import './style.css';
import { AudioEngine } from './audio/engine';
import { loadReplay } from './replay/parser';
import { loadSettings } from './settings';
import { Dashboard, type RunSource } from './ui/dashboard';
import { Library, type IndexEntry } from './ui/library';
import { PlayView } from './ui/play';
import { PlayerView } from './ui/player';

const DEMO_RUN = './runs/quick_test/';

const app = document.getElementById('app')!;
const settings = loadSettings(globalThis.localStorage);
document.documentElement.dataset.theme = settings.darkMode ? 'dark' : 'light';
const audio = new AudioEngine();
let player: PlayerView | null = null;
let dashboard: Dashboard | null = null;
let play: PlayView | null = null;
let currentRun: RunSource | null = null;
let backTarget: 'library' | 'dashboard' = 'library';

const library = new Library({
  openReplay: (buf, name) => void openReplay(buf, name),
  openRunFiles: (files) => void loadRunFromFiles(files),
  openDashboard: () => void openDashboard(),
  openDemoRun: () => void library.openUrl(`${DEMO_RUN}replays/index.json`),
  openHumanPlay: () => showPlay(),
});

function showPlay(): void {
  clear();
  play = new PlayView(settings, showLibrary, audio, showPlay);
  app.replaceChildren(play.el);
}

function clear(): void {
  player?.destroy();
  player = null;
  dashboard?.destroy();
  dashboard = null;
  play?.destroy();
  play = null;
}

function showLibrary(): void {
  clear();
  backTarget = 'library';
  app.replaceChildren(library.el);
}

async function openReplay(buf: ArrayBuffer, name: string): Promise<void> {
  try {
    const t0 = performance.now();
    const replay = await loadReplay(buf);
    console.info(`Loaded ${name}: ${replay.frameCount} frames in ${(performance.now() - t0).toFixed(0)} ms`);
    const from = backTarget;
    clear();
    player = new PlayerView(replay, settings, () => (from === 'dashboard' && currentRun ? showDashboard(currentRun) : showLibrary()), audio);
    app.replaceChildren(player.el);
    await player.start();
  } catch (e) {
    showLibrary();
    library.setStatus(`Could not open ${name}: ${(e as Error).message}`, true);
  }
}

async function loadRunFromFiles(files: Map<string, File>): Promise<void> {
  const gens = files.get('generations.jsonl');
  const idx = files.get('index.json');
  if (!gens) return;
  currentRun = {
    name: files.get('run.json') ? JSON.parse(await files.get('run.json')!.text()).name ?? 'run' : 'run',
    generations: await gens.text(),
    index: idx ? (JSON.parse(await idx.text()) as { replays: IndexEntry[] }) : null,
    openReplay: (file) => {
      const f = files.get(file);
      if (f) {
        backTarget = 'dashboard';
        void f.arrayBuffer().then((b) => openReplay(b, file));
      }
    },
  };
  library.setStatus('Run folder loaded: open the training dashboard to see its charts.');
}

async function loadRunFromUrl(base: string): Promise<RunSource> {
  const [g, i] = await Promise.all([fetch(`${base}generations.jsonl`), fetch(`${base}replays/index.json`)]);
  if (!g.ok) throw new Error(`${base}generations.jsonl: ${g.status}`);
  const index = i.ok ? ((await i.json()) as { run?: string; replays: IndexEntry[] }) : null;
  return {
    name: index?.run ?? base,
    generations: await g.text(),
    index,
    openReplay: (file) => {
      backTarget = 'dashboard';
      void fetch(`${base}replays/${file}`)
        .then((r) => r.arrayBuffer())
        .then((b) => openReplay(b, file));
    },
  };
}

function showDashboard(run: RunSource): void {
  clear();
  backTarget = 'dashboard';
  dashboard = new Dashboard(run, showLibrary);
  app.replaceChildren(dashboard.el);
}

async function openDashboard(url?: string): Promise<void> {
  try {
    if (url) currentRun = await loadRunFromUrl(url);
    else if (!currentRun) {
      library.setStatus('No run folder loaded; showing the bundled demo run.');
      currentRun = await loadRunFromUrl(DEMO_RUN);
    }
    showDashboard(currentRun);
  } catch (e) {
    library.setStatus(`Could not load the run: ${(e as Error).message}`, true);
  }
}

showLibrary();
const params = new URLSearchParams(location.search);
const q = params.get('replay');
if (q) void library.openUrl(q);
if (params.get('play') !== null) showPlay();
const run = params.get('run');
if (run) void openDashboard(run.endsWith('/') ? run : `${run}/`);
