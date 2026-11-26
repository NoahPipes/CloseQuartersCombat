import './style.css';
import { loadReplay } from './replay/parser';
import { loadSettings } from './settings';
import { Library } from './ui/library';
import { PlayerView } from './ui/player';

const app = document.getElementById('app')!;
const settings = loadSettings(globalThis.localStorage);
document.documentElement.dataset.theme = settings.darkMode ? 'dark' : 'light';
let player: PlayerView | null = null;

const library = new Library({
  openReplay: (buf, name) => void openReplay(buf, name),
});

function showLibrary(): void {
  player?.destroy();
  player = null;
  app.replaceChildren(library.el);
}

async function openReplay(buf: ArrayBuffer, name: string): Promise<void> {
  try {
    const t0 = performance.now();
    const replay = await loadReplay(buf);
    console.info(`Loaded ${name}: ${replay.frameCount} frames in ${(performance.now() - t0).toFixed(0)} ms`);
    player?.destroy();
    player = new PlayerView(replay, settings, showLibrary);
    app.replaceChildren(player.el);
    await player.start();
  } catch (e) {
    showLibrary();
    library.setStatus(`Could not open ${name}: ${(e as Error).message}`, true);
  }
}

showLibrary();
const q = new URLSearchParams(location.search).get('replay');
if (q) void library.openUrl(q);
