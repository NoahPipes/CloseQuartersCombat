// Player screen (SPEC 17.1, 17.10, 17.11): PixiJS arena, HUD, inspector, timeline and controls.
import { Canvas2DRenderer } from '../player/canvas2d';
import { formatClock, Playback } from '../player/playback';
import { analyze, type Analysis } from '../replay/analysis';
import type { Replay, ReplayEvent } from '../replay/types';
import { palette } from '../render/palette';
import { PixiRenderer } from '../render/stage';
import { saveSettings, type Settings } from '../settings';
import { h } from './dom';
import { COMPACT_TEAM_SIZE, Inspector, KillFeed, summaryHtml, TeamPanel, TimelineGraph } from './hud';

/** Audio hooks (implemented in audio/engine.ts). */
export interface AudioSink {
  onEvent(e: ReplayEvent, frame: number, replay: Replay, speed: number, camera: { cx: number; cy: number; zoom: number; arenaM: number }): void;
  setMuted(m: boolean): void;
  setVolume(v: number): void;
  resume(): void;
  matchEnd?(): void;
}

export class PlayerView {
  el: HTMLElement;
  playback: Playback;
  analysis: Analysis;
  private stageHost: HTMLElement;
  private canvas: HTMLCanvasElement;
  private pixi: PixiRenderer | null = null;
  private fallback: Canvas2DRenderer | null = null;
  private raf = 0;
  private last = 0;
  private hudTick = 0;
  private playBtn: HTMLButtonElement;
  private timeline: HTMLInputElement;
  private clock: HTMLElement;
  private frameLabel: HTMLElement;
  private speedLabel: HTMLElement;
  private aliveLabels: HTMLElement[];
  private panels: TeamPanel[];
  private killFeed: KillFeed;
  private inspector: Inspector;
  private graph: TimelineGraph;
  private summary: HTMLElement;
  private settingsPanel: HTMLElement;
  private muteBtn: HTMLButtonElement;
  private recordBtn: HTMLButtonElement;
  private recorder: MediaRecorder | null = null;
  private keyHandler = (e: KeyboardEvent) => this.onKey(e);
  private resizeObs: ResizeObserver;
  private destroyed = false;
  private dragging: { x: number; y: number; moved: boolean } | null = null;

