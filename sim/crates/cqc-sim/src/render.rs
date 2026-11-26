//! Tiny software rasterizer for `cqc-sim mapgen --png` (MAP-07), in the sketch style:
//! light floor with a faint grid, dark hatched wall blocks with a soft shadow, team spawn tints.

use cqc_core::config::Config;
use cqc_core::map::{nominal_spawns, Map, EMPTY};
use std::path::Path;

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 3]>,
}

impl Canvas {
    pub fn new(w: usize, h: usize, c: [u8; 3]) -> Self {
        Canvas {
            w,
            h,
            px: vec![c; w * h],
        }
    }
    pub fn set(&mut self, x: i64, y: i64, c: [u8; 3]) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }
    pub fn blend(&mut self, x: i64, y: i64, c: [u8; 3], a: f32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let p = &mut self.px[y as usize * self.w + x as usize];
            for i in 0..3 {
                p[i] = (p[i] as f32 * (1.0 - a) + c[i] as f32 * a).round() as u8;
            }
        }
    }
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, c: [u8; 3]) {
        let (x0, x1) = ((cx - r).floor() as i64, (cx + r).ceil() as i64);
        let (y0, y1) = ((cy - r).floor() as i64, (cy + r).ceil() as i64);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                if dx * dx + dy * dy <= r * r {
                    self.set(x, y, c);
                }
            }
        }
    }
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: [u8; 3]) {
        let steps = ((x1 - x0).abs().max((y1 - y0).abs()).ceil() as i64).max(1);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            self.set((x0 + (x1 - x0) * t) as i64, (y0 + (y1 - y0) * t) as i64, c);
        }
    }
    pub fn write_png(&self, path: &Path) -> Result<(), String> {
        let file = std::fs::File::create(path)
            .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
        let mut enc =
            png::Encoder::new(std::io::BufWriter::new(file), self.w as u32, self.h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().map_err(|e| e.to_string())?;
        let data: Vec<u8> = self.px.iter().flat_map(|p| p.iter().copied()).collect();
        wr.write_image_data(&data).map_err(|e| e.to_string())
    }
}

const FLOOR: [u8; 3] = [0xEE, 0xF0, 0xF2];
const GRID: [u8; 3] = [0xDD, 0xE1, 0xE5];
const WALL: [u8; 3] = [0x4A, 0x4F, 0x57];
const HATCH: [u8; 3] = [0x6E, 0x74, 0x7D];
const SHADOW: [u8; 3] = [0x9A, 0x9F, 0xA6];
pub const BLUE: [u8; 3] = [0x2F, 0x6F, 0xD6];
pub const RED: [u8; 3] = [0xD6, 0x3B, 0x2F];

pub fn render_map(map: &Map, cfg: &Config, max_px: usize) -> Canvas {
    let n = map.n;
    let s = (max_px / n).max(4);
    let mut c = Canvas::new(n * s, n * s, FLOOR);
    // Spawn zone tint.
    let d = cfg.map.spawn_depth;
    for ty in 1..n - 1 {
        for tx in 1..n - 1 {
            let team = if tx <= d {
                Some(BLUE)
            } else if tx >= n - 1 - d {
                Some(RED)
            } else {
                None
            };
            if let Some(col) = team {
                for py in 0..s {
                    for px in 0..s {
                        c.blend((tx * s + px) as i64, (ty * s + py) as i64, col, 0.10);
                    }
                }
            }
        }
    }
    // Faint grid.
    for i in 0..=n {
        for k in 0..n * s {
            c.set((i * s) as i64, k as i64, GRID);
            c.set(k as i64, (i * s) as i64, GRID);
        }
    }
    let shadow = (s / 4).max(1) as i64;
    for ty in 0..n {
        for tx in 0..n {
            if map.get(tx, ty) != EMPTY {
                for py in 0..s as i64 {
                    for px in 0..s as i64 {
                        c.blend(
                            tx as i64 * s as i64 + px + shadow,
                            ty as i64 * s as i64 + py + shadow,
                            SHADOW,
                            0.6,
                        );
                    }
                }
            }
        }
    }
    for ty in 0..n {
        for tx in 0..n {
            if map.get(tx, ty) != EMPTY {
                for py in 0..s {
                    for px in 0..s {
                        let gx = tx * s + px;
                        let gy = ty * s + py;
                        let col = if (gx + gy) % 5 == 0 { HATCH } else { WALL };
                        c.set(gx as i64, gy as i64, col);
                    }
                }
            }
        }
    }
    // Spawn points: circles with a gun line on the right side.
    let sp = nominal_spawns(map, cfg);
    let scale = s as f32 / map.tile_size;
    let r = (cfg.soldier.radius_m as f32 * scale).max(2.5);
    for (team, pts) in sp.iter().enumerate() {
        let (col, dir) = if team == 0 { (BLUE, 1.0) } else { (RED, -1.0) };
        for p in pts {
            let (x, y) = (p.x * scale, p.y * scale);
            c.disc(x, y, r + 1.0, [0x22, 0x25, 0x2A]);
            c.disc(x, y, r, col);
            let right = 0.15 * scale * dir;
            let fwd = 0.35 * scale * dir;
            c.line(
                x,
                y + right.abs() * dir,
                x + fwd + r * dir,
                y + right.abs() * dir,
                [0x22, 0x25, 0x2A],
            );
        }
    }
    c
}
