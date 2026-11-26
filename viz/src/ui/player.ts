// Player screen: arena canvas, playback controls and timeline (VIZ-04).
import { Canvas2DRenderer } from '../player/canvas2d';
import { formatClock, Playback } from '../player/playback';
import type { Replay } from '../replay/types';
import { h } from './dom';

export interface Renderer {
  draw(pos: number): void;
  resize?(w: number, h: number): void;
  destroy?(): void;
}

export class PlayerView {
  el: HTMLElement;
  playback: Playback;
  private canvas: HTMLCanvasElement;
  private renderer: Renderer;
  private raf = 0;
  private last = 0;
  private playBtn: HTMLButtonElement;
  private timeline: HTMLInputElement;
  private clock: HTMLElement;
  private frameLabel: HTMLElement;
  private speedLabel: HTMLElement;
  private keyHandler = (e: KeyboardEvent) => this.onKey(e);

  constructor(
    public replay: Replay,
    private onBack: () => void,
  ) {
    this.playback = new Playback(replay.frameCount, replay.header.tick_rate);
    this.canvas = h('canvas', { class: 'arena', 'data-testid': 'arena' });
    this.renderer = new Canvas2DRenderer(this.canvas, replay);
    const back = h('button', {}, '← Library');
    back.addEventListener('click', () => this.onBack());
    this.playBtn = h('button', { 'data-testid': 'play', title: 'Play / pause (Space)' }, '▶');
    this.playBtn.addEventListener('click', () => this.playback.toggle());
    const slower = h('button', { title: 'Slower ([)' }, '«');
    slower.addEventListener('click', () => this.playback.slower());
    const faster = h('button', { title: 'Faster (])' }, '»');
    faster.addEventListener('click', () => this.playback.faster());
    const stepB = h('button', { title: 'Previous frame (,)' }, '⏴');
    stepB.addEventListener('click', () => this.playback.step(-1));
    const stepF = h('button', { title: 'Next frame (.)' }, '⏵');
    stepF.addEventListener('click', () => this.playback.step(1));
    this.timeline = h('input', { type: 'range', min: 0, max: replay.frameCount - 1, step: 1, value: 0, class: 'timeline' });
    this.timeline.addEventListener('input', () => this.playback.seek(Number(this.timeline.value)));
    this.clock = h('span', { class: 'clock' });
    this.frameLabel = h('span', { class: 'frame', 'data-testid': 'frame' }, '0');
    this.speedLabel = h('span', { class: 'speed' });
    const hd = replay.header;
    const title = h(
      'div',
      { class: 'title' },
      `${hd.teams[0]?.genome_id ?? hd.teams[0]?.controller} (Blue) vs ${hd.teams[1]?.genome_id ?? hd.teams[1]?.controller} (Red)`,
    );
    this.el = h(
      'section',
      { class: 'player' },
      h('div', { class: 'topbar' }, back, title),
      h('div', { class: 'stage' }, this.canvas),
      h('div', { class: 'controls' }, stepB, this.playBtn, stepF, slower, this.speedLabel, faster, this.timeline, this.clock, this.frameLabel),
    );
    this.playback.onChange(() => this.syncControls());
    window.addEventListener('keydown', this.keyHandler);
    this.syncControls();
    this.raf = requestAnimationFrame((t) => this.loop(t));
  }

  private onKey(e: KeyboardEvent): void {
    if ((e.target as HTMLElement)?.tagName === 'INPUT' && (e.target as HTMLInputElement).type === 'text') return;
    const p = this.playback;
    switch (e.key) {
      case ' ':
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
  }

  private loop(t: number): void {
    const dt = this.last ? Math.min(100, t - this.last) : 0;
    this.last = t;
    this.playback.update(dt);
    const rect = this.canvas.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(1, Math.round(rect.width * dpr));
    const hh = Math.max(1, Math.round(rect.height * dpr));
    if (this.canvas.width !== w || this.canvas.height !== hh) {
      this.canvas.width = w;
      this.canvas.height = hh;
    }
    this.renderer.draw(this.playback.pos);
    this.raf = requestAnimationFrame((tt) => this.loop(tt));
  }

  destroy(): void {
    cancelAnimationFrame(this.raf);
    window.removeEventListener('keydown', this.keyHandler);
    this.renderer.destroy?.();
  }
}
