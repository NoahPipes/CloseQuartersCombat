import { describe, expect, it } from 'vitest';
import { DEFAULT_SETTINGS, loadSettings, saveSettings, type KV } from '../../src/settings';

function memStore(): KV & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return { data, getItem: (k) => data.get(k) ?? null, setItem: (k, v) => void data.set(k, v) };
}

describe('settings', () => {
  it('defaults when storage is empty or missing', () => {
    expect(loadSettings(undefined)).toEqual(DEFAULT_SETTINGS);
    expect(loadSettings(memStore())).toEqual(DEFAULT_SETTINGS);
  });
  it('round-trips and always starts muted', () => {
    const st = memStore();
    saveSettings(st, { ...DEFAULT_SETTINGS, volume: 0.3, muted: false, cones: 'off' });
    const s = loadSettings(st);
    expect(s.volume).toBe(0.3);
    expect(s.cones).toBe('off');
    expect(s.muted).toBe(true);
  });
  it('ignores corrupt or wrongly typed data', () => {
    const st = memStore();
    st.setItem('cqc-viz-settings-v1', '{not json');
    expect(loadSettings(st)).toEqual(DEFAULT_SETTINGS);
    st.setItem('cqc-viz-settings-v1', JSON.stringify({ volume: 'loud' }));
    expect(loadSettings(st).volume).toBe(DEFAULT_SETTINGS.volume);
  });
});
