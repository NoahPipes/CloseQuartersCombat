import { describe, expect, it } from 'vitest';
import { falloffFor, gunshotStride, panFor, VoicePool } from '../../src/audio/mixing';

const cam = { cx: 15, cy: 15, zoom: 1, arenaM: 30 };

describe('audio mixing', () => {
  it('pans by x relative to the camera centre', () => {
    expect(panFor(15, cam)).toBe(0);
    expect(panFor(0, cam)).toBe(-1);
    expect(panFor(30, cam)).toBe(1);
    expect(panFor(22.5, cam)).toBeCloseTo(0.5);
    expect(panFor(17, { ...cam, zoom: 4 })).toBeCloseTo(2 / 3.75);
  });
  it('falls off with distance only when zoomed in', () => {
    expect(falloffFor(0, 0, cam)).toBe(1);
    const z = { ...cam, zoom: 4 };
    expect(falloffFor(15, 15, z)).toBe(1);
    expect(falloffFor(29, 29, z)).toBeLessThan(0.5);
  });
  it('thins gunshots above 2x speed', () => {
    expect(gunshotStride(1)).toBe(1);
    expect(gunshotStride(2)).toBe(1);
    expect(gunshotStride(4)).toBe(2);
    expect(gunshotStride(8)).toBe(4);
  });
  it('limits voices and steals the oldest', () => {
    const stopped: number[] = [];
    const pool = new VoicePool<number>(12, (v) => stopped.push(v));
    for (let i = 0; i < 15; i++) pool.add(i, 0, 1);
    expect(pool.size).toBe(12);
    expect(stopped).toEqual([0, 1, 2]);
    // Finished voices free their slots.
    pool.add(99, 5, 1);
    expect(pool.size).toBe(1);
  });
});
