// PixiJS renderer (SPEC 17.3–17.8, VIZ-01, VIZ-05, VIZ-06).
// Layers, bottom to top: floor+grid, decals, walls, vision cones, tracers, dead soldiers,
// living soldiers, particles, then screen-space bubbles/labels/damage numbers.
import { Application, Container, Graphics, RenderTexture, Sprite, Text, Texture } from 'pixi.js';
import { analyze, debugFrameAt, type Analysis } from '../replay/analysis';
import { buildTracers, soldierAt, tracerDistance, type SoldierView } from '../replay/interpolate';
import { FLAG } from '../replay/schema';
import type { Replay, Tracer } from '../replay/types';
import type { Settings } from '../settings';
import { drawArena } from './arena';
import { Camera } from './camera';
import { Effects, hash01, particlePos } from './effects';
import { WGraphics } from './scaled';
import { COMMAND_COLORS, healthColor, palette, type Palette } from './palette';

const MAX_SEEK_STEP = 90; // frames; larger jumps rebuild effects instead of replaying events

/** Stroke an open arc (moveTo its start first: Pixi would otherwise connect it to the origin). */
function arcStroke(g: WGraphics, x: number, y: number, r: number, a0: number, a1: number, width: number, color: number, alpha: number): void {
  g.moveTo(x + Math.cos(a0) * r, y + Math.sin(a0) * r)
    .arc(x, y, r, a0, a1)
    .stroke({ width, color, alpha });
}

export interface FrameListener {
  (e: import('../replay/types').ReplayEvent, frame: number): void;
}

export class PixiRenderer {
  app: Application;
  camera: Camera;
  effects: Effects;
  analysis: Analysis;
  selected = -1;
  hover = -1;
  follow = false;
  /** For big armies: show cones only for the selected soldier unless the user asks for all. */
  coneCap: "selected" | null = null;
  /** Called for every event crossed during forward playback (audio, HUD). */
  onEvent: FrameListener | null = null;
  private world = new Container();
  private overlay = new Container();
  private floor!: Sprite;
  private walls!: Sprite;
  private decalSprite!: Sprite;
  private decalRT!: RenderTexture;
  private decalG = new Graphics();
  private conesG = new WGraphics();
  private tracersG = new WGraphics();
  private deadG = new WGraphics();
  private soldiersG = new WGraphics();
  private particlesG = new WGraphics();
  private overlayG = new Graphics();
  private texts: Text[] = [];
  private textUsed = 0;
  private tracers: Tracer[];
  private lastFrame = -1;
  private pose: SoldierView = { x: 0, y: 0, heading: 0 };
  private pal: Palette;
  private ppm = 1;
  private arenaM: number;
  private paletteKey = '';

  private constructor(
    public replay: Replay,
    public settings: Settings,
    app: Application,
  ) {
    this.app = app;
    const h = replay.header;
    this.arenaM = h.map.grid_size * h.map.tile_size_m;
    this.camera = new Camera(this.arenaM, app.screen.width, app.screen.height);
    this.analysis = analyze(replay);
    this.tracers = buildTracers(replay);
    this.effects = new Effects(replay, settings);
    this.pal = palette(settings);
    this.buildStatic();
    this.world.addChild(this.conesG.g, this.tracersG.g, this.deadG.g, this.soldiersG.g, this.particlesG.g);
    this.overlay.addChild(this.overlayG);
    app.stage.addChild(this.world, this.overlay);
  }

  static async create(canvas: HTMLCanvasElement, host: HTMLElement, replay: Replay, settings: Settings): Promise<PixiRenderer> {
    const app = new Application();
    await app.init({
      canvas,
      resizeTo: host,
      antialias: true,
      autoDensity: true,
      resolution: Math.min(2, window.devicePixelRatio || 1),
      background: palette(settings).background,
      preference: 'webgl',
    });
    app.ticker.stop(); // the player drives rendering
    return new PixiRenderer(replay, settings, app);
  }