  constructor(
    public replay: Replay,
    public settings: Settings,
    private onBack: () => void,
    private audio: AudioSink | null = null,
  ) {
    const hd = replay.header;
    const pal = palette(settings);
    this.analysis = analyze(replay);
    this.playback = new Playback(replay.frameCount, hd.tick_rate);
    this.canvas = h('canvas', { class: 'arena', 'data-testid': 'arena' });
    this.stageHost = h('div', { class: 'stage' }, this.canvas);

    const back = h('button', { title: 'Back to the library' }, '← Library');
    back.addEventListener('click', () => this.onBack());
    this.aliveLabels = [h('span', { class: 'alive' }), h('span', { class: 'alive' })];
    const teamTitle = (t: 0 | 1) =>
      h('span', { class: 'tname', style: `color:${pal.teamCss[t]}` }, `${hd.teams[t]?.name ?? (t ? 'Red' : 'Blue')} `, h('small', {}, hd.teams[t]?.genome_id ?? hd.teams[t]?.controller ?? ''), ' ', this.aliveLabels[t]);
    this.clock = h('span', { class: 'clock', 'data-testid': 'clock' });
    this.speedLabel = h('span', { class: 'speed' });
    const gen = hd.generation !== undefined ? h('span', { class: 'gen' }, `gen ${hd.generation}`) : null;
    const settingsBtn = h('button', { title: 'Settings' }, '⚙');
    this.muteBtn = h('button', { title: 'Mute (M)', 'data-testid': 'mute' }, '🔇');
    this.muteBtn.addEventListener('click', () => this.toggleMute());
    this.recordBtn = h('button', { title: 'Record a WebM clip of the arena' }, '⏺');
    this.recordBtn.addEventListener('click', () => this.toggleRecording());
    if (typeof MediaRecorder === 'undefined' || !('captureStream' in HTMLCanvasElement.prototype)) this.recordBtn.style.display = 'none';
    const fullscreen = h('button', { title: 'Fullscreen (F)' }, '⛶');
    fullscreen.addEventListener('click', () => this.toggleFullscreen());
    const topbar = h('div', { class: 'topbar' }, back, teamTitle(0), h('span', { class: 'vs' }, 'vs'), teamTitle(1), h('span', { class: 'spacer' }), gen, this.clock, this.speedLabel, this.muteBtn, this.recordBtn, settingsBtn, fullscreen);

    this.panels = [
      new TeamPanel(replay, 0, pal.teamCss[0], (s) => this.select(s)),
      new TeamPanel(replay, 1, pal.teamCss[1], (s) => this.select(s)),
    ];
    this.inspector = new Inspector(replay, this.analysis);
    this.killFeed = new KillFeed(replay.soldierCount / 2, pal.teamCss);
    this.summary = summaryHtml(replay, this.analysis, pal.teamCss);
    this.summary.style.display = 'none';
    const close = h('button', { class: 'summary-close' }, 'Close');
    close.addEventListener('click', () => (this.summary.style.display = 'none'));
    this.summary.append(close);
    this.stageHost.append(this.killFeed.el, this.summary);

    this.playBtn = h('button', { 'data-testid': 'play', title: 'Play / pause (Space)' }, '▶');
    this.playBtn.addEventListener('click', () => {
      this.audio?.resume();
      this.playback.toggle();
    });
    const btn = (label: string, title: string, f: () => void) => {
      const b = h('button', { title }, label);
      b.addEventListener('click', f);
      return b;
    };
    this.timeline = h('input', { type: 'range', min: 0, max: replay.frameCount - 1, step: 1, value: 0, class: 'timeline', 'aria-label': 'Timeline' });
    this.timeline.addEventListener('input', () => this.playback.seek(Number(this.timeline.value)));
    this.graph = new TimelineGraph(replay, this.analysis, pal.teamCss);
    this.frameLabel = h('span', { class: 'frame', 'data-testid': 'frame' }, '0');
    const controls = h(
      'div',
      { class: 'controls' },
      btn('⏮', 'Back 5 s (←)', () => this.playback.seekSeconds(-5)),
      btn('⏴', 'Previous frame (,)', () => this.playback.step(-1)),
      this.playBtn,
      btn('⏵', 'Next frame (.)', () => this.playback.step(1)),
      btn('⏭', 'Forward 5 s (→)', () => this.playback.seekSeconds(5)),
      btn('«', 'Slower ([)', () => this.playback.slower()),
      btn('»', 'Faster (])', () => this.playback.faster()),
      h('div', { class: 'tl' }, this.graph.el, this.timeline),
      this.frameLabel,
    );
    this.settingsPanel = this.buildSettings();
    this.settingsPanel.style.display = 'none';
    settingsBtn.addEventListener('click', () => {
      this.settingsPanel.style.display = this.settingsPanel.style.display === 'none' ? '' : 'none';
    });

    this.el = h(
      'section',
      { class: 'player' },
      topbar,
      h('div', { class: 'main' }, h('aside', { class: 'side left' }, this.panels[0].el), this.stageHost, h('aside', { class: 'side right' }, this.panels[1].el, this.inspector.el)),
      controls,
      this.settingsPanel,
    );
    this.inspector.update(-1, 0);
    this.playback.onChange(() => this.syncControls());
    window.addEventListener('keydown', this.keyHandler);
    this.bindPointer();
    this.resizeObs = new ResizeObserver(() => this.pixi?.resize());
    this.resizeObs.observe(this.stageHost);
    this.syncControls();
    this.updateMute();
  }

