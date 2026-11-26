// Visual style (SPEC 17.2).
import type { Settings } from '../settings';

export interface Palette {
  floor: string;
  grid: string;
  wall: string;
  hatch: string;
  shadow: string;
  team: [number, number];
  teamCss: [string, string];
  outline: number;
  tracer: number;
  background: string;
}

export function palette(s: Pick<Settings, 'darkMode' | 'colorBlind'>): Palette {
  const red = s.colorBlind ? 0xe08a00 : 0xd63b2f;
  const redCss = s.colorBlind ? '#E08A00' : '#D63B2F';
  return s.darkMode
    ? {
        floor: '#1C1F24',
        grid: '#262A31',
        wall: '#4A4F57',
        hatch: '#5E646E',
        shadow: 'rgba(0,0,0,0.55)',
        team: [0x2f6fd6, red],
        teamCss: ['#2F6FD6', redCss],
        outline: 0x0b0c0e,
        tracer: 0xffd27a,
        background: '#111317',
      }
    : {
        floor: '#EEF0F2',
        grid: '#DDE1E5',
        wall: '#4A4F57',
        hatch: '#6E747D',
        shadow: 'rgba(40,44,52,0.35)',
        team: [0x2f6fd6, red],
        teamCss: ['#2F6FD6', redCss],
        outline: 0x22252a,
        tracer: 0xf0a020,
        background: '#2A2E35',
      };
}

/** Health colour from green (full) through yellow to red (empty). */
export function healthColor(frac: number): number {
  const f = Math.max(0, Math.min(1, frac));
  const r = f < 0.5 ? 255 : Math.round(255 * (1 - f) * 2);
  const g = f > 0.5 ? 200 : Math.round(200 * f * 2);
  return (r << 16) | (g << 8) | 40;
}

export const COMMAND_COLORS = [0x00b894, 0xfdcb6e, 0xa29bfe];
export const COMMAND_CSS = ['#00B894', '#FDCB6E', '#A29BFE'];
