// Library screen (SPEC 17.1): drag-and-drop or pick .cqr files, open a run folder's
// replays/index.json (folder picker or URL), or load the bundled sample.
import { h } from './dom';

export interface IndexEntry {
  file: string;
  generation?: number;
  kind?: string;
  teams?: string[];
  winner?: number | null;
  duration_s?: number;
  size_bytes?: number;
}

export interface LibraryCallbacks {
  openReplay(data: ArrayBuffer, name: string): void;
  openRunFiles?(files: Map<string, File>): void;
  openDashboard?(): void;
  openDemoRun?(): void;
  openHumanPlay?(): void;
}

type Source = { kind: 'url'; base: string } | { kind: 'files'; files: Map<string, File> };

export class Library {
  el: HTMLElement;
  private list: HTMLElement;
  private status: HTMLElement;
  private source: Source | null = null;

  constructor(private cb: LibraryCallbacks) {
    const fileInput = h('input', { type: 'file', accept: '.cqr', multiple: true, 'data-testid': 'file-input' });
    fileInput.addEventListener('change', () => void this.openFiles(fileInput.files));
    const dirInput = h('input', { type: 'file', webkitdirectory: true, multiple: true });
    dirInput.addEventListener('change', () => void this.openFolder(dirInput.files));
    const urlInput = h('input', { type: 'text', placeholder: 'URL of replays/index.json or a .cqr file', class: 'url' });
    const urlBtn = h('button', {}, 'Load URL');
    urlBtn.addEventListener('click', () => void this.openUrl(urlInput.value.trim()));
    const sample = h('button', { class: 'primary', 'data-testid': 'load-sample' }, 'Watch the sample replay');
    sample.addEventListener('click', () => void this.openUrl('./replays/sample.cqr'));
    const demo = h('button', { 'data-testid': 'demo-run' }, 'Replays from the demo training run');
    demo.addEventListener('click', () => this.cb.openDemoRun?.());
    const dash = h('button', { 'data-testid': 'dashboard' }, 'Training dashboard');
    dash.addEventListener('click', () => this.cb.openDashboard?.());
    const play = h('button', { 'data-testid': 'human-play' }, 'Play against a brain');
    play.addEventListener('click', () => this.cb.openHumanPlay?.());
    this.list = h('div', { class: 'replay-list' });
    this.status = h('div', { class: 'status' });
    const drop = h(
      'div',
      { class: 'drop' },
      h('p', {}, 'Drop .cqr replay files or a run folder here'),
      h('label', { class: 'btn' }, 'Open replay files…', fileInput),
      h('label', { class: 'btn' }, 'Open run folder…', dirInput),
    );
    drop.addEventListener('dragover', (e) => {
      e.preventDefault();
      drop.classList.add('over');
    });
    drop.addEventListener('dragleave', () => drop.classList.remove('over'));
    drop.addEventListener('drop', (e) => {
      e.preventDefault();
      drop.classList.remove('over');
      void this.openFiles(e.dataTransfer?.files ?? null);
    });
    this.el = h(
      'section',
      { class: 'library' },
      h('h1', {}, 'CloseQuartersCombat'),
      h('p', { class: 'lede' }, 'Replays of evolved AI squads fighting with Glock 19s. Pick a replay to watch.'),
      h('div', { class: 'row' }, sample, demo, dash, play),
      drop,
      h('div', { class: 'row' }, urlInput, urlBtn),
      this.status,
      this.list,
    );
  }

  setStatus(msg: string, error = false): void {
    this.status.textContent = msg;
    this.status.classList.toggle('error', error);
  }

  private async openFiles(files: FileList | null): Promise<void> {
    if (!files || files.length === 0) return;
    const arr = Array.from(files);
    const index = arr.find((f) => f.name === 'index.json');
    if (index || arr.length > 1) return this.openFolder(files);
    const f = arr[0];
    this.cb.openReplay(await f.arrayBuffer(), f.name);
  }

  private async openFolder(files: FileList | null): Promise<void> {
    if (!files) return;
    const map = new Map<string, File>();
    for (const f of Array.from(files)) {
      const rel = (f as File & { webkitRelativePath?: string }).webkitRelativePath || f.name;
      map.set(rel.split('/').slice(-1)[0], f);
      map.set(rel, f);
    }
    this.source = { kind: 'files', files: map };
    this.cb.openRunFiles?.(map);
    const idx = map.get('index.json');
    if (idx) {
      this.showIndex(JSON.parse(await idx.text()));
    } else {
      const cqrs = [...new Set([...map.values()].filter((f) => f.name.endsWith('.cqr')))];
      this.showIndex({ replays: cqrs.map((f) => ({ file: f.name, size_bytes: f.size })) });
    }
  }

  async openUrl(url: string): Promise<void> {
    if (!url) return;
    try {
      this.setStatus(`Loading ${url}…`);
      const res = await fetch(url);
      if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
      if (url.endsWith('.json')) {
        this.source = { kind: 'url', base: url.slice(0, url.lastIndexOf('/') + 1) };
        this.showIndex(await res.json());
        this.setStatus('');
      } else {
        const buf = await res.arrayBuffer();
        this.setStatus('');
        this.cb.openReplay(buf, url.split('/').pop() ?? url);
      }
    } catch (e) {
      this.setStatus(`Could not load ${url}: ${(e as Error).message}`, true);
    }
  }

  showIndex(index: { run?: string; replays: IndexEntry[] }): void {
    this.list.replaceChildren();
    const rows = [...index.replays].sort((a, b) => (b.generation ?? 0) - (a.generation ?? 0));
    const table = h(
      'table',
      {},
      h('thead', {}, h('tr', {}, ...['Generation', 'Kind', 'Teams', 'Winner', 'Duration', 'Size'].map((t) => h('th', {}, t)))),
    );
    const tbody = h('tbody');
    for (const r of rows) {
      const tr = h(
        'tr',
        { class: 'clickable' },
        h('td', {}, r.generation === undefined ? '' : String(r.generation)),
        h('td', {}, r.kind ?? r.file),
        h('td', {}, (r.teams ?? []).join(' vs ')),
        h('td', {}, r.winner === undefined ? '' : r.winner === null ? 'draw' : r.winner === 0 ? 'Blue' : 'Red'),
        h('td', {}, r.duration_s === undefined ? '' : `${r.duration_s.toFixed(1)} s`),
        h('td', {}, r.size_bytes === undefined ? '' : `${(r.size_bytes / 1024).toFixed(0)} KB`),
      );
      tr.addEventListener('click', () => void this.openEntry(r));
      tbody.append(tr);
    }
    table.append(tbody);
    this.list.append(h('h2', {}, index.run ? `Run ${index.run}` : 'Replays'), table);
  }

  async openEntry(r: IndexEntry): Promise<void> {
    if (!this.source) return;
    if (this.source.kind === 'url') return this.openUrl(this.source.base + r.file);
    const f = this.source.files.get(r.file);
    if (!f) return this.setStatus(`${r.file} is not in the selected folder`, true);
    this.cb.openReplay(await f.arrayBuffer(), f.name);
  }
}
