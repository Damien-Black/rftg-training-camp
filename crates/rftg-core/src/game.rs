//! Game state (port of the `card`, `player` and `game` structs of `rftg.h`).
//!
//! The state is plain data: card designs are referenced by index into the
//! global [`library`](crate::cards::library), and player controllers live
//! outside the game (see [`Control`](crate::control::Control)). This makes
//! copying a game for simulation cheap and allocation-free.

use smallvec::SmallVec;

use crate::cards::{design, library, Campaign, Design};
use crate::consts::*;

pub const NP: usize = MAX_PLAYER as usize;
pub const ND: usize = MAX_DECK as usize;
pub const NG: usize = MAX_GOAL as usize;
pub const NW: usize = MAX_WHERE as usize;

/// One physical card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub owner: i8,
    pub where_: i8,
    pub start_owner: i8,
    pub start_where: i8,
    pub misc: i32,
    /// Design index into the global library.
    pub d: u16,
    pub covering: i16,
    pub num_goods: i8,
    pub order: i8,
    pub next: i16,
    pub start_next: i16,
}

impl Default for Card {
    fn default() -> Self {
        Card {
            owner: 0,
            where_: 0,
            start_owner: 0,
            start_where: 0,
            misc: 0,
            d: 0,
            covering: 0,
            num_goods: 0,
            order: 0,
            next: 0,
            start_next: 0,
        }
    }
}

impl Card {
    /// The card's design.
    #[inline]
    pub fn d(&self) -> &'static Design {
        design(self.d as usize)
    }
}

/// Per-player state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Player {
    pub ai: i32,
    pub action: [i32; 2],
    pub prev_action: [i32; 2],
    pub prestige_action_used: i32,
    pub phase_bonus_used: i32,
    pub start: i32,
    pub head: [i32; NW],
    pub start_head: [i32; NW],
    pub placing: i32,
    pub bonus_military: i32,
    pub bonus_military_xeno: i32,
    pub bonus_reduce: i32,
    pub hand_military_spent: i32,
    pub military_spent: i32,
    pub end_discard: i32,
    pub goal_claimed: [i8; NG],
    pub goal_progress: [i8; NG],
    pub prestige: i32,
    pub prestige_turn: i32,
    pub vp: i32,
    pub goal_vp: i32,
    pub end_vp: i32,
    pub winner: i32,
    pub fake_hand: i32,
    pub fake_discards: i32,
    pub drawn_round: i32,
    pub skip_develop: i32,
    pub skip_settle: i32,
    pub low_hand: i32,
    pub table_order: i32,
    pub phase_cards: i32,
    pub phase_vp: i32,
    pub phase_prestige: i32,
    /// Size of the choice log (absolute index of the end).
    pub choice_size: i32,
    /// Read position in the choice log (absolute index).
    pub choice_pos: i32,
    /// Last write position for log.
    pub choice_unread_pos: i32,
}

/// A player's choice log.
///
/// Entries are stored at absolute positions `base..base+data.len()`. A
/// simulated copy of a game starts with an empty log whose `base` equals the
/// original's size, so copies never duplicate the (possibly long) history.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChoiceLog {
    pub base: i32,
    pub data: SmallVec<[i32; 48]>,
}

impl ChoiceLog {
    /// An empty log positioned at absolute index `base`.
    #[inline]
    pub fn empty_at(base: i32) -> Self {
        ChoiceLog { base, data: SmallVec::new() }
    }

    /// Entry at absolute position `pos`.
    #[inline]
    pub fn get(&self, pos: i32) -> i32 {
        self.data[(pos - self.base) as usize]
    }

    /// Truncate the log to absolute size `size` (writes go at `size`).
    #[inline]
    pub fn truncate(&mut self, size: i32) {
        let rel = (size - self.base).max(0) as usize;
        self.data.truncate(rel);
    }

    /// The full log as a slice, if it starts at position 0.
    pub fn as_slice(&self) -> &[i32] {
        &self.data
    }
}

/// Campaign progress (card indices dealt to each player).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampaignStatus {
    pub index: [[i32; ND]; NP],
    pub pos: [i32; NP],
    pub size: [i32; NP],
}

impl Default for CampaignStatus {
    fn default() -> Self {
        CampaignStatus { index: [[0; ND]; NP], pos: [0; NP], size: [0; NP] }
    }
}

