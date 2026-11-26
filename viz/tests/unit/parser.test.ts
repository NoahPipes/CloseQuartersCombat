import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseReplay, ReplayFormatError, isGzip } from '../../src/replay/parser';
import { buildTracers, lerpAngle, soldierAt, tracerDistance } from '../../src/replay/interpolate';
import { EV, FLAG, FORMAT_VERSION, MAGIC, PAYLOAD_BYTES, SOLDIER_RECORD_BYTES, sharedSchema } from '../../src/replay/schema';

const root = resolve(__dirname, '../../..');
const gz = new Uint8Array(readFileSync(resolve(root, 'schemas/sample.cqr')));
const summary = JSON.parse(readFileSync(resolve(root, 'schemas/sample.summary.json'), 'utf8'));
const replay = parseReplay(new Uint8Array(gunzipSync(gz)));

function close(a: number, b: number, tol = 1e-4) {
  expect(Math.abs(a - b)).toBeLessThanOrEqual(tol);
}

describe('shared schema constants (ARC-05)', () => {
  it('match schemas/replay_v1.json', () => {
    expect(sharedSchema.magic).toBe(MAGIC);
    expect(sharedSchema.format_version).toBe(FORMAT_VERSION);
    expect(sharedSchema.soldier_record_bytes).toBe(SOLDIER_RECORD_BYTES);
    expect(1 << sharedSchema.flag_bits.alive).toBe(FLAG.alive);
    expect(1 << sharedSchema.flag_bits.moving).toBe(FLAG.moving);
    expect(1 << sharedSchema.flag_bits.sprinting).toBe(FLAG.sprinting);
    expect(1 << sharedSchema.flag_bits.reloading).toBe(FLAG.reloading);
    expect(1 << sharedSchema.flag_bits.fired).toBe(FLAG.fired);
    expect(1 << sharedSchema.flag_bits.hit).toBe(FLAG.hit);
    expect(1 << sharedSchema.flag_bits.sent_command).toBe(FLAG.sentCommand);
    for (const [name, code] of Object.entries(sharedSchema.event_codes)) {
      expect(EV[name as keyof typeof EV]).toBe(code);
      expect(PAYLOAD_BYTES[code as number]).toBe((sharedSchema.event_payload_bytes as Record<string, number>)[name]);
    }
  });
});

describe('sample.cqr parser (DATA-02)', () => {
  it('is gzip and has the expected header', () => {
    expect(isGzip(gz)).toBe(true);
    expect(replay.header.format).toBe('cqc-replay');
    expect(replay.header).toEqual(summary.header);
    expect(replay.frameCount).toBe(summary.frame_count);
    expect(replay.soldierCount).toBe(summary.header.soldiers_per_team * 2);
  });

  it('decodes the same event counts and kills as the simulator', () => {
    const counts: Record<string, number> = {};
    const kills: unknown[] = [];
    let debugCount = 0;
    for (let f = 0; f < replay.frameCount; f++) {
      for (const e of replay.events[f]) {
        counts[e.type] = (counts[e.type] ?? 0) + 1;
        if (e.type === 'Kill') kills.push({ tick: replay.ticks[f], killer: e.killer, victim: e.victim, friendly: e.friendly });
      }
      debugCount += replay.debug[f].length;
    }
    expect(counts).toEqual(summary.event_counts);
    expect(kills).toEqual(summary.kills);
    expect(debugCount).toBe(summary.debug_record_count);
  });

  it('decodes the same frames as the simulator', () => {
    for (const { index, frame } of summary.frames) {
      expect(replay.ticks[index]).toBe(frame.tick);
      frame.soldiers.forEach((s: Record<string, number>, i: number) => {
        const k = index * replay.soldierCount + i;
        close(replay.x[k], s.x);
        close(replay.y[k], s.y);
        close(replay.heading[k], s.heading);
        expect(replay.hp[k]).toBe(s.hp);
        expect(replay.mag[k]).toBe(s.mag);
        expect(replay.reserve[k]).toBe(s.reserve);
        expect(replay.flags[k]).toBe(s.flags);
        expect(replay.reloadProgress[k]).toBe(s.reload_progress);
      });
      expect(replay.events[index].length).toBe(frame.events.length);
      replay.events[index].forEach((e, j) => {
        const want = frame.events[j];
        expect(e.type).toBe(want.type);
        for (const [key, v] of Object.entries(want)) {
          const got = (e as Record<string, unknown>)[key];
          if (typeof v === 'number') close(got as number, v);
          else expect(got).toEqual(v);
        }
      });
      expect(replay.debug[index].length).toBe(frame.debug.length);
      replay.debug[index].forEach((d, j) => {
        expect(d.soldier).toBe(frame.debug[j].soldier);
        expect(Array.from(d.inputs)).toEqual(frame.debug[j].inputs);
        expect(Array.from(d.outputs)).toEqual(frame.debug[j].outputs);
      });
    }
  });

  it('reconstructs bullets and their endpoints', () => {
    const tracers = buildTracers(replay);
    expect(tracers.length).toBe(summary.event_counts.ShotFired);
    for (const t of tracers) {
      expect(t.endKind).not.toBe('none');
      expect(t.endFrame).toBeGreaterThanOrEqual(t.frame);
      // Endpoint lies on the shot line (within quantization).
      const dx = t.ex - t.ox;
      const dy = t.ey - t.oy;
      const cross = Math.abs(dx * Math.sin(t.angle) - dy * Math.cos(t.angle));
      expect(cross).toBeLessThan(0.02 + t.length * 2e-4);
      expect(tracerDistance(replay, t, t.endFrame)).toBeCloseTo(t.length, 5);
      expect(tracerDistance(replay, t, t.frame - 1)).toBe(0);
    }
  });
});

