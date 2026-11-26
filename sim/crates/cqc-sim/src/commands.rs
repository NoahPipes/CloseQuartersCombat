//! Implementations of the single-match and replay commands (SPEC 18).

use crate::cli::{config_or_default, load_map};
use crate::util::*;
use cqc_core::brain::Genome;
use cqc_core::config::Config;
use cqc_core::controller::ControllerSpec;
use cqc_core::params::Params;
use cqc_core::replay::reader::{parse, Replay, ReplayEvent};
use cqc_core::replay::{gzip, play_match, ReplayMeta, TeamInfo};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A controller argument: a genome JSON path, `random-genome:SEED`, or `baseline`, `dummy`, `random`.
pub enum CtlArg {
    Genome(Box<Genome>),
    Named(&'static str),
}

pub fn parse_ctl(s: &str, cfg: &Config, p: &Params) -> Result<CtlArg, String> {
    if let Some(seed) = s.strip_prefix("random-genome:") {
        let seed: u64 = seed.parse().map_err(|_| format!("bad seed in '{s}'"))?;
        let mut rng = cqc_core::rng::Rng::new(seed);
        let g = Genome::random(cfg, format!("random-{seed}"), 0, &mut rng);
        return Ok(CtlArg::Genome(Box::new(g)));
    }
    match s {
        "baseline" => Ok(CtlArg::Named("baseline")),
        "dummy" => Ok(CtlArg::Named("dummy")),
        "random" => Ok(CtlArg::Named("random")),
        path => {
            let g = Genome::from_json(&read_string(std::path::Path::new(path))?)?;
            g.check_compatible(p)?;
            Ok(CtlArg::Genome(Box::new(g)))
        }
    }
}

impl CtlArg {
    pub fn spec(&self) -> ControllerSpec<'_> {
        match self {
            CtlArg::Genome(g) => ControllerSpec::Brain(g),
            CtlArg::Named("baseline") => ControllerSpec::Baseline,
            CtlArg::Named("dummy") => ControllerSpec::Dummy,
            CtlArg::Named(_) => ControllerSpec::Random,
        }
    }
    pub fn team_info(&self, team: u8) -> TeamInfo {
        let mut t = TeamInfo::new(team, self.spec().name());
        if let CtlArg::Genome(g) = self {
            t.genome_id = Some(g.id.clone());
            t.generation = Some(g.birth_generation);
            t.fitness = g.fitness;
        }
        t
    }
}

pub struct MatchArgs {
    pub a: String,
    pub b: String,
    pub seed: u64,
    pub map_seed: Option<u64>,
    pub config: Option<PathBuf>,
    pub map_file: Option<PathBuf>,
    pub replay: Option<PathBuf>,
    pub no_debug: bool,
    pub created_utc: Option<String>,
    pub run_name: Option<String>,
}

pub fn cmd_match(a: MatchArgs) -> Result<(), String> {
    let cfg: Config = config_or_default(&a.config)?;
    let map_seed = a.map_seed.unwrap_or(a.seed);
    let map = load_map(&cfg, map_seed, &a.map_file)?;
    let p = Params::new(&cfg);
    let ca = parse_ctl(&a.a, &cfg, &p)?;
    let cb = parse_ctl(&a.b, &cfg, &p)?;
    let meta = a.replay.as_ref().map(|_| ReplayMeta {
        run: a.run_name.clone().unwrap_or_else(|| cfg.run.name.clone()),
        created_utc: a.created_utc.clone().unwrap_or_else(|| utc_iso(unix_now())),
        match_seed: a.seed,
        map_seed,
        teams: [ca.team_info(0), cb.team_info(1)],
        debug_channel: cfg.replay.debug_channel && !a.no_debug,
        extra: json!({ "kind": "match" }),
    });
    let t0 = std::time::Instant::now();
    let out = play_match(&cfg, &map, a.seed, [ca.spec(), cb.spec()], meta);
    let r = out.result;
    println!(
        "result: winner {} reason {} end_tick {} ({:.1} s) in {:.3} s wall",
        r.winner.map_or("draw".to_string(), |w| if w == 0 {
            "Blue".into()
        } else {
            "Red".into()
        }),
        r.reason.name(),
        r.end_tick,
        r.end_tick as f32 / cfg.match_.tick_rate_hz as f32,
        t0.elapsed().as_secs_f64()
    );
    for (t, st) in out.stats.iter().enumerate() {
        println!(
            "  team {t}: kills {} deaths {} shots {} hits {} acc {:.2} dmg {:.0} ff {:.0} survivors {} commands {:?}",
            st.kills, st.deaths, st.shots, st.hits, st.accuracy, st.damage_dealt, st.friendly_damage, st.survivors, st.commands
        );
    }
    if let (Some(path), Some(bytes)) = (&a.replay, &out.replay) {
        let gz = gzip(bytes);
        write_bytes(path, &gz)?;
        println!(
            "wrote {} ({} bytes, {} uncompressed)",
            path.display(),
            gz.len(),
            bytes.len()
        );
    }
    Ok(())
}