  private buildStatic(): void {
    const tex = drawArena(this.replay.header, this.pal);
    this.ppm = tex.ppm;
    const s = 1 / tex.ppm;
    this.floor?.destroy({ texture: true });
    this.walls?.destroy({ texture: true });
    this.floor = new Sprite(Texture.from(tex.floor));
    this.walls = new Sprite(Texture.from(tex.walls));
    this.floor.scale.set(s);
    this.walls.scale.set(s);
    if (!this.decalRT) {
      this.decalRT = RenderTexture.create({ width: tex.floor.width, height: tex.floor.height });
      this.decalSprite = new Sprite(this.decalRT);
      this.decalSprite.scale.set(s);
    }
    this.world.removeChildren();
    this.world.addChild(this.floor, this.decalSprite, this.walls, this.conesG.g, this.tracersG.g, this.deadG.g, this.soldiersG.g, this.particlesG.g);
    this.paletteKey = `${this.settings.darkMode}-${this.settings.colorBlind}`;
    this.app.renderer.background.color = this.pal.background;
  }

  /** Recompute derived data after frames were appended (live play). */
  refresh(): void {
    this.tracers = buildTracers(this.replay);
    this.analysis = analyze(this.replay);
  }

  resize(): void {
    this.camera.resize(this.app.screen.width, this.app.screen.height);
  }

  /** Pick the soldier under a screen point (living preferred). */
  pick(sx: number, sy: number, pos: number): number {
    const [wx, wy] = this.camera.toWorld(sx, sy);
    const r = this.replay;
    const f = Math.floor(pos);
    let best = -1;
    let bestD = Math.max(0.6, 12 / this.camera.scale);
    for (let s = 0; s < r.soldierCount; s++) {
      const p = soldierAt(r, s, pos, this.pose);
      const d = Math.hypot(p.x - wx, p.y - wy) - ((r.flags[f * r.soldierCount + s] & FLAG.alive) ? 0.2 : 0);
      if (d < bestD) {
        bestD = d;
        best = s;
      }
    }
    return best;
  }

  private stampDecals(): void {
    const ef = this.effects;
    if (ef.decals.length === 0) return;
    const g = this.decalG;
    g.clear();
    const k = this.ppm;
    for (const d of ef.decals) {
      const x = d.x * k;
      const y = d.y * k;
      if (d.kind === 'hole') {
        g.circle(x, y, 0.06 * k).fill({ color: 0x15171a, alpha: 0.8 });
      } else if (d.kind === 'casing') {
        const c = Math.cos(d.angle) * 0.05 * k;
        const s = Math.sin(d.angle) * 0.05 * k;
        g.moveTo(x - c, y - s).lineTo(x + c, y + s).stroke({ width: 0.035 * k, color: 0xb8941f, alpha: 0.9 });
      } else {
        g.circle(x, y, 0.35 * k).fill({ color: this.settings.reduceGore ? 0x8a8f98 : 0x7a1f1a, alpha: 0.22 });
      }
    }
    this.app.renderer.render({ container: g, target: this.decalRT, clear: false });
    ef.decals.length = 0;
  }

  private clearDecals(): void {
    this.decalG.clear();
    this.app.renderer.render({ container: this.decalG, target: this.decalRT, clear: true });
  }

  private outlines = new WeakMap<Text, number>();

  private text(str: string, x: number, y: number, size: number, color: string, alpha = 1, outline = 3): Text {
    let t = this.texts[this.textUsed];
    if (!t) {
      t = new Text({ text: str, style: { fontFamily: 'system-ui, sans-serif', fontSize: size, fill: color, fontWeight: '700', stroke: { color: '#000000', width: 3 } } });
      t.anchor.set(0.5);
      this.texts.push(t);
      this.overlay.addChild(t);
      this.outlines.set(t, 3);
    }
    this.textUsed++;
    if (t.text !== str) t.text = str;
    if (t.style.fontSize !== size) t.style.fontSize = size;
    if (t.style.fill !== color) t.style.fill = color;
    if (this.outlines.get(t) !== outline) {
      t.style.stroke = { color: '#000000', width: outline };
      this.outlines.set(t, outline);
    }
    t.position.set(x, y);
    t.alpha = alpha;
    t.scale.set(1);
    t.visible = true;
    return t;
  }