describe('parser robustness', () => {
  function minimal(code: number, payload: number[], version = 1): Uint8Array {
    const header = new TextEncoder().encode(
      JSON.stringify({ soldiers_per_team: 1, position_unit_m: 0.001, debug_channel: { inputs: 0, outputs: 0 } }),
    );
    const parts: number[] = [...'CQCR'].map((c) => c.charCodeAt(0));
    parts.push(version & 255, version >> 8);
    parts.push(header.length & 255, (header.length >> 8) & 255, 0, 0);
    parts.push(...header);
    parts.push(1, 0, 0, 0); // one frame
    parts.push(5, 0, 0, 0); // tick 5
    parts.push(...new Array(24).fill(0));
    parts.push(1, 0, code, payload.length, ...payload, 0);
    return new Uint8Array(parts);
  }
  it('skips unknown events using payload_len', () => {
    const r = parseReplay(minimal(200, [1, 2, 3]));
    expect(r.ticks[0]).toBe(5);
    expect(r.events[0]).toEqual([{ type: 'Unknown', code: 200, len: 3 }]);
  });
  it('rejects unknown versions with a clear message', () => {
    expect(() => parseReplay(minimal(8, [0], 2))).toThrow(ReplayFormatError);
    expect(() => parseReplay(minimal(8, [0], 2))).toThrow(/version 2/);
    expect(() => parseReplay(new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]))).toThrow(/magic/);
  });
  it('rejects truncated files', () => {
    const b = minimal(8, [3]);
    expect(() => parseReplay(b.subarray(0, b.length - 2))).toThrow(ReplayFormatError);
  });
});

describe('interpolation', () => {
  it('wraps heading around ±180°', () => {
    const a = (179 * Math.PI) / 180;
    const b = (-179 * Math.PI) / 180;
    const mid = lerpAngle(a, b, 0.5);
    expect(Math.abs(Math.abs(mid) - Math.PI)).toBeLessThan(1e-9);
    const q = lerpAngle(a, b, 0.25);
    expect(q).toBeCloseTo((179.5 * Math.PI) / 180, 9);
    expect(lerpAngle(-0.1, 0.1, 0.5)).toBeCloseTo(0, 12);
  });
  it('interpolates soldier positions between frames', () => {
    const out = { x: 0, y: 0, heading: 0 };
    soldierAt(replay, 0, 10.5, out);
    const k0 = 10 * replay.soldierCount;
    const k1 = 11 * replay.soldierCount;
    close(out.x, (replay.x[k0] + replay.x[k1]) / 2, 1e-5);
  });
});
