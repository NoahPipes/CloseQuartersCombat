// Web Audio engine (SPEC 17.9, AUD-01): per-category gains -> master -> compressor, stereo
// panning by position, distance falloff when zoomed, 12-voice gunshot limit with stealing,
// speed-aware thinning, muted until the user interacts.
import type { Replay, ReplayEvent } from '../replay/types';
import type { AudioSink } from '../ui/player';
import { falloffFor, gunshotStride, panFor, VoicePool, type CameraInfo } from './mixing';
import { Synth, type Voice } from './synth';

export type Category = 'gunfire' | 'impacts' | 'voice' | 'ui';

export const MAX_GUNSHOT_VOICES = 12;

export class AudioEngine implements AudioSink {
  private ctx: AudioContext | null = null;
  private master!: GainNode;
  private cats!: Record<Category, GainNode>;
  private synth!: Synth;
  private gunshots!: VoicePool<Voice>;
  private shotCounter = 0;
  private muted = true;
  private volume = 0.7;
  categoryLevels: Record<Category, number> = { gunfire: 0.8, impacts: 0.7, voice: 0.6, ui: 0.6 };

  /** Create/resume the context; must be called from a user gesture (autoplay rules). */
  resume(): void {
    if (!this.ctx) {
      const AC = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
      if (!AC) return;
      this.ctx = new AC();
      const comp = this.ctx.createDynamicsCompressor();
      comp.threshold.value = -14;
      comp.ratio.value = 6;
      comp.attack.value = 0.003;
      comp.release.value = 0.15;
      this.master = this.ctx.createGain();
      this.master.connect(comp).connect(this.ctx.destination);
      const mk = (c: Category) => {
        const g = this.ctx!.createGain();
        g.gain.value = this.categoryLevels[c];
        g.connect(this.master);
        return g;
      };
      this.cats = { gunfire: mk('gunfire'), impacts: mk('impacts'), voice: mk('voice'), ui: mk('ui') };
      this.synth = new Synth(this.ctx);
      this.gunshots = new VoicePool<Voice>(MAX_GUNSHOT_VOICES, (v) => v.stop());
      this.applyGain();
    }
    if (this.ctx.state === 'suspended') void this.ctx.resume();
  }

  setMuted(m: boolean): void {
    this.muted = m;
    this.applyGain();
  }

  setVolume(v: number): void {
    this.volume = v;
    this.applyGain();
  }

  private applyGain(): void {
    if (!this.ctx) return;
    this.master.gain.setTargetAtTime(this.muted ? 0 : this.volume, this.ctx.currentTime, 0.02);
  }

  /** A panner + gain chain into a category bus. */
  private spatial(cat: Category, x: number, y: number, cam: CameraInfo): AudioNode {
    const ctx = this.ctx!;
    const p = ctx.createStereoPanner();
    p.pan.value = panFor(x, cam);
    const g = ctx.createGain();
    g.gain.value = falloffFor(x, y, cam);
    p.connect(g).connect(this.cats[cat]);
    return p;
  }

  onEvent(e: ReplayEvent, frame: number, r: Replay, speed: number, cam: CameraInfo): void {
    if (!this.ctx || this.muted || this.ctx.state !== 'running') return;
    const t = this.ctx.currentTime + 0.005;
    const pos = (s: number): [number, number] => {
      const k = Math.min(r.frameCount - 1, frame) * r.soldierCount + s;
      return [r.x[k], r.y[k]];
    };
    switch (e.type) {
      case 'ShotFired': {
        this.shotCounter++;
        if (this.shotCounter % gunshotStride(speed) !== 0) return;
        const v = this.synth.gunshot(this.spatial('gunfire', e.x, e.y, cam), t, e.bullet % 7);
        this.gunshots.add(v, t, 0.25);
        break;
      }
      case 'BulletHitWall':
        if (speed > 4) return;
        this.synth.wallImpact(this.spatial('impacts', e.x, e.y, cam), t, e.bullet % 5 === 0);
        break;
      case 'BulletHitSoldier':
        this.synth.hit(this.spatial('impacts', e.x, e.y, cam), t);
        break;
      case 'Kill': {
        const [x, y] = pos(e.victim);
        this.synth.down(this.spatial('impacts', x, y, cam), t);
        break;
      }
      case 'ReloadStart': {
        const [x, y] = pos(e.soldier);
        this.synth.click(this.spatial('ui', x, y, cam), t, 2200, 0.25);
        break;
      }
      case 'ReloadEnd': {
        const [x, y] = pos(e.soldier);
        this.synth.click(this.spatial('ui', x, y, cam), t, 1500, 0.3);
        break;
      }
      case 'DryFire': {
        const [x, y] = pos(e.soldier);
        this.synth.click(this.spatial('ui', x, y, cam), t, 3500, 0.2);
        break;
      }
      case 'Command': {
        const [x, y] = pos(e.soldier);
        this.synth.chirp(this.spatial('voice', x, y, cam), t, e.command);
        break;
      }
      case 'MatchEnd':
        this.synth.sting(this.cats.ui, t);
        break;
      default:
        break;
    }
  }
}
