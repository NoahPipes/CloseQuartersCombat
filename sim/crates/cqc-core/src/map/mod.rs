//! World and map (SPEC 5).

pub mod gen;
pub mod raycast;
pub mod validate;

use crate::config::{Config, Symmetry};
use crate::geom::Vec2;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const EMPTY: u8 = 0;
pub const WALL: u8 = 1;

/// A square tile grid (MAP-01, MAP-02). Tiles are stored row-major: `tiles[y * n + x]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    pub n: usize,
    pub tile_size: f32,
    pub tiles: Vec<u8>,
    pub symmetry: Symmetry,
    /// Seed this map was generated from (0 for hand-made maps).
    pub seed: u64,
    /// Spawn tiles from a hand-made map (`B` and `R`), if any.
    pub spawn_tiles: Option<[Vec<(usize, usize)>; 2]>,
    /// Generation diagnostics.
    pub info: MapInfo,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MapInfo {
    pub regenerations: u32,
    pub fallback: bool,
    pub pockets_filled: u32,
    pub stamps_placed: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MapJson {
    pub grid_size: usize,
    pub tile_size_m: f32,
    pub seed: u64,
    pub symmetry: Symmetry,
    pub wall_density: f64,
    pub rows: Vec<String>,
    pub spawns: [Vec<[f32; 2]>; 2],
    pub info: MapInfo,
}

impl Map {
    /// Empty map with the boundary wall ring.
    pub fn empty(n: usize, tile_size: f32, symmetry: Symmetry) -> Self {
        let mut tiles = vec![EMPTY; n * n];
        for i in 0..n {
            tiles[i] = WALL;
            tiles[(n - 1) * n + i] = WALL;
            tiles[i * n] = WALL;
            tiles[i * n + n - 1] = WALL;
        }
        Map {
            n,
            tile_size,
            tiles,
            symmetry,
            seed: 0,
            spawn_tiles: None,
            info: MapInfo::default(),
        }
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> u8 {
        self.tiles[y * self.n + x]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, v: u8) {
        self.tiles[y * self.n + x] = v;
    }

    /// Wall test with out-of-range coordinates treated as wall.
    #[inline]
    pub fn is_wall_i(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.n as i32 || y >= self.n as i32 {
            return true;
        }
        self.tiles[y as usize * self.n + x as usize] != EMPTY
    }

    /// Is the world point (metres) inside a wall tile (or outside the grid)?
    #[inline]
    pub fn is_wall_at(&self, p: Vec2) -> bool {
        let inv = 1.0 / self.tile_size;
        self.is_wall_i((p.x * inv).floor() as i32, (p.y * inv).floor() as i32)
    }

    pub fn arena_size(&self) -> f32 {
        self.n as f32 * self.tile_size
    }

    /// Tile mirrored by the map's symmetry.
    #[inline]
    pub fn mirror_tile(&self, x: usize, y: usize) -> (usize, usize) {
        mirror_tile(self.symmetry, self.n, x, y)
    }

    /// World point mirrored by the map's symmetry.
    #[inline]
    pub fn mirror_point(&self, p: Vec2) -> Vec2 {
        let w = self.arena_size();
        match self.symmetry {
            Symmetry::Rotate180 => Vec2::new(w - p.x, w - p.y),
            Symmetry::MirrorX => Vec2::new(w - p.x, p.y),
        }
    }

    pub fn interior_count(&self) -> usize {
        (self.n - 2) * (self.n - 2)
    }

    pub fn interior_walls(&self) -> usize {
        let n = self.n;
        let mut c = 0;
        for y in 1..n - 1 {
            for x in 1..n - 1 {
                if self.get(x, y) != EMPTY {
                    c += 1;
                }
            }
        }
        c
    }

    pub fn wall_density(&self) -> f64 {
        self.interior_walls() as f64 / self.interior_count() as f64
    }

    pub fn is_symmetric(&self) -> bool {
        let n = self.n;
        for y in 0..n {
            for x in 0..n {
                let (mx, my) = self.mirror_tile(x, y);
                if self.get(x, y) != self.get(mx, my) {
                    return false;
                }
            }
        }
        true
    }

    /// Rows as text, `#` wall and `.` empty (used in replay headers and JSON).
    pub fn rows(&self) -> Vec<String> {
        (0..self.n)
            .map(|y| {
                (0..self.n)
                    .map(|x| if self.get(x, y) != EMPTY { '#' } else { '.' })
                    .collect()
            })
            .collect()
    }

    /// Parse a hand-made map (MAP-08): `#` wall, `.` empty, `B`/`R` spawn tiles (empty).
    /// The map must be square; the outer ring is forced to wall.
    pub fn from_text(text: &str, tile_size: f32) -> Result<Map, String> {
        let lines: Vec<&str> = text
            .lines()
            .map(|l| l.trim_end())
            .filter(|l| !l.is_empty() && !l.starts_with(';'))
            .collect();
        let n = lines.len();
        if n < 4 {
            return Err("map text must have at least 4 rows".into());
        }
        let mut m = Map::empty(n, tile_size, Symmetry::Rotate180);
        let mut spawns: [Vec<(usize, usize)>; 2] = [Vec::new(), Vec::new()];
        for (y, line) in lines.iter().enumerate() {
            let chars: Vec<char> = line.chars().collect();
            if chars.len() != n {
                return Err(format!(
                    "row {y} has {} columns, expected {n} (map must be square)",
                    chars.len()
                ));
            }
            for (x, &c) in chars.iter().enumerate() {
                let v = match c {
                    '#' => WALL,
                    '.' | ' ' => EMPTY,
                    'B' => {
                        spawns[0].push((x, y));
                        EMPTY
                    }
                    'R' => {
                        spawns[1].push((x, y));
                        EMPTY
                    }
                    _ => {
                        return Err(format!(
                            "unknown map character '{c}' at row {y}, column {x}"
                        ))
                    }
                };
                if x == 0 || y == 0 || x == n - 1 || y == n - 1 {
                    if v != WALL {
                        return Err(format!("boundary tile ({x},{y}) must be a wall"));
                    }
                } else {
                    m.set(x, y, v);
                }
            }
        }
        if !spawns[0].is_empty() || !spawns[1].is_empty() {
            if spawns[0].is_empty() || spawns[1].is_empty() {
                return Err("hand-made map must have both B and R spawn tiles, or neither".into());
            }
            for s in spawns.iter_mut() {
                s.sort_by_key(|&(x, y)| (y, x));
            }
            m.spawn_tiles = Some(spawns);
        }
        Ok(m)
    }

    pub fn to_json(&self, cfg: &Config) -> MapJson {
        let sp = nominal_spawns(self, cfg);
        MapJson {
            grid_size: self.n,
            tile_size_m: self.tile_size,
            seed: self.seed,
            symmetry: self.symmetry,
            wall_density: self.wall_density(),
            rows: self.rows(),
            spawns: [
                sp[0].iter().map(|p| [p.x, p.y]).collect(),
                sp[1].iter().map(|p| [p.x, p.y]).collect(),
            ],
            info: self.info.clone(),
        }
    }
}

#[inline]
pub fn mirror_tile(sym: Symmetry, n: usize, x: usize, y: usize) -> (usize, usize) {
    match sym {
        Symmetry::Rotate180 => (n - 1 - x, n - 1 - y),
        Symmetry::MirrorX => (n - 1 - x, y),
    }
}

/// The spawn settings needed to place soldiers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpawnSpec {
    pub per_team: usize,
    pub depth: usize,
    pub jitter: f32,
    /// Soldier radius, used to space large armies.
    pub radius: f32,
}

impl SpawnSpec {
    pub fn from_config(cfg: &Config) -> Self {
        SpawnSpec {
            per_team: cfg.match_.soldiers_per_team,
            depth: cfg.map.spawn_depth,
            jitter: cfg.map.spawn_jitter_m as f32,
            radius: cfg.soldier.radius_m as f32,
        }
    }
}

/// Spawn layout for `count` soldiers per team: (columns, rows). One column when they fit with
/// room to spare (the original layout), otherwise more columns across the spawn zone.
fn spawn_layout(map: &Map, spec: &SpawnSpec) -> (usize, usize) {
    let interior = (map.n - 2) as f32 * map.tile_size;
    let min_gap = 2.5 * spec.radius.max(0.0);
    let per_col = ((interior / min_gap.max(1e-3)).floor() as usize).max(1);
    let cols = spec.per_team.div_ceil(per_col).max(1);
    (cols, spec.per_team.div_ceil(cols).max(1))
}

/// Nominal (un-jittered) spawn positions per team, SPEC 5.6.
pub fn nominal_spawns(map: &Map, cfg: &Config) -> [Vec<Vec2>; 2] {
    nominal_spawns_spec(map, &SpawnSpec::from_config(cfg))
}

pub fn nominal_spawns_spec(map: &Map, spec: &SpawnSpec) -> [Vec<Vec2>; 2] {
    let count = spec.per_team;
    let t = map.tile_size;
    if let Some(st) = &map.spawn_tiles {
        let pick = |tiles: &Vec<(usize, usize)>| -> Vec<Vec2> {
            (0..count)
                .map(|i| {
                    let (x, y) = tiles[i * tiles.len() / count];
                    Vec2::new((x as f32 + 0.5) * t, (y as f32 + 0.5) * t)
                })
                .collect()
        };
        return [pick(&st[0]), pick(&st[1])];
    }
    let depth = spec.depth as f32;
    let interior = (map.n - 2) as f32;
    let (cols, rows) = spawn_layout(map, spec);
    let blue: Vec<Vec2> = (0..count)
        .map(|i| {
            let (col, row) = (i % cols, i / cols);
            let x = if cols == 1 {
                (1.0 + depth * 0.5) * t
            } else {
                (1.0 + (col as f32 + 0.5) * depth / cols as f32) * t
            };
            Vec2::new(x, t * (1.0 + (row as f32 + 0.5) * interior / rows as f32))
        })
        .collect();
    let red = blue.iter().map(|&p| map.mirror_point(p)).collect();
    [blue, red]
}

/// Spawn positions with mirrored vertical jitter drawn from the match RNG (SPEC 5.6, MAP-09).
/// Returns positions indexed by soldier id (Blue 0..n, Red n..2n) and initial headings.
pub fn spawn_positions(map: &Map, cfg: &Config, rng: &mut Rng) -> (Vec<Vec2>, Vec<f32>) {
    spawn_positions_spec(map, &SpawnSpec::from_config(cfg), rng)
}

pub fn spawn_positions_spec(map: &Map, spec: &SpawnSpec, rng: &mut Rng) -> (Vec<Vec2>, Vec<f32>) {
    let nominal = nominal_spawns_spec(map, spec);
    let count = spec.per_team;
    // Packed armies leave little room between neighbours: shrink the jitter so spawns never overlap.
    let (_, rows) = spawn_layout(map, spec);
    let spacing = (map.n - 2) as f32 * map.tile_size / rows as f32;
    let jitter = spec
        .jitter
        .min(((spacing - 2.1 * spec.radius) * 0.5).max(0.0));
    let mut pos = Vec::with_capacity(count * 2);
    let mut head = Vec::with_capacity(count * 2);
    let mut dys = Vec::with_capacity(count);
    for p in &nominal[0] {
        let dy = if jitter > 0.0 {
            rng.range_f32(-jitter, jitter)
        } else {
            0.0
        };
        dys.push(dy);
        pos.push(Vec2::new(p.x, p.y + dy));
        head.push(0.0);
    }
    let hand_made = map.spawn_tiles.is_some();
    for (i, p) in nominal[1].iter().enumerate() {
        let dy = if hand_made {
            dys[i]
        } else {
            match map.symmetry {
                Symmetry::Rotate180 => -dys[i],
                Symmetry::MirrorX => dys[i],
            }
        };
        pos.push(Vec2::new(p.x, p.y + dy));
        head.push(std::f32::consts::PI);
    }
    // Keep jittered spawns out of walls (only possible on hand-made maps).
    for p in pos.iter_mut() {
        if map.is_wall_at(*p) {
            let ty = (p.y / map.tile_size).floor();
            p.y = (ty + 0.5) * map.tile_size;
        }
    }
    (pos, head)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hand_made_map() {
        let txt = "\
######
#B..R#
#.##.#
#.##.#
#B..R#
######
";
        let m = Map::from_text(txt, 1.0).unwrap();
        assert_eq!(m.n, 6);
        assert_eq!(m.get(2, 2), WALL);
        assert_eq!(m.get(1, 1), EMPTY);
        assert_eq!(m.spawn_tiles.as_ref().unwrap()[0], vec![(1, 1), (1, 4)]);
        assert_eq!(m.rows()[2], "#.##.#");
        assert!(Map::from_text("####\n#..#\n#..\n####\n", 1.0).is_err());
        assert!(Map::from_text("####\n#.x#\n#..#\n####\n", 1.0).is_err());
        assert!(Map::from_text("####\n...#\n#..#\n####\n", 1.0).is_err());
    }

    #[test]
    fn default_spawns_are_symmetric_and_face_each_other() {
        let cfg = Config::default();
        let m = Map::empty(cfg.map.grid_size, 1.0, Symmetry::Rotate180);
        let mut rng = Rng::new(3);
        let (p, h) = spawn_positions(&m, &cfg, &mut rng);
        let n = cfg.match_.soldiers_per_team;
        assert_eq!(p.len(), 2 * n);
        for i in 0..n {
            let mirrored = m.mirror_point(p[i]);
            assert!((mirrored - p[n + i]).length() < 1e-4);
            assert!((p[i].x - 2.5).abs() < 1e-6);
            assert_eq!(h[i], 0.0);
            assert!((h[n + i] - std::f32::consts::PI).abs() < 1e-6);
        }
        assert!((p[n].x - 97.5).abs() < 1e-4);
    }
}
