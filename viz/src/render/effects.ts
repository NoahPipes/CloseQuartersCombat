// Event-driven visual effects (SPEC 17.6–17.8): muzzle flashes, shell casings, sparks, dust,
// hit puffs, floating damage numbers, speech bubbles, hearing rings, kill feed and decals.
// Particles are analytic functions of their birth time, so pausing freezes them and seeking
// rebuilds the last 0.5 s exactly (SPEC 17.10). Objects are pooled (VIZ-06).
import type { Replay, ReplayEvent } from '../replay/types';

export type ParticleKind = 'spark' | 'dust' | 'puff' | 'casing' | 'mag' | 'flash';

export interface Particle {
  kind: ParticleKind;
  t0: number;
  life: number;
  x: number;
  y: number;
  vx: number;
  vy: number;
  /** Velocity damping per second. */
  drag: number;
  size: number;
  color: number;
  rot: number;
  spin: number;
}

export interface FloatText {
  t0: number;
  x: number;
  y: number;
  text: string;
  color: string;
}

export interface Bubble {
  t0: number;
  soldier: number;
  command: number;
}

export interface Ring {
  t0: number;
  x: number;
  y: number;
  radius: number;
  command: number;
}

export interface FeedEntry {
  t0: number;
  killer: number;
  victim: number;
  friendly: boolean;
}

export interface Decal {
  kind: 'hole' | 'casing' | 'body';
  x: number;
  y: number;
  angle: number;
  team: number;
}

export interface EffectSettings {
  reduceGore: boolean;
  damageNumbers: boolean;
}

/** Deterministic pseudo-random numbers from integer keys (stable across rebuilds). */
export function hash01(a: number, b: number): number {
  let h = (Math.imul(a ^ 0x9e3779b9, 0x85ebca6b) ^ Math.imul(b + 0x632be5ab, 0xc2b2ae35)) >>> 0;
  h ^= h >>> 15;
  h = Math.imul(h, 0x2c1b3c6d) >>> 0;
  h ^= h >>> 12;
  return (h >>> 0) / 4294967296;
}

const FACE_NORMALS: [number, number][] = [
  [0, -1],
  [1, 0],
  [0, 1],
  [-1, 0],
];

export const PARTICLE_LIMIT = 1500;

export class Effects {
  particles: Particle[] = [];
  private pool: Particle[] = [];
  floats: FloatText[] = [];
  bubbles: Bubble[] = [];
  rings: Ring[] = [];
  feed: FeedEntry[] = [];
  /** Pending decals to stamp into the decal texture. */
  decals: Decal[] = [];
  /** Last hit time per soldier (for the white flash and wobble). */
  hitTime: Float64Array;
  /** Last shot time per soldier (muzzle flash). */
  shotTime: Float64Array;
  /** Time each soldier was heard a command (blink). */
  heardTime: Float64Array;
  deathTime: Float64Array;
  lastShake = -1;
  private dt: number;

  constructor(
    public replay: Replay,
    public settings: EffectSettings,
  ) {
    const n = replay.soldierCount;
    this.hitTime = new Float64Array(n).fill(-1e9);
    this.shotTime = new Float64Array(n).fill(-1e9);
    this.heardTime = new Float64Array(n).fill(-1e9);
    this.deathTime = new Float64Array(n).fill(-1e9);
    this.dt = 1 / replay.header.tick_rate;
  }

  reset(): void {
    for (const p of this.particles) this.pool.push(p);
    this.particles.length = 0;
    this.floats.length = 0;
    this.bubbles.length = 0;
    this.rings.length = 0;
    this.feed.length = 0;
    this.decals.length = 0;
    this.hitTime.fill(-1e9);
    this.shotTime.fill(-1e9);
    this.heardTime.fill(-1e9);
    this.deathTime.fill(-1e9);
    this.lastShake = -1;
  }

  private spawn(p: Omit<Particle, never>): void {
    if (this.particles.length >= PARTICLE_LIMIT) return;
    const o = this.pool.pop() ?? ({} as Particle);
    Object.assign(o, p);
    this.particles.push(o);
  }

  /** Time (s) of frame f: events of frame f happen during the step ending at f. */
  timeOf(f: number): number {
    return f * this.dt;
  }

  private soldierPos(f: number, s: number): [number, number, number] {
    const r = this.replay;
    const k = Math.max(0, Math.min(r.frameCount - 1, f)) * r.soldierCount + s;
    return [r.x[k], r.y[k], r.heading[k]];
  }