  /** Create the renderer once the element is in the document. */
  async start(): Promise<void> {
    try {
      this.pixi = await PixiRenderer.create(this.canvas, this.stageHost, this.replay, this.settings);
      if (this.replay.soldierCount / 2 > COMPACT_TEAM_SIZE) this.pixi.coneCap = 'selected';
      this.pixi.onEvent = (e, f) => this.audio?.onEvent(e, f, this.replay, this.playback.speed, this.cameraInfo());
    } catch (err) {
      console.warn('WebGL renderer unavailable, using the 2D canvas fallback', err);
      this.fallback = new Canvas2DRenderer(this.canvas, this.replay);
    }
    if (this.destroyed) return this.destroy();
    this.raf = requestAnimationFrame((t) => this.loop(t));
  }

  private cameraInfo() {
    const c = this.pixi?.camera;
    return { cx: c?.cx ?? 0, cy: c?.cy ?? 0, zoom: c?.zoom ?? 1, arenaM: c?.arenaM ?? 1 };
  }

  private buildSettings(): HTMLElement {
    const s = this.settings;
    const row = (label: string, input: HTMLElement) => h('label', { class: 'srow-setting' }, input, ` ${label}`);
    const check = (key: 'debugRays' | 'labels' | 'colorBlind' | 'reduceGore' | 'damageNumbers' | 'darkMode' | 'cameraShake', label: string) => {
      const i = h('input', { type: 'checkbox' });
      i.checked = s[key];
      i.addEventListener('change', () => {
        s[key] = i.checked;
        this.applySettings();
      });
      return row(label, i);
    };
    const cones = h('select', {}, ...['off', 'selected', 'all'].map((v) => h('option', { value: v }, v)));
    cones.value = s.cones;
    cones.addEventListener('change', () => {
      if (this.pixi) this.pixi.coneCap = null;
      s.cones = cones.value as Settings['cones'];
      this.applySettings();
    });
    const health = h('select', {}, h('option', { value: 'ring' }, 'ring'), h('option', { value: 'bar' }, 'bar'));
    health.value = s.healthStyle;
    health.addEventListener('change', () => {
      s.healthStyle = health.value as Settings['healthStyle'];
      this.applySettings();
    });
    const vol = h('input', { type: 'range', min: 0, max: 1, step: 0.05 });
    vol.value = String(s.volume);
    vol.addEventListener('input', () => {
      s.volume = Number(vol.value);
      this.audio?.setVolume(s.volume);
      this.applySettings();
    });
    const coneR = h('input', { type: 'range', min: 2, max: 40, step: 1 });
    coneR.value = String(s.coneRadiusM);
    coneR.addEventListener('input', () => {
      s.coneRadiusM = Number(coneR.value);
      this.applySettings();
    });
    return h(
      'div',
      { class: 'settings-panel' },
      h('h3', {}, 'Settings'),
      row('vision cones (V)', cones),
      row('cone radius (m)', coneR),
      check('debugRays', 'debug rays for the selected soldier (R)'),
      check('labels', 'labels (L)'),
      row('health display', health),
      check('damageNumbers', 'floating damage numbers'),
      check('reduceGore', 'reduce gore (white hit puffs)'),
      check('colorBlind', 'colour-blind palette (blue / orange)'),
      check('darkMode', 'dark floor'),
      check('cameraShake', 'camera shake'),
      row('volume', vol),
      h('p', { class: 'hint' }, 'Keys: Space play, [ ] speed, , . frame, ← → 5 s, 0–9 follow Blue (Shift: Red), Esc release, wheel zoom, drag pan, double-click fit, M mute, F fullscreen.'),
    );
  }

  private applySettings(): void {
    saveSettings(globalThis.localStorage, this.settings);
    document.documentElement.dataset.theme = this.settings.darkMode ? 'dark' : 'light';
  }

  private toggleMute(): void {
    this.settings.muted = !this.settings.muted;
    this.audio?.resume();
    this.updateMute();
    this.applySettings();
  }

