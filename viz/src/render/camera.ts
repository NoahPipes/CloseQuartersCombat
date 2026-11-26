// Camera: fit, zoom around the cursor, drag pan, follow a soldier (SPEC 17.10).

export class Camera {
  /** Screen pixels per metre. */
  scale = 1;
  /** World point at the screen centre. */
  cx = 0;
  cy = 0;
  private fitScale = 1;

  constructor(
    public arenaM: number,
    public viewW = 1,
    public viewH = 1,
  ) {
    this.fit();
  }

  resize(w: number, h: number): void {
    const wasFit = Math.abs(this.scale - this.fitScale) < 1e-9;
    this.viewW = w;
    this.viewH = h;
    this.fitScale = Math.min(w, h) / (this.arenaM * 1.04);
    if (wasFit) this.fit();
  }

  fit(): void {
    this.fitScale = Math.min(this.viewW, this.viewH) / (this.arenaM * 1.04);
    this.scale = this.fitScale;
    this.cx = this.arenaM / 2;
    this.cy = this.arenaM / 2;
  }

  get isFit(): boolean {
    return Math.abs(this.scale - this.fitScale) < 1e-9;
  }

  /** Zoom factor relative to "fit" (1 = whole arena visible). */
  get zoom(): number {
    return this.scale / this.fitScale;
  }

  toScreen(x: number, y: number): [number, number] {
    return [(x - this.cx) * this.scale + this.viewW / 2, (y - this.cy) * this.scale + this.viewH / 2];
  }

  toWorld(sx: number, sy: number): [number, number] {
    return [(sx - this.viewW / 2) / this.scale + this.cx, (sy - this.viewH / 2) / this.scale + this.cy];
  }

  zoomAt(sx: number, sy: number, factor: number): void {
    const [wx, wy] = this.toWorld(sx, sy);
    this.scale = Math.max(this.fitScale * 0.5, Math.min(this.fitScale * 40, this.scale * factor));
    // Keep the world point under the cursor fixed.
    this.cx = wx - (sx - this.viewW / 2) / this.scale;
    this.cy = wy - (sy - this.viewH / 2) / this.scale;
    this.clamp();
  }

  pan(dxPx: number, dyPx: number): void {
    this.cx -= dxPx / this.scale;
    this.cy -= dyPx / this.scale;
    this.clamp();
  }

  follow(x: number, y: number, k = 0.2): void {
    this.cx += (x - this.cx) * k;
    this.cy += (y - this.cy) * k;
    this.clamp();
  }

  private clamp(): void {
    this.cx = Math.max(0, Math.min(this.arenaM, this.cx));
    this.cy = Math.max(0, Math.min(this.arenaM, this.cy));
  }
}
