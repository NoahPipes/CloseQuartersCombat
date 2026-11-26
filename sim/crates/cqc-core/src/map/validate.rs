//! Map validation rules (SPEC 5.5, MAP-04).

use super::{nominal_spawns, Map, EMPTY, WALL};
use crate::config::Config;
use crate::geom::Vec2;

#[derive(Debug, Clone, PartialEq)]
pub enum ValidationError {
    /// Red spawn cannot be reached from Blue spawn.
    SpawnsDisconnected,
    /// An empty tile is unreachable from Blue spawn (only reported if pockets were not filled).
    UnreachableTile(usize, usize),
    /// Two walls touch only at a corner with both other tiles of the 2x2 window empty.
    DiagonalPinch(usize, usize),
    /// A wall inside a spawn zone or its buffer.
    SpawnNotClear(usize, usize),
    /// Unobstructed straight line from a Blue spawn point to a Red spawn point.
    SpawnLineOfSight(usize, usize),
    /// Interior wall density outside the configured range.
    Density(f64),
    Asymmetric,
}

/// Is tile column `x` inside a spawn zone or its buffer (either team)?
pub fn is_protected_column(cfg: &Config, n: usize, x: usize) -> bool {
    let d = cfg.map.spawn_depth + cfg.map.spawn_buffer;
    (x >= 1 && x <= d) || (x + 1 + d >= n && x < n - 1)
}

fn blue_start(map: &Map, cfg: &Config) -> (usize, usize) {
    let p = nominal_spawns(map, cfg)[0][0];
    tile_of(map, p)
}

fn tile_of(map: &Map, p: Vec2) -> (usize, usize) {
    (
        ((p.x / map.tile_size).floor() as usize).min(map.n - 1),
        ((p.y / map.tile_size).floor() as usize).min(map.n - 1),
    )
}

/// 4-connected flood fill over empty tiles. Returns a reachability mask.
pub fn flood_fill(map: &Map, start: (usize, usize)) -> Vec<bool> {
    let n = map.n;
    let mut seen = vec![false; n * n];
    if map.get(start.0, start.1) != EMPTY {
        return seen;
    }
    let mut stack = vec![start];
    seen[start.1 * n + start.0] = true;
    while let Some((x, y)) = stack.pop() {
        let nb = [
            (x + 1, y),
            (x.wrapping_sub(1), y),
            (x, y + 1),
            (x, y.wrapping_sub(1)),
        ];
        for (nx, ny) in nb {
            if nx < n && ny < n && !seen[ny * n + nx] && map.get(nx, ny) == EMPTY {
                seen[ny * n + nx] = true;
                stack.push((nx, ny));
            }
        }
    }
    seen
}

/// Convert every empty tile unreachable from Blue spawn into wall (SPEC 5.5 connectivity).
/// Fails if Red spawn is unreachable. Returns the number of tiles filled.
pub fn fill_pockets(map: &mut Map, cfg: &Config) -> Result<u32, ValidationError> {
    let seen = flood_fill(map, blue_start(map, cfg));
    let red = tile_of(map, nominal_spawns(map, cfg)[1][0]);
    if !seen[red.1 * map.n + red.0] {
        return Err(ValidationError::SpawnsDisconnected);
    }
    let mut filled = 0;
    for i in 0..map.tiles.len() {
        if map.tiles[i] == EMPTY && !seen[i] {
            map.tiles[i] = WALL;
            filled += 1;
        }
    }
    Ok(filled)
}

/// Does the 2x2 window with top-left (x, y) form a diagonal pinch?
#[inline]
pub fn is_pinch(map: &Map, x: usize, y: usize) -> bool {
    let a = map.get(x, y) != EMPTY;
    let b = map.get(x + 1, y) != EMPTY;
    let c = map.get(x, y + 1) != EMPTY;
    let d = map.get(x + 1, y + 1) != EMPTY;
    (a && d && !b && !c) || (b && c && !a && !d)
}

/// Spawn sample points used for the line-of-sight rule: nominal points and jitter extremes.
fn spawn_samples(map: &Map, cfg: &Config) -> [Vec<Vec2>; 2] {
    let nom = nominal_spawns(map, cfg);
    let j = cfg.map.spawn_jitter_m as f32;
    let expand = |v: &Vec<Vec2>| -> Vec<Vec2> {
        let mut out = Vec::with_capacity(v.len() * 3);
        for p in v {
            out.push(*p);
            if j > 0.0 {
                out.push(Vec2::new(p.x, p.y - j));
                out.push(Vec2::new(p.x, p.y + j));
            }
        }
        out
    };
    [expand(&nom[0]), expand(&nom[1])]
}

