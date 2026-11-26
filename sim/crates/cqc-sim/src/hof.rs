//! Hall of Fame (SPEC 13.2 Part 2; GA-04): past champions used as extra opponents.

use cqc_core::brain::Genome;

#[derive(Debug, Clone, Default)]
pub struct HallOfFame {
    pub members: Vec<Genome>,
}

impl HallOfFame {
    /// Add a champion. When full, the oldest entry is replaced, except the first, which is kept
    /// forever as a reference point.
    pub fn add(&mut self, g: Genome, max: usize) {
        self.members.push(g);
        while self.members.len() > max.max(1) {
            if self.members.len() > 1 {
                self.members.remove(1);
            } else {
                break;
            }
        }
    }

    pub fn len(&self) -> usize {
        self.members.len()
    }

    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cqc_core::config::Config;
    use cqc_core::rng::Rng;

    #[test]
    fn keeps_first_and_replaces_oldest() {
        let cfg = Config::default();
        let mut h = HallOfFame::default();
        for i in 0..6 {
            h.add(
                Genome::random(&cfg, format!("g{i}"), i, &mut Rng::new(i)),
                3,
            );
        }
        let ids: Vec<&str> = h.members.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, vec!["g0", "g4", "g5"]);
    }
}
