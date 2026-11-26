// Plain 2D-canvas renderer (milestone M5 minimal viewer; also a fallback if WebGL is unavailable).
import { buildTracers, soldierAt, tracerDistance } from '../replay/interpolate';
import type { Replay, Tracer } from '../replay/types';

const BLUE = '#2F6FD6';
const RED = '#D63B2F';

export class Canvas2DRenderer {
  private ctx: CanvasRenderingContext2D;
  private tracers: Tracer[];
  private walls: HTMLCanvasElement;
  private pose = { x: 0, y: 0, heading: 0 };

  constructor(
    public canvas: HTMLCanvasElement,
    public replay: Replay,
  ) {
    const c = canvas.getContext('2d');
    if (!c) throw new Error('2D canvas unavailable');
    this.ctx = c;
    this.tracers = buildTracers(replay);
    this.walls = this.renderStatic(512);
  }

  private renderStatic(px: number): HTMLCanvasElement {
    const r = this.replay;
    const n = r.header.map.grid_size;
    const c = document.createElement('canvas');
    c.width = c.height = px;
    const g = c.getContext('2d')!;
    const s = px / n;
    g.fillStyle = '#EEF0F2';
    g.fillRect(0, 0, px, px);
    g.strokeStyle = '#DDE1E5';
    g.lineWidth = 1;
    for (let i = 0; i <= n; i++) {
      g.beginPath();
      g.moveTo(i * s, 0);
      g.lineTo(i * s, px);
      g.moveTo(0, i * s);
      g.lineTo(px, i * s);
      g.stroke();
    }
    g.fillStyle = '#4A4F57';
    r.header.map.rows.forEach((row, y) => {
      for (let x = 0; x < row.length; x++) if (row[x] === '#') g.fillRect(x * s, y * s, s + 0.5, s + 0.5);
    });
    return c;
  }

  draw(pos: number): void {
    const { ctx, canvas, replay: r } = this;
    const w = canvas.width;
    const h = canvas.height;
    const arena = r.header.map.grid_size * r.header.map.tile_size_m;
    const scale = Math.min(w, h) / arena;
    const ox = (w - arena * scale) / 2;
    const oy = (h - arena * scale) / 2;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.fillStyle = '#1C1F24';
    ctx.fillRect(0, 0, w, h);
    ctx.drawImage(this.walls, ox, oy, arena * scale, arena * scale);
    ctx.setTransform(scale, 0, 0, scale, ox, oy);
    // Tracers: dashed trail from the muzzle, fading over 250 ms after impact.
    const fadeFrames = 0.25 * r.header.tick_rate;
    ctx.lineWidth = 0.05;
    ctx.setLineDash([0.3, 0.2]);
    for (const t of this.tracers) {
      if (pos < t.frame - 1 || pos > t.endFrame + fadeFrames) continue;
      const d = tracerDistance(r, t, pos);
      const alpha = pos > t.endFrame ? 1 - (pos - t.endFrame) / fadeFrames : 1;
      ctx.strokeStyle = `rgba(255, 200, 80, ${0.9 * alpha})`;
      ctx.beginPath();
      ctx.moveTo(t.ox, t.oy);
      ctx.lineTo(t.ox + Math.cos(t.angle) * d, t.oy + Math.sin(t.angle) * d);
      ctx.stroke();
    }
    ctx.setLineDash([]);
    const n = r.soldierCount;
    const rad = r.header.soldier_radius;
    const f = Math.min(r.frameCount - 1, Math.max(0, Math.floor(pos)));
    for (const pass of [0, 1]) {
      for (let s = 0; s < n; s++) {
        const alive = (r.flags[f * n + s] & 1) !== 0;
        if ((pass === 0) === alive) continue;
        const p = soldierAt(r, s, pos, this.pose);
        const col = s < n / 2 ? BLUE : RED;
        ctx.globalAlpha = alive ? 1 : 0.3;
        const fx = Math.cos(p.heading);
        const fy = Math.sin(p.heading);
        // Gun on the right side, pointing along the heading.
        ctx.strokeStyle = '#22252A';
        ctx.lineWidth = 0.08;
        ctx.beginPath();
        ctx.moveTo(p.x - fy * 0.15, p.y + fx * 0.15);
        ctx.lineTo(p.x - fy * 0.15 + fx * 0.35, p.y + fx * 0.15 + fy * 0.35);
        ctx.stroke();
        ctx.fillStyle = col;
        ctx.beginPath();
        ctx.arc(p.x, p.y, rad, 0, Math.PI * 2);
        ctx.fill();
        ctx.lineWidth = 0.04;
        ctx.stroke();
      }
    }
    ctx.globalAlpha = 1;
  }
}
