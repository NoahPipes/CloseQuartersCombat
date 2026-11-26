// Typed wrapper around the cqc-wasm C ABI (sim/crates/cqc-wasm).

interface Exports {
  memory: WebAssembly.Memory;
  cqc_alloc(len: number): number;
  cqc_free(ptr: number, len: number): void;
  cqc_game_new(cfg: number, cfgLen: number, genome: number, genomeLen: number, mapSeed: bigint, matchSeed: bigint, ally: number, enemy: number): number;
  cqc_game_free(g: number): void;
  cqc_game_set_input(g: number, forward: number, strafe: number, turn: number, flags: number, command: number): void;
  cqc_game_step(g: number, ticks: number): number;
  cqc_game_take_frames(g: number): number;
  cqc_game_header(g: number): number;
  cqc_game_result(g: number): number;
  cqc_out_len(): number;
  cqc_last_error(): number;
}

export const CTL = { dummy: 0, baseline: 1, brain: 2 } as const;
export type CtlName = keyof typeof CTL;

export class Core {
  private constructor(private x: Exports) {}

  static async load(url: string): Promise<Core> {
    const res = await fetch(url);
    if (!res.ok) throw new Error(`cannot load ${url}: ${res.status}`);
    const { instance } = await WebAssembly.instantiate(await res.arrayBuffer(), {});
    return new Core(instance.exports as unknown as Exports);
  }

  private out(ptr: number): Uint8Array {
    return new Uint8Array(this.x.memory.buffer, ptr, this.x.cqc_out_len());
  }

  private str(ptr: number): string {
    return new TextDecoder().decode(this.out(ptr));
  }

  private put(s: string): [number, number] {
    const b = new TextEncoder().encode(s);
    const p = this.x.cqc_alloc(b.length);
    new Uint8Array(this.x.memory.buffer, p, b.length).set(b);
    return [p, b.length];
  }

  newGame(config: string, genome: string, mapSeed: number, matchSeed: number, ally: CtlName, enemy: CtlName): Game {
    const [cp, cl] = this.put(config);
    const [gp, gl] = this.put(genome);
    const h = this.x.cqc_game_new(cp, cl, gp, gl, BigInt(mapSeed), BigInt(matchSeed), CTL[ally], CTL[enemy]);
    this.x.cqc_free(cp, cl);
    this.x.cqc_free(gp, gl);
    if (h === 0) throw new Error(this.str(this.x.cqc_last_error()));
    return new Game(this.x, h, (p) => this.str(p), (p) => this.out(p));
  }
}

export class Game {
  constructor(
    private x: Exports,
    private h: number,
    private str: (p: number) => string,
    private out: (p: number) => Uint8Array,
  ) {}

  header(): string {
    return this.str(this.x.cqc_game_header(this.h));
  }

  setInput(forward: number, strafe: number, turn: number, sprint: boolean, shoot: boolean, reload: boolean, command: number): void {
    const flags = (sprint ? 1 : 0) | (shoot ? 2 : 0) | (reload ? 4 : 0);
    this.x.cqc_game_set_input(this.h, forward, strafe, turn, flags, command);
  }

  step(ticks: number): boolean {
    return this.x.cqc_game_step(this.h, ticks) !== 0;
  }

  /** New frame bytes (copied out of wasm memory). */
  takeFrames(): Uint8Array {
    return this.out(this.x.cqc_game_take_frames(this.h)).slice();
  }

  result(): { winner: number | null; reason: string; end_tick: number; stats: Record<string, Record<string, unknown>> } | null {
    return JSON.parse(this.str(this.x.cqc_game_result(this.h)));
  }

  free(): void {
    this.x.cqc_game_free(this.h);
  }
}
