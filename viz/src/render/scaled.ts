// Graphics wrapper that draws in centimetres. Pixi chooses circle/arc segment counts from the
// radius in local units, so drawing a 0.25 m soldier directly would give an octagon when zoomed.
import { Graphics, type ColorSource } from 'pixi.js';

export const UNITS = 100;

type StrokeOpts = { width: number; color: ColorSource; alpha?: number };
type FillOpts = { color: ColorSource; alpha?: number };

export class WGraphics {
  readonly g = new Graphics();
  constructor() {
    this.g.scale.set(1 / UNITS);
  }
  clear(): this {
    this.g.clear();
    return this;
  }
  moveTo(x: number, y: number): this {
    this.g.moveTo(x * UNITS, y * UNITS);
    return this;
  }
  lineTo(x: number, y: number): this {
    this.g.lineTo(x * UNITS, y * UNITS);
    return this;
  }
  arc(x: number, y: number, r: number, a0: number, a1: number): this {
    this.g.arc(x * UNITS, y * UNITS, r * UNITS, a0, a1);
    return this;
  }
  circle(x: number, y: number, r: number): this {
    this.g.circle(x * UNITS, y * UNITS, r * UNITS);
    return this;
  }
  rect(x: number, y: number, w: number, h: number): this {
    this.g.rect(x * UNITS, y * UNITS, w * UNITS, h * UNITS);
    return this;
  }
  poly(points: number[]): this {
    this.g.poly(points.map((v) => v * UNITS));
    return this;
  }
  fill(o: FillOpts): this {
    this.g.fill(o);
    return this;
  }
  stroke(o: StrokeOpts): this {
    this.g.stroke({ ...o, width: o.width * UNITS });
    return this;
  }
}
