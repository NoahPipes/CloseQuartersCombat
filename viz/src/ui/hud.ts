// HUD and inspector (SPEC 17.11): top bar, team panels, kill feed, soldier inspector,
// timeline with kill markers and the team-alive graph, end-of-match summary.
import { countUpTo, debugFrameAt, mvp, soldierLabel, type Analysis } from '../replay/analysis';
import { FLAG } from '../replay/schema';
import type { Replay } from '../replay/types';
import { formatClock } from '../player/playback';
import { COMMAND_CSS } from '../render/palette';
import type { FeedEntry } from '../render/effects';
import { h } from './dom';

/** Teams larger than this show a compact grid of health cells instead of one row per soldier. */
export const COMPACT_TEAM_SIZE = 20;

export class TeamPanel {
  el: HTMLElement;
  private rows: { row: HTMLElement; hp: HTMLElement; ammo: HTMLElement; status: HTMLElement }[] = [];
  private cells: HTMLElement[] = [];
  private compact: boolean;
  private tally: HTMLElement | null = null;

  constructor(
    private r: Replay,
    private team: 0 | 1,
    color: string,
    onSelect: (s: number) => void,
  ) {
    const half = r.soldierCount / 2;
    const info = r.header.teams[team];
    this.el = h('div', { class: `team-panel team${team}` }, h('div', { class: 'team-name', style: `color:${color}` }, `${info?.name ?? (team ? 'Red' : 'Blue')}`, h('small', {}, ` ${info?.genome_id ?? info?.controller ?? ''}`)));
    this.compact = half > COMPACT_TEAM_SIZE;
    if (this.compact) {
      this.tally = h('div', { class: 'tally' });
      const grid = h('div', { class: 'cells' });
      for (let i = 0; i < half; i++) {
        const cell = h('div', { class: 'cell', title: soldierLabel(team * half + i, half) });
        cell.addEventListener('click', () => onSelect(team * half + i));
        this.cells.push(cell);
        grid.append(cell);
      }
      this.el.append(this.tally, grid);
      return;
    }
    for (let i = 0; i < half; i++) {
      const s = team * half + i;
      const hp = h('div', { class: 'hpbar' });
      const ammo = h('span', { class: 'ammo' });
      const status = h('span', { class: 'st' });
      const row = h('div', { class: 'srow', title: soldierLabel(s, half) }, h('span', { class: 'sid' }, String(i)), h('div', { class: 'hpwrap' }, hp), ammo, status);
      row.addEventListener('click', () => onSelect(s));
      this.rows.push({ row, hp, ammo, status });
      this.el.append(row);
    }
  }

  update(frame: number, selected: number): void {
    const r = this.r;
    const half = r.soldierCount / 2;
    const maxHp = r.header.max_hp ?? 100;
    if (this.compact) {
      let alive = 0;
      let hpSum = 0;
      for (let i = 0; i < half; i++) {
        const s = this.team * half + i;
        const k = frame * r.soldierCount + s;
        const up = (r.flags[k] & FLAG.alive) !== 0;
        const pct = (100 * r.hp[k]) / maxHp;
        if (up) {
          alive++;
          hpSum += pct;
        }
        const cell = this.cells[i];
        cell.style.background = up ? (pct > 60 ? '#3cb371' : pct > 30 ? '#e0b020' : '#d64545') : 'rgba(127,127,127,0.25)';
        cell.classList.toggle('selected', s === selected);
      }
      if (this.tally) this.tally.textContent = `${alive}/${half} alive, mean HP ${alive ? Math.round(hpSum / alive) : 0}%`;
      return;
    }
    for (let i = 0; i < half; i++) {
      const s = this.team * half + i;
      const k = frame * r.soldierCount + s;
      const f = r.flags[k];
      const alive = (f & FLAG.alive) !== 0;
      const row = this.rows[i];
      row.row.classList.toggle('dead', !alive);
      row.row.classList.toggle('selected', s === selected);
      const pct = Math.round((100 * r.hp[k]) / maxHp);
      row.hp.style.width = `${pct}%`;
      row.hp.style.background = pct > 60 ? '#3cb371' : pct > 30 ? '#e0b020' : '#d64545';
      row.ammo.textContent = alive ? `${r.mag[k]}/${r.reserve[k]}` : '';
      row.status.textContent = !alive ? '✕' : f & FLAG.reloading ? '⟳' : f & FLAG.sprinting ? '»' : '';
    }
  }
}

