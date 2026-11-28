// Derived data for the HUD, timeline and inspector, computed once per replay.
import type { Replay } from './types';

export interface KillInfo {
  frame: number;
  killer: number;
  victim: number;
  friendly: boolean;
}

export interface CommandInfo {
  frame: number;
  soldier: number;
  command: number;
  heardBy: number[];
}

export interface Analysis {
  kills: KillInfo[];
  commands: CommandInfo[];
  /** Living soldiers per team per frame: alive[team][frame]. */
  alive: [Uint8Array, Uint8Array];
  /** Frames (sorted) of shots fired by each soldier. */
  shotFrames: number[][];
  /** Frames of enemy hits landed by each soldier (as shooter). */
  hitFrames: number[][];
  /** Damage dealt to enemies by each soldier over the whole match. */
  damageDealt: number[];
  /** Index of frames that carry debug records (sorted), for nearest-lookup. */
  debugFrames: number[];
  team(soldier: number): number;
}

export function analyze(r: Replay): Analysis {
  const n = r.soldierCount;
  const half = n / 2;
  const team = (s: number) => (s >= half ? 1 : 0);
  const kills: KillInfo[] = [];
  const commands: CommandInfo[] = [];
  const shotFrames: number[][] = Array.from({ length: n }, () => []);
  const hitFrames: number[][] = Array.from({ length: n }, () => []);
  const damageDealt = new Array<number>(n).fill(0);
  const debugFrames: number[] = [];
  const shooterOf = new Map<number, number>();
  const alive: [Uint8Array, Uint8Array] = [new Uint8Array(r.frameCount), new Uint8Array(r.frameCount)];
  for (let f = 0; f < r.frameCount; f++) {
    let a0 = 0;
    let a1 = 0;
    for (let s = 0; s < n; s++) {
      if (r.flags[f * n + s] & 1) {
        if (s < half) a0++;
        else a1++;
      }
    }
    alive[0][f] = a0;
    alive[1][f] = a1;
    if (r.debug[f].length > 0) debugFrames.push(f);
    for (const e of r.events[f]) {
      switch (e.type) {
        case 'ShotFired':
          shotFrames[e.shooter].push(f);
          shooterOf.set(e.bullet, e.shooter);
          break;
        case 'BulletHitSoldier': {
          const sh = shooterOf.get(e.bullet);
          if (sh !== undefined && team(sh) !== team(e.target)) {
            hitFrames[sh].push(f);
            damageDealt[sh] += e.damage;
          }
          break;
        }
        case 'Kill':
          kills.push({ frame: f, killer: e.killer, victim: e.victim, friendly: e.friendly });
          break;
        case 'Command':
          commands.push({ frame: f, soldier: e.soldier, command: e.command, heardBy: e.heard_by });
          break;
      }
    }
  }
  return { kills, commands, alive, shotFrames, hitFrames, damageDealt, debugFrames, team };
}

/** Number of entries in sorted `frames` that are <= f. */
export function countUpTo(frames: number[], f: number): number {
  let lo = 0;
  let hi = frames.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (frames[mid] <= f) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/** Latest frame <= f that carries debug data, or -1. */
export function debugFrameAt(a: Analysis, f: number): number {
  const i = countUpTo(a.debugFrames, f) - 1;
  return i >= 0 ? a.debugFrames[i] : -1;
}

/** Most damage dealt (SPEC 17.11 MVP). */
export function mvp(a: Analysis): number {
  let best = 0;
  for (let s = 1; s < a.damageDealt.length; s++) if (a.damageDealt[s] > a.damageDealt[best]) best = s;
  return best;
}

export function soldierLabel(s: number, half: number): string {
  return s < half ? `Blue ${s}` : `Red ${s - half}`;
}
