//! Coach mode: plain-English card text plus researched strategy notes,
//! shown in a modal when a card is right-clicked.
//!
//! Notes live in `crates/rftg-gui/data/coach/*.json` (one file per card set)
//! and are compiled into the binary. See `docs/coach/research-prompt.md` for
//! how they were produced.

pub mod power_text;
pub mod stats;

use std::collections::HashMap;
use std::sync::OnceLock;

use rftg_core::cards::{Design, library};
use serde::Deserialize;

/// Card sets with notes, in `cards.txt` order, with their embedded JSON.
const FILES: &[(&str, &str)] = &[
    ("promo", include_str!("../../data/coach/promo.json")),
    ("base", include_str!("../../data/coach/base.json")),
    (
        "gathering-storm",
        include_str!("../../data/coach/gathering-storm.json"),
    ),
    (
        "rebel-vs-imperium",
        include_str!("../../data/coach/rebel-vs-imperium.json"),
    ),
];

/// `cards.txt` section headers that start each card set.
const SET_HEADERS: &[(&str, &str)] = &[
    ("# Promo home worlds", "promo"),
    ("# Base game", "base"),
    ("# First expansion", "gathering-storm"),
    ("# Second expansion", "rebel-vs-imperium"),
    ("# Third expansion", "brink-of-war"),
    ("# Fourth expansion", "alien-artifacts"),
    ("# Fifth expansion", "xeno-invasion"),
];

/// Allowed `strategies` tags.
pub const STRATEGIES: &[&str] = &[
    "military",
    "produce-consume",
    "trade",
    "develop",
    "explore",
    "six-cost",
    "prestige",
    "alien",
    "rebel",
    "imperium",
    "uplift",
    "genes",
    "novelty",
    "rare",
    "start-world",
];

#[derive(Clone, Debug, Deserialize)]
pub struct CoachFile {
    pub set: String,
    pub cards: Vec<CoachNote>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoachNote {
    pub name: String,
    pub summary: String,
    #[serde(default)]
    pub strategies: Vec<String>,
    #[serde(default)]
    pub how_to_play: Vec<String>,
    #[serde(default)]
    pub combos: Vec<Combo>,
    #[serde(default)]
    pub synergies: Vec<String>,
    #[serde(default)]
    pub skip_when: Vec<String>,
    #[serde(default)]
    pub setup_notes: Vec<String>,
    /// Strength judgements from players and reviewers, attributed.
    #[serde(default)]
    pub opinions: Vec<String>,
    /// How well-sourced the notes are, when research found little.
    #[serde(default)]
    pub caveat: Option<String>,
    pub sources: Vec<Source>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Combo {
    pub card: String,
    /// Card set, to pick between designs that share a name.
    #[serde(default)]
    pub set: Option<String>,
    pub why: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub title: String,
    pub url: String,
}

/// Card set of every design, by design index.
pub fn design_sets() -> &'static [&'static str] {
    static SETS: OnceLock<Vec<&'static str>> = OnceLock::new();
    SETS.get_or_init(|| {
        let mut set = "promo";
        let mut out = Vec::new();
        for line in rftg_core::cards::DEFAULT_CARDS.lines() {
            if let Some(&(_, s)) = SET_HEADERS.iter().find(|(h, _)| line.starts_with(h)) {
                set = s;
            }
            if line.starts_with("N:") {
                out.push(set);
            }
        }
        out
    })
}

/// Number of copies of a design in the deck at an expansion level.
pub fn copies_at(d: &Design, expansion: i32) -> i32 {
    d.expand.get(expansion as usize).copied().unwrap_or(0)
}

/// Finds a design by name. With duplicates, prefers `set`, then a design that
/// is in the deck at `expansion`, then the first one.
pub fn find_design(name: &str, set: Option<&str>, expansion: i32) -> Option<usize> {
    let designs = &library().designs;
    let sets = design_sets();
    let hits: Vec<usize> = (0..designs.len())
        .filter(|&i| designs[i].name == name)
        .collect();
    if let Some(&i) = set.and_then(|s| hits.iter().find(|&&i| sets.get(i) == Some(&s))) {
        return Some(i);
    }
    hits.iter()
        .copied()
        .find(|&i| copies_at(&designs[i], expansion) > 0)
        .or_else(|| hits.first().copied())
}

/// Parses one embedded file into `(design index, note)` pairs.
fn parse(set: &str, json: &str) -> Result<Vec<(usize, CoachNote)>, String> {
    let file: CoachFile = serde_json::from_str(json).map_err(|e| format!("{set}.json: {e}"))?;
    file.cards
        .into_iter()
        .map(|n| {
            find_design(&n.name, Some(set), -1)
                .filter(|&i| design_sets()[i] == set)
                .map(|i| (i, n.clone()))
                .ok_or_else(|| format!("{set}.json: no card named {:?} in this set", n.name))
        })
        .collect()
}

/// All notes, by design index.
pub fn notes() -> &'static HashMap<usize, CoachNote> {
    static NOTES: OnceLock<HashMap<usize, CoachNote>> = OnceLock::new();
    NOTES.get_or_init(|| {
        let mut map = HashMap::new();
        for (set, json) in FILES {
            match parse(set, json) {
                Ok(v) => map.extend(v),
                Err(e) => {
                    debug_assert!(false, "{e}");
                    eprintln!("coach notes: {e}");
                }
            }
        }
        map
    })
}

