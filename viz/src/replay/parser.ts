// .cqr replay parser (VIZ-02, DATA-01). Handles gzip transparently.
import { FORMAT_VERSION, MAGIC, PAYLOAD_BYTES, SOLDIER_RECORD_BYTES } from './schema';
import type { DebugRecord, Replay, ReplayEvent, ReplayHeader } from './types';

export class ReplayFormatError extends Error {}

const EMPTY_EVENTS: ReplayEvent[] = [];
const EMPTY_DEBUG: DebugRecord[] = [];

export function isGzip(b: Uint8Array): boolean {
  return b.length >= 2 && b[0] === 0x1f && b[1] === 0x8b;
}

/** Decompress gzip in the browser (DecompressionStream) when needed. */
export async function decompress(b: Uint8Array): Promise<Uint8Array> {
  if (!isGzip(b)) return b;
  const ds = new DecompressionStream('gzip');
  const stream = new Blob([b as BlobPart]).stream().pipeThrough(ds);
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

export async function loadReplay(buf: ArrayBuffer | Uint8Array): Promise<Replay> {
  const b = buf instanceof Uint8Array ? buf : new Uint8Array(buf);
  const raw = await decompress(b);
  const r = parseReplay(raw);
  r.sizeBytes = b.length;
  return r;
}

export function decodeAngle(u: number): number {
  const a = (u / 65536) * Math.PI * 2;
  return a >= Math.PI ? a - Math.PI * 2 : a;
}

/** Parse an uncompressed replay. */
export function parseReplay(b: Uint8Array): Replay {
  const dv = new DataView(b.buffer, b.byteOffset, b.byteLength);
  let i = 0;
  const need = (n: number) => {
    if (i + n > b.length) throw new ReplayFormatError(`unexpected end of replay at byte ${i}`);
  };
  need(10);
  const magic = String.fromCharCode(b[0], b[1], b[2], b[3]);
  if (magic !== MAGIC) throw new ReplayFormatError('Not a CloseQuartersCombat replay (bad magic).');
  const version = dv.getUint16(4, true);
  if (version !== FORMAT_VERSION) {
    throw new ReplayFormatError(
      `Unsupported replay format version ${version}. This visualizer reads version ${FORMAT_VERSION}; please update it.`,
    );
  }
  const hlen = dv.getUint32(6, true);
  i = 10;
  need(hlen);
  const header = JSON.parse(new TextDecoder().decode(b.subarray(i, i + hlen))) as ReplayHeader;
  i += hlen;
  const n = header.soldiers_per_team * 2;
  const unit = header.position_unit_m ?? 0.001;
  const nIn = header.debug_channel?.enabled === false ? 0 : (header.debug_channel?.inputs ?? 0);
  const nOut = header.debug_channel?.enabled === false ? 0 : (header.debug_channel?.outputs ?? 0);
  need(4);
  const frameCount = dv.getUint32(i, true);
  i += 4;
  const ticks = new Uint32Array(frameCount);
  const x = new Float32Array(frameCount * n);
  const y = new Float32Array(frameCount * n);
  const heading = new Float32Array(frameCount * n);
  const hp = new Uint8Array(frameCount * n);
  const mag = new Uint8Array(frameCount * n);
  const reserve = new Uint8Array(frameCount * n);
  const flags = new Uint8Array(frameCount * n);
  const reloadProgress = new Uint8Array(frameCount * n);
  const events: ReplayEvent[][] = new Array(frameCount);
  const debug: DebugRecord[][] = new Array(frameCount);
  const r: Replay = {
    formatVersion: version,
    header,
    frameCount,
    soldierCount: n,
    unit,
    ticks,
    x,
    y,
    heading,
    hp,
    mag,
    reserve,
    flags,
    reloadProgress,
    events,
    debug,
    sizeBytes: b.length,
  };
  for (let f = 0; f < frameCount; f++) i = decodeFrame(b, dv, i, r, f, nIn, nOut);
  if (i !== b.length) throw new ReplayFormatError(`${b.length - i} trailing bytes after the last frame`);
  return r;
}


/**
 * Decode one frame starting at byte `i` of `b` into slot `f` of `r`'s arrays.
 * Returns the offset just after the frame. Shared by file parsing and live play.
 */
export function decodeFrame(b: Uint8Array, dv: DataView, i: number, r: Replay, f: number, nIn: number, nOut: number): number {
  const n = r.soldierCount;
  const unit = r.unit;
  const need = (k: number) => {
    if (i + k > b.length) throw new ReplayFormatError(`unexpected end of replay at byte ${i}`);
  };
  need(4 + n * SOLDIER_RECORD_BYTES + 2);
  r.ticks[f] = dv.getUint32(i, true);
  i += 4;
  for (let s = 0; s < n; s++) {
    const k = f * n + s;
    r.x[k] = dv.getUint16(i, true) * unit;
    r.y[k] = dv.getUint16(i + 2, true) * unit;
    r.heading[k] = decodeAngle(dv.getUint16(i + 4, true));
    r.hp[k] = b[i + 6];
    r.mag[k] = b[i + 7];
    r.reserve[k] = b[i + 8];
    r.flags[k] = b[i + 9];
    r.reloadProgress[k] = b[i + 10];
    i += SOLDIER_RECORD_BYTES;
  }
  const ne = dv.getUint16(i, true);
  i += 2;
  if (ne === 0) {
    r.events[f] = EMPTY_EVENTS;
  } else {
    const evs: ReplayEvent[] = [];
    for (let e = 0; e < ne; e++) {
      need(2);
      const code = b[i];
      const len = b[i + 1];
      i += 2;
      need(len);
      evs.push(decodeEvent(code, len, dv, i, unit));
      i += len;
    }
    r.events[f] = evs;
  }
  need(1);
  const nd = b[i];
  i += 1;
  if (nd === 0) {
    r.debug[f] = EMPTY_DEBUG;
  } else {
    const recs: DebugRecord[] = [];
    for (let d = 0; d < nd; d++) {
      need(1 + nIn + nOut);
      const soldier = b[i];
      const inputs = b.slice(i + 1, i + 1 + nIn);
      const outputs = new Int8Array(b.slice(i + 1 + nIn, i + 1 + nIn + nOut).buffer);
      recs.push({ soldier, inputs, outputs });
      i += 1 + nIn + nOut;
    }
    r.debug[f] = recs;
  }
  return i;
}

/** Soldier ids in a heard-by bitmask of `bytes` bytes (bit k of byte i = soldier 8 i + k). */
function heardIds(dv: DataView, offset: number, bytes: number): number[] {
  const ids: number[] = [];
  for (let b = 0; b < bytes; b++) {
    const v = dv.getUint8(offset + b);
    if (v === 0) continue;
    for (let k = 0; k < 8; k++) if (v & (1 << k)) ids.push(b * 8 + k);
  }
  return ids;
}

function decodeEvent(code: number, len: number, dv: DataView, i: number, unit: number): ReplayEvent {
  const u8 = (o: number) => dv.getUint8(i + o);
  const u16 = (o: number) => dv.getUint16(i + o, true);
  const known = PAYLOAD_BYTES[code];
  if (known === undefined || len < known) return { type: 'Unknown', code, len };
  switch (code) {
    case 1:
      return { type: 'ShotFired', shooter: u8(0), bullet: u16(1), x: u16(3) * unit, y: u16(5) * unit, angle: decodeAngle(u16(7)) };
    case 2:
      return { type: 'BulletHitWall', bullet: u16(0), x: u16(2) * unit, y: u16(4) * unit, face: u8(6) };
    case 3:
      return {
        type: 'BulletHitSoldier',
        bullet: u16(0),
        target: u8(2),
        x: u16(3) * unit,
        y: u16(5) * unit,
        damage: u8(7),
        quality: u8(8) / 255,
        critical: u8(9) !== 0,
      };
    case 4:
      return { type: 'BulletExpired', bullet: u16(0) };
    case 5:
      return { type: 'Kill', killer: u8(0), victim: u8(1), friendly: u8(2) !== 0 };
    case 6:
      return { type: 'ReloadStart', soldier: u8(0), duration_ms: u16(1) };
    case 7:
      return { type: 'ReloadEnd', soldier: u8(0), mag: u8(1) };
    case 8:
      return { type: 'DryFire', soldier: u8(0) };
    case 9:
      return { type: 'Command', soldier: u8(0), command: u8(1), heard_by: heardIds(dv, i + 2, len - 2) };
    case 10:
      return { type: 'MatchEnd', winner: u8(0), reason: u8(1) };
    default:
      return { type: 'Unknown', code, len };
  }
}
