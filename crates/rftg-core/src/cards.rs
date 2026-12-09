//! Card designs and campaign definitions (port of the parsers in `init.c`).
//!
//! The card library is global and immutable once loaded, mirroring the C
//! `library[]` array. It is embedded in the binary (`data/cards.txt`) and may
//! be replaced by calling [`init_library`] before first use.

use std::sync::OnceLock;

use crate::consts::*;
use crate::error::DataError;

/// A single card power.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Power {
    /// Phase the power is used in.
    pub phase: i32,
    /// Power's effect code (bitmask, meaning depends on phase).
    pub code: u64,
    /// Power's value.
    pub value: i32,
    /// Number of times power may be used.
    pub times: i32,
}

/// A special VP bonus (6-cost developments).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VpBonus {
    pub point: i32,
    pub type_: u64,
    pub name: String,
}

/// A card design.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Design {
    pub name: String,
    pub index: i32,
    pub type_: i32,
    pub cost: i32,
    pub vp: i32,
    pub expand: [i32; MAX_EXPANSION as usize],
    pub good_type: i32,
    pub flags: u32,
    pub dup: i32,
    pub powers: Vec<Power>,
    pub bonuses: Vec<VpBonus>,
}

impl Design {
    #[inline]
    pub fn num_power(&self) -> usize {
        self.powers.len()
    }
    #[inline]
    pub fn num_vp_bonus(&self) -> usize {
        self.bonuses.len()
    }
}

/// A campaign definition.
#[derive(Clone, Debug)]
pub struct Campaign {
    pub expanded: i32,
    pub min_num_players: i32,
    pub max_num_players: i32,
    pub advanced: i32,
    pub goal_disabled: i32,
    pub takeover_disabled: i32,
    pub name: String,
    pub desc: String,
    /// Set-aside card order, per player. `None` means a random card.
    pub order: [Vec<Option<u16>>; MAX_PLAYER as usize],
    pub flags: i32,
    pub goal: Vec<i32>,
}

impl Campaign {
    pub fn size(&self, who: usize) -> i32 {
        self.order[who].len() as i32
    }
}

pub const FLAG_NAME: &[&str] = &[
    "MILITARY", "WINDFALL", "START", "START_RED", "START_BLUE", "PROMO", "REBEL", "UPLIFT",
    "ALIEN", "TERRAFORMING", "IMPERIUM", "CHROMO", "PRESTIGE", "STARTHAND_3", "START_SAVE",
    "DISCARD_TO_12", "GAME_END_14", "TAKE_DISCARDS", "SELECT_LAST", "EXTRA_SURVEY", "NO_PRODUCE",
    "DISCARD_PRODUCE", "XENO", "ANTI_XENO",
];

pub const GOOD_NAME: &[&str] = &["", "ANY", "NOVELTY", "RARE", "GENE", "ALIEN"];

pub const CAMP_FLAGS: &[&str] = &["DRAW_EXTRA", "DRAW_FOUR"];