export class KillFeed {
  el = h('div', { class: 'killfeed', 'aria-live': 'polite' });
  private last = '';
  constructor(
    private half: number,
    private colors: [string, string],
  ) {}

  update(feed: FeedEntry[]): void {
    const key = feed.map((f) => `${f.t0}:${f.victim}`).join(',');
    if (key === this.last) return;
    this.last = key;
    this.el.replaceChildren(
      ...feed.slice(-6).map((k) => {
        const kt = k.killer < this.half ? 0 : 1;
        const vt = k.victim < this.half ? 0 : 1;
        return h(
          'div',
          { class: `kf${k.friendly ? ' friendly' : ''}` },
          h('span', { style: `color:${this.colors[kt]}` }, soldierLabel(k.killer, this.half)),
          ' ✕ ',
          h('span', { style: `color:${this.colors[vt]}` }, soldierLabel(k.victim, this.half)),
          k.friendly ? h('em', {}, ' (friendly)') : null,
        );
      }),
    );
  }
}

/** Soldier inspector: live input/output bars from the debug channel plus shot statistics. */
export class Inspector {
  el = h('div', { class: 'inspector' });
  private title = h('div', { class: 'insp-title' });
  private stats = h('div', { class: 'insp-stats' });
  private inputs = h('div', { class: 'bars' });
  private outputs = h('div', { class: 'bars' });
  private cmds = h('div', { class: 'insp-cmds' });
  private inBars: HTMLElement[] = [];
  private outBars: HTMLElement[] = [];
  private soldier = -1;

  constructor(
    private r: Replay,
    private a: Analysis,
  ) {
    const dbg = r.header.debug_channel;
    const hasDebug = dbg?.enabled && dbg.inputs > 0;
    this.el.append(this.title, this.stats);
    if (hasDebug) {
      this.el.append(h('div', { class: 'insp-h' }, 'Inputs'), this.inputs, h('div', { class: 'insp-h' }, 'Outputs'), this.outputs);
      for (const name of dbg.input_names) this.inBars.push(this.bar(this.inputs, name, false));
      for (const name of dbg.output_names) this.outBars.push(this.bar(this.outputs, name, true));
    } else {
      this.el.append(h('div', { class: 'insp-h' }, 'No debug channel in this replay.'));
    }
    this.el.append(h('div', { class: 'insp-h' }, 'Commands'), this.cmds);
  }

  private bar(parent: HTMLElement, name: string, signed: boolean): HTMLElement {
    const fill = h('div', { class: signed ? 'fill signed' : 'fill' });
    parent.append(h('div', { class: 'bar' }, h('span', { class: 'bname' }, name), h('div', { class: 'btrack' }, fill)));
    return fill;
  }

  update(soldier: number, frame: number): void {
    this.el.style.display = soldier < 0 ? 'none' : '';
    if (soldier < 0) return;
    const r = this.r;
    const half = r.soldierCount / 2;
    const shots = countUpTo(this.a.shotFrames[soldier], frame);
    const hits = countUpTo(this.a.hitFrames[soldier], frame);
    if (soldier !== this.soldier) {
      this.soldier = soldier;
      this.title.textContent = `${soldierLabel(soldier, half)} (id ${soldier})`;
    }
    const k = frame * r.soldierCount + soldier;
    this.stats.textContent = `HP ${r.hp[k]}  ammo ${r.mag[k]}/${r.reserve[k]}  shots ${shots}  hits ${hits}  accuracy ${shots ? ((100 * hits) / shots).toFixed(0) : 0}%`;
    const df = debugFrameAt(this.a, frame);
    const rec = df >= 0 ? r.debug[df].find((d) => d.soldier === soldier) : undefined;
    this.inBars.forEach((b, i) => {
      const v = rec ? rec.inputs[i] / 255 : 0;
      b.style.width = `${(v * 100).toFixed(1)}%`;
    });
    this.outBars.forEach((b, i) => {
      const v = rec ? rec.outputs[i] / 127 : 0;
      b.style.width = `${(Math.abs(v) * 50).toFixed(1)}%`;
      b.style.left = v >= 0 ? '50%' : `${(50 - Math.abs(v) * 50).toFixed(1)}%`;
      b.classList.toggle('neg', v < 0);
    });
    const sent = this.a.commands.filter((c) => c.frame <= frame && c.soldier === soldier).slice(-5);
    const heard = this.a.commands.filter((c) => c.frame <= frame && c.heardBy.includes(soldier)).slice(-5);
    const fmt = (c: { frame: number; command: number }) => `<span style="color:${COMMAND_CSS[c.command - 1]}">${c.command}</span>@${formatClock(c.frame, r.header.tick_rate)}`;
    this.cmds.innerHTML = `sent: ${sent.map(fmt).join(' ') || '–'}<br>heard: ${heard.map(fmt).join(' ') || '–'}`;
  }
}

