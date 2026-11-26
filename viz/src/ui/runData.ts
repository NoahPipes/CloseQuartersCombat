// Training run data for the dashboard: generations.jsonl and replays/index.json (SPEC 15.6, 15.3).

export interface GenerationRow {
  generation: number;
  wall_time_s: number;
  matches: number;
  fitness_best: number;
  fitness_mean: number;
  fitness_median: number;
  fitness_std: number;
  terms_mean: Record<string, number>;
  terms_best: Record<string, number>;
  win_rate_vs_baseline: number | null;
  win_rate_vs_hof: number | null;
  population_win_rate_vs_baseline?: number | null;
  avg_match_duration_s: number;
  timeout_fraction: number;
  accuracy_mean: number;
  friendly_fire_mean: number;
  commands_per_match: number[];
  sigma_mean: number;
  elite_turnover: number;
  best_genome_id: string;
  best_genome_age: number;
}

export function parseGenerations(text: string): GenerationRow[] {
  const rows: GenerationRow[] = [];
  for (const line of text.split('\n')) {
    const t = line.trim();
    if (!t) continue;
    try {
      rows.push(JSON.parse(t) as GenerationRow);
    } catch {
      // Skip a partially written last line (the run may still be training).
    }
  }
  rows.sort((a, b) => a.generation - b.generation);
  return rows;
}

/** Column arrays for charts; nulls stay null (uPlot draws gaps). */
export function columns(rows: GenerationRow[]) {
  const col = <T>(f: (r: GenerationRow) => T) => rows.map(f);
  return {
    gen: col((r) => r.generation),
    best: col((r) => r.fitness_best),
    mean: col((r) => r.fitness_mean),
    median: col((r) => r.fitness_median),
    vsBaseline: col((r) => r.win_rate_vs_baseline),
    vsHof: col((r) => r.win_rate_vs_hof),
    popVsBaseline: col((r) => r.population_win_rate_vs_baseline ?? null),
    timeout: col((r) => r.timeout_fraction),
    duration: col((r) => r.avg_match_duration_s),
    accuracy: col((r) => r.accuracy_mean),
    ff: col((r) => r.friendly_fire_mean),
    cmd1: col((r) => r.commands_per_match?.[0] ?? 0),
    cmd2: col((r) => r.commands_per_match?.[1] ?? 0),
    cmd3: col((r) => r.commands_per_match?.[2] ?? 0),
    sigma: col((r) => r.sigma_mean),
  };
}

/** Moving average that skips nulls (for the noisy benchmark series). */
export function smooth(v: (number | null)[], window: number): (number | null)[] {
  const out: (number | null)[] = [];
  for (let i = 0; i < v.length; i++) {
    let s = 0;
    let n = 0;
    for (let j = Math.max(0, i - window + 1); j <= i; j++) {
      const x = v[j];
      if (x !== null && x !== undefined) {
        s += x;
        n++;
      }
    }
    out.push(n > 0 && v[i] !== null ? s / n : null);
  }
  return out;
}
