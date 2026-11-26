// Playback clock (VIZ-04): play/pause, variable speed, frame stepping, seeking.

export const SPEEDS = [0.1, 0.25, 0.5, 1, 2, 4, 8] as const;

export class Playback {
  /** Fractional frame position in [0, frameCount - 1]. */
  pos = 0;
  playing = false;
  speedIndex = 3;
  private listeners: Array<() => void> = [];

  constructor(
    public frameCount: number,
    public tickRate: number,
  ) {}

  get speed(): number {
    return SPEEDS[this.speedIndex];
  }

  get frame(): number {
    return Math.floor(this.pos);
  }

  get lastFrame(): number {
    return Math.max(0, this.frameCount - 1);
  }

  onChange(f: () => void): void {
    this.listeners.push(f);
  }

  private emit(): void {
    for (const f of this.listeners) f();
  }

  /** Advance by wall-clock milliseconds. Returns true if the position changed. */
  update(dtMs: number): boolean {
    if (!this.playing) return false;
    const before = this.pos;
    this.pos = Math.min(this.lastFrame, this.pos + (dtMs / 1000) * this.tickRate * this.speed);
    if (this.pos >= this.lastFrame) this.playing = false;
    if (this.pos !== before) this.emit();
    return this.pos !== before;
  }

  toggle(): void {
    if (!this.playing && this.pos >= this.lastFrame) this.pos = 0;
    this.playing = !this.playing;
    this.emit();
  }

  seek(frame: number): void {
    this.pos = Math.max(0, Math.min(this.lastFrame, frame));
    this.emit();
  }

  seekSeconds(delta: number): void {
    this.seek(this.pos + delta * this.tickRate);
  }

  step(delta: number): void {
    this.playing = false;
    this.seek(Math.round(this.pos) + delta);
  }

  faster(): void {
    this.speedIndex = Math.min(SPEEDS.length - 1, this.speedIndex + 1);
    this.emit();
  }

  slower(): void {
    this.speedIndex = Math.max(0, this.speedIndex - 1);
    this.emit();
  }
}

export function formatClock(frames: number, tickRate: number): string {
  const s = frames / tickRate;
  const m = Math.floor(s / 60);
  return `${m}:${(s - m * 60).toFixed(1).padStart(4, '0')}`;
}
