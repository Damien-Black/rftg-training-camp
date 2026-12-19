//! Plain-language descriptions of the action (role) cards: what the phase does
//! for everyone, the bonus for choosing it, and the prestige boost.
//!
//! The wording follows the engine's `player_chose` checks in
//! `rftg_core::engine` (`phase_explore`, `develop_discount`, `settle_bonus`,
//! `trade_value`, `consume_vp_mult`, `produce_action`, `phase_search`).

use rftg_core::consts::*;

/// What an action card does.
#[derive(Clone, Copy, Debug)]
pub struct ActionInfo {
    pub title: &'static str,
    /// What only the player who chose the action gets.
    pub bonus: &'static [&'static str],
    /// What every player does in the phase.
    pub everyone: &'static [&'static str],
    /// What a prestige boost adds (empty when it cannot be boosted).
    pub boost: &'static [&'static str],
    pub notes: &'static [&'static str],
}

const DEVELOP_EVERYONE: &[&str] =
    &["Each player may place one development from hand, discarding cards equal to its cost."];
const DEVELOP_BONUS: &[&str] = &["Your development costs 1 less."];
const DEVELOP_BOOST: &[&str] = &["Your development costs another 2 less (3 less in all)."];
const SETTLE_EVERYONE: &[&str] = &[
    "Each player may place one world from hand: pay a non-military world's cost in cards, or \
     have Military at least equal to a military world's defense.",
];
const SETTLE_BONUS: &[&str] = &["Draw 1 card after you place a world."];
const SETTLE_BOOST: &[&str] = &[
    "Non-military worlds cost you 3 less.",
    "+2 Military for this phase.",
];
const SETTLE_NOTE: &str = "No world placed means no bonus card.";
const CONSUME_EVERYONE: &[&str] =
    &["Each player must use their Consume powers, turning goods into VP chips and cards."];

/// Description of action `a` (`ACT_*`, without the prestige flag).
pub fn action_info(a: i32) -> Option<ActionInfo> {
    Some(match a {
        ACT_SEARCH => ActionInfo {
            title: "Search",
            bonus: &[
                "Name a category, then reveal cards from the deck until one matches.",
                "Keep the match, or decline it and keep the next match instead.",
            ],
            everyone: &["Nothing: only players who chose Search get to search."],
            boost: &[],
            notes: &[
                "Once per game, and it uses up your prestige boost: you get one or the other.",
                "It costs no prestige. If nothing matches, you get the action back.",
            ],
        },
        ACT_EXPLORE_5_0 => ActionInfo {
            title: "Explore +5",
            bonus: &["Draw 5 more cards: draw 7, keep 1."],
            everyone: &["Each player draws 2 cards and keeps 1."],
            boost: &[
                "Draw another 6 cards and keep 1 more: draw 13, keep 2.",
                "You may discard cards from your hand instead of the ones you drew.",
            ],
            notes: &["Best when you are digging for one particular card."],
        },
        ACT_EXPLORE_1_1 => ActionInfo {
            title: "Explore +1,+1",
            bonus: &["Draw 1 more card and keep 1 more: draw 3, keep 2."],
            everyone: &["Each player draws 2 cards and keeps 1."],
            boost: &[
                "Draw another 6 cards and keep 1 more: draw 9, keep 3.",
                "You may discard cards from your hand instead of the ones you drew.",
            ],
            notes: &["Best when you need more cards rather than a particular one."],
        },
        ACT_DEVELOP => ActionInfo {
            title: "Develop",
            bonus: DEVELOP_BONUS,
            everyone: DEVELOP_EVERYONE,
            boost: DEVELOP_BOOST,
            notes: &[],
        },
        ACT_DEVELOP2 => ActionInfo {
            title: "Develop (2nd)",
            bonus: DEVELOP_BONUS,
            everyone: DEVELOP_EVERYONE,
            boost: DEVELOP_BOOST,
            notes: &["Pick it with Develop for two Develop phases, with the bonus in both."],
        },
        ACT_SETTLE => ActionInfo {
            title: "Settle",
            bonus: SETTLE_BONUS,
            everyone: SETTLE_EVERYONE,
            boost: SETTLE_BOOST,
            notes: &[SETTLE_NOTE],
        },
        ACT_SETTLE2 => ActionInfo {
            title: "Settle (2nd)",
            bonus: SETTLE_BONUS,
            everyone: SETTLE_EVERYONE,
            boost: SETTLE_BOOST,
            notes: &[
                SETTLE_NOTE,
                "Pick it with Settle for two Settle phases, with the bonus in both.",
            ],
        },
        ACT_CONSUME_TRADE => ActionInfo {
            title: "Consume-Trade",
            bonus: &[
                "Before consuming, sell 1 good for cards: Novelty 2, Rare 3, Genes 4, Alien 5.",
                "Trade powers in your tableau add to the price.",
            ],
            everyone: CONSUME_EVERYONE,
            boost: &[
                "Sell for 3 more cards.",
                "Your Consume powers give double VP chips.",
                "You may discard up to 2 cards from your hand for 1 VP each (not doubled).",
            ],
            notes: &["The sale is not optional if you have a good that can be sold."],
        },
        ACT_CONSUME_X2 => ActionInfo {
            title: "Consume-x2",
            bonus: &["Your Consume powers give double VP chips."],
            everyone: CONSUME_EVERYONE,
            boost: &["Your Consume powers give triple VP chips instead."],
            notes: &["Only VP chips are multiplied, not cards drawn."],
        },
        ACT_PRODUCE => ActionInfo {
            title: "Produce",
            bonus: &["Also produce a good on one of your empty windfall worlds."],
            everyone: &[
                "Each player produces a good on every production world without one, and uses \
                 their other Produce powers.",
            ],
            boost: &["Produce on a second empty windfall world.", "Draw 3 cards."],
            notes: &["Windfall worlds do not refill by themselves in this phase."],
        },
        _ => return None,
    })
}

