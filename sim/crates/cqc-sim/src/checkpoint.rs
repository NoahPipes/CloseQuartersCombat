//! Checkpoints (SPEC 15.4; DATA-03, HPC-03, HPC-04).
//!
//! Binary layout (little-endian): magic `CQCK`, format version u16, config hash u64, generation
//! u64, master RNG state 4 x u64, effective config TOML (u32 length + UTF-8), population,
//! Hall of Fame, benchmark history, previous elites, previous-session best, last best, CRC32.
//! Written atomically: `<name>.tmp`, fsync, rename; `latest.txt` is updated the same way.

use crate::hof::HallOfFame;
use crate::train::TrainState;
use cqc_core::brain::nn::Arch;
use cqc_core::brain::Genome;
use cqc_core::config::Config;
use cqc_core::rng::Rng;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const MAGIC: &[u8; 4] = b"CQCK";
pub const VERSION: u16 = 1;

#[derive(Debug)]
pub struct Checkpoint {
    pub config_hash: u64,
    pub config_toml: String,
    pub rng_state: [u64; 4],
    pub state: TrainState,
}

struct W(Vec<u8>);
impl W {
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f64(&mut self, v: f64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
    fn opt_str(&mut self, s: &Option<String>) {
        match s {
            Some(s) => {
                self.0.push(1);
                self.str(s);
            }
            None => self.0.push(0),
        }
    }
    fn genome(&mut self, g: &Genome) {
        self.str(&g.id);
        self.opt_str(&g.parent);
        self.u64(g.birth_generation);
        self.u32(g.elite_age);
        self.f32(g.sigma);
        match g.fitness {
            Some(f) => {
                self.0.push(1);
                self.f64(f);
            }
            None => self.0.push(0),
        }
        self.str(&serde_json::to_string(&g.architecture).unwrap());
        self.str(&g.sensor_config_hash);
        self.u32(g.weights.len() as u32);
        for w in &g.weights {
            self.f32(*w);
        }
    }
    fn opt_genome(&mut self, g: &Option<Genome>) {
        match g {
            Some(g) => {
                self.0.push(1);
                self.genome(g);
            }
            None => self.0.push(0),
        }
    }
}

struct R<'a> {
    b: &'a [u8],
    i: usize,
}
impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.i + n > self.b.len() {
            return Err("checkpoint truncated".into());
        }
        let s = &self.b[self.i..self.i + n];
        self.i += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn str(&mut self) -> Result<String, String> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "bad UTF-8 in checkpoint".to_string())
    }
    fn opt_str(&mut self) -> Result<Option<String>, String> {
        Ok(if self.u8()? == 1 {
            Some(self.str()?)
        } else {
            None
        })
    }
    fn genome(&mut self) -> Result<Genome, String> {
        let id = self.str()?;
        let parent = self.opt_str()?;
        let birth_generation = self.u64()?;
        let elite_age = self.u32()?;
        let sigma = self.f32()?;
        let fitness = if self.u8()? == 1 {
            Some(self.f64()?)
        } else {
            None
        };
        let architecture: Arch =
            serde_json::from_str(&self.str()?).map_err(|e| format!("bad architecture: {e}"))?;
        let sensor_config_hash = self.str()?;
        let n = self.u32()? as usize;
        let mut weights = Vec::with_capacity(n);
        for _ in 0..n {
            weights.push(self.f32()?);
        }
        Ok(Genome {
            id,
            parent,
            birth_generation,
            elite_age,
            architecture,
            sensor_config_hash,
            sigma,
            fitness,
            weights,
        })
    }
    fn opt_genome(&mut self) -> Result<Option<Genome>, String> {
        Ok(if self.u8()? == 1 {
            Some(self.genome()?)
        } else {
            None
        })
    }
}

pub fn encode(cfg: &Config, st: &TrainState) -> Vec<u8> {
    let mut w = W(Vec::with_capacity(64 + st.population.len() * 4096));
    w.0.extend_from_slice(MAGIC);
    w.u16(VERSION);
    w.u64(cfg.hash());
    w.u64(st.generation);
    for v in Rng::from_parts(&[cfg.run.seed, st.generation]).state() {
        w.u64(v);
    }
    w.str(&cfg.to_toml_string());
    w.u32(st.population.len() as u32);
    for g in &st.population {
        w.genome(g);
    }
    w.u32(st.hof.members.len() as u32);
    for g in &st.hof.members {
        w.genome(g);
    }
    w.u32(st.benchmark_history.len() as u32);
    for (g, r) in &st.benchmark_history {
        w.u64(*g);
        w.f64(*r);
    }
    w.u32(st.prev_elites.len() as u32);
    for id in &st.prev_elites {
        w.str(id);
    }
    w.opt_genome(&st.prev_session_best);
    w.opt_genome(&st.last_best);
    let crc = crc32fast::hash(&w.0);
    w.u32(crc);
    w.0
}

