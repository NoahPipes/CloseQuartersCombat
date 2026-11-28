//! Navigation field: shortest walkable path to a goal region, computed once per map.
//!
//! A breadth-first search over empty tiles gives every tile its walking distance (in tiles) to the
//! goal; each tile also stores the neighbouring tile that leads downhill. Soldiers query it for the
//! direction to head, which accounts for walls without the brain having to learn mazes
//! (`sensors.extra.nav`).

use crate::geom::Vec2;
use crate::map::{Map, EMPTY};

pub const UNREACHABLE: u16 = u16::MAX;
const NO_NEXT: u32 = u32::MAX;

#[derive(Debug, Clone)]
pub struct NavField {
    n: usize,
    tile: f32,
    /// Walking distance in tiles to the goal (4-connected); `UNREACHABLE` for walls and sealed tiles.
    dist: Vec<u16>,
    /// Index of the neighbouring tile to step to (8-connected, no corner cutting), `NO_NEXT` at the goal.
    next: Vec<u32>,
    /// Largest finite distance, for normalisation.
    pub max_dist: u16,
}

impl NavField {
    /// Build the field for the given goal tiles.
    pub fn build(map: &Map, goals: &[(usize, usize)]) -> Self {
        let n = map.n;
        let mut dist = vec![UNREACHABLE; n * n];
        let mut queue: Vec<u32> = Vec::with_capacity(n * n);
        for &(x, y) in goals {
            if x < n && y < n && map.get(x, y) == EMPTY && dist[y * n + x] == UNREACHABLE {
                dist[y * n + x] = 0;
                queue.push((y * n + x) as u32);
            }
        }
        let mut head = 0;
        let mut max_dist = 0;
        while head < queue.len() {
            let idx = queue[head] as usize;
            head += 1;
            let (x, y) = (idx % n, idx / n);
            let d = dist[idx];
            max_dist = max_dist.max(d);
            let nb = [
                (x + 1, y),
                (x.wrapping_sub(1), y),
                (x, y + 1),
                (x, y.wrapping_sub(1)),
            ];
            for (nx, ny) in nb {
                if nx < n && ny < n && map.get(nx, ny) == EMPTY && dist[ny * n + nx] == UNREACHABLE
                {
                    dist[ny * n + nx] = d + 1;
                    queue.push((ny * n + nx) as u32);
                }
            }
        }
        // Downhill neighbour of every reachable tile: the 8-neighbour with the smallest distance.
        // Diagonal steps are only allowed when both orthogonal tiles are open (no corner cutting).
        let mut next = vec![NO_NEXT; n * n];
        const STEPS: [(i32, i32); 8] = [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (-1, 1),
            (1, -1),
            (-1, -1),
        ];
        for y in 1..n - 1 {
            for x in 1..n - 1 {
                let idx = y * n + x;
                let d = dist[idx];
                if d == UNREACHABLE || d == 0 {
                    continue;
                }
                let mut best = d;
                for (dx, dy) in STEPS {
                    let (nx, ny) = ((x as i32 + dx) as usize, (y as i32 + dy) as usize);
                    if dx != 0 && dy != 0 && (map.get(nx, y) != EMPTY || map.get(x, ny) != EMPTY) {
                        continue;
                    }
                    let nd = dist[ny * n + nx];
                    if nd < best {
                        best = nd;
                        next[idx] = (ny * n + nx) as u32;
                    }
                }
            }
        }
        NavField {
            n,
            tile: map.tile_size,
            dist,
            next,
            max_dist,
        }
    }

    /// Walking distance in tiles from the tile containing `p` (`UNREACHABLE` if none).
    pub fn distance_at(&self, p: Vec2) -> u16 {
        match self.tile_of(p) {
            Some(i) => self.dist[i],
            None => UNREACHABLE,
        }
    }

    fn tile_of(&self, p: Vec2) -> Option<usize> {
        let (x, y) = ((p.x / self.tile).floor(), (p.y / self.tile).floor());
        if x < 0.0 || y < 0.0 || x >= self.n as f32 || y >= self.n as f32 {
            return None;
        }
        Some(y as usize * self.n + x as usize)
    }

    /// Unit direction to head from `p` and the remaining walking distance in tiles. The direction
    /// follows the route `lookahead` tiles ahead (a smooth heading that bends around corners). At the
    /// goal, or if no route exists, `fallback` is returned.
    pub fn direction(&self, p: Vec2, lookahead: usize, fallback: Vec2) -> (Vec2, u16) {
        let Some(mut idx) = self.tile_of(p) else {
            return (fallback, UNREACHABLE);
        };
        let d = self.dist[idx];
        if d == UNREACHABLE || d == 0 {
            return (fallback, d);
        }
        for _ in 0..lookahead.max(1) {
            let nx = self.next[idx];
            if nx == NO_NEXT {
                break;
            }
            idx = nx as usize;
        }
        let target = Vec2::new(
            ((idx % self.n) as f32 + 0.5) * self.tile,
            ((idx / self.n) as f32 + 0.5) * self.tile,
        );
        let v = target - p;
        let len = v.length();
        if len < 1e-3 {
            (fallback, d)
        } else {
            (v * (1.0 / len), d)
        }
    }
}

