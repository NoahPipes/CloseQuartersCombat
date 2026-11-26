//! Human-play bridge (goal G7): runs a live match with the exact `cqc-core` simulation in the
//! browser. A plain C ABI (no wasm-bindgen) keeps the build to `cargo build --target
//! wasm32-unknown-unknown`. Frames are streamed in the replay frame format (SPEC 15.3) so the
//! visualizer's renderer draws live games and replays the same way.
//!
//! The human controls Blue soldier 0; the other soldiers use the chosen controllers.

use cqc_core::action::Action;
use cqc_core::brain::Genome;
use cqc_core::config::Config;
use cqc_core::controller::ControllerSpec;
use cqc_core::map::gen::generate;
use cqc_core::map::Map;
use cqc_core::match_runner::Match;
use cqc_core::params::Params;
use cqc_core::replay::{Recorder, ReplayMeta, ReplayRecorder, TeamInfo};

/// Controller kinds accepted by `game_new`.
pub const CTL_DUMMY: u32 = 0;
pub const CTL_BASELINE: u32 = 1;
pub const CTL_BRAIN: u32 = 2;

/// A live game. The match borrows the map and genome, which are leaked for the game's lifetime
/// and reclaimed by `cqc_game_free` (the match field is dropped before they are freed).
pub struct Game {
    m: Match<'static>,
    rec: ReplayRecorder,
    map: *mut Map,
    genome: Option<*mut Genome>,
    human: usize,
    action: Action,
    header: String,
    out: Vec<u8>,
    error: String,
}

fn spec(kind: u32, g: Option<&'static Genome>) -> ControllerSpec<'static> {
    match (kind, g) {
        (CTL_BRAIN, Some(g)) => ControllerSpec::Brain(g),
        (CTL_BASELINE, _) | (CTL_BRAIN, None) => ControllerSpec::Baseline,
        _ => ControllerSpec::Dummy,
    }
}

/// Create a game. `config` is TOML, `genome` JSON (may be empty if no brain is used).
pub fn new_game(
    config: &str,
    genome: &str,
    map_seed: u64,
    match_seed: u64,
    ally: u32,
    enemy: u32,
) -> Result<Box<Game>, String> {
    let cfg = Config::from_toml_str(config).map_err(|e| e.to_string())?;
    let p = Params::new(&cfg);
    let g: Option<&'static Genome> = if genome.trim().is_empty() {
        None
    } else {
        let g = Genome::from_json(genome)?;
        g.check_compatible(&p)?;
        Some(Box::leak(Box::new(g)))
    };
    let map: &'static Map = Box::leak(Box::new(generate(&cfg, map_seed)));
    let ctl = [
        spec(ally, g).build(&cfg, &p, match_seed, 0),
        spec(enemy, g).build(&cfg, &p, match_seed, 1),
    ];
    let mut m = Match::with_params(p, map, match_seed, ctl);
    m.emit_events = true;
    let human = 0;
    m.overrides[human] = Some(Action::IDLE);
    let mut you = TeamInfo::new(0, "human");
    you.genome_id = Some("you".into());
    let mut red = TeamInfo::new(1, spec(enemy, g).name());
    red.genome_id = g.map(|g| g.id.clone());
    let meta = ReplayMeta {
        run: "human-play".into(),
        created_utc: String::new(),
        match_seed,
        map_seed,
        teams: [you, red],
        debug_channel: false,
        extra: serde_json::json!({ "kind": "human_play", "human_soldier": human }),
    };
    let mut rec = ReplayRecorder::new(&cfg, &m, meta);
    rec.frame(&m);
    let header = rec.header_json();
    Ok(Box::new(Game {
        m,
        rec,
        map: map as *const Map as *mut Map,
        genome: g.map(|g| g as *const Genome as *mut Genome),
        human,
        action: Action::IDLE,
        header,
        out: Vec::new(),
        error: String::new(),
    }))
}

impl Game {
    pub fn set_input(&mut self, forward: f32, strafe: f32, turn: f32, flags: u32, command: u32) {
        self.action = Action {
            forward: forward.clamp(-1.0, 1.0),
            strafe: strafe.clamp(-1.0, 1.0),
            turn: turn.clamp(-1.0, 1.0),
            sprint: flags & 1 != 0,
            shoot: flags & 2 != 0,
            reload: flags & 4 != 0,
            command: command.min(3) as u8,
        };
    }

    /// Advance up to `ticks` ticks. Returns true once the match has ended.
    pub fn step(&mut self, ticks: u32) -> bool {
        for _ in 0..ticks {
            if self.m.result.is_some() {
                break;
            }
            let a = self.action;
            self.m.overrides[self.human] = Some(a);
            let done = self.m.step();
            self.rec.frame(&self.m);
            // One-shot actions apply once.
            self.action.reload = false;
            self.action.command = 0;
            if done {
                break;
            }
        }
        self.m.result.is_some()
    }

    /// Frames recorded since the last call, in the replay frame format.
    pub fn take_frames(&mut self) -> &[u8] {
        self.out = self.rec.take_frames();
        &self.out
    }

    pub fn result_json(&self) -> String {
        match self.m.result {
            None => "null".into(),
            Some(r) => serde_json::json!({
                "winner": r.winner, "reason": r.reason.name(), "end_tick": r.end_tick,
                "stats": { "0": cqc_core::replay::writer::stats_json(&self.m.team_stats(0)), "1": cqc_core::replay::writer::stats_json(&self.m.team_stats(1)) },
            })
            .to_string(),
        }
    }

