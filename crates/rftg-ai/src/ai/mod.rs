//! The RFTG AI (port of `ai.c`).
//!
//! All C globals live in [`Ai`]. One `Ai` instance controls every AI seat of
//! a game (the C nets were global and shared by all seats, and the self-play
//! learner relies on that). Simulated games are always fully AI-controlled,
//! so AI functions pass `ai` itself as the engine's `ctl`.

use std::path::PathBuf;

use rustc_hash::FxHashMap;

pub(crate) use rftg_core::cards::{design, num_design, Power};
pub(crate) use rftg_core::consts::*;
pub(crate) use rftg_core::control::Control;
pub(crate) use rftg_core::engine::*;
pub(crate) use rftg_core::game::*;
pub(crate) use rftg_core::qsort::qsort;

pub(crate) use crate::net::Net;

pub mod choose_a;
pub mod choose_b;
pub mod choose_c;
pub mod core;
pub mod eval;
pub mod glue;
pub mod predict;

pub use self::core::*;
pub use choose_a::*;
pub use choose_b::*;
pub use choose_c::*;
pub use eval::*;
pub use glue::*;
pub use predict::*;

pub const EVAL_HIDDEN: i32 = 50;
pub const ROLE_HIDDEN: i32 = 50;
pub const ROLE_OUT: i32 = 7;
pub const ROLE_OUT_ADV: i32 = 23;
pub const ROLE_OUT_EXP3: i32 = 15;
pub const ROLE_OUT_ADV_EXP3: i32 = 76;
pub const COMPLETE_ROUND: i32 = 0;
pub const COMPLETE_CHECK: i32 = 1;
pub const COMPLETE_DEVSET: i32 = 2;
pub const LEADER_VP: i32 = 0;
pub const LEADER_PRESTIGE: i32 = 1;
pub const LEADER_BUILT: i32 = 2;
pub const LEADER_CARDS: i32 = 3;
pub const LEADER_GOODS: i32 = 4;
pub const MAX_LEADER: usize = 5;
pub const MAX_EXPLORE_SAMPLE: usize = 10;

/// C `quick_discard`.
#[derive(Clone, Copy, Debug, Default)]
pub struct QuickDiscard {
    pub which: i32,
    pub score: f64,
}

/// C `struct sample_score`.
#[derive(Clone, Debug)]
pub struct SampleScore {
    pub valid: i32,
    pub drawn: i32,
    pub keep: i32,
    pub discard_any: i32,
    pub score: f64,
    pub list: [i32; ND],
    pub discards: [i32; ND],
}

impl Default for SampleScore {
    fn default() -> Self {
        SampleScore {
            valid: 0,
            drawn: 0,
            keep: 0,
            discard_any: 0,
            score: 0.0,
            list: [0; ND],
            discards: [0; ND],
        }
    }
}

/// The AI's rating of one role choice (or advanced-game pair of roles),
/// averaged over the opponent action combinations it searched. The rating is
/// the `eval_game` score: win probability + 0.1 plus small tie-breakers (VP,
/// hand size, +0.2 for a won game). Filled only when
/// [`Ai::capture_role_scores`] is set; options pruned early by the search get
/// lower-bound ratings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoleScore {
    /// Chosen action(s); `actions[1]` is -1 except in the advanced game.
    pub actions: [i32; 2],
    pub score: f64,
}

/// C `action_prob`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ActionProb {
    pub prob: f64,
    pub choice: i32,
}

/// C `struct opponent_act`.
#[derive(Clone, Copy, Debug, Default)]
pub struct OpponentAct {
    pub act: [i32; NP],
    pub prob: f64,
}

/// C `struct legal_payment`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LegalPayment {
    pub chosen_special: i32,
    pub needed: i32,
}

/// Where to find network weight files.
#[derive(Clone, Debug, Default)]
pub struct NetConfig {
    /// Directories searched (in order) for `rftg.{eval,role}.*.net` files.
    pub dirs: Vec<PathBuf>,
    /// Directory nets are written to by `ai_shutdown` (training). `None`
    /// means "don't save".
    pub save_dir: Option<PathBuf>,
}

/// All AI state (the C globals of `ai.c`).
pub struct Ai {
    pub config: NetConfig,
    /// Learning rate factor given to `ai_initialize`.
    pub factor: f64,
    /// Print verbose learner statistics on shutdown.
    pub verbose: bool,

    pub num_computes: i32,
    pub eval: Net,
    pub role: Net,
    pub role_hit: i32,
    pub role_miss: i32,
    pub role_avg: f64,
    pub eval_cache_hit: i32,
    pub eval_cache_miss: i32,
    /// `discard_list[MAX_PLAYER][MAX_DECK]` (+1 slot for the -1 sentinel).
    pub discard_list: Vec<[QuickDiscard; ND + 1]>,
    pub adv_combo: [[i32; 2]; ROLE_OUT_ADV_EXP3 as usize],
    pub role_out: [i32; ROLE_OUT_EXP3 as usize],
    pub card_input: [i32; MAX_DESIGN as usize],
    pub num_c_input: i32,
    pub good_input: [i32; MAX_DESIGN as usize],
    pub num_g_input: i32,
    /// `eval_hash`: key -> score (C chained table keyed by the same u64).
    pub eval_hash: FxHashMap<u64, f64>,
    /// `opp_place_hash`: key -> score.
    pub opp_place_hash: FxHashMap<u64, f64>,
    pub explore_seen: Vec<SampleScore>,
    pub opponent_combos: Vec<OpponentAct>,
    pub opponent_combo_len: i32,
    pub opponent_combo_size: i32,
    pub payment_list: [LegalPayment; 100],
    pub num_legal_payment: i32,
    /// `static int loaded_p, loaded_e, loaded_a` in `ai_initialize`.
    pub loaded_p: i32,
    pub loaded_e: i32,
    pub loaded_a: i32,
    /// `static int saved` in `ai_shutdown`.
    pub saved: i32,
    /// Copy the per-role scores of the next action choice into
    /// `role_scores` (read-only: does not change any decision).
    pub capture_role_scores: bool,
    /// Scores captured by the last action choice (see `capture_role_scores`).
    pub role_scores: Vec<RoleScore>,
}