  draw(pos: number): void {
    const r = this.replay;
    const st = this.settings;
    if (`${st.darkMode}-${st.colorBlind}` !== this.paletteKey) {
      this.pal = palette(st);
      this.buildStatic();
    }
    this.effects.settings = st;
    const frame = Math.max(0, Math.min(r.frameCount - 1, Math.floor(pos)));
    const now = pos / r.header.tick_rate;
    // Events: replay forward crossings; rebuild after backward or large jumps.
    if (frame !== this.lastFrame) {
      if (frame > this.lastFrame && frame - this.lastFrame <= MAX_SEEK_STEP && this.lastFrame >= 0) {
        this.effects.crossFrames(this.lastFrame, frame, this.onEvent ?? undefined);
      } else {
        this.clearDecals();
        this.effects.rebuild(frame);
      }
      this.lastFrame = frame;
    }
    this.effects.prune(now);
    this.stampDecals();

    // Camera.
    const cam = this.camera;
    cam.resize(this.app.screen.width, this.app.screen.height);
    if (this.follow && this.selected >= 0) {
      const p = soldierAt(r, this.selected, pos, this.pose);
      cam.follow(p.x, p.y, 0.25);
    }
    let shakeX = 0;
    let shakeY = 0;
    if (st.cameraShake && now - this.effects.lastShake < 0.05 && now >= this.effects.lastShake) {
      shakeX = (hash01(frame, 1) - 0.5) * 0.06;
      shakeY = (hash01(frame, 2) - 0.5) * 0.06;
    }
    this.world.scale.set(cam.scale);
    this.world.position.set(cam.viewW / 2 - (cam.cx + shakeX) * cam.scale, cam.viewH / 2 - (cam.cy + shakeY) * cam.scale);

    this.drawCones(pos, frame);
    this.drawTracers(pos);
    this.drawSoldiers(pos, frame, now);
    this.drawParticles(now);
    this.drawOverlay(pos, frame, now);
    this.app.render();
  }

  private drawCones(pos: number, frame: number): void {
    const g = this.conesG;
    g.clear();
    const r = this.replay;
    const st = this.settings;
    const n = r.soldierCount;
    const fov = ((r.header.sensors?.fov_deg ?? 120) * Math.PI) / 180;
    const coneMode = this.coneCap === 'selected' && st.cones === 'all' ? 'selected' : st.cones;
    if (coneMode !== 'off') {
      for (let s = 0; s < n; s++) {
        if (coneMode === 'selected' && s !== this.selected) continue;
        if (!(r.flags[frame * n + s] & FLAG.alive)) continue;
        const p = soldierAt(r, s, pos, this.pose);
        const rad = st.coneRadiusM;
        g.moveTo(p.x, p.y);
        g.arc(p.x, p.y, rad, p.heading - fov / 2, p.heading + fov / 2);
        g.lineTo(p.x, p.y);
        g.fill({ color: this.pal.team[s < n / 2 ? 0 : 1], alpha: 0.08 });
      }
    }
    if (st.debugRays && this.selected >= 0) this.drawDebugRays(pos, frame);
  }