/// Complete game state.
#[derive(Clone, Debug)]
pub struct Game {
    /// Campaign in use (index into the campaign library).
    pub camp: Option<usize>,
    pub camp_status: Option<Box<CampaignStatus>>,
    pub session_id: i32,
    pub random_seed: u32,
    pub start_seed: u32,
    pub simulation: i32,
    pub debug_game: i32,
    pub debug_rotate: i32,
    pub sim_who: i32,
    pub human_name: Option<Name>,
    /// Player names (inline, so copying a game never allocates).
    pub names: [Name; NP],
    pub p: [Player; NP],
    /// Choice logs, one per player.
    pub logs: [ChoiceLog; NP],
    pub num_players: i32,
    pub advanced: i32,
    pub expanded: i32,
    pub goal_disabled: i32,
    pub takeover_disabled: i32,
    pub promo: i32,
    pub deck_size: i32,
    pub deck: [Card; ND],
    pub vp_pool: i32,
    pub goal_active: [i32; NG],
    pub goal_avail: [i32; NG],
    pub goal_most: [i32; NG],
    pub num_takeover: i32,
    pub takeover_target: [i32; MAX_TAKEOVER as usize],
    pub takeover_who: [i32; MAX_TAKEOVER as usize],
    pub takeover_power: [i32; MAX_TAKEOVER as usize],
    pub takeover_defeated: [i32; MAX_TAKEOVER as usize],
    pub oort_kind: i32,
    pub best_oort_kind: i32,
    pub action_selected: [i32; MAX_ACTION as usize],
    pub cur_action: i32,
    pub turn: i32,
    pub round: i32,
    pub game_over: i32,
}

impl Default for Game {
    /// A zero-initialized game, like a C global `game` struct.
    fn default() -> Self {
        Game {
            camp: None,
            camp_status: None,
            session_id: 0,
            random_seed: 0,
            start_seed: 0,
            simulation: 0,
            debug_game: 0,
            debug_rotate: 0,
            sim_who: 0,
            human_name: None,
            names: [Name::default(); NP],
            p: [Player::default(); NP],
            logs: Default::default(),
            num_players: 0,
            advanced: 0,
            expanded: 0,
            goal_disabled: 0,
            takeover_disabled: 0,
            promo: 0,
            deck_size: 0,
            deck: [Card::default(); ND],
            vp_pool: 0,
            goal_active: [0; NG],
            goal_avail: [0; NG],
            goal_most: [0; NG],
            num_takeover: 0,
            takeover_target: [0; MAX_TAKEOVER as usize],
            takeover_who: [0; MAX_TAKEOVER as usize],
            takeover_power: [0; MAX_TAKEOVER as usize],
            takeover_defeated: [0; MAX_TAKEOVER as usize],
            oort_kind: 0,
            best_oort_kind: 0,
            action_selected: [0; MAX_ACTION as usize],
            cur_action: 0,
            turn: 0,
            round: 0,
            game_over: 0,
        }
    }
}

impl Game {
    /// A new game with the given setup (before `init_game`).
    pub fn new(num_players: i32, expanded: i32, advanced: bool, seed: u32) -> Self {
        let mut g = Game {
            num_players,
            expanded,
            advanced: advanced as i32,
            random_seed: seed,
            ..Default::default()
        };
        for i in 0..NP {
            g.names[i] = Name::new(&format!("Player {i}"));
        }
        g
    }

    /// Copy of this game for simulation purposes: identical state except that
    /// the choice logs are empty (positioned at the original's end) and the
    /// campaign status is dropped (simulations never use it).
    ///
    /// This mirrors the C `memcpy` in `simulate_game`, which shared log
    /// buffers; sims only ever read entries they themselves wrote.
    #[inline]
    pub fn sim_copy(&self) -> Game {
        Game {
            camp: self.camp,
            camp_status: None,
            session_id: self.session_id,
            random_seed: self.random_seed,
            start_seed: self.start_seed,
            simulation: self.simulation,
            debug_game: self.debug_game,
            debug_rotate: self.debug_rotate,
            sim_who: self.sim_who,
            human_name: self.human_name,
            names: self.names,
            p: self.p,
            logs: std::array::from_fn(|i| ChoiceLog::empty_at(self.p[i].choice_size)),
            num_players: self.num_players,
            advanced: self.advanced,
            expanded: self.expanded,
            goal_disabled: self.goal_disabled,
            takeover_disabled: self.takeover_disabled,
            promo: self.promo,
            deck_size: self.deck_size,
            deck: self.deck,
            vp_pool: self.vp_pool,
            goal_active: self.goal_active,
            goal_avail: self.goal_avail,
            goal_most: self.goal_most,
            num_takeover: self.num_takeover,
            takeover_target: self.takeover_target,
            takeover_who: self.takeover_who,
            takeover_power: self.takeover_power,
            takeover_defeated: self.takeover_defeated,
            oort_kind: self.oort_kind,
            best_oort_kind: self.best_oort_kind,
            action_selected: self.action_selected,
            cur_action: self.cur_action,
            turn: self.turn,
            round: self.round,
            game_over: self.game_over,
        }
    }

