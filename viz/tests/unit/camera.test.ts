import { describe, expect, it } from 'vitest';
import { Camera } from '../../src/render/camera';

describe('camera', () => {
  it('fits, round-trips coordinates and zooms around the cursor', () => {
    const c = new Camera(100, 800, 600);
    c.resize(800, 600);
    expect(c.isFit).toBe(true);
    const [sx, sy] = c.toScreen(50, 50);
    expect(sx).toBeCloseTo(400);
    expect(sy).toBeCloseTo(300);
    const [wx, wy] = c.toWorld(123, 456);
    const back = c.toScreen(wx, wy);
    expect(back[0]).toBeCloseTo(123);
    expect(back[1]).toBeCloseTo(456);
    const before = c.toWorld(200, 100);
    c.zoomAt(200, 100, 2);
    const after = c.toWorld(200, 100);
    expect(after[0]).toBeCloseTo(before[0], 6);
    expect(after[1]).toBeCloseTo(before[1], 6);
    expect(c.zoom).toBeCloseTo(2);
    c.fit();
    expect(c.zoom).toBeCloseTo(1);
  });
});
