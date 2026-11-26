// A replay that grows while a live game runs: arrays are pre-sized for the whole match and
// frames streamed from the WebAssembly core are decoded into them (same format as files).
import { decodeFrame } from '../replay/parser';
import type { Replay, ReplayHeader } from '../replay/types';

export function createLiveReplay(header: ReplayHeader): Replay {
  const cap = header.max_ticks + 2;
  const n = header.soldiers_per_team * 2;
  return {
    formatVersion: header.format_version,
    header,
    frameCount: 0,
    soldierCount: n,
    unit: header.position_unit_m ?? 0.001,
    ticks: new Uint32Array(cap),
    x: new Float32Array(cap * n),
    y: new Float32Array(cap * n),
    heading: new Float32Array(cap * n),
    hp: new Uint8Array(cap * n),
    mag: new Uint8Array(cap * n),
    reserve: new Uint8Array(cap * n),
    flags: new Uint8Array(cap * n),
    reloadProgress: new Uint8Array(cap * n),
    events: [],
    debug: [],
    sizeBytes: 0,
  };
}

/** Append frames (concatenated frame records) to a live replay. Returns how many were added. */
export function appendFrames(r: Replay, bytes: Uint8Array): number {
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let i = 0;
  let added = 0;
  const dbg = r.header.debug_channel;
  const nIn = dbg?.enabled ? dbg.inputs : 0;
  const nOut = dbg?.enabled ? dbg.outputs : 0;
  while (i < bytes.length) {
    i = decodeFrame(bytes, dv, i, r, r.frameCount, nIn, nOut);
    r.frameCount++;
    added++;
  }
  r.sizeBytes += bytes.length;
  return added;
}
