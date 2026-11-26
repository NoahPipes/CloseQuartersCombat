//! Procedural map generation (SPEC 5.3, MAP-03, MAP-06).
//!
//! A pure function of (seed, map config): build one half from wall "stamps" and copy each stamp
//! by the configured symmetry, then validate; regenerate with sub-seeds on failure.

use super::validate::{fill_pockets, is_pinch, is_protected_column, validate, ValidationError};
use super::{mirror_tile, Map, EMPTY, WALL};
use crate::config::{Config, StampWeights};
use crate::rng::{derive_seed, Rng};

/// Stamp kinds in the order of SPEC Table 8.
pub const STAMP_NAMES: [&str; 7] = [
    "bar2",
    "bar3_4",
    "long_bar5_6",
    "square2",
    "square3_rect3x2",
    "l_shape",
    "t_plus",
];

fn weights(w: &StampWeights) -> [f64; 7] {
    [
        w.bar2,
        w.bar3_4,
        w.long_bar5_6,
        w.square2,
        w.square3_rect3x2,
        w.l_shape,
        w.t_plus,
    ]
}

fn rect(w: i32, h: i32, out: &mut Vec<(i32, i32)>) {
    for y in 0..h {
        for x in 0..w {
            out.push((x, y));
        }
    }
}

/// Unrotated tile offsets of a stamp of the given kind (variant chosen with `rng`).
pub fn stamp_shape(kind: usize, rng: &mut Rng, out: &mut Vec<(i32, i32)>) {
    out.clear();
    match kind {
        0 => rect(2, 1, out),
        1 => rect(3 + rng.below(2) as i32, 1, out),
        2 => rect(5 + rng.below(2) as i32, 1, out),
        3 => rect(2, 2, out),
        4 => {
            if rng.below(2) == 0 {
                rect(3, 3, out)
            } else {
                rect(3, 2, out)
            }
        }
        5 => {
            // L: a 5-tile bar plus 2 tiles down from one end.
            rect(5, 1, out);
            out.push((4, 1));
            out.push((4, 2));
        }
        _ => match rng.below(3) {
            // T (5 tiles), plus (5 tiles), large T (7 tiles).
            0 => {
                rect(3, 1, out);
                out.push((1, 1));
                out.push((1, 2));
            }
            1 => out.extend_from_slice(&[(1, 0), (0, 1), (1, 1), (2, 1), (1, 2)]),
            _ => {
                rect(5, 1, out);
                out.push((2, 1));
                out.push((2, 2));
            }
        },
    }
}

/// Rotate offsets by `quarter` × 90° and shift so the minimum is (0, 0).
pub fn rotate_shape(shape: &mut [(i32, i32)], quarter: u32) {
    for _ in 0..quarter % 4 {
        for p in shape.iter_mut() {
            *p = (-p.1, p.0);
        }
    }
    let mx = shape.iter().map(|p| p.0).min().unwrap_or(0);
    let my = shape.iter().map(|p| p.1).min().unwrap_or(0);
    for p in shape.iter_mut() {
        p.0 -= mx;
        p.1 -= my;
    }
}

/// One generation attempt without validation (steps 1–6 of SPEC 5.3).
pub fn place_stamps(cfg: &Config, seed: u64) -> Map {
    let mc = &cfg.map;
    let n = mc.grid_size;
    let mut map = Map::empty(n, mc.tile_size_m as f32, mc.symmetry);
    map.seed = seed;
    let mut rng = Rng::new(seed);
    let interior = (n - 2) * (n - 2);
    let density = rng.range_f64(mc.wall_density_min, mc.wall_density_max);
    let target = (density * interior as f64).round() as usize;
    let max_count = (mc.wall_density_max * interior as f64).floor() as usize;
    let w = weights(&mc.stamp_weights);
    let gap = mc.block_gap as i32;
    let half = n / 2;

    let mut count = 0usize;
    let mut failures = 0usize;
    let mut shape = Vec::with_capacity(16);
    let mut union: Vec<(usize, usize)> = Vec::with_capacity(32);
    let mut placed = 0u32;

    'outer: while count < target && failures < mc.max_attempts {
        let kind = rng.weighted_index(&w);
        stamp_shape(kind, &mut rng, &mut shape);
        rotate_shape(&mut shape, rng.below(4) as u32);
        // Anchor in the left half of the interior (stamps may straddle the centre line).
        let ax = 1 + rng.below_usize(half.saturating_sub(1).max(1));
        let ay = 1 + rng.below_usize(n - 2);

        union.clear();
        for &(dx, dy) in &shape {
            let x = ax as i32 + dx;
            let y = ay as i32 + dy;
            if x < 1 || y < 1 || x >= n as i32 - 1 || y >= n as i32 - 1 {
                failures += 1;
                continue 'outer;
            }
            let (x, y) = (x as usize, y as usize);
            union.push((x, y));
            let m = mirror_tile(mc.symmetry, n, x, y);
            union.push(m);
        }
        union.sort_unstable();
        union.dedup();

        if count + union.len() > max_count {
            failures += 1;
            continue;
        }
        // Spawn zones / buffers and the minimum gap between distinct blocks.
        for &(x, y) in &union {
            if is_protected_column(cfg, n, x) {
                failures += 1;
                continue 'outer;
            }
            for dy in -gap..=gap {
                for dx in -gap..=gap {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx >= 1
                        && ny >= 1
                        && nx < n as i32 - 1
                        && ny < n as i32 - 1
                        && map.get(nx as usize, ny as usize) != EMPTY
                    {
                        failures += 1;
                        continue 'outer;
                    }
                }
            }
        }
        for &(x, y) in &union {
            map.set(x, y, WALL);
        }
        // A stamp touching its own mirror near the centre must not create a diagonal pinch.
        let mut pinch = false;
        'check: for &(x, y) in &union {
            for (wx, wy) in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
                if wx + 1 < n && wy + 1 < n && is_pinch(&map, wx, wy) {
                    pinch = true;
                    break 'check;
                }
            }
        }
        if pinch {
            for &(x, y) in &union {
                map.set(x, y, EMPTY);
            }
            failures += 1;
            continue;
        }
        count += union.len();
        placed += 1;
    }
    map.info.stamps_placed = placed;
    map
}