pub fn decode(b: &[u8]) -> Result<Checkpoint, String> {
    if b.len() < 10 || &b[0..4] != MAGIC {
        return Err("not a checkpoint (bad magic)".into());
    }
    let body = &b[..b.len() - 4];
    let stored = u32::from_le_bytes(b[b.len() - 4..].try_into().unwrap());
    if crc32fast::hash(body) != stored {
        return Err("checkpoint CRC mismatch (file is corrupted)".into());
    }
    let mut r = R { b: body, i: 4 };
    let version = r.u16()?;
    if version != VERSION {
        return Err(format!("unsupported checkpoint version {version}"));
    }
    let config_hash = r.u64()?;
    let generation = r.u64()?;
    let rng_state = [r.u64()?, r.u64()?, r.u64()?, r.u64()?];
    let config_toml = r.str()?;
    let n = r.u32()? as usize;
    let mut population = Vec::with_capacity(n);
    for _ in 0..n {
        population.push(r.genome()?);
    }
    let n = r.u32()? as usize;
    let mut hof = HallOfFame::default();
    for _ in 0..n {
        hof.members.push(r.genome()?);
    }
    let n = r.u32()? as usize;
    let mut benchmark_history = Vec::with_capacity(n);
    for _ in 0..n {
        benchmark_history.push((r.u64()?, r.f64()?));
    }
    let n = r.u32()? as usize;
    let mut prev_elites = Vec::with_capacity(n);
    for _ in 0..n {
        prev_elites.push(r.str()?);
    }
    let prev_session_best = r.opt_genome()?;
    let last_best = r.opt_genome()?;
    if r.i != body.len() {
        return Err("trailing bytes in checkpoint".into());
    }
    Ok(Checkpoint {
        config_hash,
        config_toml,
        rng_state,
        state: TrainState {
            generation,
            population,
            hof,
            benchmark_history,
            prev_elites,
            prev_session_best,
            last_best,
        },
    })
}

/// Hall of Fame file (hof/hof.bin): magic `CQHF`, version, genomes, CRC32.
pub fn encode_hof(hof: &HallOfFame) -> Vec<u8> {
    let mut w = W(Vec::new());
    w.0.extend_from_slice(b"CQHF");
    w.u16(VERSION);
    w.u32(hof.members.len() as u32);
    for g in &hof.members {
        w.genome(g);
    }
    let crc = crc32fast::hash(&w.0);
    w.u32(crc);
    w.0
}

pub fn decode_hof(b: &[u8]) -> Result<HallOfFame, String> {
    if b.len() < 14 || &b[0..4] != b"CQHF" {
        return Err("not a Hall of Fame file".into());
    }
    let body = &b[..b.len() - 4];
    if crc32fast::hash(body) != u32::from_le_bytes(b[b.len() - 4..].try_into().unwrap()) {
        return Err("Hall of Fame CRC mismatch".into());
    }
    let mut r = R { b: body, i: 6 };
    let n = r.u32()? as usize;
    let mut hof = HallOfFame::default();
    for _ in 0..n {
        hof.members.push(r.genome()?);
    }
    Ok(hof)
}

/// Write `bytes` to `path` atomically: temp file, fsync, rename, fsync the directory.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("")
    ));
    {
        let mut f =
            File::create(&tmp).map_err(|e| format!("cannot create {}: {e}", tmp.display()))?;
        f.write_all(bytes)
            .map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
        f.sync_all()
            .map_err(|e| format!("cannot sync {}: {e}", tmp.display()))?;
    }
    std::fs::rename(&tmp, path)
        .map_err(|e| format!("cannot rename {} -> {}: {e}", tmp.display(), path.display()))?;
    if let Some(dir) = path.parent() {
        if let Ok(d) = File::open(dir) {
            let _ = d.sync_all();
        }
    }
    Ok(())
}

pub fn checkpoint_name(generation: u64) -> String {
    format!("ckpt_g{generation:06}.bin")
}

