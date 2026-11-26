// Synthesized sound effects (SPEC 17.9, AUD-02): noise bursts, filtered thumps, clicks and chirps,
// all generated with Web Audio nodes. No sample files, no copyrighted audio.

export interface Voice {
  stop(): void;
}

function noiseBuffer(ctx: BaseAudioContext, seconds: number): AudioBuffer {
  const len = Math.max(1, Math.floor(ctx.sampleRate * seconds));
  const buf = ctx.createBuffer(1, len, ctx.sampleRate);
  const d = buf.getChannelData(0);
  let s = 0x12345678;
  for (let i = 0; i < len; i++) {
    s ^= s << 13;
    s ^= s >>> 17;
    s ^= s << 5;
    d[i] = ((s >>> 0) / 4294967296) * 2 - 1;
  }
  return buf;
}

export class Synth {
  private noise: AudioBuffer;

  constructor(private ctx: BaseAudioContext) {
    this.noise = noiseBuffer(ctx, 1.0);
  }

  private env(g: GainNode, t: number, peak: number, attack: number, decay: number): void {
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(peak, t + attack);
    g.gain.exponentialRampToValueAtTime(0.0001, t + attack + decay);
  }

  private noiseSrc(t: number, dur: number, offset = 0): AudioBufferSourceNode {
    const src = this.ctx.createBufferSource();
    src.buffer = this.noise;
    src.start(t, offset % 0.5, dur);
    return src;
  }

  /** Pistol shot: sharp crack (high-passed noise) plus a low body thump. */
  gunshot(out: AudioNode, t: number, variant: number): Voice {
    const ctx = this.ctx;
    const crack = this.noiseSrc(t, 0.25, variant * 0.037);
    const hp = ctx.createBiquadFilter();
    hp.type = 'highpass';
    hp.frequency.value = 900 + variant * 40;
    const g1 = ctx.createGain();
    this.env(g1, t, 0.9, 0.001, 0.12);
    crack.connect(hp).connect(g1).connect(out);
    const body = ctx.createOscillator();
    body.type = 'triangle';
    body.frequency.setValueAtTime(160, t);
    body.frequency.exponentialRampToValueAtTime(45, t + 0.12);
    const g2 = ctx.createGain();
    this.env(g2, t, 0.6, 0.002, 0.14);
    body.connect(g2).connect(out);
    body.start(t);
    body.stop(t + 0.2);
    return {
      stop: () => {
        try {
          crack.stop();
          body.stop();
        } catch {
          /* already stopped */
        }
      },
    };
  }

  /** Bullet hitting a wall: a short gritty thud plus an occasional ricochet whine. */
  wallImpact(out: AudioNode, t: number, ricochet: boolean): void {
    const ctx = this.ctx;
    const n = this.noiseSrc(t, 0.1, 0.21);
    const bp = ctx.createBiquadFilter();
    bp.type = 'bandpass';
    bp.frequency.value = 1800;
    bp.Q.value = 0.8;
    const g = ctx.createGain();
    this.env(g, t, 0.35, 0.001, 0.06);
    n.connect(bp).connect(g).connect(out);
    if (ricochet) {
      const o = ctx.createOscillator();
      o.type = 'sine';
      o.frequency.setValueAtTime(2600, t);
      o.frequency.exponentialRampToValueAtTime(900, t + 0.25);
      const g2 = ctx.createGain();
      this.env(g2, t, 0.08, 0.005, 0.25);
      o.connect(g2).connect(out);
      o.start(t);
      o.stop(t + 0.3);
    }
  }

  /** Bullet hitting a soldier: a dull low thud. */
  hit(out: AudioNode, t: number): void {
    const ctx = this.ctx;
    const o = ctx.createOscillator();
    o.type = 'sine';
    o.frequency.setValueAtTime(120, t);
    o.frequency.exponentialRampToValueAtTime(60, t + 0.1);
    const g = ctx.createGain();
    this.env(g, t, 0.5, 0.002, 0.12);
    o.connect(g).connect(out);
    o.start(t);
    o.stop(t + 0.15);
    const n = this.noiseSrc(t, 0.06, 0.4);
    const lp = ctx.createBiquadFilter();
    lp.type = 'lowpass';
    lp.frequency.value = 600;
    const g2 = ctx.createGain();
    this.env(g2, t, 0.3, 0.001, 0.05);
    n.connect(lp).connect(g2).connect(out);
  }

  /** Soldier going down: short descending tone. */
  down(out: AudioNode, t: number): void {
    const ctx = this.ctx;
    const o = ctx.createOscillator();
    o.type = 'sawtooth';
    o.frequency.setValueAtTime(320, t);
    o.frequency.exponentialRampToValueAtTime(70, t + 0.35);
    const lp = ctx.createBiquadFilter();
    lp.type = 'lowpass';
    lp.frequency.value = 900;
    const g = ctx.createGain();
    this.env(g, t, 0.18, 0.01, 0.35);
    o.connect(lp).connect(g).connect(out);
    o.start(t);
    o.stop(t + 0.4);
  }

  /** Mechanical click (magazine out/in, dry fire). */
  click(out: AudioNode, t: number, freq: number, level: number): void {
    const ctx = this.ctx;
    const n = this.noiseSrc(t, 0.03, freq / 10000);
    const bp = ctx.createBiquadFilter();
    bp.type = 'bandpass';
    bp.frequency.value = freq;
    bp.Q.value = 4;
    const g = ctx.createGain();
    this.env(g, t, level, 0.0005, 0.025);
    n.connect(bp).connect(g).connect(out);
  }

  /** Radio chirp; pitch differs for commands 1, 2, 3. */
  chirp(out: AudioNode, t: number, command: number): void {
    const ctx = this.ctx;
    const base = [880, 1175, 1480][command - 1] ?? 1000;
    const o = ctx.createOscillator();
    o.type = 'square';
    o.frequency.setValueAtTime(base, t);
    o.frequency.setValueAtTime(base * 1.25, t + 0.06);
    const lp = ctx.createBiquadFilter();
    lp.type = 'lowpass';
    lp.frequency.value = 2500;
    const g = ctx.createGain();
    this.env(g, t, 0.08, 0.005, 0.12);
    o.connect(lp).connect(g).connect(out);
    o.start(t);
    o.stop(t + 0.15);
  }

  /** Round-end sting: a short major chord. */
  sting(out: AudioNode, t: number): void {
    const ctx = this.ctx;
    for (const [i, f] of [392, 494, 587, 784].entries()) {
      const o = ctx.createOscillator();
      o.type = 'triangle';
      o.frequency.value = f;
      const g = ctx.createGain();
      this.env(g, t + i * 0.06, 0.12, 0.01, 0.9);
      o.connect(g).connect(out);
      o.start(t + i * 0.06);
      o.stop(t + 1.2);
    }
  }
}