  /** Recreate the bottom half of the sketch: the selected soldier's sensor rays (SPEC 17.5). */
  private drawDebugRays(pos: number, frame: number): void {
    const r = this.replay;
    const s = this.selected;
    const df = debugFrameAt(this.analysis, frame);
    if (df < 0) return;
    const rec = r.debug[df].find((d) => d.soldier === s);
    if (!rec) return;
    const sens = r.header.sensors;
    if (!sens) return;
    const rays = sens.rays_per_set;
    const range = sens.max_range_m;
    const fov = (sens.fov_deg * Math.PI) / 180;
    const angles =
      sens.mode !== 'rays'
        ? Array.from({ length: rays }, (_, k) => -fov / 2 + ((k + 0.5) * fov) / rays)
        : sens.ray_angles_deg.map((a) => (a * Math.PI) / 180);
    const p = soldierAt(r, s, pos, this.pose);
    const g = this.conesG;
    const n = r.soldierCount;
    const myTeam = s < n / 2 ? 0 : 1;
    const dist = (c: number) => (1 - c / 255) * range;
    if (sens.mode !== 'rays') {
      for (let k = 0; k <= rays; k++) {
        const a = p.heading - fov / 2 + (k * fov) / rays;
        g.moveTo(p.x, p.y).lineTo(p.x + Math.cos(a) * 3, p.y + Math.sin(a) * 3).stroke({ width: 0.02, color: 0xffffff, alpha: 0.35 });
      }
    }
    for (let k = 0; k < rays; k++) {
      const a = p.heading + angles[k];
      const ca = Math.cos(a);
      const sa = Math.sin(a);
      const w = rec.inputs[k];
      const dw = w > 0 ? dist(w) : range;
      // Dashed wall ray with a grey end marker.
      for (let d = 0; d < dw; d += 0.5) {
        const e = Math.min(dw, d + 0.3);
        g.moveTo(p.x + ca * d, p.y + sa * d).lineTo(p.x + ca * e, p.y + sa * e);
      }
      g.stroke({ width: 0.03, color: 0xbfc5cc, alpha: 0.8 });
      if (w > 0) g.circle(p.x + ca * dw, p.y + sa * dw, 0.12).fill({ color: 0x8a9099 });
      const en = rec.inputs[rays + k];
      if (en > 0) {
        const d = dist(en);
        g.circle(p.x + ca * d, p.y + sa * d, 0.16).fill({ color: this.pal.team[1 - myTeam] }).stroke({ width: 0.04, color: 0xffffff });
      }
      const fr = rec.inputs[2 * rays + k];
      if (fr > 0) {
        const d = dist(fr);
        g.circle(p.x + ca * d, p.y + sa * d, 0.13).fill({ color: this.pal.team[myTeam] }).stroke({ width: 0.04, color: 0xffffff });
      }
    }
  }

  private drawTracers(pos: number): void {
    const g = this.tracersG;
    g.clear();
    const r = this.replay;
    const fade = 0.25 * r.header.tick_rate;
    const color = this.pal.tracer;
    for (const t of this.tracers) {
      if (pos < t.frame - 1 || pos > t.endFrame + fade) continue;
      const d = tracerDistance(r, t, pos);
      if (d <= 0) continue;
      const alpha = pos > t.endFrame ? Math.max(0, 1 - (pos - t.endFrame) / fade) : 1;
      const ca = Math.cos(t.angle);
      const sa = Math.sin(t.angle);
      // Dashed trail from the muzzle to the head.
      for (let s = 0; s < d; s += 0.5) {
        const e = Math.min(d, s + 0.3);
        g.moveTo(t.ox + ca * s, t.oy + sa * s).lineTo(t.ox + ca * e, t.oy + sa * e);
      }
      g.stroke({ width: 0.045, color, alpha: 0.85 * alpha });
      if (pos <= t.endFrame) {
        const hx = t.ox + ca * d;
        const hy = t.oy + sa * d;
        g.moveTo(hx - ca * 0.4, hy - sa * 0.4).lineTo(hx, hy).stroke({ width: 0.09, color: 0xffffff, alpha: 0.95 });
      }
    }
  }