/// Write a checkpoint, point latest.txt at it and keep only the newest `keep`.
pub fn save(dir: &Path, cfg: &Config, st: &TrainState, keep: usize) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let name = checkpoint_name(st.generation);
    let path = dir.join(&name);
    atomic_write(&path, &encode(cfg, st))?;
    atomic_write(&dir.join("latest.txt"), format!("{name}\n").as_bytes())?;
    let mut all = list(dir);
    all.sort();
    let keep = keep.max(1);
    if all.len() > keep {
        for old in &all[..all.len() - keep] {
            let _ = std::fs::remove_file(dir.join(old));
        }
    }
    Ok(path)
}

/// Checkpoint file names in `dir` (complete files only, no .tmp).
pub fn list(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| n.starts_with("ckpt_g") && n.ends_with(".bin"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Load the newest valid checkpoint: the one named in latest.txt, falling back to older files
/// if it is missing or corrupted. Returns the checkpoint, its path and any warnings.
pub fn load_latest(dir: &Path) -> Result<(Checkpoint, PathBuf, Vec<String>), String> {
    let mut warnings = Vec::new();
    let mut candidates = list(dir);
    candidates.reverse();
    if let Ok(latest) = std::fs::read_to_string(dir.join("latest.txt")) {
        let latest = latest.trim().to_string();
        candidates.retain(|c| *c != latest);
        candidates.insert(0, latest);
    }
    for c in candidates {
        let p = dir.join(&c);
        match std::fs::read(&p)
            .map_err(|e| e.to_string())
            .and_then(|b| decode(&b))
        {
            Ok(ck) => return Ok((ck, p, warnings)),
            Err(e) => warnings.push(format!("skipping {}: {e}", p.display())),
        }
    }
    Err(format!(
        "no valid checkpoint in {} ({})",
        dir.display(),
        warnings.join("; ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(cfg: &Config) -> TrainState {
        let mut st = TrainState::new(cfg);
        st.generation = 7;
        st.hof.add(st.population[3].clone(), 5);
        st.benchmark_history.push((5, 0.25));
        st.prev_elites = vec!["g6-0001".into()];
        st.population[2].fitness = Some(12.5);
        st.population[2].parent = Some("g5-0003".into());
        st.last_best = Some(st.population[1].clone());
        st
    }

    #[test]
    fn round_trip() {
        let mut cfg = Config::default();
        cfg.ga.population = 6;
        let st = state(&cfg);
        let b = encode(&cfg, &st);
        let ck = decode(&b).unwrap();
        assert_eq!(ck.config_hash, cfg.hash());
        assert_eq!(Config::from_toml_str(&ck.config_toml).unwrap(), cfg);
        assert_eq!(ck.state.generation, 7);
        assert_eq!(ck.state.population, st.population);
        assert_eq!(ck.state.hof.members, st.hof.members);
        assert_eq!(ck.state.benchmark_history, st.benchmark_history);
        assert_eq!(ck.state.prev_elites, st.prev_elites);
        assert_eq!(ck.state.last_best, st.last_best);
        assert!(ck.state.prev_session_best.is_none());
    }

    #[test]
    fn corruption_detected_by_crc() {
        let mut cfg = Config::default();
        cfg.ga.population = 4;
        let mut b = encode(&cfg, &state(&cfg));
        let mid = b.len() / 2;
        b[mid] ^= 0x40;
        assert!(decode(&b).unwrap_err().contains("CRC"));
        assert!(decode(&b[..b.len() - 10]).is_err());
        assert!(decode(b"NOPE0000000000").is_err());
    }

    #[test]
    fn save_keeps_newest_and_survives_interrupted_write() {
        let mut cfg = Config::default();
        cfg.ga.population = 4;
        let dir = std::env::temp_dir().join(format!("cqc-ckpt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut st = state(&cfg);
        for g in 1..=5 {
            st.generation = g;
            save(&dir, &cfg, &st, 3).unwrap();
        }
        assert_eq!(
            list(&dir),
            vec!["ckpt_g000003.bin", "ckpt_g000004.bin", "ckpt_g000005.bin"]
        );
        // Simulate a kill in the middle of writing the next checkpoint: a partial .tmp file.
        std::fs::write(dir.join("ckpt_g000006.bin.tmp"), &encode(&cfg, &st)[..100]).unwrap();
        let (ck, p, _) = load_latest(&dir).unwrap();
        assert_eq!(ck.state.generation, 5);
        assert!(p.ends_with("ckpt_g000005.bin"));
        // A corrupted latest checkpoint falls back to the previous one.
        let mut b = std::fs::read(&p).unwrap();
        b[50] ^= 1;
        std::fs::write(&p, b).unwrap();
        let (ck, _, warnings) = load_latest(&dir).unwrap();
        assert_eq!(ck.state.generation, 4);
        assert!(warnings[0].contains("CRC"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