/// Index of the action card picture for action `a`: the second Develop and
/// Settle share the first one's.
pub fn action_image(a: i32) -> usize {
    (match a {
        ACT_DEVELOP2 => ACT_DEVELOP,
        ACT_SETTLE2 => ACT_SETTLE,
        x => x,
    }) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::GameSetup;
    use crate::labels::ACTION_LABEL;
    use rftg_core::engine::{develop_discount, trade_value};

    #[test]
    fn every_action_is_described() {
        for (a, label) in ACTION_LABEL.iter().enumerate() {
            let i = action_info(a as i32).unwrap_or_else(|| panic!("{label}: no description"));
            assert_eq!(i.title, *label);
            assert!(!i.bonus.is_empty() && !i.everyone.is_empty(), "{label}");
            // Everything but Search can be boosted.
            assert_eq!(i.boost.is_empty(), a as i32 == ACT_SEARCH, "{label}");
        }
        assert!(action_info(MAX_ACTION).is_none());
    }

    #[test]
    fn numbers_match_engine() {
        let mut g = GameSetup {
            expansion: EXP_BOW,
            ..GameSetup::default()
        }
        .make_game();
        for a in [ACT_DEVELOP, ACT_DEVELOP2] {
            g.cur_action = a;
            g.p[0].action = [a, -1];
            assert_eq!(develop_discount(&mut g, 0), 1);
            g.p[0].action = [a | ACT_PRESTIGE, -1];
            assert_eq!(develop_discount(&mut g, 0), 3);
        }
        let prices = [
            (GOOD_NOVELTY, 2),
            (GOOD_RARE, 3),
            (GOOD_GENE, 4),
            (GOOD_ALIEN, 5),
        ];
        // A vanilla card, so that it adds no trade power of its own.
        let c = (0..g.deck_size)
            .find(|&i| g.d(i).powers.is_empty())
            .unwrap();
        for (kind, price) in prices {
            g.p[0].action = [ACT_CONSUME_TRADE, -1];
            assert_eq!(trade_value(&mut g, 0, c, kind, 0), price);
            g.p[0].action = [ACT_CONSUME_TRADE | ACT_PRESTIGE, -1];
            assert_eq!(trade_value(&mut g, 0, c, kind, 0), price + 3);
        }
    }
}