pub const POWER_NAME: [&[&str]; 6] = [
    &[],
    &["DRAW", "KEEP", "DISCARD_ANY", "DISCARD_PRESTIGE", "ORB_MOVEMENT", "PER_REBEL_MILITARY"],
    &[
        "DRAW", "REDUCE", "DRAW_AFTER", "EXPLORE", "DISCARD_REDUCE", "SAVE_COST", "PRESTIGE",
        "PRESTIGE_REBEL", "PRESTIGE_SIX", "CONSUME_RARE",
    ],
    &[
        "REDUCE", "NOVELTY", "RARE", "GENE", "ALIEN", "DISCARD", "REDUCE_ZERO", "MILITARY_HAND",
        "EXTRA_MILITARY", "AGAINST_REBEL", "AGAINST_CHROMO", "PER_MILITARY", "PER_CHROMO",
        "IF_IMPERIUM", "PAY_MILITARY", "PAY_DISCOUNT", "PAY_PRESTIGE", "CONQUER_SETTLE",
        "NO_TAKEOVER", "DRAW_AFTER", "EXPLORE_AFTER", "PRESTIGE", "PRESTIGE_REBEL", "SAVE_COST",
        "PLACE_TWO", "PLACE_MILITARY", "PLACE_LEFTOVER", "PLACE_ZERO", "CONSUME_RARE",
        "CONSUME_GENE", "CONSUME_ALIEN", "CONSUME_PRESTIGE", "AUTO_PRODUCE", "PRODUCE_PRESTIGE",
        "TAKEOVER_REBEL", "TAKEOVER_IMPERIUM", "TAKEOVER_MILITARY", "TAKEOVER_PRESTIGE", "DESTROY",
        "TAKEOVER_DEFENSE", "PREVENT_TAKEOVER", "UPGRADE_WORLD", "FLIP_ZERO", "XENO",
        "XENO_DEFENSE", "DISCARD_HAND", "PER_IMPERIUM", "PER_REBEL_MILITARY", "PER_PEACEFUL",
        "CONSUME_NOVELTY", "CONSUME_ANY",
    ],
    &[
        "TRADE_ANY", "TRADE_NOVELTY", "TRADE_RARE", "TRADE_GENE", "TRADE_ALIEN", "TRADE_THIS",
        "TRADE_BONUS_CHROMO", "NO_TRADE", "TRADE_ACTION", "TRADE_NO_BONUS", "CONSUME_ANY",
        "CONSUME_NOVELTY", "CONSUME_RARE", "CONSUME_GENE", "CONSUME_ALIEN", "CONSUME_THIS",
        "CONSUME_TWO", "CONSUME_3_DIFF", "CONSUME_N_DIFF", "CONSUME_ALL", "CONSUME_PRESTIGE",
        "GET_CARD", "GET_2_CARD", "GET_3_CARD", "GET_VP", "GET_PRESTIGE", "DRAW", "DRAW_LUCKY",
        "DISCARD_HAND", "ANTE_CARD", "VP",
    ],
    &[
        "PRODUCE", "WINDFALL_ANY", "WINDFALL_NOVELTY", "WINDFALL_RARE", "WINDFALL_GENE",
        "WINDFALL_ALIEN", "NOT_THIS", "DISCARD", "DRAW", "DRAW_IF", "PRESTIGE_IF",
        "DRAW_EACH_NOVELTY", "DRAW_EACH_RARE", "DRAW_EACH_GENE", "DRAW_EACH_ALIEN",
        "DRAW_WORLD_GENE", "DRAW_MOST_PRODUCED", "DRAW_DIFFERENT", "DRAW_MOST_NOVELTY",
        "DRAW_MOST_RARE", "DRAW_MOST_GENE", "PRESTIGE_MOST_CHROMO", "DRAW_MILITARY", "DRAW_REBEL",
        "DRAW_REBEL_MILITARY", "DRAW_IMPERIUM", "DRAW_CHROMO", "DRAW_5_DEV", "TAKE_SAVED",
        "SHIFT_RARE", "REPAIR", "DRAW_EVERY_TWO", "DRAW_WORLD_RARE", "DRAW_XENO_MILITARY",
        "DRAW_TWO_MILITARY",
    ],
];

pub const VP_NAME: &[&str] = &[
    "NOVELTY_PRODUCTION", "RARE_PRODUCTION", "GENE_PRODUCTION", "ALIEN_PRODUCTION",
    "NOVELTY_WINDFALL", "RARE_WINDFALL", "GENE_WINDFALL", "ALIEN_WINDFALL", "DEVEL_EXPLORE",
    "WORLD_EXPLORE", "DEVEL_TRADE", "WORLD_TRADE", "DEVEL_CONSUME", "WORLD_CONSUME", "SIX_DEVEL",
    "DEVEL", "WORLD", "NONMILITARY_WORLD", "NONMILITARY_TRADE", "REBEL_FLAG", "ALIEN_FLAG",
    "TERRAFORMING_FLAG", "UPLIFT_FLAG", "IMPERIUM_FLAG", "CHROMO_FLAG", "MILITARY",
    "TOTAL_MILITARY", "NEGATIVE_MILITARY", "REBEL_MILITARY", "THREE_VP", "KIND_GOOD", "PRESTIGE",
    "ALIEN_TECHNOLOGY", "ALIEN_SCIENCE", "ALIEN_UPLIFT", "NAME", "ANTI_XENO_FLAG",
    "ANTI_XENO_WORLD", "ANTI_XENO_DEVEL", "XENO_MILITARY",
];