pub fn note(design: usize) -> Option<&'static CoachNote> {
    notes().get(&design)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rftg_core::consts::*;
    use std::collections::HashSet;

    /// Expansion level the notes were researched for (Rebel vs Imperium).
    const NOTES_EXPANSION: i32 = 2;

    #[test]
    fn files_parse_and_names_resolve() {
        for (set, json) in FILES {
            let file: CoachFile = serde_json::from_str(json).unwrap();
            assert_eq!(&file.set, set);
            parse(set, json).unwrap();
        }
    }

    #[test]
    fn every_card_in_scope_has_one_note() {
        let designs = &library().designs;
        let sets = design_sets();
        assert_eq!(sets.len(), designs.len());
        let mut seen = HashSet::new();
        for (set, json) in FILES {
            for (i, _) in parse(set, json).unwrap() {
                assert!(seen.insert(i), "duplicate note for {}", designs[i].name);
            }
        }
        let missing: Vec<&str> = (0..designs.len())
            .filter(|&i| copies_at(&designs[i], NOTES_EXPANSION) > 0 && !seen.contains(&i))
            .map(|i| designs[i].name.as_str())
            .collect();
        assert!(missing.is_empty(), "no notes for: {missing:?}");
        assert_eq!(seen.len(), 156);
    }

    #[test]
    fn notes_are_well_formed() {
        let mut errors = Vec::new();
        for (i, n) in notes() {
            let name = &library().designs[*i].name;
            if n.summary.trim().is_empty() {
                errors.push(format!("{name}: empty summary"));
            }
            for s in &n.strategies {
                if !STRATEGIES.contains(&s.as_str()) {
                    errors.push(format!("{name}: unknown strategy {s:?}"));
                }
            }
            for c in &n.combos {
                if find_design(&c.card, c.set.as_deref(), NOTES_EXPANSION).is_none() {
                    errors.push(format!("{name}: combo card {:?} doesn't exist", c.card));
                }
            }
            if !n.sources.iter().any(|s| s.url.starts_with("https://")) {
                errors.push(format!("{name}: no https source"));
            }
        }
        errors.sort();
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }

    /// Goals that never appear at Rebel vs Imperium level (Brink of War only).
    #[test]
    fn only_rvi_goals_are_mentioned() {
        let rvi: Vec<&str> = rftg_core::cards::GOAL_NAME[..=GOAL_FIRST_8_ACTIVE as usize]
            .iter()
            .chain(
                &rftg_core::cards::GOAL_NAME
                    [GOAL_MOST_MILITARY as usize..=GOAL_MOST_REBEL as usize],
            )
            .copied()
            .collect();
        let other: Vec<&str> = rftg_core::cards::GOAL_NAME
            .iter()
            .copied()
            .filter(|g| !rvi.contains(g))
            .collect();
        for (set, json) in FILES {
            for g in &other {
                assert!(
                    !json.contains(g),
                    "{set}.json mentions {g}, which isn't an RvI goal"
                );
            }
        }
    }

    #[test]
    fn duplicate_names_resolve_by_expansion() {
        let d = &library().designs;
        let gw = find_design("Gambling World", None, 2).unwrap();
        assert_eq!(design_sets()[gw], "rebel-vs-imperium");
        let gw0 = find_design("Gambling World", None, 0).unwrap();
        assert_eq!(design_sets()[gw0], "base");
        assert_eq!(d[gw].name, d[gw0].name);
    }
}