  private updateMute(): void {
    this.muteBtn.textContent = this.settings.muted ? '🔇' : '🔊';
    this.audio?.setMuted(this.settings.muted);
    this.audio?.setVolume(this.settings.volume);
  }

  /** Export a clip as WebM with MediaRecorder on the canvas (VIZ-10). */
  private toggleRecording(): void {
    if (this.recorder) {
      this.recorder.stop();
      return;
    }
    const stream = this.canvas.captureStream(60);
    const type = ['video/webm;codecs=vp9', 'video/webm;codecs=vp8', 'video/webm'].find((t) => MediaRecorder.isTypeSupported(t)) ?? 'video/webm';
    const rec = new MediaRecorder(stream, { mimeType: type, videoBitsPerSecond: 6_000_000 });
    const chunks: Blob[] = [];
    rec.ondataavailable = (e) => {
      if (e.data.size > 0) chunks.push(e.data);
    };
    rec.onstop = () => {
      const blob = new Blob(chunks, { type: 'video/webm' });
      const a = h('a', { href: URL.createObjectURL(blob), download: `cqc-clip-${Math.floor(this.playback.pos)}.webm` });
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
      this.recorder = null;
      this.recordBtn.textContent = '⏺';
      this.recordBtn.classList.remove('recording');
    };
    rec.start(250);
    this.recorder = rec;
    this.recordBtn.textContent = '⏹';
    this.recordBtn.classList.add('recording');
  }

  private toggleFullscreen(): void {
    if (document.fullscreenElement) void document.exitFullscreen();
    else void this.el.requestFullscreen?.();
  }

  select(s: number, follow = true): void {
    if (!this.pixi) return;
    this.pixi.selected = s;
    this.pixi.follow = s >= 0 && follow;
    if (s < 0) this.pixi.camera.fit();
    else if (this.pixi.camera.isFit) this.pixi.camera.zoomAt(this.pixi.camera.viewW / 2, this.pixi.camera.viewH / 2, 2.5);
  }

  private bindPointer(): void {
    const c = this.canvas;
    c.addEventListener('wheel', (e) => {
      e.preventDefault();
      const r = c.getBoundingClientRect();
      this.pixi?.camera.zoomAt(e.clientX - r.left, e.clientY - r.top, Math.exp(-e.deltaY * 0.0015));
      if (this.pixi) this.pixi.follow = false;
    }, { passive: false });
    c.addEventListener('pointerdown', (e) => {
      this.dragging = { x: e.clientX, y: e.clientY, moved: false };
      c.setPointerCapture(e.pointerId);
    });
    c.addEventListener('pointermove', (e) => {
      const r = c.getBoundingClientRect();
      if (this.dragging) {
        const dx = e.clientX - this.dragging.x;
        const dy = e.clientY - this.dragging.y;
        if (Math.abs(dx) + Math.abs(dy) > 3) this.dragging.moved = true;
        if (this.dragging.moved && this.pixi) {
          this.pixi.camera.pan(dx, dy);
          this.pixi.follow = false;
          this.dragging.x = e.clientX;
          this.dragging.y = e.clientY;
        }
      } else if (this.pixi) {
        this.pixi.hover = this.pixi.pick(e.clientX - r.left, e.clientY - r.top, this.playback.pos);
      }
    });
    c.addEventListener('pointerup', (e) => {
      const r = c.getBoundingClientRect();
      if (this.dragging && !this.dragging.moved && this.pixi) {
        const s = this.pixi.pick(e.clientX - r.left, e.clientY - r.top, this.playback.pos);
        this.select(s);
      }
      this.dragging = null;
    });
    c.addEventListener('dblclick', () => {
      if (!this.pixi) return;
      this.pixi.follow = false;
      this.pixi.camera.fit();
    });
  }

