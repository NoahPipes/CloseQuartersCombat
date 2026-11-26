import { describe, expect, it } from 'vitest';
import { formatClock, Playback, SPEEDS } from '../../src/player/playback';

describe('playback clock', () => {
  it('advances at the tick rate times speed and stops at the end', () => {
    const p = new Playback(601, 60);
    p.toggle();
    p.update(1000);
    expect(p.pos).toBeCloseTo(60, 6);
    p.faster();
    p.update(1000);
    expect(p.pos).toBeCloseTo(180, 6);
    p.update(100000);
    expect(p.pos).toBe(600);
    expect(p.playing).toBe(false);
    p.toggle();
    expect(p.pos).toBe(0);
  });
  it('steps, seeks and clamps', () => {
    const p = new Playback(100, 60);
    p.seek(50.6);
    p.step(1);
    expect(p.pos).toBe(52);
    p.step(-100);
    expect(p.pos).toBe(0);
    p.seekSeconds(5);
    expect(p.pos).toBe(99);
    for (let i = 0; i < 20; i++) p.slower();
    expect(p.speed).toBe(SPEEDS[0]);
  });
  it('formats the match clock', () => {
    expect(formatClock(0, 60)).toBe('0:00.0');
    expect(formatClock(60 * 75 + 30, 60)).toBe('1:15.5');
  });
});