/// Generate a valid map for `seed` (SPEC 5.3 step 7). Pure and deterministic.
pub fn generate(cfg: &Config, seed: u64) -> Map {
    for attempt in 0..cfg.map.max_regenerations as u64 {
        let sub = if attempt == 0 {
            seed
        } else {
            derive_seed(&[seed, attempt])
        };
        let mut m = place_stamps(cfg, sub);
        let filled = match fill_pockets(&mut m, cfg) {
            Ok(f) => f,
            Err(_) => continue,
        };
        if validate(&m, cfg).is_empty() {
            m.seed = seed;
            m.info.regenerations = attempt as u32;
            m.info.pockets_filled = filled;
            return m;
        }
    }
    let mut m = fallback_map(cfg);
    m.seed = seed;
    m.info.regenerations = cfg.map.max_regenerations as u32;
    m.info.fallback = true;
    m
}

/// Validation errors of the map a seed would produce on its first attempt (diagnostics).
pub fn first_attempt_errors(cfg: &Config, seed: u64) -> Vec<ValidationError> {
    let mut m = place_stamps(cfg, seed);
    match fill_pockets(&mut m, cfg) {
        Ok(_) => validate(&m, cfg),
        Err(e) => vec![e],
    }
}

/// Fixed known-good map used when generation keeps failing: staggered columns of 1x3 bars,
/// so every horizontal sightline between the spawn zones is blocked. The column spacing is the
/// first of a fixed list that passes validation for the configured arena.
pub fn fallback_map(cfg: &Config) -> Map {
    let mut last = None;
    for step in [4, 3, 5, 6, 7, 8] {
        let m = fallback_with_step(cfg, step);
        if validate(&m, cfg).is_empty() {
            return m;
        }
        last = Some(m);
    }
    last.expect("at least one fallback built")
}

fn fallback_with_step(cfg: &Config, step: usize) -> Map {
    let mc = &cfg.map;
    let n = mc.grid_size;
    let mut m = Map::empty(n, mc.tile_size_m as f32, mc.symmetry);
    let start = mc.spawn_depth + mc.spawn_buffer + 2;
    let mut k = 0;
    let mut x = start;
    while x + 2 <= n / 2 {
        let mut y = 2 + (k % 2) * 2;
        while y + 3 < n - 1 {
            for dy in 0..3 {
                let (mx, my) = mirror_tile(mc.symmetry, n, x, y + dy);
                m.set(x, y + dy, WALL);
                m.set(mx, my, WALL);
            }
            y += 4;
        }
        x += step;
        k += 1;
    }
    m.info.fallback = true;
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Symmetry;

    #[test]
    fn rotation_normalizes() {
        let mut s = vec![(0, 0), (1, 0), (2, 0)];
        rotate_shape(&mut s, 1);
        s.sort();
        assert_eq!(s, vec![(0, 0), (0, 1), (0, 2)]);
    }

    #[test]
    fn stamp_sizes_match_table() {
        let mut rng = Rng::new(1);
        let mut out = Vec::new();
        let ranges = [(2, 2), (3, 4), (5, 6), (4, 4), (6, 9), (7, 7), (5, 7)];
        for (k, (lo, hi)) in ranges.iter().enumerate() {
            for _ in 0..50 {
                stamp_shape(k, &mut rng, &mut out);
                assert!(
                    out.len() >= *lo && out.len() <= *hi,
                    "stamp {k} has {} tiles",
                    out.len()
                );
            }
        }
    }

    #[test]
    fn default_map_is_valid_and_deterministic() {
        let cfg = Config::default();
        let a = generate(&cfg, 42);
        let b = generate(&cfg, 42);
        assert_eq!(a, b);
        assert!(!a.info.fallback);
        assert_eq!(validate(&a, &cfg), vec![]);
        assert_ne!(a.tiles, generate(&cfg, 43).tiles);
    }

    #[test]
    fn mirror_x_symmetry_supported() {
        let mut cfg = Config::default();
        cfg.map.symmetry = Symmetry::MirrorX;
        let m = generate(&cfg, 7);
        assert!(m.is_symmetric());
        assert_eq!(validate(&m, &cfg), vec![]);
    }

    #[test]
    fn fallback_map_is_valid_for_common_sizes() {
        for n in [30, 50, 100] {
            let mut cfg = Config::default();
            cfg.map.grid_size = n;
            let m = fallback_map(&cfg);
            assert_eq!(
                validate(&m, &cfg),
                vec![],
                "grid {n}, density {}",
                m.wall_density()
            );
        }
    }

    #[test]
    fn gap_between_blocks_respected() {
        let cfg = Config::default();
        let m = generate(&cfg, 99);
        // With block_gap = 1 no two walls are diagonal-only neighbours anywhere.
        for y in 0..m.n - 1 {
            for x in 0..m.n - 1 {
                assert!(!is_pinch(&m, x, y));
            }
        }
    }
}
