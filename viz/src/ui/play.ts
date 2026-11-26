// Human play mode (goal G7, owner answer Q13): you control Blue soldier 0 against an evolved brain,
// with the exact simulator running in the browser as WebAssembly. Same rules, same renderer.
import { turnToward } from '../play/aim';
import { appendFrames, createLiveReplay } from '../play/live';
import { Core, type CtlName, type Game } from '../play/wasm';
import { FLAG } from '../replay/schema';
import type { Replay, ReplayHeader } from '../replay/types';
import { PixiRenderer } from '../render/stage';
import type { Settings } from '../settings';
import { h } from './dom';
import type { AudioSink } from './player';

let corePromise: Promise<Core> | null = null;

export class PlayView {
  el: HTMLElement;
  private stageHost: HTMLElement;
  private canvas: HTMLCanvasElement;
  private hud: HTMLElement;
  private overlay: HTMLElement;
  private setup: HTMLElement;
  private game: Game | null = null;
  private replay: Replay | null = null;
  private renderer: PixiRenderer | null = null;
  private raf = 0;
  private last = 0;
  private acc = 0;
  private keys = new Set<string>();
  private mouse = { x: 0, y: 0, down: false, inside: false };
  private pendingCommand = 0;
  private pendingReload = false;
  private finished = false;
  private destroyed = false;
  private onKeyDown = (e: KeyboardEvent) => this.keyDown(e);
  private onKeyUp = (e: KeyboardEvent) => this.keys.delete(e.code);

  constructor(
    private settings: Settings,
    private onBack: () => void,
    private audio: AudioSink | null,
    private onRestart: () => void = onBack,
  ) {
    this.canvas = h('canvas', { class: 'arena', 'data-testid': 'play-arena' });
    this.hud = h('div', { class: 'play-hud', 'data-testid': 'play-hud' });
    this.overlay = h('div', { class: 'summary', style: 'display:none' });
    this.stageHost = h('div', { class: 'stage' }, this.canvas, this.hud, this.overlay);
    const back = h('button', {}, '← Library');
    back.addEventListener('click', () => this.onBack());
    const enemy = h('select', { 'data-testid': 'enemy' }, h('option', { value: 'brain' }, 'evolved champion brain'), h('option', { value: 'baseline' }, 'scripted baseline bot'));
    const ally = h('select', {}, h('option', { value: 'brain' }, 'evolved champion brain'), h('option', { value: 'baseline' }, 'scripted baseline bot'), h('option', { value: 'dummy' }, 'none (they stand still)'));
    const seed = h('input', { type: 'number', value: String(1 + Math.floor(Math.random() * 1e6)), min: 0, style: 'width:9em' });
    const start = h('button', { class: 'primary', 'data-testid': 'start-play' }, 'Start match');
    start.addEventListener('click', () => void this.start(seed.value ? Number(seed.value) : 1, ally.value as CtlName, enemy.value as CtlName));
    this.setup = h(
      'div',
      { class: 'play-setup' },
      h('h2', {}, 'Play against an evolved brain'),
      h('p', {}, 'You are Blue soldier 0 (white ring). The simulation is the real simulator compiled to WebAssembly, so every rule is identical to training.'),
      h('label', {}, 'Opponents (Red): ', enemy),
      h('label', {}, 'Your teammates: ', ally),
      h('label', {}, 'Map seed: ', seed),
      h('p', { class: 'hint' }, 'W/S forward/back, A/D strafe, Shift sprint, mouse to aim, left click or Space to shoot, R reload, 1/2/3 voice commands, Esc to quit.'),
      start,
    );
    this.el = h('section', { class: 'player play' }, h('div', { class: 'topbar' }, back, h('strong', {}, 'Human play')), h('div', { class: 'main' }, this.stageHost), this.setup);
    window.addEventListener('keydown', this.onKeyDown);
    window.addEventListener('keyup', this.onKeyUp);
    this.canvas.addEventListener('pointermove', (e) => {
      const r = this.canvas.getBoundingClientRect();
      this.mouse.x = e.clientX - r.left;
      this.mouse.y = e.clientY - r.top;
      this.mouse.inside = true;
    });
    this.canvas.addEventListener('pointerdown', (e) => {
      if (e.button === 0) this.mouse.down = true;
    });
    window.addEventListener('pointerup', () => (this.mouse.down = false));
    this.canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  }

  private keyDown(e: KeyboardEvent): void {
    if ((e.target as HTMLElement)?.tagName === 'INPUT' || (e.target as HTMLElement)?.tagName === 'SELECT') return;
    this.keys.add(e.code);
    if (e.code === 'KeyR') this.pendingReload = true;
    if (e.code === 'Digit1' || e.code === 'Digit2' || e.code === 'Digit3') this.pendingCommand = Number(e.code.slice(5));
    if (e.code === 'Escape') this.onBack();
    if (['Space', 'KeyW', 'KeyA', 'KeyS', 'KeyD'].includes(e.code)) e.preventDefault();
  }

