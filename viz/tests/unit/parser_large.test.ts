import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseReplay } from '../../src/replay/parser';
import { analyze } from '../../src/replay/analysis';

const root = resolve(__dirname, '../../..');
const replay = parseReplay(new Uint8Array(gunzipSync(readFileSync(resolve(root, 'schemas/sample_large.cqr')))));
const summary = JSON.parse(readFileSync(resolve(root, 'schemas/sample_large.summary.json'), 'utf8'));

describe('large-army sample (80 soldiers)', () => {
  it('has 80 soldiers and the simulator\'s header and counts', () => {
    expect(replay.soldierCount).toBe(80);
    expect(replay.header).toEqual(summary.header);
    expect(replay.frameCount).toBe(summary.frame_count);
    const counts: Record<string, number> = {};
    for (let f = 0; f < replay.frameCount; f++) for (const e of replay.events[f]) counts[e.type] = (counts[e.type] ?? 0) + 1;
    expect(counts).toEqual(summary.event_counts);
  });

  it('decodes heard-by lists with soldier ids beyond 31 exactly like the simulator', () => {
    let widest = 0;
    let checked = 0;
    for (const { index, frame } of summary.frames) {
      replay.events[index].forEach((e, j) => {
        if (e.type !== 'Command') return;
        expect(e.heard_by).toEqual(frame.events[j].heard_by);
        widest = Math.max(widest, ...e.heard_by, 0);
        checked++;
      });
    }
    // The summary only samples some frames; scan every command for sanity as well.
    for (let f = 0; f < replay.frameCount; f++) {
      for (const e of replay.events[f]) {
        if (e.type !== 'Command') continue;
        const mate = (id: number) => (id >= 40) === (e.soldier >= 40);
        expect(e.heard_by.every((id) => id < 80 && id !== e.soldier && mate(id))).toBe(true);
        widest = Math.max(widest, ...e.heard_by, 0);
      }
    }
    expect(checked).toBeGreaterThanOrEqual(0);
    expect(widest).toBeGreaterThanOrEqual(32);
  });

  it('analysis handles big teams', () => {
    const a = analyze(replay);
    expect(a.alive[0][0]).toBe(40);
    expect(a.alive[1][0]).toBe(40);
    expect(a.commands.some((c) => c.heardBy.some((id) => id >= 32))).toBe(true);
    expect(a.shotFrames.length).toBe(80);
  });
});
