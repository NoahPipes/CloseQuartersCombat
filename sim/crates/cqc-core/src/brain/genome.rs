//! Genome: one team brain plus metadata (SPEC 13, 15.5; NN-06, GA-09).

use super::nn::Arch;
use crate::config::{fnv1a64, Config};
use crate::params::Params;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Genome {
    pub id: String,
    pub parent: Option<String>,
    pub birth_generation: u64,
    /// Generations survived as an elite.
    #[serde(default)]
    pub elite_age: u32,
    pub architecture: Arch,
    /// Hash of the sensor/comms configuration the inputs were produced with.
    pub sensor_config_hash: String,
    /// Self-adaptive mutation step size.
    pub sigma: f32,
    #[serde(default)]
    pub fitness: Option<f64>,
    pub weights: Vec<f32>,
}

/// Hash of everything that changes the meaning of the network inputs.
pub fn sensor_config_hash(cfg: &Config) -> String {
    let v = serde_json::json!({ "sensors": cfg.sensors, "comms": cfg.comms, "max_hp": cfg.soldier.max_hp,
        "mag": cfg.weapon.mag_capacity });
    format!("{:016x}", fnv1a64(v.to_string().as_bytes()))
}

pub fn genome_id(generation: u64, index: usize) -> String {
    format!("g{generation}-{index:04}")
}

impl Genome {
    /// Random generation-0 genome (Xavier init).
    pub fn random(cfg: &Config, id: String, generation: u64, rng: &mut Rng) -> Self {
        let p = Params::new(cfg);
        let arch = Arch::from_params(&p);
        let weights = arch.init_weights(rng);
        Genome {
            id,
            parent: None,
            birth_generation: generation,
            elite_age: 0,
            architecture: arch,
            sensor_config_hash: sensor_config_hash(cfg),
            sigma: cfg.mutation.sigma as f32,
            fitness: None,
            weights,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("genome serializes")
    }

    pub fn from_json(s: &str) -> Result<Self, String> {
        let g: Genome = serde_json::from_str(s).map_err(|e| format!("bad genome JSON: {e}"))?;
        if g.weights.len() != g.architecture.param_count() {
            return Err(format!(
                "genome {} has {} weights but its architecture needs {}",
                g.id,
                g.weights.len(),
                g.architecture.param_count()
            ));
        }
        Ok(g)
    }

    /// Check the genome can run with this configuration's sensors and outputs.
    pub fn check_compatible(&self, p: &Params) -> Result<(), String> {
        let a = &self.architecture;
        if a.inputs != p.n_inputs || a.outputs != p.n_outputs || a.memory != p.memory {
            return Err(format!(
                "genome {} expects {} inputs / {} outputs / {} memory, config gives {} / {} / {}",
                self.id, a.inputs, a.outputs, a.memory, p.n_inputs, p.n_outputs, p.memory
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip() {
        let cfg = Config::default();
        let g = Genome::random(&cfg, genome_id(500, 7), 500, &mut Rng::new(1));
        assert_eq!(g.id, "g500-0007");
        let s = g.to_json();
        let back = Genome::from_json(&s).unwrap();
        assert_eq!(g, back);
        assert!(s.contains("\"architecture\""));
        assert!(s.contains("\"hidden_activation\": \"tanh\""));
        g.check_compatible(&Params::new(&cfg)).unwrap();
    }

    #[test]
    fn rejects_wrong_weight_count_and_incompatible_config() {
        let cfg = Config::default();
        let mut g = Genome::random(&cfg, "x".into(), 0, &mut Rng::new(1));
        let p = Params::new(&cfg);
        g.weights.pop();
        assert!(Genome::from_json(&g.to_json()).is_err());
        let mut cfg2 = cfg.clone();
        cfg2.sensors.extra.reloading = true;
        let g2 = Genome::random(&cfg2, "y".into(), 0, &mut Rng::new(1));
        assert!(g2.check_compatible(&p).is_err());
    }
}