  private drawSoldiers(pos: number, frame: number, now: number): void {
    const r = this.replay;
    const st = this.settings;
    const dead = this.deadG;
    const live = this.soldiersG;
    dead.clear();
    live.clear();
    const n = r.soldierCount;
    const rad = r.header.soldier_radius;
    const maxHp = r.header.max_hp ?? 100;
    const muzzle = r.header.weapon.muzzle_offset_m ?? [0.15, 0.35];
    const ef = this.effects;
    for (let s = 0; s < n; s++) {
      const k = frame * n + s;
      const flags = r.flags[k];
      const alive = (flags & FLAG.alive) !== 0;
      const p = soldierAt(r, s, pos, this.pose);
      const team = s < n / 2 ? 0 : 1;
      const col = this.pal.team[team];
      const fx = Math.cos(p.heading);
      const fy = Math.sin(p.heading);
      const rx = -fy;
      const ry = fx;
      if (!alive) {
        const age = now - ef.deathTime[s];
        const t = age >= 0 && age < 0.4 ? age / 0.4 : 1;
        const alpha = 1 - 0.7 * t;
        const scale = 1 - 0.15 * t;
        dead.circle(p.x, p.y, rad * scale).fill({ color: col, alpha }).stroke({ width: 0.03, color: this.pal.outline, alpha });
        const x = rad * 0.55 * scale;
        dead.moveTo(p.x - x, p.y - x).lineTo(p.x + x, p.y + x).moveTo(p.x + x, p.y - x).lineTo(p.x - x, p.y + x).stroke({ width: 0.05, color: 0xffffff, alpha });
        continue;
      }
      // Hit wobble (visual only).
      const hitAge = now - ef.hitTime[s];
      let px = p.x;
      let py = p.y;
      if (hitAge >= 0 && hitAge < 0.2) {
        const w = Math.sin(hitAge * 60) * 0.05 * (1 - hitAge / 0.2);
        px += rx * w;
        py += ry * w;
      }
      // Sprint motion streak.
      if (flags & FLAG.sprinting) {
        for (let i = 1; i <= 3; i++) {
          live.moveTo(px - fx * (rad + 0.1 * i) + rx * (i - 2) * 0.1, py - fy * (rad + 0.1 * i) + ry * (i - 2) * 0.1).lineTo(px - fx * (rad + 0.35 + 0.15 * i) + rx * (i - 2) * 0.1, py - fy * (rad + 0.35 + 0.15 * i) + ry * (i - 2) * 0.1);
        }
        live.stroke({ width: 0.04, color: 0xffffff, alpha: 0.5 });
      }
      // Gun on the right side, along the heading.
      const gx = px + rx * muzzle[0];
      const gy = py + ry * muzzle[0];
      live.moveTo(gx - fx * 0.02, gy - fy * 0.02).lineTo(gx + fx * muzzle[1], gy + fy * muzzle[1]).stroke({ width: 0.075, color: this.pal.outline });
      // Body.
      live.circle(px, py, rad).fill({ color: col }).stroke({ width: 0.04, color: this.pal.outline });
      // Hit flash.
      if (hitAge >= 0 && hitAge < 0.12) live.circle(px, py, rad).fill({ color: 0xffffff, alpha: 0.85 * (1 - hitAge / 0.12) });
      // Health ring or bar.
      const hp = r.hp[k] / maxHp;
      if (st.healthStyle === 'ring') {
        if (hp < 0.999) arcStroke(live, px, py, rad + 0.07, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * hp, 0.05, healthColor(hp), 1);
      } else {
        live.rect(px - 0.3, py + rad + 0.1, 0.6, 0.07).fill({ color: 0x000000, alpha: 0.5 });
        live.rect(px - 0.3, py + rad + 0.1, 0.6 * hp, 0.07).fill({ color: healthColor(hp) });
      }
      // Reload progress arc.
      if (flags & FLAG.reloading) {
        const prog = r.reloadProgress[k] / 255;
        arcStroke(live, px, py, rad + 0.15, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * Math.max(0.02, prog), 0.04, 0xffffff, 0.9);
      }
      // Heard-command blink.
      const ha = now - ef.heardTime[s];
      if (ha >= 0 && ha < 0.3) live.circle(px, py, rad + 0.22).stroke({ width: 0.05, color: 0xffffff, alpha: 1 - ha / 0.3 });
      // Selection ring.
      if (s === this.selected) live.circle(px, py, rad + 0.32).stroke({ width: 0.06, color: 0xffffff, alpha: 0.95 });
      else if (s === this.hover) live.circle(px, py, rad + 0.32).stroke({ width: 0.04, color: 0xffffff, alpha: 0.5 });
    }
  }

  private drawParticles(now: number): void {
    const g = this.particlesG;
    g.clear();
    for (const p of this.effects.particles) {
      const age = now - p.t0;
      if (age < 0) continue;
      const lf = age / p.life;
      const [x, y] = particlePos(p, age);
      switch (p.kind) {
        case 'flash': {
          const c = Math.cos(p.rot);
          const s = Math.sin(p.rot);
          const L = p.size;
          g.poly([x - s * 0.08, y + c * 0.08, x + c * L, y + s * L, x + s * 0.08, y - c * 0.08]).fill({ color: p.color, alpha: 0.95 });
          g.circle(x, y, 0.12).fill({ color: 0xffffff, alpha: 0.8 });
          g.circle(x, y, 0.35).fill({ color: 0xffe08a, alpha: 0.18 });
          break;
        }
        case 'spark':
          g.moveTo(x, y).lineTo(x - p.vx * 0.012, y - p.vy * 0.012).stroke({ width: p.size, color: p.color, alpha: 1 - lf });
          break;
        case 'dust':
          g.circle(x, y, p.size * (1 + lf * 1.5)).fill({ color: p.color, alpha: 0.45 * (1 - lf) });
          break;
        case 'puff':
          g.circle(x, y, p.size * (1 + lf)).fill({ color: p.color, alpha: 0.8 * (1 - lf) });
          break;
        case 'casing':
        case 'mag': {
          const a = p.rot + p.spin * age;
          const c = Math.cos(a) * p.size * 0.7;
          const s = Math.sin(a) * p.size * 0.7;
          g.moveTo(x - c, y - s).lineTo(x + c, y + s).stroke({ width: p.kind === 'casing' ? 0.035 : 0.07, color: p.color });
          break;
        }
      }
    }
  }

