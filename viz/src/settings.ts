// User settings persisted in localStorage (VIZ-09).

export type ConeMode = 'off' | 'selected' | 'all';

export interface Settings {
  volume: number;
  muted: boolean;
  cones: ConeMode;
  debugRays: boolean;
  labels: boolean;
  colorBlind: boolean;
  reduceGore: boolean;
  damageNumbers: boolean;
  darkMode: boolean;
  healthStyle: 'ring' | 'bar';
  cameraShake: boolean;
  coneRadiusM: number;
}

export const DEFAULT_SETTINGS: Settings = {
  volume: 0.7,
  muted: true,
  cones: 'all',
  debugRays: false,
  labels: false,
  colorBlind: false,
  reduceGore: false,
  damageNumbers: true,
  darkMode: false,
  healthStyle: 'ring',
  cameraShake: true,
  coneRadiusM: 6,
};

const KEY = 'cqc-viz-settings-v1';

export interface KV {
  getItem(k: string): string | null;
  setItem(k: string, v: string): void;
}

export function loadSettings(store: KV | undefined): Settings {
  if (!store) return { ...DEFAULT_SETTINGS };
  try {
    const raw = store.getItem(KEY);
    if (!raw) return { ...DEFAULT_SETTINGS };
    const parsed = JSON.parse(raw) as Partial<Settings>;
    const out = { ...DEFAULT_SETTINGS };
    for (const k of Object.keys(DEFAULT_SETTINGS) as (keyof Settings)[]) {
      if (parsed[k] !== undefined && typeof parsed[k] === typeof DEFAULT_SETTINGS[k]) {
        (out as Record<string, unknown>)[k] = parsed[k];
      }
    }
    // Audio always starts muted until the user interacts (browser autoplay rules).
    out.muted = true;
    return out;
  } catch {
    return { ...DEFAULT_SETTINGS };
  }
}

export function saveSettings(store: KV | undefined, s: Settings): void {
  if (!store) return;
  try {
    store.setItem(KEY, JSON.stringify(s));
  } catch {
    // Storage may be unavailable (private mode); settings then last for the session only.
  }
}
