import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseReplay } from '../../src/replay/parser';
import { analyze, countUpTo, debugFrameAt, mvp } from '../../src/replay/analysis';

const root = resolve(__dirname, '../../..');
const replay = parseReplay(new Uint8Array(gunzipSync(readFileSync(resolve(root, 'schemas/sample.cqr')))));
const summary = JSON.parse(readFileSync(resolve(root, 'schemas/sample.summary.json'), 'utf8'));

describe('replay analysis', () => {
  const a = analyze(replay);
  it('matches header statistics', () => {
    expect(a.kills.length).toBe(summary.event_counts.Kill ?? 0);
    const shots0 = a.shotFrames.slice(0, 10).reduce((s, v) => s + v.length, 0);
    expect(shots0).toBe(replay.header.stats['0'].shots);
    const hits1 = a.hitFrames.slice(10).reduce((s, v) => s + v.length, 0);
    expect(hits1).toBe(replay.header.stats['1'].hits);
    const last = replay.frameCount - 1;
    expect(a.alive[0][last]).toBe(replay.header.stats['0'].survivors);
    expect(a.alive[1][last]).toBe(replay.header.stats['1'].survivors);
    expect(a.alive[0][0]).toBe(10);
  });
  it('binary searches', () => {
    expect(countUpTo([1, 3, 3, 7], 3)).toBe(3);
    expect(countUpTo([1, 3, 3, 7], 0)).toBe(0);
    expect(countUpTo([], 5)).toBe(0);
    const f = debugFrameAt(a, 10);
    expect(f).toBeLessThanOrEqual(10);
    expect(replay.debug[f].length).toBeGreaterThan(0);
    expect(debugFrameAt(a, 0)).toBe(-1);
    expect(a.damageDealt[mvp(a)]).toBe(Math.max(...a.damageDealt));
  });
});