  private drawOverlay(pos: number, frame: number, now: number): void {
    const r = this.replay;
    const g = this.overlayG;
    g.clear();
    this.textUsed = 0;
    const cam = this.camera;
    const ef = this.effects;
    const n = r.soldierCount;
    // Hearing rings (world radius, drawn in screen space).
    const big = n / 2 > 20;
    for (const ring of ef.rings) {
      if (big && ring.soldier !== this.selected) continue; // too cluttered with hundreds of speakers
      const age = now - ring.t0;
      const t = age / 0.6;
      const [sx, sy] = cam.toScreen(ring.x, ring.y);
      g.circle(sx, sy, ring.radius * cam.scale * Math.min(1, 0.2 + t)).stroke({ width: 2, color: COMMAND_COLORS[ring.command - 1] ?? 0xffffff, alpha: 0.5 * (1 - t) });
    }
    // Speech bubbles with the command number (scale-in).
    for (const b of ef.bubbles) {
      const p = soldierAt(r, b.soldier, pos, this.pose);
      const [sx, sy] = cam.toScreen(p.x, p.y);
      const age = now - b.t0;
      const sc = Math.min(1, age / 0.12);
      const pop = sc < 1 ? sc : 1 + 0.08 * Math.max(0, 1 - (age - 0.12) / 0.15);
      const bs = big ? 0.6 : 1;
      const w = 22 * pop * bs;
      const h = 20 * pop * bs;
      const by = sy - 18 - Math.max(8, cam.scale * 0.4) - h;
      const alpha = age > 0.8 ? (1 - age) / 0.2 : 1;
      const c = COMMAND_COLORS[b.command - 1] ?? 0xffffff;
      g.roundRect(sx - w / 2, by, w, h, 6 * pop).fill({ color: c, alpha }).stroke({ width: 1.5, color: 0x111111, alpha });
      g.poly([sx - 4 * pop, by + h - 1, sx + 4 * pop, by + h - 1, sx, by + h + 6 * pop]).fill({ color: c, alpha });
      const t = this.text(String(b.command), sx, by + h / 2, big ? 9 : 13, '#111111', alpha, 0);
      t.scale.set(pop);
    }
    // Floating damage numbers and "click" texts.
    for (const f of ef.floats) {
      const age = now - f.t0;
      const [sx, sy] = cam.toScreen(f.x, f.y);
      this.text(f.text, sx, sy - 14 - age * 40, f.text === 'click' ? 11 : 13, f.color, Math.max(0, 1 - age / 0.9));
    }
    // Labels on hover, selection or when enabled.
    for (let s = 0; s < n; s++) {
      const alive = (r.flags[frame * n + s] & FLAG.alive) !== 0;
      if (!(this.settings.labels || s === this.hover || s === this.selected)) continue;
      const p = soldierAt(r, s, pos, this.pose);
      const [sx, sy] = cam.toScreen(p.x, p.y);
      const label = s < n / 2 ? `B${s}` : `R${s - n / 2}`;
      this.text(label, sx, sy + Math.max(10, cam.scale * 0.55) + 6, 11, this.pal.teamCss[s < n / 2 ? 0 : 1], alive ? 1 : 0.5);
    }
    for (let i = this.textUsed; i < this.texts.length; i++) this.texts[i].visible = false;
  }

  destroy(): void {
    this.app.destroy({ removeView: false }, { children: true, texture: true });
  }
}
