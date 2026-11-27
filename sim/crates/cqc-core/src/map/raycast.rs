//! Exact grid ray casting (Amanatides–Woo DDA), SEN-03 / BUL-01.

use super::Map;
use crate::geom::Vec2;

/// Wall face hit by a ray, as seen on the wall tile (matches replay event codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Face {
    North = 0,
    East = 1,
    South = 2,
    West = 3,
}

impl Face {
    /// Outward normal of the face.
    pub fn normal(self) -> Vec2 {
        match self {
            Face::North => Vec2::new(0.0, -1.0),
            Face::East => Vec2::new(1.0, 0.0),
            Face::South => Vec2::new(0.0, 1.0),
            Face::West => Vec2::new(-1.0, 0.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallHit {
    /// Distance along the ray in metres.
    pub t: f32,
    pub face: Face,
    pub tile: (i32, i32),
}

impl Map {
    /// Cast a ray from `origin` along unit vector `dir`; return the first wall hit within `max_dist`.
    /// If the origin is already inside a wall the hit is at t = 0 (face opposite to the direction).
    pub fn raycast(&self, origin: Vec2, dir: Vec2, max_dist: f32) -> Option<WallHit> {
        let inv = 1.0 / self.tile_size;
        let ox = origin.x * inv;
        let oy = origin.y * inv;
        let mut ix = ox.floor() as i32;
        let mut iy = oy.floor() as i32;
        let back_face = || {
            if dir.x.abs() >= dir.y.abs() {
                if dir.x > 0.0 {
                    Face::West
                } else {
                    Face::East
                }
            } else if dir.y > 0.0 {
                Face::North
            } else {
                Face::South
            }
        };
        if self.is_wall_i(ix, iy) {
            return Some(WallHit {
                t: 0.0,
                face: back_face(),
                tile: (ix, iy),
            });
        }
        let max_t = max_dist * inv; // in tile units (dir is unit length in metres)
        let (step_x, mut t_max_x, t_delta_x) = if dir.x > 0.0 {
            (1, (ix as f32 + 1.0 - ox) / dir.x, 1.0 / dir.x)
        } else if dir.x < 0.0 {
            (-1, (ox - ix as f32) / -dir.x, -1.0 / dir.x)
        } else {
            (0, f32::INFINITY, f32::INFINITY)
        };
        let (step_y, mut t_max_y, t_delta_y) = if dir.y > 0.0 {
            (1, (iy as f32 + 1.0 - oy) / dir.y, 1.0 / dir.y)
        } else if dir.y < 0.0 {
            (-1, (oy - iy as f32) / -dir.y, -1.0 / dir.y)
        } else {
            (0, f32::INFINITY, f32::INFINITY)
        };
        loop {
            let (t, face);
            if t_max_x < t_max_y {
                t = t_max_x;
                ix += step_x;
                t_max_x += t_delta_x;
                face = if step_x > 0 { Face::West } else { Face::East };
            } else {
                t = t_max_y;
                iy += step_y;
                t_max_y += t_delta_y;
                face = if step_y > 0 { Face::North } else { Face::South };
            }
            if t > max_t {
                return None;
            }
            if self.is_wall_i(ix, iy) {
                return Some(WallHit {
                    t: t * self.tile_size,
                    face,
                    tile: (ix, iy),
                });
            }
        }
    }

    /// Number of wall tiles the straight segment from `a` to `b` passes through (grid traversal).
    /// Used for sound: each wall tile between shooter and listener muffles the shot.
    pub fn wall_tiles_between(&self, a: Vec2, b: Vec2) -> u32 {
        let d = b - a;
        let len = d.length();
        if len <= 0.0 {
            return 0;
        }
        let dir = d * (1.0 / len);
        let inv = 1.0 / self.tile_size;
        let (ox, oy) = (a.x * inv, a.y * inv);
        let (mut ix, mut iy) = (ox.floor() as i32, oy.floor() as i32);
        let max_t = len * inv;
        let (step_x, mut t_max_x, t_delta_x) = if dir.x > 0.0 {
            (1, (ix as f32 + 1.0 - ox) / dir.x, 1.0 / dir.x)
        } else if dir.x < 0.0 {
            (-1, (ox - ix as f32) / -dir.x, -1.0 / dir.x)
        } else {
            (0, f32::INFINITY, f32::INFINITY)
        };
        let (step_y, mut t_max_y, t_delta_y) = if dir.y > 0.0 {
            (1, (iy as f32 + 1.0 - oy) / dir.y, 1.0 / dir.y)
        } else if dir.y < 0.0 {
            (-1, (oy - iy as f32) / -dir.y, -1.0 / dir.y)
        } else {
            (0, f32::INFINITY, f32::INFINITY)
        };
        let mut walls = u32::from(self.is_wall_i(ix, iy));
        loop {
            let t;
            if t_max_x < t_max_y {
                t = t_max_x;
                ix += step_x;
                t_max_x += t_delta_x;
            } else {
                t = t_max_y;
                iy += step_y;
                t_max_y += t_delta_y;
            }
            if t > max_t {
                return walls;
            }
            walls += u32::from(self.is_wall_i(ix, iy));
        }
    }

    /// Distance to the first wall along the ray, or `max_dist` if none within range.
    #[inline]
    pub fn wall_distance(&self, origin: Vec2, dir: Vec2, max_dist: f32) -> f32 {
        self.raycast(origin, dir, max_dist)
            .map_or(max_dist, |h| h.t)
    }

    /// True if no wall lies on the straight segment between `a` and `b`.
    pub fn line_of_sight(&self, a: Vec2, b: Vec2) -> bool {
        let d = b - a;
        let len = d.length();
        if len <= 0.0 {
            return !self.is_wall_at(a);
        }
        self.raycast(a, d * (1.0 / len), len).is_none()
    }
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
    fn axis_aligned_rays_hit_boundary() {
        let m = open(10);
        let o = Vec2::new(5.5, 5.5);
        let h = m.raycast(o, Vec2::new(1.0, 0.0), 100.0).unwrap();
        assert!((h.t - 3.5).abs() < 1e-5);
        assert_eq!(h.face, Face::West);
        assert_eq!(h.tile, (9, 5));
        let h = m.raycast(o, Vec2::new(-1.0, 0.0), 100.0).unwrap();
        assert!((h.t - 4.5).abs() < 1e-5);
        assert_eq!(h.face, Face::East);
        let h = m.raycast(o, Vec2::new(0.0, 1.0), 100.0).unwrap();
        assert!((h.t - 3.5).abs() < 1e-5);
        assert_eq!(h.face, Face::North);
        let h = m.raycast(o, Vec2::new(0.0, -1.0), 100.0).unwrap();
        assert_eq!(h.face, Face::South);
        assert!(m.raycast(o, Vec2::new(1.0, 0.0), 3.0).is_none());
    }

    #[test]
    fn diagonal_ray_hand_computed() {
        let mut m = open(10);
        m.set(4, 4, WALL);
        // From (1.5, 1.5) at 45° the ray enters tile (4,4)... passing exactly through corners
        // is ambiguous, so start slightly off the diagonal.
        let o = Vec2::new(1.5, 1.6);
        let d = Vec2::new(1.0, 1.0).normalized();
        let h = m.raycast(o, d, 100.0).unwrap();
        assert_eq!(h.tile, (4, 4));
        // Path y = x + 0.1 crosses y = 4 at x = 3.9 (empty tile), then x = 4 at y = 4.1:
        // enters through the west face, t = (4 - 1.5) * sqrt(2).
        assert_eq!(h.face, Face::West);
        assert!((h.t - 2.5 * 2f32.sqrt()).abs() < 1e-4);
        // A shallow diagonal ray that only grazes past the corner misses the block.
        let o2 = Vec2::new(1.5, 4.74); // passes y = 3.99 at x = 4, just above the corner
        let d2 = Vec2::new(1.0, -0.3).normalized();
        let h2 = m.raycast(o2, d2, 100.0).unwrap();
        assert_ne!(h2.tile, (4, 4));
    }

    #[test]
    fn grazing_corner_cases() {
        let mut m = open(10);
        m.set(5, 5, WALL);
        // Ray along y = 5.0 exactly (the top edge of the wall tile) hits it (tile [5,6) in y).
        let h = m
            .raycast(Vec2::new(1.5, 5.0), Vec2::new(1.0, 0.0), 100.0)
            .unwrap();
        assert_eq!(h.tile, (5, 5));
        // Ray just above the edge passes over it.
        let h = m
            .raycast(Vec2::new(1.5, 4.999), Vec2::new(1.0, 0.0), 100.0)
            .unwrap();
        assert_eq!(h.tile, (9, 4));
    }

    #[test]
    fn origin_in_wall_hits_immediately() {
        let m = open(10);
        let h = m
            .raycast(Vec2::new(0.5, 5.0), Vec2::new(1.0, 0.0), 10.0)
            .unwrap();
        assert_eq!(h.t, 0.0);
    }

    #[test]
    fn line_of_sight_and_occlusion() {
        let mut m = open(10);
        assert!(m.line_of_sight(Vec2::new(1.5, 1.5), Vec2::new(8.5, 8.5)));
        m.set(5, 5, WALL);
        assert!(!m.line_of_sight(Vec2::new(1.5, 5.5), Vec2::new(8.5, 5.5)));
        assert!(m.line_of_sight(Vec2::new(1.5, 2.5), Vec2::new(8.5, 2.5)));
    }

    #[test]
    fn counts_wall_tiles_between_points() {
        let mut m = open(12);
        for x in 5..8 {
            m.set(x, 5, WALL);
        }
        m.set(9, 5, WALL);
        let a = Vec2::new(2.5, 5.5);
        assert_eq!(m.wall_tiles_between(a, Vec2::new(4.5, 5.5)), 0);
        assert_eq!(
            m.wall_tiles_between(a, Vec2::new(6.5, 5.5)),
            2,
            "ends inside the third tile"
        );
        assert_eq!(m.wall_tiles_between(a, Vec2::new(10.5, 5.5)), 4);
        assert_eq!(
            m.wall_tiles_between(Vec2::new(10.5, 5.5), a),
            4,
            "symmetric"
        );
        assert_eq!(
            m.wall_tiles_between(Vec2::new(2.5, 2.5), Vec2::new(2.5, 8.5)),
            0
        );
        assert_eq!(m.wall_tiles_between(a, a), 0);
        // A diagonal line through one block.
        let mut m = open(12);
        m.set(5, 5, WALL);
        assert_eq!(
            m.wall_tiles_between(Vec2::new(3.5, 3.6), Vec2::new(7.5, 7.4)),
            1
        );
    }

    #[test]
    fn non_unit_tile_size() {
        let m = Map::empty(10, 0.5, Symmetry::Rotate180);
        let h = m
            .raycast(Vec2::new(2.5, 2.5), Vec2::new(1.0, 0.0), 100.0)
            .unwrap();
        assert!((h.t - 2.0).abs() < 1e-5); // wall starts at x = 4.5
    }
}