/// Expansions each expansion's card counts carry forward to.
const SUCC_IN_ARC: [&[usize]; MAX_EXPANSION as usize] =
    [&[0, 1, 2, 3, 4, 5, 6], &[1, 2, 3], &[2, 3, 6], &[3], &[4], &[5], &[]];

/// C `strtol(s, NULL, 0)` restricted to what the data files use: optional
/// sign, decimal digits, stopping at the first non-digit. Returns 0 if none.
pub(crate) fn strtol(s: &str) -> i64 {
    let s = s.trim_start();
    let (neg, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let mut v: i64 = 0;
    for b in rest.bytes() {
        if b.is_ascii_digit() {
            v = v * 10 + (b - b'0') as i64;
        } else {
            break;
        }
    }
    if neg { -v } else { v }
}

/// Minimal reimplementation of C `strtok` semantics over a string.
pub(crate) struct Strtok<'a> {
    rest: &'a str,
}

impl<'a> Strtok<'a> {
    pub(crate) fn new(s: &'a str) -> Self {
        Strtok { rest: s }
    }
    pub(crate) fn next(&mut self, delims: &str) -> Option<&'a str> {
        let s = self.rest.trim_start_matches(|c| delims.contains(c));
        if s.is_empty() {
            self.rest = s;
            return None;
        }
        match s.find(|c| delims.contains(c)) {
            Some(i) => {
                self.rest = &s[i + 1..];
                Some(&s[..i])
            }
            None => {
                self.rest = "";
                Some(s)
            }
        }
    }
}

fn lookup_power(name: &str, phase: usize, line: usize) -> Result<u64, DataError> {
    POWER_NAME
        .get(phase)
        .and_then(|names| names.iter().position(|n| *n == name))
        .map(|i| 1u64 << i)
        .ok_or_else(|| DataError::new(line, format!("No power named '{name}'")))
}

/// Parse a `cards.txt` file.
pub fn parse_cards(text: &str) -> Result<Vec<Design>, DataError> {
    let mut lib: Vec<Design> = Vec::new();
    for (lineno, raw) in text.lines().enumerate() {
        let line = lineno + 1;
        let buf = raw.trim_end_matches('\r');
        if buf.is_empty() || buf.starts_with('#') {
            continue;
        }
        let kind = buf.as_bytes()[0];
        let body = buf.get(2..).unwrap_or("");
        if kind == b'N' {
            if lib.len() == AVAILABLE_DESIGN as usize {
                return Err(DataError::new(line, "Maximum number of design slots reached"));
            }
            let index = lib.len() as i32;
            lib.push(Design { name: body.to_string(), index, ..Default::default() });
            continue;
        }
        let d = match lib.last_mut() {
            Some(d) => d,
            None => {
                if matches!(kind, b'T' | b'E' | b'F' | b'G' | b'P' | b'V') {
                    return Err(DataError::new(line, "card data before first N: line"));
                }
                continue;
            }
        };
        match kind {
            b'T' => {
                let mut t = Strtok::new(body);
                d.type_ = strtol(t.next(":").unwrap_or("")) as i8 as i32;
                d.cost = strtol(t.next(":").unwrap_or("")) as i8 as i32;
                d.vp = strtol(t.next(":").unwrap_or("")) as i8 as i32;
            }
            b'E' => {
                let mut t = Strtok::new(body);
                let mut ptr = t.next(":");
                while let Some(p) = ptr {
                    let exp = strtol(p) as i8 as i64;
                    let x = t.next("@").map(|s| strtol(s) as i8 as i32).unwrap_or(0);
                    let succ = usize::try_from(exp)
                        .ok()
                        .and_then(|e| SUCC_IN_ARC.get(e))
                        .ok_or_else(|| DataError::new(line, format!("bad expansion {exp}")))?;
                    for &s in succ.iter() {
                        d.expand[s] += x;
                    }
                    ptr = t.next(":");
                }
            }
            b'F' => {
                let mut t = Strtok::new(body);
                while let Some(p) = t.next(" |") {
                    let i = FLAG_NAME
                        .iter()
                        .position(|n| *n == p)
                        .ok_or_else(|| DataError::new(line, format!("Unknown flag '{p}'")))?;
                    d.flags |= 1u32 << i;
                }
            }
            b'G' => {
                let i = GOOD_NAME
                    .iter()
                    .position(|n| *n == body)
                    .ok_or_else(|| DataError::new(line, format!("No good name '{body}'")))?;
                d.good_type = i as i32;
            }
            b'P' => {
                if d.powers.len() >= MAX_POWER as usize {
                    return Err(DataError::new(line, "too many powers"));
                }
                let mut t = Strtok::new(body);
                let phase = strtol(t.next(":").unwrap_or("")) as i32;
                let mut code = 0u64;
                let mut ptr = "";
                while let Some(p) = t.next("|: ") {
                    ptr = p;
                    let c = p.as_bytes()[0];
                    if c.is_ascii_digit() || c == b'-' {
                        break;
                    }
                    code |= lookup_power(p, phase as usize, line)?;
                    ptr = "";
                }
                let value = strtol(ptr) as i8 as i32;
                let times = strtol(t.next(":").unwrap_or("")) as i8 as i32;
                d.powers.push(Power { phase, code, value, times });
            }
            b'V' => {
                if d.bonuses.len() >= MAX_VP_BONUS as usize {
                    return Err(DataError::new(line, "too many VP bonuses"));
                }
                let mut t = Strtok::new(body);
                let point = strtol(t.next(":").unwrap_or("")) as i8 as i32;
                let tname = t.next(":").unwrap_or("");
                let i = VP_NAME
                    .iter()
                    .position(|n| *n == tname)
                    .ok_or_else(|| DataError::new(line, format!("No VP type '{tname}'")))?;
                let name = t.next(":").unwrap_or("").to_string();
                d.bonuses.push(VpBonus { point, type_: i as u64, name });
            }
            _ => {}
        }
    }
    for d in lib.iter_mut() {
        if d.type_ == TYPE_WORLD && d.flags & FLAG_MILITARY == 0 {
            d.flags |= FLAG_PEACEFUL;
        }
    }
    Ok(lib)
}

