//! Current value of a card with "?" VP (a card with end-game VP bonuses,
//! mostly 6-cost developments), itemized.
//!
//! Mirrors `rftg_core::engine::get_score_bonus` line by line, but keeps track
//! of what each bonus line counted so the coach modal can show the sum. The
//! tests check the totals against the engine.

use rftg_core::cards::{Design, VpBonus};
use rftg_core::consts::*;
use rftg_core::engine::{bonus_match, total_military};
use rftg_core::game::{GOOD_PRINTABLE, Game};
use rftg_core::library;

use crate::coach::power_text::describe_bonus;

/// What a player's scoring depends on.
#[derive(Clone, Debug, Default)]
pub struct Tableau {
    /// Designs of the cards in the tableau.
    pub designs: Vec<usize>,
    pub vp_chips: i32,
    pub military: i32,
    pub prestige: i32,
    /// Kind the "any kind" world (Oort Cloud) counts as; `GOOD_ANY` if unset.
    pub oort_kind: i32,
}

impl Tableau {
    /// Player `who`'s tableau in a live game.
    pub fn from_game(g: &Game, who: i32) -> Tableau {
        let p = &g.p[who as usize];
        let mut designs = Vec::new();
        let mut x = p.head[WHERE_ACTIVE as usize];
        while x != -1 {
            designs.push(g.deck[x as usize].d as usize);
            x = g.deck[x as usize].next as i32;
        }
        Tableau {
            designs,
            vp_chips: p.vp,
            military: total_military(&mut g.clone(), who),
            prestige: p.prestige,
            oort_kind: g.oort_kind,
        }
    }
}

/// One line of a card's bonus.
#[derive(Clone, Debug, PartialEq)]
pub struct VpLine {
    /// The rule, e.g. "2 VP per Novelty production world."
    pub rule: String,
    /// How the rule applied, e.g. "3 cards" or "11 VP chips".
    pub detail: String,
    pub points: i32,
    /// Cards the rule counted (per-card rules only).
    pub cards: Vec<String>,
}

/// A card's current value.
#[derive(Clone, Debug, PartialEq)]
pub struct VpBreakdown {
    pub card: String,
    /// VP printed on the card.
    pub base: i32,
    pub lines: Vec<VpLine>,
    /// `base` plus every line.
    pub total: i32,
    /// The card is not in the tableau: the value is what it would be worth
    /// if it were played now.
    pub if_played: bool,
}

/// Whether design `d` has a variable ("?") VP value.
pub fn has_bonus(d: usize) -> bool {
    !library().designs[d].bonuses.is_empty()
}

/// Value of design `card` in tableau `t`. When the card is not in the
/// tableau it is counted as if it had just been played. `None` for cards
/// without bonuses.
pub fn breakdown(card: usize, t: &Tableau) -> Option<VpBreakdown> {
    let d: &Design = &library().designs[card];
    if d.bonuses.is_empty() {
        return None;
    }
    let if_played = !t.designs.contains(&card);
    let mut designs = t.designs.clone();
    if if_played {
        designs.push(card);
    }

    // Per-card rules: each tableau card scores for the first rule it matches.
    let mut matched: Vec<Vec<usize>> = vec![Vec::new(); d.bonuses.len()];
    let mut g = Game {
        oort_kind: t.oort_kind,
        ..Game::default()
    };
    for &c in &designs {
        if let Some(i) = d
            .bonuses
            .iter()
            .position(|v| bonus_match(&mut g, v, c) != 0)
        {
            matched[i].push(c);
        }
    }

    let lines: Vec<VpLine> = d
        .bonuses
        .iter()
        .zip(matched)
        .map(|(v, cards)| line(v, &cards, &designs, t))
        .collect();
    let total = d.vp + lines.iter().map(|l| l.points).sum::<i32>();
    Some(VpBreakdown {
        card: d.name.clone(),
        base: d.vp,
        lines,
        total,
        if_played,
    })
}

