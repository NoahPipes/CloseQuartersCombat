// Static arena textures drawn once with the 2D canvas API: floor with a 1 m grid and spawn tints,
// and hatched wall blocks with a soft drop shadow (SPEC 17.2, 17.3 layers 1 and 3).
import type { ReplayHeader } from '../replay/types';
import type { Palette } from './palette';

export interface ArenaTextures {
  floor: HTMLCanvasElement;
  walls: HTMLCanvasElement;
  /** Texture pixels per metre. */
  ppm: number;
  arenaM: number;
}

export function pixelsPerMetre(arenaM: number): number {
  return Math.max(8, Math.min(64, Math.floor(2400 / arenaM)));
}

export function drawArena(h: ReplayHeader, pal: Palette): ArenaTextures {
  const n = h.map.grid_size;
  const tile = h.map.tile_size_m;
  const arenaM = n * tile;
  const ppm = pixelsPerMetre(arenaM);
  const px = Math.round(arenaM * ppm);
  const t = tile * ppm;

  const floor = document.createElement('canvas');
  floor.width = floor.height = px;
  const f = floor.getContext('2d')!;
  f.fillStyle = pal.floor;
  f.fillRect(0, 0, px, px);
  // Spawn zone tints along each edge.
  const depth = h.map.spawn_depth ?? 3;
  f.fillStyle = 'rgba(47,111,214,0.10)';
  f.fillRect(t, t, depth * t, px - 2 * t);
  f.fillStyle = pal.teamCss[1] === '#E08A00' ? 'rgba(224,138,0,0.10)' : 'rgba(214,59,47,0.10)';
  f.fillRect(px - t - depth * t, t, depth * t, px - 2 * t);
  f.strokeStyle = pal.grid;
  f.lineWidth = Math.max(1, ppm / 32);
  f.beginPath();
  for (let i = 0; i <= n; i++) {
    f.moveTo(i * t + 0.5, 0);
    f.lineTo(i * t + 0.5, px);
    f.moveTo(0, i * t + 0.5);
    f.lineTo(px, i * t + 0.5);
  }
  f.stroke();

  const walls = document.createElement('canvas');
  walls.width = walls.height = px;
  const w = walls.getContext('2d')!;
  const isWall = (x: number, y: number) => x >= 0 && y >= 0 && x < n && y < n && h.map.rows[y][x] === '#';
  // Soft drop shadow.
  w.save();
  w.shadowColor = pal.shadow;
  w.shadowBlur = t * 0.35;
  w.shadowOffsetX = t * 0.12;
  w.shadowOffsetY = t * 0.12;
  w.fillStyle = pal.wall;
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (isWall(x, y)) w.fillRect(x * t, y * t, t + 0.5, t + 0.5);
  w.restore();
  // Diagonal hatching, clipped to the walls (as in the sketch).
  w.save();
  w.beginPath();
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (isWall(x, y)) w.rect(x * t, y * t, t + 0.5, t + 0.5);
  w.clip();
  w.strokeStyle = pal.hatch;
  w.lineWidth = Math.max(1, t * 0.06);
  const step = Math.max(4, t * 0.28);
  w.beginPath();
  for (let d = -px; d < px; d += step) {
    w.moveTo(d, px);
    w.lineTo(d + px, 0);
  }
  w.stroke();
  w.restore();
  // Block outlines on edges that border empty floor.
  w.strokeStyle = 'rgba(0,0,0,0.35)';
  w.lineWidth = Math.max(1, t * 0.05);
  w.beginPath();
  for (let y = 0; y < n; y++)
    for (let x = 0; x < n; x++) {
      if (!isWall(x, y)) continue;
      if (!isWall(x, y - 1)) {
        w.moveTo(x * t, y * t);
        w.lineTo((x + 1) * t, y * t);
      }
      if (!isWall(x, y + 1)) {
        w.moveTo(x * t, (y + 1) * t);
        w.lineTo((x + 1) * t, (y + 1) * t);
      }
      if (!isWall(x - 1, y)) {
        w.moveTo(x * t, y * t);
        w.lineTo(x * t, (y + 1) * t);
      }
      if (!isWall(x + 1, y)) {
        w.moveTo((x + 1) * t, y * t);
        w.lineTo((x + 1) * t, (y + 1) * t);
      }
    }
  w.stroke();
  return { floor, walls, ppm, arenaM };
}