/// Parse a `campaign.txt` file against a card library.
pub fn parse_campaigns(text: &str, lib: &[Design]) -> Result<Vec<Campaign>, DataError> {
    let mut out: Vec<Campaign> = Vec::new();
    let mut who = 0usize;
    for (lineno, raw) in text.lines().enumerate() {
        let line = lineno + 1;
        let buf = raw.trim_end_matches('\r');
        if buf.is_empty() || buf.starts_with('#') {
            continue;
        }
        let kind = buf.as_bytes()[0];
        let body = buf.get(2..).unwrap_or("");
        if kind == b'N' {
            out.push(Campaign {
                expanded: 0,
                min_num_players: 0,
                max_num_players: 0,
                advanced: 0,
                goal_disabled: 0,
                takeover_disabled: 0,
                name: body.to_string(),
                desc: String::new(),
                order: Default::default(),
                flags: 0,
                goal: Vec::new(),
            });
            who = 0;
            continue;
        }
        let Some(a) = out.last_mut() else { continue };
        match kind {
            b'O' => {
                let mut t = Strtok::new(body);
                a.expanded = strtol(t.next(":").unwrap_or("")) as i32;
                let np = t.next(":").unwrap_or("");
                a.min_num_players = strtol(np) as i32;
                a.max_num_players = if np.as_bytes().get(1) == Some(&b'-') {
                    strtol(&np[2..]) as i32
                } else {
                    a.min_num_players
                };
                a.advanced = strtol(t.next(":").unwrap_or("")) as i32;
                a.goal_disabled = strtol(t.next(":").unwrap_or("")) as i32;
                a.takeover_disabled = strtol(t.next(":").unwrap_or("")) as i32;
            }
            b'D' => {
                if !a.desc.is_empty() {
                    a.desc.push('\n');
                }
                a.desc.push_str(body);
            }
            b'F' => {
                let mut t = Strtok::new(body);
                while let Some(p) = t.next(" |") {
                    let i = CAMP_FLAGS
                        .iter()
                        .position(|n| *n == p)
                        .ok_or_else(|| DataError::new(line, format!("Unknown flag '{p}'")))?;
                    a.flags |= 1 << i;
                }
            }
            b'C' => {
                if body == "---" {
                    who += 1;
                    continue;
                }
                if who >= MAX_PLAYER as usize {
                    return Err(DataError::new(line, "too many campaign players"));
                }
                if body == "RANDOM" {
                    a.order[who].push(None);
                    continue;
                }
                let exp = a.expanded as usize;
                let i = lib
                    .iter()
                    .position(|d| d.name == body && d.expand.get(exp).copied().unwrap_or(0) != 0)
                    .ok_or_else(|| DataError::new(line, format!("Could not find card {body}")))?;
                a.order[who].push(Some(i as u16));
            }
            b'G' => {
                let i = GOAL_NAME
                    .iter()
                    .position(|n| *n == body)
                    .ok_or_else(|| DataError::new(line, format!("Could not find goal {body}")))?;
                a.goal.push(i as i32);
            }
            _ => {}
        }
    }
    Ok(out)
}

