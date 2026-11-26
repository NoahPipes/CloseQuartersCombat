//! Bullets and damage (SPEC 8; BUL-01..BUL-06).

use crate::geom::Vec2;
use crate::params::Params;
use crate::rng::Rng;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bullet {
    pub id: u16,
    pub shooter: u8,
    pub team: u8,
    pub pos: Vec2,
    /// Unit direction.
    pub dir: Vec2,
    pub travelled: f32,
}

/// Hit quality q in [0, 1]: perpendicular distance from the target centre to the bullet path,
/// divided by the radius (0 = dead centre, 1 = grazing edge). SPEC 8.2.
#[inline]
pub fn hit_quality(path_point: Vec2, dir: Vec2, center: Vec2, radius: f32) -> f32 {
    let offset = (center - path_point).cross(dir).abs();
    (offset / radius).min(1.0)
}

/// Mean damage for hit quality q (SPEC 8.3).
#[inline]
pub fn mean_damage(q: f32, p: &Params) -> f32 {
    p.dmg_edge + (p.dmg_center - p.dmg_edge) * (1.0 - q * q)
}

/// Roll damage for a hit of quality q with the match RNG. Returns (damage, critical).
pub fn roll_damage(q: f32, p: &Params, rng: &mut Rng) -> (f32, bool) {
    let mut dmg = mean_damage(q, p) * rng.range_f32(1.0 - p.dmg_jitter, 1.0 + p.dmg_jitter);
    let mut crit = false;
    if q < p.crit_zone && rng.next_f32() < p.crit_chance {
        dmg = p.crit_damage;
        crit = true;
    }
    (dmg.round().clamp(p.min_damage, p.max_damage), crit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn quality_from_offset() {
        let d = Vec2::new(1.0, 0.0);
        assert_eq!(hit_quality(Vec2::ZERO, d, Vec2::new(5.0, 0.0), 0.25), 0.0);
        assert!((hit_quality(Vec2::ZERO, d, Vec2::new(5.0, 0.125), 0.25) - 0.5).abs() < 1e-6);
        assert_eq!(hit_quality(Vec2::ZERO, d, Vec2::new(5.0, 0.3), 0.25), 1.0);
    }

    #[test]
    fn mean_damage_matches_table_15() {
        let p = Params::new(&Config::default());
        for (q, expect) in [
            (0.0, 70.0),
            (0.25, 66.875),
            (0.5, 57.5),
            (0.75, 41.875),
            (1.0, 20.0),
        ] {
            assert!((mean_damage(q, &p) - expect).abs() < 1e-3, "q {q}");
        }
    }

    #[test]
    fn damage_distribution_by_quality() {
        let p = Params::new(&Config::default());
        let mut rng = Rng::new(11);
        let n = 100_000;
        // Centre hits: 15% crits of 100, others within 70 ± 25%.
        let mut crits = 0;
        let mut sum_noncrit = 0.0;
        for _ in 0..n {
            let (d, c) = roll_damage(0.0, &p, &mut rng);
            if c {
                crits += 1;
                assert_eq!(d, 100.0);
            } else {
                assert!((52.0..=88.0).contains(&d), "{d}");
                sum_noncrit += d as f64;
            }
        }
        let frac = crits as f64 / n as f64;
        assert!((frac - 0.15).abs() < 0.01, "crit fraction {frac}");
        assert!((sum_noncrit / (n - crits) as f64 - 70.0).abs() < 0.5);
        // Grazes: never critical, 15..25.
        let mut sum = 0.0;
        for _ in 0..n {
            let (d, c) = roll_damage(1.0, &p, &mut rng);
            assert!(!c);
            assert!((15.0..=25.0).contains(&d));
            sum += d as f64;
        }
        assert!((sum / n as f64 - 20.0).abs() < 0.2);
        // q = 0.5: 43..72.
        for _ in 0..1000 {
            let (d, _) = roll_damage(0.5, &p, &mut rng);
            assert!((43.0..=72.0).contains(&d));
        }
    }
}