  private onKey(e: KeyboardEvent): void {
    const tgt = e.target as HTMLElement;
    if (tgt?.tagName === 'INPUT' && (tgt as HTMLInputElement).type === 'text') return;
    const p = this.playback;
    const half = this.replay.soldierCount / 2;
    if (/^Digit[0-9]$/.test(e.code)) {
      const i = Number(e.code.slice(5));
      if (i < half) this.select(e.shiftKey ? half + i : i);
      e.preventDefault();
      return;
    }
    switch (e.key) {
      case ' ':
        this.audio?.resume();
        p.toggle();
        break;
      case '[':
        p.slower();
        break;
      case ']':
        p.faster();
        break;
      case ',':
        p.step(-1);
        break;
      case '.':
        p.step(1);
        break;
      case 'ArrowLeft':
        p.seekSeconds(-5);
        break;
      case 'ArrowRight':
        p.seekSeconds(5);
        break;
      case 'Escape':
        this.select(-1);
        break;
      case 'v':
      case 'V':
        if (this.pixi) this.pixi.coneCap = null;
        this.settings.cones = this.settings.cones === 'off' ? 'selected' : this.settings.cones === 'selected' ? 'all' : 'off';
        this.applySettings();
        break;
      case 'r':
      case 'R':
        this.settings.debugRays = !this.settings.debugRays;
        this.applySettings();
        break;
      case 'l':
      case 'L':
        this.settings.labels = !this.settings.labels;
        this.applySettings();
        break;
      case 'm':
      case 'M':
        this.toggleMute();
        break;
      case 'f':
      case 'F':
        this.toggleFullscreen();
        break;
      default:
        return;
    }
    e.preventDefault();
  }

  private syncControls(): void {
    const p = this.playback;
    this.playBtn.textContent = p.playing ? '⏸' : '▶';
    this.timeline.value = String(Math.floor(p.pos));
    this.clock.textContent = `${formatClock(p.pos, p.tickRate)} / ${formatClock(p.lastFrame, p.tickRate)}`;
    this.frameLabel.textContent = String(Math.floor(p.pos));
    this.speedLabel.textContent = `${p.speed}×`;
    const atEnd = p.pos >= p.lastFrame && !p.playing;
    this.summary.style.display = atEnd ? '' : 'none';
  }

  private loop(t: number): void {
    if (this.destroyed) return;
    const dt = this.last ? Math.min(100, t - this.last) : 0;
    this.last = t;
    const wasPlaying = this.playback.playing;
    this.playback.update(dt);
    if (wasPlaying && !this.playback.playing) this.audio?.matchEnd?.();
    const pos = this.playback.pos;
    const frame = Math.floor(pos);
    if (this.pixi) {
      this.pixi.draw(pos);
      this.killFeed.update(this.pixi.effects.feed);
    } else if (this.fallback) {
      const rect = this.canvas.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      this.canvas.width = Math.max(1, Math.round(rect.width * dpr));
      this.canvas.height = Math.max(1, Math.round(rect.height * dpr));
      this.fallback.draw(pos);
    }
    // DOM HUD at ~15 Hz.
    if (t - this.hudTick > 66) {
      this.hudTick = t;
      const sel = this.pixi?.selected ?? -1;
      this.panels[0].update(frame, sel);
      this.panels[1].update(frame, sel);
      this.inspector.update(sel, frame);
      const half = this.replay.soldierCount / 2;
      this.aliveLabels[0].textContent = `${this.analysis.alive[0][frame]}/${half}`;
      this.aliveLabels[1].textContent = `${this.analysis.alive[1][frame]}/${half}`;
      this.graph.draw();
    }
    this.raf = requestAnimationFrame((tt) => this.loop(tt));
  }

  destroy(): void {
    this.destroyed = true;
    if (this.recorder?.state === 'recording') this.recorder.stop();
    cancelAnimationFrame(this.raf);
    window.removeEventListener('keydown', this.keyHandler);
    this.resizeObs.disconnect();
    this.pixi?.destroy();
    this.pixi = null;
  }
}
