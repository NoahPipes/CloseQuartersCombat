// Training dashboard (SPEC 17.1, VIZ-07): charts from generations.jsonl; click a generation to
// list and open its replays.
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';
import { h } from './dom';
import type { IndexEntry } from './library';
import { columns, parseGenerations, smooth, type GenerationRow } from './runData';

export interface RunSource {
  name: string;
  generations: string;
  index: { run?: string; replays: IndexEntry[] } | null;
  openReplay(file: string): void;
}

export class Dashboard {
  el: HTMLElement;
  private plots: uPlot[] = [];
  private replayList: HTMLElement;
  private rows: GenerationRow[];
  private resizeObs: ResizeObserver;

  constructor(
    private src: RunSource,
    onBack: () => void,
  ) {
    this.rows = parseGenerations(src.generations);
    const back = h('button', {}, '← Library');
    back.addEventListener('click', onBack);
    this.replayList = h('div', { class: 'gen-replays' }, h('p', { class: 'hint' }, 'Click a chart to list the replays recorded nearest that generation.'));
    const last = this.rows[this.rows.length - 1];
    const summary = last
      ? `${this.rows.length} generations, latest ${last.generation}: best ${last.fitness_best.toFixed(1)}, mean ${last.fitness_mean.toFixed(1)}, best genome ${last.best_genome_id}`
      : 'No generations yet.';
    const grid = h('div', { class: 'charts', 'data-testid': 'charts' });
    this.el = h('section', { class: 'dashboard' }, h('div', { class: 'topbar' }, back, h('strong', {}, `Training dashboard: ${src.name}`), h('span', { class: 'hint' }, summary)), grid, this.replayList);
    this.resizeObs = new ResizeObserver(() => this.resize(grid));
    requestAnimationFrame(() => this.build(grid));
    this.resizeObs.observe(grid);
  }

  private build(grid: HTMLElement): void {
    if (this.rows.length === 0) return;
    const c = columns(this.rows);
    const charts: { title: string; series: { label: string; data: (number | null)[]; color: string; points?: boolean }[]; range?: [number, number] }[] = [
      { title: 'Fitness', series: [ { label: 'best', data: c.best, color: '#2f6fd6' }, { label: 'mean', data: c.mean, color: '#3cb371' }, { label: 'median', data: c.median, color: '#a0a6b0' } ] },
      {
        title: 'Win rate',
        range: [0, 1],
        series: [
          { label: 'vs baseline (best genome)', data: c.vsBaseline, color: '#d63b2f', points: true },
          { label: 'vs baseline, smoothed', data: smooth(c.vsBaseline, 10), color: '#7a1f1a' },
          { label: 'population vs baseline', data: c.popVsBaseline, color: '#f0a020' },
          { label: 'vs Hall of Fame', data: c.vsHof, color: '#6c5ce7' },
        ],
      },
      { title: 'Timeout fraction', range: [0, 1], series: [{ label: 'timeouts', data: c.timeout, color: '#e17055' }] },
      { title: 'Accuracy', series: [{ label: 'accuracy', data: c.accuracy, color: '#00b894' }] },
      { title: 'Friendly damage per team-match', series: [{ label: 'friendly fire', data: c.ff, color: '#fdcb6e' }] },
      { title: 'Commands per match', series: [ { label: 'cmd 1', data: c.cmd1, color: '#00b894' }, { label: 'cmd 2', data: c.cmd2, color: '#fdcb6e' }, { label: 'cmd 3', data: c.cmd3, color: '#a29bfe' } ] },
      { title: 'Mutation sigma (mean)', series: [{ label: 'sigma', data: c.sigma, color: '#636e72' }] },
      { title: 'Average match duration (s)', series: [{ label: 'duration', data: c.duration, color: '#0984e3' }] },
    ];
    for (const ch of charts) {
      const box = h('div', { class: 'chart' }, h('h3', {}, ch.title));
      grid.append(box);
      const width = Math.max(280, box.clientWidth - 16);
      const opts: uPlot.Options = {
        width,
        height: 200,
        scales: { x: { time: false }, y: ch.range ? { range: ch.range } : {} },
        axes: [{ label: 'generation' }, {}],
        series: [{ label: 'gen' }, ...ch.series.map((s) => ({ label: s.label, stroke: s.color, width: 1.5, spanGaps: !s.points, points: { show: !!s.points, size: 4 } }))],
        cursor: { drag: { x: true, y: false } },
      };
      const data = [c.gen, ...ch.series.map((s) => s.data)] as uPlot.AlignedData;
      const plot = new uPlot(opts, data, box);
      plot.over.addEventListener('click', () => {
        const i = plot.cursor.idx;
        if (i !== null && i !== undefined) this.showReplays(c.gen[i]);
      });
      this.plots.push(plot);
    }
  }

  private resize(grid: HTMLElement): void {
    for (const p of this.plots) {
      const box = p.root.parentElement ?? grid;
      p.setSize({ width: Math.max(280, box.clientWidth - 16), height: 200 });
    }
  }

  showReplays(generation: number): void {
    const idx = this.src.index;
    this.replayList.replaceChildren();
    if (!idx || idx.replays.length === 0) {
      this.replayList.append(h('p', { class: 'hint' }, 'This run has no replays/index.json.'));
      return;
    }
    const gens = [...new Set(idx.replays.map((r) => r.generation ?? 0))].sort((a, b) => Math.abs(a - generation) - Math.abs(b - generation));
    const g = gens[0];
    this.replayList.append(h('h3', {}, `Replays from generation ${g} (nearest to ${generation})`));
    for (const r of idx.replays.filter((x) => (x.generation ?? 0) === g)) {
      const b = h('button', {}, `${r.kind ?? r.file}: ${(r.teams ?? []).join(' vs ')} (${r.winner === null ? 'draw' : r.winner === 0 ? 'Blue wins' : 'Red wins'}, ${r.duration_s?.toFixed(1)} s)`);
      b.addEventListener('click', () => this.src.openReplay(r.file));
      this.replayList.append(b, ' ');
    }
  }

  destroy(): void {
    this.resizeObs.disconnect();
    for (const p of this.plots) p.destroy();
  }
}