  /** Spawn effects for one event at frame f. `stampOnly` is used when rebuilding old decals. */
  onEvent(e: ReplayEvent, f: number, stampOnly = false): void {
    const t = this.timeOf(f);
    const half = this.replay.soldierCount / 2;
    switch (e.type) {
      case 'ShotFired': {
        const [, , head] = this.soldierPos(f, e.shooter);
        const rx = -Math.sin(head);
        const ry = Math.cos(head);
        // Shell casing ejected to the right; lands and stays as a decal.
        const a = hash01(e.bullet, 1);
        const sp = 1.6 + a * 1.2;
        const back = 0.3 + hash01(e.bullet, 2) * 0.5;
        const vx = rx * sp - Math.cos(head) * back;
        const vy = ry * sp - Math.sin(head) * back;
        const life = 0.45;
        const drag = 6;
        if (stampOnly) {
          const k = (1 - Math.exp(-drag * life)) / drag;
          this.decals.push({ kind: 'casing', x: e.x + vx * k, y: e.y + vy * k, angle: hash01(e.bullet, 3) * 6.28, team: 0 });
          return;
        }
        this.shotTime[e.shooter] = t;
        this.lastShake = t;
        this.spawn({ kind: 'flash', t0: t, life: 2 * this.dt, x: e.x, y: e.y, vx: 0, vy: 0, drag: 0, size: 0.35, color: 0xfff2a8, rot: e.angle, spin: 0 });
        this.spawn({ kind: 'casing', t0: t, life, x: e.x, y: e.y, vx, vy, drag, size: 0.07, color: 0xd4af37, rot: a * 6.28, spin: 25 });
        break;
      }
      case 'BulletHitWall': {
        const n = FACE_NORMALS[e.face] ?? [0, 0];
        this.decals.push({ kind: 'hole', x: e.x, y: e.y, angle: 0, team: 0 });
        if (stampOnly) return;
        for (let i = 0; i < 6; i++) {
          const ang = Math.atan2(n[1], n[0]) + (hash01(e.bullet, 10 + i) - 0.5) * 2.2;
          const sp = 3 + hash01(e.bullet, 20 + i) * 5;
          this.spawn({ kind: 'spark', t0: t, life: 0.18 + hash01(e.bullet, 30 + i) * 0.15, x: e.x, y: e.y, vx: Math.cos(ang) * sp, vy: Math.sin(ang) * sp, drag: 8, size: 0.04, color: 0xffd27a, rot: ang, spin: 0 });
        }
        for (let i = 0; i < 3; i++) {
          const ang = Math.atan2(n[1], n[0]) + (hash01(e.bullet, 40 + i) - 0.5) * 1.6;
          const sp = 0.4 + hash01(e.bullet, 50 + i) * 0.6;
          this.spawn({ kind: 'dust', t0: t, life: 0.7, x: e.x, y: e.y, vx: Math.cos(ang) * sp, vy: Math.sin(ang) * sp, drag: 3, size: 0.12 + 0.08 * hash01(e.bullet, 60 + i), color: 0xb8b2a6, rot: 0, spin: 0 });
        }
        this.onImpact?.(e.x, e.y, 'wall');
        break;
      }
      case 'BulletHitSoldier': {
        if (stampOnly) return;
        this.hitTime[e.target] = t;
        const color = this.settings.reduceGore ? 0xf2f2f2 : 0xc0392b;
        for (let i = 0; i < 5; i++) {
          const ang = hash01(e.bullet, 70 + i) * 6.283;
          const sp = 0.6 + hash01(e.bullet, 80 + i) * 1.4;
          this.spawn({ kind: 'puff', t0: t, life: 0.35, x: e.x, y: e.y, vx: Math.cos(ang) * sp, vy: Math.sin(ang) * sp, drag: 5, size: 0.08, color, rot: 0, spin: 0 });
        }
        if (this.settings.damageNumbers) {
          this.floats.push({ t0: t, x: e.x, y: e.y, text: e.critical ? `${e.damage}!` : String(e.damage), color: e.critical ? '#ff5252' : '#ffffff' });
        }
        this.onImpact?.(e.x, e.y, 'soldier');
        break;
      }
      case 'Kill': {
        const [x, y] = this.soldierPos(f, e.victim);
        this.decals.push({ kind: 'body', x, y, angle: 0, team: e.victim >= half ? 1 : 0 });
        if (stampOnly) return;
        this.deathTime[e.victim] = t;
        this.feed.push({ t0: t, killer: e.killer, victim: e.victim, friendly: e.friendly });
        if (this.feed.length > 8) this.feed.shift();
        break;
      }
      case 'ReloadStart': {
        if (stampOnly) return;
        const [x, y, head] = this.soldierPos(f, e.soldier);
        const rx = -Math.sin(head);
        const ry = Math.cos(head);
        this.spawn({ kind: 'mag', t0: t, life: 0.6, x: x + rx * 0.15, y: y + ry * 0.15, vx: rx * 0.4, vy: ry * 0.4, drag: 5, size: 0.1, color: 0x222222, rot: head, spin: 6 });
        break;
      }
      case 'DryFire': {
        if (stampOnly) return;
        const [x, y] = this.soldierPos(f, e.soldier);
        this.floats.push({ t0: t, x, y, text: 'click', color: '#cfd6e0' });
        break;
      }
      case 'Command': {
        if (stampOnly) return;
        this.bubbles = this.bubbles.filter((b) => b.soldier !== e.soldier);
        this.bubbles.push({ t0: t, soldier: e.soldier, command: e.command });
        const [x, y] = this.soldierPos(f, e.soldier);
        this.rings.push({ t0: t, x, y, radius: this.replay.header.comms.hearing_radius_m, command: e.command });
        for (let s = 0; s < this.replay.soldierCount; s++) if (e.heard_by & (1 << s)) this.heardTime[s] = t;
        break;
      }
      default:
        break;
    }
  }