impl Default for Ai {
    fn default() -> Self {
        Self::new(NetConfig::default())
    }
}

impl Ai {
    pub fn new(config: NetConfig) -> Self {
        let a = |x| x;
        Ai {
            config,
            factor: 1.0,
            verbose: false,
            num_computes: 0,
            eval: Net::default(),
            role: Net::default(),
            role_hit: 0,
            role_miss: 0,
            role_avg: 0.0,
            eval_cache_hit: 0,
            eval_cache_miss: 0,
            discard_list: vec![[QuickDiscard::default(); ND + 1]; NP],
            adv_combo: [
                [ACT_EXPLORE_5_0, ACT_EXPLORE_1_1], [ACT_EXPLORE_5_0, ACT_DEVELOP],
                [ACT_EXPLORE_5_0, ACT_SETTLE], [ACT_EXPLORE_5_0, ACT_CONSUME_TRADE],
                [ACT_EXPLORE_5_0, ACT_CONSUME_X2], [ACT_EXPLORE_5_0, ACT_PRODUCE],
                [ACT_EXPLORE_1_1, ACT_DEVELOP], [ACT_EXPLORE_1_1, ACT_SETTLE],
                [ACT_EXPLORE_1_1, ACT_CONSUME_TRADE], [ACT_EXPLORE_1_1, ACT_CONSUME_X2],
                [ACT_EXPLORE_1_1, ACT_PRODUCE], [ACT_DEVELOP, ACT_DEVELOP2],
                [ACT_DEVELOP, ACT_SETTLE], [ACT_DEVELOP, ACT_CONSUME_TRADE],
                [ACT_DEVELOP, ACT_CONSUME_X2], [ACT_DEVELOP, ACT_PRODUCE],
                [ACT_SETTLE, ACT_SETTLE2], [ACT_SETTLE, ACT_CONSUME_TRADE],
                [ACT_SETTLE, ACT_CONSUME_X2], [ACT_SETTLE, ACT_PRODUCE],
                [ACT_CONSUME_TRADE, ACT_CONSUME_X2], [ACT_CONSUME_TRADE, ACT_PRODUCE],
                [ACT_CONSUME_X2, ACT_PRODUCE], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0],
                [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0],
                [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0],
                [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0],
                [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0],
                [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0],
            ],
            role_out: [
                ACT_EXPLORE_5_0, ACT_EXPLORE_1_1, ACT_DEVELOP, ACT_SETTLE, ACT_CONSUME_TRADE,
                ACT_CONSUME_X2, ACT_PRODUCE, ACT_SEARCH, a(ACT_PRESTIGE | ACT_EXPLORE_5_0),
                ACT_PRESTIGE | ACT_EXPLORE_1_1, ACT_PRESTIGE | ACT_DEVELOP,
                ACT_PRESTIGE | ACT_SETTLE, ACT_PRESTIGE | ACT_CONSUME_TRADE,
                ACT_PRESTIGE | ACT_CONSUME_X2, ACT_PRESTIGE | ACT_PRODUCE,
            ],
            card_input: [0; MAX_DESIGN as usize],
            num_c_input: 0,
            good_input: [0; MAX_DESIGN as usize],
            num_g_input: 0,
            eval_hash: FxHashMap::default(),
            opp_place_hash: FxHashMap::default(),
            explore_seen: vec![SampleScore::default(); MAX_EXPLORE_SAMPLE],
            opponent_combos: Vec::new(),
            opponent_combo_len: 0,
            opponent_combo_size: 0,
            payment_list: [LegalPayment::default(); 100],
            num_legal_payment: 0,
            loaded_p: 0,
            loaded_e: 0,
            loaded_a: 0,
            saved: 0,
            capture_role_scores: false,
            role_scores: Vec::new(),
        }
    }
}

impl Control for Ai {
    fn notify_rotation(&mut self, g: &mut Game, who: i32) {
        ai_notify_rotation(self, g, who);
    }

    fn make_choice(
        &mut self,
        g: &mut Game,
        who: i32,
        type_: i32,
        list: &mut [i32],
        nl: Option<&mut i32>,
        special: &mut [i32],
        ns: Option<&mut i32>,
        arg1: i32,
        arg2: i32,
        arg3: i32,
    ) {
        ai_make_choice(self, g, who, type_, list, nl, special, ns, arg1, arg2, arg3);
    }

    fn has_explore_sample(&self, _who: i32) -> bool {
        true
    }

    fn explore_sample(&mut self, g: &mut Game, who: i32, draw: i32, keep: i32, discard_any: i32) {
        ai_explore_sample(self, g, who, draw, keep, discard_any);
    }

    fn game_over(&mut self, g: &mut Game, who: i32) {
        ai_game_over(self, g, who);
    }

    fn shutdown(&mut self, g: &mut Game, who: i32) {
        ai_shutdown(self, g, who);
    }
}
