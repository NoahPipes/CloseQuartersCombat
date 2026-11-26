// Frame interpolation and bullet reconstruction.
import type { Replay, Tracer } from './types';

/** Shortest-path angle interpolation (handles wrap-around at ±π). */
export function lerpAngle(a: number, b: number, t: number): number {
  let d = b - a;
  while (d > Math.PI) d -= Math.PI * 2;
  while (d < -Math.PI) d += Math.PI * 2;
  let r = a + d * t;
  if (r >= Math.PI) r -= Math.PI * 2;
  if (r < -Math.PI) r += Math.PI * 2;
  return r;
}

export interface SoldierView {
  x: number;
  y: number;
  heading: number;
}

/** Interpolated pose of soldier `s` at fractional frame `pos` (0..frameCount-1). */
export function soldierAt(r: Replay, s: number, pos: number, out: SoldierView): SoldierView {
  const f0 = Math.max(0, Math.min(r.frameCount - 1, Math.floor(pos)));
  const f1 = Math.min(r.frameCount - 1, f0 + 1);
  const t = Math.max(0, Math.min(1, pos - f0));
  const k0 = f0 * r.soldierCount + s;
  const k1 = f1 * r.soldierCount + s;
  // Do not interpolate across death (dead bodies stay put).
  const alive1 = (r.flags[k1] & 1) !== 0;
  const tt = alive1 ? t : 0;
  out.x = r.x[k0] + (r.x[k1] - r.x[k0]) * tt;
  out.y = r.y[k0] + (r.y[k1] - r.y[k0]) * tt;
  out.heading = lerpAngle(r.heading[k0], r.heading[k1], tt);
  return out;
}

/** Reconstruct every bullet from its ShotFired event and terminating event. */
export function buildTracers(r: Replay): Tracer[] {
  const n = r.header.soldiers_per_team;
  const open = new Map<number, Tracer>();
  const all: Tracer[] = [];
  for (let f = 0; f < r.frameCount; f++) {
    for (const e of r.events[f]) {
      if (e.type === 'ShotFired') {
        const t: Tracer = {
          bullet: e.bullet,
          shooter: e.shooter,
          team: e.shooter >= n ? 1 : 0,
          frame: f,
          ox: e.x,
          oy: e.y,
          angle: e.angle,
          length: Infinity,
          endFrame: r.frameCount - 1,
          endKind: 'none',
          ex: e.x,
          ey: e.y,
        };
        open.set(e.bullet, t);
        all.push(t);
      } else if (e.type === 'BulletHitWall' || e.type === 'BulletHitSoldier') {
        const t = open.get(e.bullet);
        if (t) {
          t.endFrame = f;
          t.endKind = e.type === 'BulletHitWall' ? 'wall' : 'soldier';
          t.ex = e.x;
          t.ey = e.y;
          t.length = Math.hypot(e.x - t.ox, e.y - t.oy);
          open.delete(e.bullet);
        }
      } else if (e.type === 'BulletExpired') {
        const t = open.get(e.bullet);
        if (t) {
          t.endFrame = f;
          t.endKind = 'expired';
          t.length = r.header.weapon.max_range_m ?? 60;
          t.ex = t.ox + Math.cos(t.angle) * t.length;
          t.ey = t.oy + Math.sin(t.angle) * t.length;
          open.delete(e.bullet);
        }
      }
    }
  }
  return all;
}

/**
 * Distance a bullet has travelled at fractional frame `pos`. The bullet is created during the
 * step that produced frame `t.frame` and moves `speed * dt` in that same step.
 */
export function tracerDistance(r: Replay, t: Tracer, pos: number): number {
  const dt = 1 / r.header.tick_rate;
  const travelled = (pos - (t.frame - 1)) * r.header.weapon.muzzle_velocity_mps * dt;
  return Math.max(0, Math.min(t.length, travelled));
}