    pub fn header(&self) -> &str {
        &self.header
    }
}

impl Game {
    fn free_leaked(self: Box<Self>) {
        let map = self.map;
        let genome = self.genome;
        drop(self);
        // SAFETY: both were created with Box::leak in new_game and nothing references them now.
        unsafe {
            drop(Box::from_raw(map));
            if let Some(g) = genome {
                drop(Box::from_raw(g));
            }
        }
    }
}

// ----------------------------------------------------------------------------------------------
// C ABI for JavaScript.

/// Allocate `len` bytes in wasm memory (for passing strings in).
#[no_mangle]
pub extern "C" fn cqc_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Free memory from `cqc_alloc`.
///
/// # Safety
/// `ptr` and `len` must come from one `cqc_alloc` call.
#[no_mangle]
pub unsafe extern "C" fn cqc_free(ptr: *mut u8, len: usize) {
    drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
}

unsafe fn str_arg<'a>(ptr: *const u8, len: usize) -> &'a str {
    if len == 0 {
        return "";
    }
    std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).unwrap_or("")
}

static mut LAST_ERROR: String = String::new();
static mut OUT_LEN: usize = 0;

/// Create a game; returns a handle, or 0 on error (see `cqc_last_error`).
///
/// # Safety
/// Pointers must reference valid UTF-8 buffers of the given lengths.
#[no_mangle]
pub unsafe extern "C" fn cqc_game_new(
    cfg: *const u8,
    cfg_len: usize,
    genome: *const u8,
    genome_len: usize,
    map_seed: u64,
    match_seed: u64,
    ally: u32,
    enemy: u32,
) -> *mut Game {
    match new_game(
        str_arg(cfg, cfg_len),
        str_arg(genome, genome_len),
        map_seed,
        match_seed,
        ally,
        enemy,
    ) {
        Ok(g) => Box::into_raw(g),
        Err(e) => {
            LAST_ERROR = e;
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `g` must be a live handle from `cqc_game_new`.
#[no_mangle]
pub unsafe extern "C" fn cqc_game_free(g: *mut Game) {
    if !g.is_null() {
        Box::from_raw(g).free_leaked();
    }
}

/// # Safety
/// `g` must be a live handle.
#[no_mangle]
pub unsafe extern "C" fn cqc_game_set_input(
    g: *mut Game,
    forward: f32,
    strafe: f32,
    turn: f32,
    flags: u32,
    command: u32,
) {
    let g = &mut *g;
    g.set_input(forward, strafe, turn, flags, command);
}

/// # Safety
/// `g` must be a live handle.
#[no_mangle]
pub unsafe extern "C" fn cqc_game_step(g: *mut Game, ticks: u32) -> u32 {
    let g = &mut *g;
    g.step(ticks) as u32
}

/// Pointer to new frame bytes; the length is returned by `cqc_out_len`.
///
/// # Safety
/// `g` must be a live handle. The buffer is valid until the next call on this game.
#[no_mangle]
pub unsafe extern "C" fn cqc_game_take_frames(g: *mut Game) -> *const u8 {
    let g = &mut *g;
    let s = g.take_frames();
    OUT_LEN = s.len();
    s.as_ptr()
}

/// # Safety
/// `g` must be a live handle.
#[no_mangle]
pub unsafe extern "C" fn cqc_game_header(g: *mut Game) -> *const u8 {
    let g = &*g;
    let s = g.header();
    OUT_LEN = s.len();
    s.as_ptr()
}

/// # Safety
/// `g` must be a live handle.
#[no_mangle]
pub unsafe extern "C" fn cqc_game_result(g: *mut Game) -> *const u8 {
    let g = &mut *g;
    g.error = g.result_json();
    OUT_LEN = g.error.len();
    g.error.as_ptr()
}

/// Length of the buffer returned by the last pointer-returning call.
#[no_mangle]
pub extern "C" fn cqc_out_len() -> usize {
    unsafe { OUT_LEN }
}

/// Last error message (UTF-8; length from `cqc_out_len`).
#[no_mangle]
pub extern "C" fn cqc_last_error() -> *const u8 {
    unsafe {
        #[allow(static_mut_refs)]
        let s: &String = &LAST_ERROR;
        OUT_LEN = s.len();
        s.as_ptr()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_game_streams_frames_and_matches_the_simulator() {
        let cfg = "[map]\ngrid_size = 30\n[match]\nmax_duration_s = 5\n";
        let mut g = new_game(cfg, "", 3, 4, CTL_BASELINE, CTL_BASELINE).unwrap();
        let header: serde_json::Value = serde_json::from_str(g.header()).unwrap();
        assert_eq!(header["map"]["grid_size"], 30);
        let first = g.take_frames().len();
        assert!(first > 0, "tick-0 frame");
        g.set_input(1.0, 0.0, 0.2, 2, 1);
        let mut frames = 0;
        while !g.step(7) {
            frames += 1;
            assert!(!g.take_frames().is_empty());
        }
        assert!(frames > 30);
        let r: serde_json::Value = serde_json::from_str(&g.result_json()).unwrap();
        assert_eq!(r["end_tick"], 300);
        assert!(g.m.soldiers[0].stats.shots > 0, "human shot");
        assert_eq!(
            g.m.soldiers[0].stats.commands_sent[0], 1,
            "one-shot command applied once"
        );
        g.free_leaked();
        assert!(new_game("[map]\ngrid_sise = 3", "", 1, 1, 0, 0).is_err());
    }
}