    /// Overwrite `self` with a simulation copy of `orig`, reusing buffers.
    #[inline]
    pub fn sim_copy_from(&mut self, orig: &Game) {
        *self = orig.sim_copy();
    }

    /// The game's random number generator (`game_rand` in the C frontends).
    #[inline]
    pub fn rand(&mut self) -> i32 {
        simple_rand(&mut self.random_seed)
    }

    /// Card design of card `idx`.
    #[inline]
    pub fn d(&self, idx: i32) -> &'static Design {
        self.deck[idx as usize].d()
    }

    /// Campaign in use, if any.
    #[inline]
    pub fn campaign(&self) -> Option<&'static Campaign> {
        self.camp.map(|i| &library().campaigns[i])
    }

    /// Name of player `who`.
    #[inline]
    pub fn name(&self, who: i32) -> &str {
        &self.names[who as usize]
    }

    /// Append a choice record `[type, rv, nl, list.., ns, special..]` to a
    /// player's log (what every controller's `make_choice` does in C).
    pub fn log_choice(
        &mut self,
        who: i32,
        type_: i32,
        rv: i32,
        list: Option<&[i32]>,
        special: Option<&[i32]>,
    ) {
        let w = who as usize;
        let size = self.p[w].choice_size;
        let log = &mut self.logs[w];
        log.truncate(size);
        log.data.push(type_);
        log.data.push(rv);
        match list {
            Some(l) => {
                log.data.push(l.len() as i32);
                log.data.extend_from_slice(l);
            }
            None => log.data.push(0),
        }
        match special {
            Some(s) => {
                log.data.push(s.len() as i32);
                log.data.extend_from_slice(s);
            }
            None => log.data.push(0),
        }
        self.p[w].choice_size = log.base + log.data.len() as i32;
    }

    /// Replace a player's full choice log (e.g. when loading a save).
    pub fn set_log(&mut self, who: usize, data: &[i32]) {
        self.logs[who] = ChoiceLog { base: 0, data: SmallVec::from_slice(data) };
        self.p[who].choice_size = data.len() as i32;
        self.p[who].choice_pos = 0;
        self.p[who].choice_unread_pos = 0;
    }
}

/// A short inline string (player name), up to 47 bytes. `Copy`, so game
/// states stay plain data.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Name {
    len: u8,
    buf: [u8; 47],
}

impl Default for Name {
    fn default() -> Self {
        Name { len: 0, buf: [0; 47] }
    }
}

impl Name {
    /// Create a name, truncating at a character boundary if needed.
    pub fn new(s: &str) -> Self {
        let mut end = s.len().min(47);
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        let mut buf = [0u8; 47];
        buf[..end].copy_from_slice(&s.as_bytes()[..end]);
        Name { len: end as u8, buf }
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len as usize]).unwrap_or("")
    }
}

impl std::ops::Deref for Name {
    type Target = str;
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl std::fmt::Debug for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), f)
    }
}

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Return a random number using the given argument as a seed (C `simple_rand`).
#[inline]
pub fn simple_rand(seed: &mut u32) -> i32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*seed / 65536) % 32768) as i32
}

/// Information about each expansion (C `exp_info`).
#[derive(Clone, Copy, Debug)]
pub struct Expansion {
    pub name: &'static str,
    pub short_name: &'static str,
    pub display_order: i32,
    pub max_players: i32,
    pub has_goals: bool,
    pub has_takeovers: bool,
    pub has_prestige: bool,
    pub has_start_world_choice: bool,
}