  async start(seed: number, ally: CtlName, enemy: CtlName): Promise<void> {
    try {
      this.audio?.resume();
      corePromise ??= Core.load('./play/cqc.wasm');
      const [core, config, genome] = await Promise.all([
        corePromise,
        fetch('./play/config.toml').then((r) => r.text()),
        ally === 'brain' || enemy === 'brain' ? fetch('./play/champion.json').then((r) => r.text()) : Promise.resolve(''),
      ]);
      this.stop();
      this.game = core.newGame(config, genome, seed, seed ^ 0x5a5a, ally, enemy);
      const header = JSON.parse(this.game.header()) as ReplayHeader;
      header.result = { winner: null, reason: 'in progress', end_tick: 0 };
      header.stats = {};
      this.replay = createLiveReplay(header);
      appendFrames(this.replay, this.game.takeFrames());
      this.settings.cones = 'selected';
      this.renderer = await PixiRenderer.create(this.canvas, this.stageHost, this.replay, this.settings);
      this.renderer.onEvent = (e, f) => this.audio?.onEvent(e, f, this.replay!, 1, { cx: this.renderer!.camera.cx, cy: this.renderer!.camera.cy, zoom: this.renderer!.camera.zoom, arenaM: this.renderer!.camera.arenaM });
      this.renderer.selected = 0;
      this.renderer.follow = true;
      this.renderer.camera.zoomAt(this.renderer.camera.viewW / 2, this.renderer.camera.viewH / 2, 2.2);
      this.setup.style.display = 'none';
      this.overlay.style.display = 'none';
      this.finished = false;
      this.acc = 0;
      this.last = 0;
      if (this.destroyed) return this.destroy();
      this.raf = requestAnimationFrame((t) => this.loop(t));
    } catch (e) {
      this.setup.style.display = '';
      this.setup.append(h('p', { class: 'status error' }, `Could not start: ${(e as Error).message}`));
    }
  }

  private input(): void {
    const g = this.game!;
    const r = this.replay!;
    const k = (code: string) => this.keys.has(code);
    const forward = (k('KeyW') || k('ArrowUp') ? 1 : 0) - (k('KeyS') || k('ArrowDown') ? 1 : 0);
    const strafe = (k('KeyD') ? 1 : 0) - (k('KeyA') ? 1 : 0);
    const sprint = k('ShiftLeft') || k('ShiftRight');
    const shoot = this.mouse.down || k('Space');
    let turn = (k('ArrowRight') ? 1 : 0) - (k('ArrowLeft') ? 1 : 0);
    const f = r.frameCount - 1;
    if (this.mouse.inside && this.renderer && turn === 0) {
      const [wx, wy] = this.renderer.camera.toWorld(this.mouse.x, this.mouse.y);
      const kk = f * r.soldierCount;
      const target = Math.atan2(wy - r.y[kk], wx - r.x[kk]);
      const rate = ((sprint ? r.header.soldier?.sprint_turn_rate_dps ?? 180 : r.header.soldier?.turn_rate_dps ?? 360) * Math.PI) / 180;
      turn = turnToward(r.heading[kk], target, rate / r.header.tick_rate);
    }
    g.setInput(forward, strafe, turn, sprint, shoot, this.pendingReload, this.pendingCommand);
    this.pendingReload = false;
    this.pendingCommand = 0;
  }

  private loop(t: number): void {
    if (this.destroyed || !this.game || !this.replay || !this.renderer) return;
    const dt = this.last ? Math.min(100, t - this.last) : 0;
    this.last = t;
    const r = this.replay;
    if (!this.finished) {
      this.acc += (dt / 1000) * r.header.tick_rate;
      let ticks = Math.min(6, Math.floor(this.acc));
      this.acc -= ticks;
      while (ticks > 0 && !this.finished) {
        this.input();
        this.finished = this.game.step(1);
        ticks--;
      }
      const added = appendFrames(r, this.game.takeFrames());
      if (added > 0) this.renderer.refresh();
      if (this.finished) this.showResult();
    }
    this.renderer.draw(Math.max(0, r.frameCount - 1));
    this.updateHud();
    this.raf = requestAnimationFrame((tt) => this.loop(tt));
  }

  private updateHud(): void {
    const r = this.replay!;
    const f = r.frameCount - 1;
    const half = r.soldierCount / 2;
    const k = f * r.soldierCount;
    const alive = (team: number) => {
      let c = 0;
      for (let s = team * half; s < (team + 1) * half; s++) if (r.flags[k + s] & FLAG.alive) c++;
      return c;
    };
    const me = r.flags[k] & FLAG.alive;
    const reloading = r.flags[k] & FLAG.reloading;
    const secs = r.ticks[f] / r.header.tick_rate;
    this.hud.textContent = `${me ? `HP ${r.hp[k]}  ammo ${r.mag[k]}/${r.reserve[k]}${reloading ? '  reloading…' : ''}` : 'You are down — your team fights on'}   |   Blue ${alive(0)} vs Red ${alive(1)}   |   ${secs.toFixed(1)} s`;
  }

  private showResult(): void {
    const res = this.game!.result();
    if (!res) return;
    const won = res.winner === 0;
    const again = h('button', { class: 'primary', 'data-testid': 'play-again' }, 'Play again');
    again.addEventListener('click', () => this.onRestart());
    const s0 = res.stats['0'] as Record<string, number>;
    const s1 = res.stats['1'] as Record<string, number>;
    this.overlay.replaceChildren(
      h('h2', {}, res.winner === null ? 'Draw' : won ? 'Blue wins: you beat the brain!' : 'Red wins'),
      h('p', {}, `${res.reason.replace('_', ' ')} after ${(res.end_tick / this.replay!.header.tick_rate).toFixed(1)} s`),
      h('p', {}, `Blue kills ${s0.kills}, accuracy ${(100 * s0.accuracy).toFixed(0)}%   ·   Red kills ${s1.kills}, accuracy ${(100 * s1.accuracy).toFixed(0)}%`),
      again,
    );
    this.overlay.style.display = '';
  }

  private stop(): void {
    cancelAnimationFrame(this.raf);
    this.renderer?.destroy();
    this.renderer = null;
    this.game?.free();
    this.game = null;
  }

  destroy(): void {
    this.destroyed = true;
    this.stop();
    window.removeEventListener('keydown', this.onKeyDown);
    window.removeEventListener('keyup', this.onKeyUp);
  }
}
