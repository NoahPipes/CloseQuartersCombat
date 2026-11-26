// Pure audio decisions (unit-tested without Web Audio): panning, distance falloff,
// voice stealing and speed-aware gunshot thinning (SPEC 17.9, AUD-01).

export interface CameraInfo {
  cx: number;
  cy: number;
  zoom: number;
  arenaM: number;
}

/** Stereo pan in [-1, 1] from the source x relative to the camera centre. */
export function panFor(x: number, cam: CameraInfo): number {
  const halfView = cam.arenaM / 2 / Math.max(1, cam.zoom);
  return Math.max(-1, Math.min(1, (x - cam.cx) / halfView));
}

/** Volume factor: full when the whole arena is shown, falling off with distance when zoomed in. */
export function falloffFor(x: number, y: number, cam: CameraInfo): number {
  if (cam.zoom <= 1.05) return 1;
  const viewR = cam.arenaM / 2 / cam.zoom;
  const d = Math.hypot(x - cam.cx, y - cam.cy);
  return 1 / (1 + Math.max(0, d - viewR * 0.5) / viewR);
}

/** Above 2x speed only every Nth gunshot plays (N = ceil(speed / 2)). */
export function gunshotStride(speed: number): number {
  return speed > 2 ? Math.ceil(speed / 2) : 1;
}

/** Fixed-size voice pool: when full, the oldest voice is stolen. */
export class VoicePool<T> {
  private voices: { started: number; v: T }[] = [];
  constructor(
    public max: number,
    private stop: (v: T) => void,
  ) {}

  add(v: T, now: number, duration: number): void {
    // Voices that have finished playing free their slots.
    this.voices = this.voices.filter((x) => x.started + duration > now);
    if (this.voices.length >= this.max) {
      const oldest = this.voices.shift()!;
      this.stop(oldest.v);
    }
    this.voices.push({ started: now, v });
  }

  get size(): number {
    return this.voices.length;
  }
}