pub const EXP_INFO: [Expansion; MAX_EXPANSION as usize] = [
    Expansion {
        name: "Base game only",
        short_name: "Base",
        display_order: 0,
        max_players: 4,
        has_goals: false,
        has_takeovers: false,
        has_prestige: false,
        has_start_world_choice: false,
    },
    Expansion {
        name: "The Gathering Storm",
        short_name: "TGS",
        display_order: 1,
        max_players: 5,
        has_goals: true,
        has_takeovers: false,
        has_prestige: false,
        has_start_world_choice: false,
    },
    Expansion {
        name: "Rebel vs Imperium",
        short_name: "RvI",
        display_order: 6,
        max_players: 6,
        has_goals: true,
        has_takeovers: true,
        has_prestige: false,
        has_start_world_choice: true,
    },
    Expansion {
        name: "The Brink of War",
        short_name: "BoW",
        display_order: 2,
        max_players: 6,
        has_goals: true,
        has_takeovers: true,
        has_prestige: true,
        has_start_world_choice: true,
    },
    Expansion {
        name: "Alien Artifacts",
        short_name: "AA",
        display_order: 3,
        max_players: 5,
        has_goals: false,
        has_takeovers: false,
        has_prestige: false,
        has_start_world_choice: true,
    },
    Expansion {
        name: "Xeno Invasion",
        short_name: "XI",
        display_order: 4,
        max_players: 5,
        has_goals: false,
        has_takeovers: false,
        has_prestige: false,
        has_start_world_choice: true,
    },
    Expansion {
        name: "Rebel vs Imperium only",
        short_name: "RvIo",
        display_order: 5,
        max_players: 5,
        has_goals: false,
        has_takeovers: true,
        has_prestige: false,
        has_start_world_choice: false,
    },
];

/// Expansion info for game `g`.
#[inline]
pub fn exp_info(g: &Game) -> &'static Expansion {
    &EXP_INFO[g.expanded as usize]
}

pub const PLAYER_LABELS: [&str; 5] =
    ["Two players", "Three players", "Four players", "Five players", "Six players"];

pub const LOCATION_NAMES: [&str; NW] =
    ["Deck", "Discard", "Hand", "Active", "Good", "Saved", "Aside", "Campaign"];

pub const GOOD_PRINTABLE: [&str; MAX_GOOD as usize] =
    ["", "Any", "Novelty", "Rare", "Genes", "Alien"];

pub const SEARCH_NAME: [&str; MAX_SEARCH as usize] = [
    "development providing +1 or +2 Military",
    "military windfall with 1 or 2 defense",
    "peaceful windfall with 1 or 2 cost",
    "world with Chromosome symbol",
    "world producing or coming with Alien good",
    "card consuming two or more goods",
    "military world with 5 or more defense",
    "6-cost development giving ? VPs",
    "card with takeover power",
];

pub const ACTNAME: [&str; (MAX_ACTION * 2 - 1) as usize] = [
    "Search",
    "Explore +5",
    "Explore +1,+1",
    "Develop",
    "Develop",
    "Settle",
    "Settle",
    "Consume-Trade",
    "Consume-x2",
    "Produce",
    "Prestige Explore +5",
    "Prestige Explore +1,+1",
    "Prestige Develop",
    "Prestige Develop",
    "Prestige Settle",
    "Prestige Settle",
    "Prestige Consume-Trade",
    "Prestige Consume-x2",
    "Prestige Produce",
];

pub const PLAIN_ACTNAME: [&str; (MAX_ACTION + 1) as usize] = [
    "Search",
    "Explore",
    "Explore",
    "Develop",
    "Second develop",
    "Settle",
    "Second settle",
    "Consume",
    "Consume",
    "Produce",
    "End of round",
];

/// `PLURAL(x)` macro.
#[inline]
pub fn plural(x: i32) -> &'static str {
    if x == 1 { "" } else { "s" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lcg_matches_c() {
        // Values from the C implementation: seed 1.
        let mut s = 1u32;
        let a = simple_rand(&mut s);
        assert_eq!(s, 1u32.wrapping_mul(1664525).wrapping_add(1013904223));
        assert_eq!(a, ((s / 65536) % 32768) as i32);
    }

    #[test]
    fn game_is_small() {
        // Sim copies should stay cheap.
        assert!(std::mem::size_of::<Game>() < 32 * 1024, "{}", std::mem::size_of::<Game>());
    }
}

#[cfg(test)]
mod size_tests {
    #[test]
    fn print_sizes() {
        println!(
            "Rust game {} card {} player {} log {}",
            std::mem::size_of::<super::Game>(),
            std::mem::size_of::<super::Card>(),
            std::mem::size_of::<super::Player>(),
            std::mem::size_of::<super::ChoiceLog>()
        );
    }
}