  /** Optional hook for impact sounds etc. */
  onImpact?: (x: number, y: number, kind: 'wall' | 'soldier') => void;

  /** Drop expired effects. */
  prune(now: number): void {
    let w = 0;
    for (const p of this.particles) {
      if (now - p.t0 <= p.life && now >= p.t0) this.particles[w++] = p;
      else {
        if (p.kind === 'casing' && now - p.t0 > p.life) {
          const [x, y] = particlePos(p, p.life);
          this.decals.push({ kind: 'casing', x, y, angle: p.rot + p.spin * p.life, team: 0 });
        }
        this.pool.push(p);
      }
    }
    this.particles.length = w;
    this.floats = this.floats.filter((f) => now - f.t0 < 0.9 && now >= f.t0);
    this.bubbles = this.bubbles.filter((b) => now - b.t0 < 1.0 && now >= b.t0);
    this.rings = this.rings.filter((r) => now - r.t0 < 0.6 && now >= r.t0);
    this.feed = this.feed.filter((k) => now - k.t0 < 6 && now >= k.t0);
  }

  /** Process every event in frames (from, to]. */
  crossFrames(from: number, to: number, cb?: (e: ReplayEvent, f: number) => void): void {
    for (let f = Math.max(0, from + 1); f <= to; f++) {
      for (const e of this.replay.events[f]) {
        this.onEvent(e, f);
        cb?.(e, f);
      }
    }
  }

  /** Rebuild after a seek: decals from all earlier frames, live effects for the last `window` s. */
  rebuild(frame: number, windowS = 0.5): void {
    this.reset();
    const start = Math.max(0, frame - Math.round(windowS / this.dt));
    for (let f = 0; f <= start; f++) for (const e of this.replay.events[f]) this.onEvent(e, f, true);
    for (let f = start + 1; f <= frame; f++) for (const e of this.replay.events[f]) this.onEvent(e, f);
    // Kill feed and death times for older kills still matter for the fade and feed window.
    for (let f = Math.max(0, frame - Math.round(6 / this.dt)); f <= start; f++) {
      for (const e of this.replay.events[f]) {
        if (e.type === 'Kill') {
          this.deathTime[e.victim] = this.timeOf(f);
          this.feed.push({ t0: this.timeOf(f), killer: e.killer, victim: e.victim, friendly: e.friendly });
        }
      }
    }
    this.feed.sort((a, b) => a.t0 - b.t0);
    if (this.feed.length > 8) this.feed.splice(0, this.feed.length - 8);
  }
}

/** Analytic particle position after `age` seconds (exponential velocity damping). */
export function particlePos(p: Particle, age: number): [number, number] {
  const k = p.drag > 0 ? (1 - Math.exp(-p.drag * age)) / p.drag : age;
  return [p.x + p.vx * k, p.y + p.vy * k];
}