fn line(v: &VpBonus, cards: &[usize], designs: &[usize], t: &Tableau) -> VpLine {
    let rule = describe_bonus(v).unwrap_or_else(|raw| raw);
    let simple = |detail: String, points: i32| VpLine {
        rule: rule.clone(),
        detail,
        points,
        cards: Vec::new(),
    };
    let t_ = v.type_;
    if t_ == VP_THREE_VP as u64 {
        simple(format!("{} VP chips", t.vp_chips), t.vp_chips / 3)
    } else if t_ == VP_TOTAL_MILITARY as u64 {
        simple(format!("Military {}", t.military), t.military)
    } else if t_ == VP_NEGATIVE_MILITARY as u64 {
        simple(format!("Military {}", t.military), -t.military)
    } else if t_ == VP_PRESTIGE as u64 {
        simple(format!("{} prestige", t.prestige), t.prestige)
    } else if t_ == VP_KIND_GOOD as u64 {
        let mut kinds = [false; MAX_GOOD as usize];
        for &c in designs {
            let cd = &library().designs[c];
            if cd.type_ == TYPE_DEVELOPMENT {
                continue;
            }
            let k = if cd.good_type == GOOD_ANY {
                t.oort_kind
            } else {
                cd.good_type
            };
            if let Some(slot) = kinds.get_mut(k as usize) {
                *slot = true;
            }
        }
        let have: Vec<&str> = (GOOD_NOVELTY..=GOOD_ALIEN)
            .filter(|&k| kinds[k as usize])
            .map(|k| GOOD_PRINTABLE[k as usize])
            .collect();
        let points = match have.len() {
            1 => 1,
            2 => 3,
            3 => 6,
            4 => 10,
            _ => 0,
        };
        let detail = if have.is_empty() {
            "no kinds".to_string()
        } else {
            format!(
                "{} kind{} ({})",
                have.len(),
                if have.len() == 1 { "" } else { "s" },
                have.join(", ")
            )
        };
        simple(detail, points)
    } else {
        let n = cards.len();
        VpLine {
            rule,
            detail: format!("{n} card{}", if n == 1 { "" } else { "s" }),
            points: v.point * n as i32,
            cards: cards
                .iter()
                .map(|&c| library().designs[c].name.clone())
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::GameSetup;
    use rftg_core::engine::{get_score_bonus, move_card};

    /// Put `n` cards into player 0's tableau (skipping bonus cards), then
    /// check every bonus card against the engine, in and out of the tableau.
    fn check(expansion: i32, seed: u32, n: usize, step: usize) -> (usize, usize) {
        let (mut checked, mut nonzero) = (0, 0);
        let mut g = GameSetup {
            expansion,
            players: 2,
            seed,
            ..GameSetup::default()
        }
        .make_game();
        let size = g.deck_size as usize;
        let mut placed = 0;
        for k in 0..size {
            if placed == n {
                break;
            }
            let i = (seed as usize + k * step) % size;
            let c = &g.deck[i];
            if c.owner == -1 && c.where_ as i32 == WHERE_DECK && !has_bonus(c.d as usize) {
                move_card(&mut g, i as i32, 0, WHERE_ACTIVE);
                placed += 1;
            }
        }
        g.p[0].vp = 11;
        g.p[0].prestige = 4;
        for oort in [GOOD_ANY, GOOD_NOVELTY, GOOD_ALIEN] {
            g.oort_kind = oort;
            for x in 0..size {
                let c = g.deck[x];
                if c.owner != -1 || c.where_ as i32 != WHERE_DECK || !has_bonus(c.d as usize) {
                    continue;
                }
                let before = Tableau::from_game(&g, 0);
                move_card(&mut g, x as i32, 0, WHERE_ACTIVE);
                let mut gm = g.clone();
                let want = c.d().vp + get_score_bonus(&mut gm, 0, x as i32);
                let inside = breakdown(c.d as usize, &Tableau::from_game(&g, 0)).unwrap();
                assert!(!inside.if_played);
                assert_eq!(inside.total, want, "{} (seed {seed})", inside.card);
                checked += 1;
                nonzero += (want != c.d().vp) as usize;
                // Same card in hand: the "if played now" value matches, unless
                // a copy of it is already in the tableau.
                if !before.designs.contains(&(c.d as usize)) {
                    let hand = breakdown(c.d as usize, &before).unwrap();
                    assert!(hand.if_played);
                    assert_eq!(hand.total, want, "{} in hand (seed {seed})", hand.card);
                }
                move_card(&mut g, x as i32, -1, WHERE_DECK);
            }
        }
        (checked, nonzero)
    }

    #[test]
    fn totals_match_engine() {
        let (mut checked, mut nonzero) = (0, 0);
        for exp in 0..MAX_EXPANSION {
            for seed in 1..6 {
                let (c, nz) = check(exp, seed, 4 + 3 * seed as usize, 7 + seed as usize);
                checked += c;
                nonzero += nz;
            }
        }
        eprintln!("checked {checked} card values, {nonzero} with a nonzero bonus");
        assert!(checked > 500 && nonzero > checked / 2);
    }

    #[test]
    fn itemizes_per_card_rules() {
        let lib = library();
        let card = lib
            .designs
            .iter()
            .position(|d| d.bonuses.iter().any(|b| b.type_ == VP_DEVEL as u64))
            .expect("a card scoring per development");
        let dev = lib
            .designs
            .iter()
            .position(|d| d.type_ == TYPE_DEVELOPMENT && d.bonuses.is_empty())
            .unwrap();
        let t = Tableau {
            designs: vec![dev],
            oort_kind: GOOD_ANY,
            ..Tableau::default()
        };
        let b = breakdown(card, &t).unwrap();
        assert!(b.if_played);
        assert!(
            b.lines
                .iter()
                .any(|l| l.cards.contains(&lib.designs[card].name))
        );
        assert_eq!(
            b.total,
            b.base + b.lines.iter().map(|l| l.points).sum::<i32>()
        );
    }
}