/// Goal tiles for a team heading to the enemy side: the enemy spawn zone (its `depth` columns), or
/// the enemy's `B`/`R` spawn tiles on a hand-made map.
pub fn enemy_side_goals(map: &Map, team: u8, depth: usize) -> Vec<(usize, usize)> {
    if let Some(st) = &map.spawn_tiles {
        return st[1 - team as usize].clone();
    }
    let n = map.n;
    let cols: Vec<usize> = if team == 0 {
        (n - 1 - depth..n - 1).collect()
    } else {
        (1..=depth).collect()
    };
    let mut goals = Vec::with_capacity(cols.len() * n);
    for &x in &cols {
        for y in 1..n - 1 {
            goals.push((x, y));
        }
    }
    goals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Symmetry;
    use crate::map::WALL;

    fn open(n: usize) -> Map {
        Map::empty(n, 1.0, Symmetry::Rotate180)
    }

    #[test]
    fn distances_count_walking_tiles_and_walls_are_unreachable() {
        let m = open(12);
        let f = NavField::build(&m, &[(10, 5)]);
        assert_eq!(f.distance_at(Vec2::new(10.5, 5.5)), 0);
        assert_eq!(f.distance_at(Vec2::new(5.5, 5.5)), 5);
        assert_eq!(
            f.distance_at(Vec2::new(5.5, 2.5)),
            8,
            "4-connected: 5 across + 3 down"
        );
        assert_eq!(
            f.distance_at(Vec2::new(0.5, 0.5)),
            UNREACHABLE,
            "boundary wall"
        );
        assert_eq!(f.distance_at(Vec2::new(-3.0, 1.0)), UNREACHABLE, "outside");
    }

    #[test]
    fn direction_goes_around_walls() {
        // A wall column with a gap at the top forces a detour north.
        let mut m = open(14);
        for y in 3..13 {
            m.set(7, y, WALL);
        }
        let goals: Vec<(usize, usize)> = (1..13).map(|y| (12, y)).collect();
        let f = NavField::build(&m, &goals);
        // From (4.5, 9.5), left of the wall and far below the gap at y = 1..2, the straight line east is
        // blocked: the route heads north-east, not east.
        let (dir, d) = f.direction(Vec2::new(4.5, 9.5), 4, Vec2::new(1.0, 0.0));
        assert!(dir.y < -0.3, "heads north toward the gap: {dir:?}");
        assert!(dir.x > 0.0);
        assert!(
            d > 8,
            "detour is longer than the straight-line 8 tiles: {d}"
        );
        // Beside the gap it heads east through it.
        let (dir, _) = f.direction(Vec2::new(5.5, 1.5), 3, Vec2::new(1.0, 0.0));
        assert!(dir.x > 0.8, "{dir:?}");
        // A soldier already on the goal gets the fallback direction.
        let (dir, d) = f.direction(Vec2::new(12.5, 5.5), 4, Vec2::new(1.0, 0.0));
        assert_eq!((dir, d), (Vec2::new(1.0, 0.0), 0));
    }

    #[test]
    fn route_never_cuts_wall_corners() {
        let mut m = open(10);
        m.set(5, 5, WALL);
        let f = NavField::build(&m, &[(8, 8)]);
        // Follow the route from every open tile: it must reach the goal without ever stepping onto a wall
        // or squeezing diagonally between two touching wall tiles.
        for y in 1..9 {
            for x in 1..9 {
                if m.get(x, y) != EMPTY {
                    continue;
                }
                let mut idx = y * 10 + x;
                let mut steps = 0;
                while f.next[idx] != NO_NEXT {
                    let nx = f.next[idx] as usize;
                    let (cx, cy) = (idx % 10, idx / 10);
                    let (tx, ty) = (nx % 10, nx / 10);
                    assert_eq!(m.get(tx, ty), EMPTY);
                    if cx != tx && cy != ty {
                        assert_eq!(m.get(tx, cy), EMPTY);
                        assert_eq!(m.get(cx, ty), EMPTY);
                    }
                    idx = nx;
                    steps += 1;
                    assert!(steps < 100, "route loops");
                }
                assert_eq!((idx % 10, idx / 10), (8, 8));
            }
        }
    }

    #[test]
    fn goals_are_the_enemy_spawn_columns() {
        let m = open(20);
        let blue = enemy_side_goals(&m, 0, 3);
        assert!(blue.iter().all(|&(x, _)| (16..=18).contains(&x)));
        assert_eq!(blue.len(), 3 * 18);
        let red = enemy_side_goals(&m, 1, 3);
        assert!(red.iter().all(|&(x, _)| (1..=3).contains(&x)));
    }

    #[test]
    fn generated_maps_are_navigable_from_both_spawns() {
        let cfg = crate::config::Config::default();
        for seed in 0..20 {
            let m = crate::map::gen::generate(&cfg, seed);
            let to_red = NavField::build(&m, &enemy_side_goals(&m, 0, 3));
            let to_blue = NavField::build(&m, &enemy_side_goals(&m, 1, 3));
            // Both spawn edges can reach the other side, with a path length of at least the arena width minus the zones.
            let d_blue = to_red.distance_at(Vec2::new(2.5, 50.0));
            let d_red = to_blue.distance_at(Vec2::new(97.5, 50.0));
            assert!(
                d_blue != UNREACHABLE && d_blue >= 90,
                "seed {seed}: {d_blue}"
            );
            assert!(d_red != UNREACHABLE && d_red >= 90, "seed {seed}: {d_red}");
        }
    }
}