/// Run every rule in SPEC 5.5. Empty result = valid.
pub fn validate(map: &Map, cfg: &Config) -> Vec<ValidationError> {
    let mut errs = Vec::new();
    let n = map.n;

    // Symmetry.
    if !map.is_symmetric() {
        errs.push(ValidationError::Asymmetric);
    }

    // Connectivity: every empty tile reachable from Blue spawn, Red spawn included.
    let seen = flood_fill(map, blue_start(map, cfg));
    let red = tile_of(map, nominal_spawns(map, cfg)[1][0]);
    if !seen[red.1 * n + red.0] {
        errs.push(ValidationError::SpawnsDisconnected);
    }
    if let Some(i) = (0..n * n).find(|&i| map.tiles[i] == EMPTY && !seen[i]) {
        errs.push(ValidationError::UnreachableTile(i % n, i / n));
    }

    // Passability: no diagonal pinch points.
    'pinch: for y in 0..n - 1 {
        for x in 0..n - 1 {
            if is_pinch(map, x, y) {
                errs.push(ValidationError::DiagonalPinch(x, y));
                break 'pinch;
            }
        }
    }

    // Spawn clearance.
    'spawn: for y in 1..n - 1 {
        for x in 1..n - 1 {
            if is_protected_column(cfg, n, x) && map.get(x, y) != EMPTY {
                errs.push(ValidationError::SpawnNotClear(x, y));
                break 'spawn;
            }
        }
    }

    // No spawn camping lines.
    if cfg.map.forbid_spawn_los {
        let s = spawn_samples(map, cfg);
        'los: for (i, a) in s[0].iter().enumerate() {
            for (j, b) in s[1].iter().enumerate() {
                if map.line_of_sight(*a, *b) {
                    errs.push(ValidationError::SpawnLineOfSight(i, j));
                    break 'los;
                }
            }
        }
    }

    // Density.
    let d = map.wall_density();
    if d < cfg.map.wall_density_min - 1e-12 || d > cfg.map.wall_density_max + 1e-12 {
        errs.push(ValidationError::Density(d));
    }
    errs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Symmetry;

    fn small_cfg() -> Config {
        let mut c = Config::default();
        c.map.grid_size = 12;
        c.map.spawn_depth = 2;
        c.map.spawn_buffer = 1;
        c.map.wall_density_min = 0.0;
        c.map.wall_density_max = 0.5;
        c.map.forbid_spawn_los = false;
        c.match_.soldiers_per_team = 2;
        c
    }

    #[test]
    fn open_map_passes_without_los_rule() {
        let c = small_cfg();
        let m = Map::empty(12, 1.0, Symmetry::Rotate180);
        assert_eq!(validate(&m, &c), vec![]);
        let mut c2 = c.clone();
        c2.map.forbid_spawn_los = true;
        assert!(validate(&m, &c2)
            .iter()
            .any(|e| matches!(e, ValidationError::SpawnLineOfSight(..))));
    }

    #[test]
    fn detects_pinch_and_asymmetry() {
        let c = small_cfg();
        let mut m = Map::empty(12, 1.0, Symmetry::Rotate180);
        m.set(5, 5, WALL);
        m.set(6, 6, WALL);
        let e = validate(&m, &c);
        assert!(e
            .iter()
            .any(|e| matches!(e, ValidationError::DiagonalPinch(5, 5))));
        // (5,5)+(6,6) is symmetric under 180° rotation of a 12-grid: (6,6)<->(5,5).
        assert!(!e.contains(&ValidationError::Asymmetric));
        m.set(5, 4, WALL);
        assert!(validate(&m, &c).contains(&ValidationError::Asymmetric));
    }

    #[test]
    fn sealed_pocket_is_filled() {
        let c = small_cfg();
        let mut m = Map::empty(12, 1.0, Symmetry::Rotate180);
        // A ring around tile (5,5) and its mirror (6,6)... use a box enclosing (5..=6, 5..=6).
        for x in 4..=7 {
            m.set(x, 4, WALL);
            m.set(x, 7, WALL);
        }
        for y in 4..=7 {
            m.set(4, y, WALL);
            m.set(7, y, WALL);
        }
        assert!(validate(&m, &c)
            .iter()
            .any(|e| matches!(e, ValidationError::UnreachableTile(..))));
        let filled = fill_pockets(&mut m, &c).unwrap();
        assert_eq!(filled, 4);
        assert_eq!(validate(&m, &c), vec![]);
    }

    #[test]
    fn disconnected_spawns_fail() {
        let c = small_cfg();
        let mut m = Map::empty(12, 1.0, Symmetry::Rotate180);
        for y in 1..11 {
            m.set(5, y, WALL);
            m.set(6, y, WALL);
        }
        assert_eq!(
            fill_pockets(&mut m, &c),
            Err(ValidationError::SpawnsDisconnected)
        );
    }

    #[test]
    fn spawn_zone_must_be_clear() {
        let c = small_cfg();
        let mut m = Map::empty(12, 1.0, Symmetry::Rotate180);
        m.set(3, 2, WALL); // buffer column (depth 2 + buffer 1)
        m.set(8, 9, WALL);
        assert!(validate(&m, &c)
            .iter()
            .any(|e| matches!(e, ValidationError::SpawnNotClear(3, 2))));
    }

    #[test]
    fn density_out_of_range() {
        let mut c = small_cfg();
        c.map.wall_density_min = 0.1;
        let m = Map::empty(12, 1.0, Symmetry::Rotate180);
        assert!(validate(&m, &c)
            .iter()
            .any(|e| matches!(e, ValidationError::Density(_))));
    }
}
