//! Minimal 2D geometry. Coordinates: origin top-left, +x right, +y down (SPEC 1.4).
//! Angles: 0 = +x (east); positive rotates clockwise on screen.

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Vec2 { x, y }
    }

    /// Unit vector pointing along `angle` (radians).
    #[inline]
    pub fn from_angle(angle: f32) -> Self {
        let (s, c) = crate::math::sin_cos(angle);
        Vec2 { x: c, y: s }
    }

    #[inline]
    pub fn dot(self, o: Vec2) -> f32 {
        self.x * o.x + self.y * o.y
    }

    /// 2D cross product (z component).
    #[inline]
    pub fn cross(self, o: Vec2) -> f32 {
        self.x * o.y - self.y * o.x
    }

    #[inline]
    pub fn length_sq(self) -> f32 {
        self.dot(self)
    }

    #[inline]
    pub fn length(self) -> f32 {
        self.length_sq().sqrt()
    }

    #[inline]
    pub fn normalized(self) -> Self {
        let l = self.length();
        if l > 0.0 {
            self * (1.0 / l)
        } else {
            Vec2::ZERO
        }
    }

    /// Rotate by +90° (clockwise on screen): the soldier's "right" for a heading vector.
    #[inline]
    pub fn perp_right(self) -> Self {
        Vec2 {
            x: -self.y,
            y: self.x,
        }
    }

    #[inline]
    pub fn angle(self) -> f32 {
        crate::math::atan2(self.y, self.x)
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    #[inline]
    fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
}
impl AddAssign for Vec2 {
    #[inline]
    fn add_assign(&mut self, o: Vec2) {
        self.x += o.x;
        self.y += o.y;
    }
}
impl Sub for Vec2 {
    type Output = Vec2;
    #[inline]
    fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
}
impl SubAssign for Vec2 {
    #[inline]
    fn sub_assign(&mut self, o: Vec2) {
        self.x -= o.x;
        self.y -= o.y;
    }
}
impl Mul<f32> for Vec2 {
    type Output = Vec2;
    #[inline]
    fn mul(self, s: f32) -> Vec2 {
        Vec2::new(self.x * s, self.y * s)
    }
}
impl Neg for Vec2 {
    type Output = Vec2;
    #[inline]
    fn neg(self) -> Vec2 {
        Vec2::new(-self.x, -self.y)
    }
}

/// Wrap an angle to [-π, π).
#[inline]
pub fn wrap_angle(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    // Fast path for the common case of a small step past the boundary.
    let mut r = a;
    if (-3.0 * PI..3.0 * PI).contains(&r) {
        while r >= PI {
            r -= TAU;
        }
        while r < -PI {
            r += TAU;
        }
        return r;
    }
    r = (a + PI) % TAU;
    if r < 0.0 {
        r += TAU;
    }
    let out = r - PI;
    if out >= PI {
        -PI
    } else {
        out
    }
}

/// Exact ray–circle intersection. `dir` must be a unit vector.
/// Returns the smallest t >= 0 at which the ray enters the circle (0 if it starts inside).
#[inline]
pub fn ray_circle(origin: Vec2, dir: Vec2, center: Vec2, radius: f32) -> Option<f32> {
    let m = origin - center;
    let c = m.length_sq() - radius * radius;
    if c <= 0.0 {
        return Some(0.0);
    }
    let b = m.dot(dir);
    if b > 0.0 {
        return None; // pointing away and outside
    }
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let t = -b - disc.sqrt();
    Some(t.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn wrap() {
        assert!((wrap_angle(3.0 * PI) - (-PI)).abs() < 1e-5);
        assert!((wrap_angle(PI / 2.0) - PI / 2.0).abs() < 1e-6);
        assert!((wrap_angle(-PI / 2.0 - 2.0 * PI) + PI / 2.0).abs() < 1e-5);
        for i in -100..100 {
            let a = wrap_angle(i as f32 * 0.37);
            assert!((-PI..PI).contains(&a));
        }
    }

    #[test]
    fn right_is_clockwise() {
        // Heading east: right side is +y (down on screen).
        let r = Vec2::new(1.0, 0.0).perp_right();
        assert_eq!(r, Vec2::new(0.0, 1.0));
    }

    #[test]
    fn ray_circle_hits_and_misses() {
        let o = Vec2::new(0.0, 0.0);
        let d = Vec2::new(1.0, 0.0);
        assert!((ray_circle(o, d, Vec2::new(5.0, 0.0), 0.25).unwrap() - 4.75).abs() < 1e-5);
        // Grazing hit at offset slightly below radius.
        assert!(ray_circle(o, d, Vec2::new(5.0, 0.249), 0.25).is_some());
        assert!(ray_circle(o, d, Vec2::new(5.0, 0.251), 0.25).is_none());
        // Behind the origin.
        assert!(ray_circle(o, d, Vec2::new(-5.0, 0.0), 0.25).is_none());
        // Starting inside.
        assert_eq!(ray_circle(o, d, Vec2::new(0.1, 0.0), 0.25), Some(0.0));
    }
}