pub fn event_counts(r: &Replay) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for f in &r.frames {
        for e in &f.events {
            let name = serde_json::to_value(e).unwrap()["type"]
                .as_str()
                .unwrap_or("?")
                .to_string();
            *m.entry(name).or_insert(0) += 1;
        }
    }
    m
}

pub fn cmd_replay_info(file: PathBuf) -> Result<(), String> {
    let bytes = read_bytes(&file)?;
    let r = parse(&bytes)?;
    let mut h = r.header.clone();
    if let Some(m) = h.get_mut("map") {
        if let Some(rows) = m.get_mut("rows") {
            let n = rows.as_array().map_or(0, |a| a.len());
            *rows = json!(format!("<{n} rows>"));
        }
    }
    for k in ["soldier_stats"] {
        if let Some(obj) = h.as_object_mut() {
            obj.remove(k);
        }
    }
    if let Some(d) = h.get_mut("debug_channel") {
        if let Some(o) = d.as_object_mut() {
            o.remove("input_names");
            o.remove("output_names");
        }
    }
    println!("file: {} ({} bytes)", file.display(), bytes.len());
    println!("format_version: {}", r.format_version);
    println!("header: {}", serde_json::to_string_pretty(&h).unwrap());
    println!(
        "frames: {} (ticks {}..={})",
        r.frames.len(),
        r.frames.first().map_or(0, |f| f.tick),
        r.frames.last().map_or(0, |f| f.tick)
    );
    println!("events: {:?}", event_counts(&r));
    let dbg: usize = r.frames.iter().map(|f| f.debug.len()).sum();
    println!("debug records: {dbg}");
    Ok(())
}

/// Compact summary used by the cross-language format test (DATA-02).
pub fn summary(r: &Replay) -> Value {
    let mut picks: Vec<usize> = vec![0, 1, 2];
    let mut seen = std::collections::BTreeSet::new();
    for (i, f) in r.frames.iter().enumerate() {
        for e in &f.events {
            let name = serde_json::to_value(e).unwrap()["type"]
                .as_str()
                .unwrap_or("?")
                .to_string();
            if seen.insert(name) {
                picks.push(i);
            }
        }
    }
    if let Some(i) = r.frames.iter().position(|f| !f.debug.is_empty()) {
        picks.push(i);
    }
    picks.push(r.frames.len() - 1);
    picks.sort_unstable();
    picks.dedup();
    let kills: Vec<Value> = r
        .frames
        .iter()
        .flat_map(|f| {
            f.events.iter().filter_map(move |e| match e {
                ReplayEvent::Kill { killer, victim, friendly } => Some(json!({"tick": f.tick, "killer": killer, "victim": victim, "friendly": friendly})),
                _ => None,
            })
        })
        .collect();
    json!({
        "header": r.header,
        "frame_count": r.frames.len(),
        "event_counts": event_counts(r),
        "debug_record_count": r.frames.iter().map(|f| f.debug.len()).sum::<usize>(),
        "kills": kills,
        "frames": picks.iter().map(|&i| json!({ "index": i, "frame": r.frames[i] })).collect::<Vec<_>>(),
    })
}

pub fn cmd_replay_to_json(
    file: PathBuf,
    out: Option<PathBuf>,
    summary_only: bool,
) -> Result<(), String> {
    let r = parse(&read_bytes(&file)?)?;
    let v = if summary_only {
        summary(&r)
    } else {
        serde_json::to_value(&r).map_err(|e| e.to_string())?
    };
    let s = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
    match out {
        Some(p) => write_bytes(&p, s.as_bytes()),
        None => {
            println!("{s}");
            Ok(())
        }
    }
}
