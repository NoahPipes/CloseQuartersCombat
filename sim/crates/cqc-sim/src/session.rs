//! One training session (SPEC 16.1): train until the budget, a signal or the generation limit,
//! checkpointing periodically and at shutdown, then record end-of-session replays.

use crate::checkpoint;
use crate::logging::Logger;
use crate::signals::StopFlag;
use crate::train::*;
use crate::util::*;
use cqc_core::config::Config;
use cqc_core::controller::ControllerSpec;
use cqc_core::replay::TeamInfo;
use serde_json::{json, Value};
use std::time::Instant;

pub struct SessionArgs {
    pub budget_s: f64,
    pub threads: usize,
    pub generations: Option<u64>,
    pub quiet: bool,
}

pub fn run_session(
    cfg: &Config,
    dir: &RunDir,
    st: &mut TrainState,
    args: &SessionArgs,
    log: &mut Logger,
    mut sessions: Vec<Value>,
    stop: &StopFlag,
) -> Result<StopReason, String> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(args.threads)
        .build()
        .map_err(|e| e.to_string())?;
    let idx = sessions.len() - 1;
    let interval = cfg.run.checkpoint_every_minutes * 60.0;
    let mut last_ckpt = Instant::now();
    let keep = cfg.run.keep_checkpoints;
    let opts = TrainOptions {
        time_budget_s: args.budget_s,
        max_generations: args.generations,
        threads: args.threads,
        quiet: args.quiet,
    };
    let reason = pool.install(|| {
        train_loop(
            cfg,
            dir,
            st,
            &opts,
            log,
            &|| stop.requested(),
            &mut |st, log| {
                if last_ckpt.elapsed().as_secs_f64() >= interval {
                    let t = Instant::now();
                    let p = checkpoint::save(&dir.checkpoints(), cfg, st, keep)?;
                    write_bytes(&dir.hof().join("hof.bin"), &checkpoint::encode_hof(&st.hof))?;
                    log.line(&format!(
                        "checkpoint {} written in {:.3} s",
                        p.display(),
                        t.elapsed().as_secs_f64()
                    ));
                    last_ckpt = Instant::now();
                }
                Ok(())
            },
        )
    })?;
    log.line(&format!(
        "stopping: {reason:?} at generation {}",
        st.generation
    ));
    // End-of-session replay: best vs the previous session's best (SPEC 13.8).
    if cfg.replay.record_end_of_session {
        if let (Some(prev), Some(best)) = (st.prev_session_best.clone(), st.last_best.clone()) {
            let g = st.generation.saturating_sub(1);
            let mut a = TeamInfo::new(0, "brain");
            a.genome_id = Some(best.id.clone());
            a.generation = Some(best.birth_generation);
            a.fitness = best.fitness;
            let mut b = TeamInfo::new(1, "brain");
            b.genome_id = Some(prev.id.clone());
            b.generation = Some(prev.birth_generation);
            b.fitness = prev.fitness;
            let file = format!("g{g:06}_session_best_vs_previous.cqr");
            pool.install(|| {
                record_replay(
                    cfg,
                    dir,
                    g,
                    "session_best_vs_previous",
                    &file,
                    (ControllerSpec::Brain(&best), a),
                    (ControllerSpec::Brain(&prev), b),
                    3,
                )
            })?;
            log.line(&format!("recorded replays/{file}"));
        }
    }
    if st.last_best.is_some() {
        st.prev_session_best = st.last_best.clone();
    }
    let t = Instant::now();
    let p = checkpoint::save(&dir.checkpoints(), cfg, st, keep)?;
    write_bytes(&dir.hof().join("hof.bin"), &checkpoint::encode_hof(&st.hof))?;
    log.line(&format!(
        "final checkpoint {} written in {:.3} s",
        p.display(),
        t.elapsed().as_secs_f64()
    ));
    sessions[idx]["end_utc"] = json!(utc_iso(unix_now()));
    sessions[idx]["end_generation"] = json!(st.generation);
    sessions[idx]["stop_reason"] = json!(format!("{reason:?}"));
    write_run_json(dir, cfg, &sessions)?;
    Ok(reason)
}

/// Drop generations.jsonl lines at or after `generation` (they are recomputed after a resume).
pub fn truncate_generation_log(dir: &RunDir, generation: u64) -> Result<usize, String> {
    let path = dir.generations();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(0);
    };
    let mut kept = String::new();
    let mut dropped = 0;
    for line in text.lines() {
        let g = serde_json::from_str::<Value>(line)
            .ok()
            .and_then(|v| v["generation"].as_u64());
        match g {
            Some(g) if g < generation => {
                kept.push_str(line);
                kept.push('\n');
            }
            _ => dropped += 1,
        }
    }
    checkpoint::atomic_write(&path, kept.as_bytes())?;
    Ok(dropped)
}