/// The embedded default card list.
pub const DEFAULT_CARDS: &str = include_str!("../data/cards.txt");
/// The embedded default campaign list.
pub const DEFAULT_CAMPAIGNS: &str = include_str!("../data/campaign.txt");

/// Loaded card + campaign data.
#[derive(Debug)]
pub struct Library {
    pub designs: Vec<Design>,
    pub campaigns: Vec<Campaign>,
}

impl Library {
    pub fn parse(cards: &str, campaigns: &str) -> Result<Self, DataError> {
        let designs = parse_cards(cards)?;
        let campaigns = parse_campaigns(campaigns, &designs)?;
        Ok(Library { designs, campaigns })
    }

    pub fn find_campaign(&self, name: &str) -> Option<usize> {
        self.campaigns.iter().position(|c| c.name == name)
    }

    pub fn find_design(&self, name: &str) -> Option<usize> {
        self.designs.iter().position(|d| d.name == name)
    }
}

static LIBRARY: OnceLock<Library> = OnceLock::new();

/// Install a custom library. Must be called before the first call to
/// [`library`]. Returns an error if the library was already initialized.
pub fn init_library(lib: Library) -> Result<(), Library> {
    LIBRARY.set(lib)
}

/// The global card library (embedded data unless [`init_library`] was called).
#[inline]
pub fn library() -> &'static Library {
    LIBRARY.get_or_init(|| {
        Library::parse(DEFAULT_CARDS, DEFAULT_CAMPAIGNS).expect("embedded card data is valid")
    })
}

/// Look up a design by index.
#[inline]
pub fn design(idx: usize) -> &'static Design {
    &library().designs[idx]
}

/// Number of designs in the library.
#[inline]
pub fn num_design() -> usize {
    library().designs.len()
}

pub const GOAL_NAME: [&str; MAX_GOAL as usize] = [
    "Galactic Standard of Living",
    "System Diversity",
    "Overlord Discoveries",
    "Budget Surplus",
    "Innovation Leader",
    "Galactic Status",
    "Uplift Knowledge",
    "Galactic Riches",
    "Expansion Leader",
    "Peace/War Leader",
    "Galactic Standing",
    "Military Influence",
    "Greatest Military",
    "Largest Industry",
    "Greatest Infrastructure",
    "Production Leader",
    "Research Leader",
    "Propaganda Edge",
    "Galactic Prestige",
    "Prosperity Lead",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_cards_parse() {
        let lib = library();
        assert_eq!(lib.designs.len(), MAX_DESIGN as usize);
        assert!(lib.campaigns.len() >= 36);
        let n_powers: usize = lib.designs.iter().map(|d| d.powers.len()).sum();
        let n_bonus: usize = lib.designs.iter().map(|d| d.bonuses.len()).sum();
        assert_eq!(n_powers, 499);
        assert_eq!(n_bonus, 133);
    }

    #[test]
    fn strtok_semantics() {
        let mut t = Strtok::new("0:1@2:-1");
        assert_eq!(t.next(":"), Some("0"));
        assert_eq!(t.next("@"), Some("1"));
        assert_eq!(t.next(":"), Some("2"));
        assert_eq!(t.next("@"), Some("-1"));
        assert_eq!(t.next(":"), None);
    }
}