/** Timeline canvas: team-alive graph and kill markers above the scrub bar. */
export class TimelineGraph {
  el: HTMLCanvasElement = h('canvas', { class: 'tl-graph', height: 28 });
  constructor(
    private r: Replay,
    private a: Analysis,
    private colors: [string, string],
  ) {}

  draw(): void {
    const c = this.el;
    const w = Math.max(1, c.clientWidth);
    const dpr = window.devicePixelRatio || 1;
    if (c.width !== Math.round(w * dpr)) c.width = Math.round(w * dpr);
    c.height = Math.round(28 * dpr);
    const g = c.getContext('2d')!;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, w, 28);
    const n = this.r.frameCount;
    const half = this.r.soldierCount / 2;
    for (const team of [0, 1] as const) {
      g.strokeStyle = this.colors[team];
      g.lineWidth = 1.5;
      g.beginPath();
      for (let x = 0; x < w; x++) {
        const f = Math.min(n - 1, Math.floor((x / w) * n));
        const y = 26 - (this.a.alive[team][f] / half) * 22;
        if (x === 0) g.moveTo(x, y);
        else g.lineTo(x, y);
      }
      g.stroke();
    }
    for (const k of this.a.kills) {
      const x = (k.frame / Math.max(1, n - 1)) * w;
      g.fillStyle = k.friendly ? '#f0a020' : this.colors[k.killer < half ? 0 : 1];
      g.fillRect(x - 1, 0, 2, 6);
    }
  }
}

export function summaryHtml(r: Replay, a: Analysis, colors: [string, string]): HTMLElement {
  const hd = r.header;
  const res = hd.result;
  const half = r.soldierCount / 2;
  const winner = res.winner === null ? 'Draw' : `${hd.teams[res.winner]?.name ?? (res.winner ? 'Red' : 'Blue')} wins`;
  const rows: [string, (s: Record<string, unknown>) => string][] = [
    ['Kills', (s) => String(s.kills)],
    ['Deaths', (s) => String(s.deaths)],
    ['Shots', (s) => String(s.shots)],
    ['Hits', (s) => String(s.hits)],
    ['Accuracy', (s) => `${(100 * Number(s.accuracy)).toFixed(0)}%`],
    ['Damage dealt', (s) => Number(s.damage_dealt).toFixed(0)],
    ['Friendly damage', (s) => Number(s.friendly_damage).toFixed(0)],
    ['Survivors', (s) => String(s.survivors)],
    ['Commands 1/2/3', (s) => (s.commands as number[]).join(' / ')],
  ];
  const m = mvp(a);
  const table = h(
    'table',
    { class: 'summary-table' },
    h('thead', {}, h('tr', {}, h('th', {}, ''), h('th', { style: `color:${colors[0]}` }, hd.teams[0]?.name ?? 'Blue'), h('th', { style: `color:${colors[1]}` }, hd.teams[1]?.name ?? 'Red'))),
    h('tbody', {}, ...rows.map(([name, f]) => h('tr', {}, h('td', {}, name), h('td', {}, f(hd.stats['0'] as Record<string, unknown>)), h('td', {}, f(hd.stats['1'] as Record<string, unknown>))))),
  );
  return h(
    'div',
    { class: 'summary', 'data-testid': 'summary' },
    h('h2', {}, winner),
    h('p', {}, `${res.reason.replace('_', ' ')} at ${formatClock(res.end_tick, hd.tick_rate)}`),
    table,
    h('p', {}, `MVP: ${soldierLabel(m, half)} (${a.damageDealt[m].toFixed(0)} damage)`),
  );
}
