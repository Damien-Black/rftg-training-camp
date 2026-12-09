//! Parity harness: the original C engine/AI (compiled by `build.rs`) and
//! helpers to run the same games through the Rust port.

use std::ffi::c_char;
use std::sync::Mutex;

use rftg_core::engine::*;
use rftg_core::game::{Game, NP};
use rftg_core::init::init_game;
use rftg_core::Control;

unsafe extern "C" {
    fn rftg_c_play_ai(
        expanded: i32,
        num_players: i32,
        advanced: i32,
        seed: u32,
        factor: f64,
        out_logs: *mut i32,
        log_cap: i32,
        out_sizes: *mut i32,
        out_vp: *mut i32,
        out_winner: *mut i32,
    ) -> i32;
    fn rftg_c_digest(buf: *mut c_char, cap: i32) -> i32;
}

/// The C implementation uses global state; serialize all calls.
static C_LOCK: Mutex<()> = Mutex::new(());

const LOG_CAP: usize = 65536;

/// Result of one game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameResult {
    pub logs: Vec<Vec<i32>>,
    pub vp: Vec<i32>,
    pub winner: Vec<i32>,
    pub round: i32,
    pub digest: String,
}

/// Play one AI game with the original C code.
pub fn c_play_ai(expanded: i32, num_players: i32, advanced: bool, seed: u32, factor: f64) -> GameResult {
    let _guard = C_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut logs = vec![0i32; NP * LOG_CAP];
    let mut sizes = [0i32; NP];
    let mut vp = [0i32; NP];
    let mut winner = [0i32; NP];
    let mut buf = vec![0u8; 1 << 16];
    // SAFETY: buffers are sized as the C harness expects (LOG_CAP per player,
    // MAX_PLAYER entries), and calls are serialized by C_LOCK.
    let (round, digest) = unsafe {
        let round = rftg_c_play_ai(
            expanded,
            num_players,
            advanced as i32,
            seed,
            factor,
            logs.as_mut_ptr(),
            LOG_CAP as i32,
            sizes.as_mut_ptr(),
            vp.as_mut_ptr(),
            winner.as_mut_ptr(),
        );
        let n = rftg_c_digest(buf.as_mut_ptr() as *mut c_char, buf.len() as i32);
        (round, String::from_utf8_lossy(&buf[..n as usize]).into_owned())
    };
    let np = num_players as usize;
    GameResult {
        logs: (0..np).map(|i| logs[i * LOG_CAP..i * LOG_CAP + sizes[i] as usize].to_vec()).collect(),
        vp: vp[..np].to_vec(),
        winner: winner[..np].to_vec(),
        round,
        digest,
    }
}

/// Canonical digest of a Rust game state (same format as the C harness).
pub fn digest(g: &Game) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let _ = writeln!(s, "round={} vp_pool={} over={}", g.round, g.vp_pool, g.game_over);
    for i in 0..g.num_players as usize {
        let p = &g.p[i];
        let _ = writeln!(
            s,
            "p{} vp={} goal_vp={} end_vp={} prestige={} winner={}",
            i, p.vp, p.goal_vp, p.end_vp, p.prestige, p.winner
        );
    }
    for i in 0..g.deck_size as usize {
        let c = &g.deck[i];
        let _ = writeln!(s, "c{} {} {} {} {} {}", i, c.owner, c.where_, c.num_goods, c.covering, c.order);
    }
    s
}

/// A controller that only replays pre-recorded choice logs.
pub struct ReplayOnly;

impl Control for ReplayOnly {
    fn make_choice(
        &mut self,
        g: &mut Game,
        who: i32,
        type_: i32,
        _list: &mut [i32],
        _nl: Option<&mut i32>,
        _special: &mut [i32],
        _ns: Option<&mut i32>,
        _arg1: i32,
        _arg2: i32,
        _arg3: i32,
    ) {
        panic!("replay ran out of log entries: player {who}, choice type {type_}, round {}", g.round);
    }
}

/// Replay C choice logs through the Rust engine.
pub fn rust_replay(expanded: i32, num_players: i32, advanced: bool, seed: u32, logs: &[Vec<i32>]) -> GameResult {
    let mut g = Game::new(num_players, expanded, advanced, seed);
    for (i, l) in logs.iter().enumerate() {
        g.set_log(i, l);
    }
    let mut ctl = ReplayOnly;
    play_game(&mut g, &mut ctl);
    result_of(&g)
}

/// Run a full game with the given controller.
pub fn play_game(g: &mut Game, ctl: &mut dyn Control) {
    init_game(g);
    g.session_id = -2;
    begin_game(g, ctl);
    while game_round(g, ctl) != 0 {}
    score_game(g, ctl);
    declare_winner(g, ctl);
}

/// Extract a [`GameResult`] from a finished Rust game.
pub fn result_of(g: &Game) -> GameResult {
    let np = g.num_players as usize;
    // Players may have been rotated: report by original seat ("Player k").
    let mut seat = vec![0usize; np];
    for i in 0..np {
        let k: usize = g.names[i].trim_start_matches("Player ").parse().unwrap_or(i);
        seat[k] = i;
    }
    GameResult {
        logs: (0..np).map(|k| g.logs[seat[k]].as_slice()[..g.p[seat[k]].choice_size as usize].to_vec()).collect(),
        vp: (0..np).map(|k| g.p[seat[k]].end_vp).collect(),
        winner: (0..np).map(|k| g.p[seat[k]].winner).collect(),
        round: g.round,
        digest: digest(g),
    }
}

/// Play one AI game with the Rust port (fresh AI state, nets from the
/// original source tree).
pub fn rust_play_ai(expanded: i32, num_players: i32, advanced: bool, seed: u32, factor: f64) -> GameResult {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/network"));
    let mut ai = rftg_ai::Ai::new(rftg_ai::NetConfig { dirs: vec![dir], save_dir: None });
    rust_play_ai_with(&mut ai, expanded, num_players, advanced, seed, factor)
}

/// Play one AI game with the Rust port using an existing AI.
pub fn rust_play_ai_with(
    ai: &mut rftg_ai::Ai,
    expanded: i32,
    num_players: i32,
    advanced: bool,
    seed: u32,
    factor: f64,
) -> GameResult {
    let mut g = Game::new(num_players, expanded, advanced, seed);
    for i in 0..num_players {
        rftg_ai::ai::ai_initialize(ai, &mut g, i, factor);
    }
    play_game(&mut g, ai);
    for i in 0..num_players {
        ai.game_over(&mut g, i);
    }
    result_of(&g)
}
