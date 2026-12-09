//! Plain-English descriptions of decisions and answers (for the game record).

use rftg_core::consts::*;
use rftg_core::game::Game;

use crate::decision::{DecisionRequest, OptVal, Selection, Widget, Zone};
use crate::labels::{ACTION_LABEL, action_name};

/// Short name of a choice type.
pub fn decision_kind(type_: i32) -> &'static str {
    match type_ {
        CHOICE_ACTION => "Choose action",
        CHOICE_START => "Choose start world and discards",
        CHOICE_DISCARD => "Discard",
        CHOICE_SAVE => "Save a card",
        CHOICE_DISCARD_PRESTIGE => "Discard for prestige",
        CHOICE_PLACE => "Place a card",
        CHOICE_PAYMENT => "Pay for a card",
        CHOICE_SETTLE => "Use a settle power",
        CHOICE_TAKEOVER => "Takeover",
        CHOICE_DEFEND => "Defend against takeover",
        CHOICE_TAKEOVER_PREVENT => "Prevent a takeover",
        CHOICE_UPGRADE => "Upgrade a world",
        CHOICE_TRADE => "Trade a good",
        CHOICE_CONSUME => "Use a consume power",
        CHOICE_CONSUME_HAND => "Consume cards from hand",
        CHOICE_GOOD => "Choose goods to consume",
        CHOICE_LUCKY => "Gamble (pick a number)",
        CHOICE_ANTE => "Ante a card",
        CHOICE_KEEP => "Keep a card",
        CHOICE_WINDFALL => "Produce on a windfall world",
        CHOICE_PRODUCE => "Use a produce power",
        CHOICE_DISCARD_PRODUCE => "Discard to produce",
        CHOICE_SEARCH_TYPE => "Choose search category",
        CHOICE_SEARCH_KEEP => "Keep the found card?",
        CHOICE_OORT_KIND => "Choose Alien Oort Cloud kind",
        _ => "Decision",
    }
}

fn card_name(g: &Game, c: i32) -> String {
    if c >= 0 && c < g.deck_size {
        g.deck[c as usize].d().name.clone()
    } else {
        "?".to_string()
    }
}

fn names(g: &Game, cards: &[i32]) -> String {
    cards
        .iter()
        .map(|&c| card_name(g, c))
        .collect::<Vec<_>>()
        .join(", ")
}

fn or_nothing(s: String) -> String {
    if s.is_empty() { "nothing".into() } else { s }
}

/// The answer `(rv, list, special)` (as written to the choice log) in words.
pub fn describe_answer(
    req: &DecisionRequest,
    rv: i32,
    list: Option<&[i32]>,
    special: Option<&[i32]>,
) -> String {
    let g = &req.game;
    let l = list.unwrap_or(&[]);
    let s = special.unwrap_or(&[]);
    if req.type_ == CHOICE_ACTION {
        let acts: Vec<String> = l
            .iter()
            .filter(|&&a| a >= 0)
            .map(|&a| action_name(a))
            .collect();
        return or_nothing(acts.join(" + "));
    }
    if let Widget::Options { labels } = &req.widget {
        let hit = req.options.iter().position(|o| match *o {
            OptVal::Pair(c, p) => l.first() == Some(&c) && s.first() == Some(&p),
            OptVal::Rv(v) => rv == v,
            OptVal::Nothing => l.is_empty(),
        });
        if let Some(i) = hit {
            if let Some(t) = labels.get(i) {
                return t.clone();
            }
        }
    }
    match req.type_ {
        CHOICE_PLACE | CHOICE_ANTE | CHOICE_KEEP => {
            if rv >= 0 {
                card_name(g, rv)
            } else {
                "nothing".into()
            }
        }
        CHOICE_TAKEOVER => {
            if rv < 0 {
                "no takeover".into()
            } else if let Some(&p) = s.first() {
                format!("take over {} using {}", card_name(g, rv), card_name(g, p))
            } else {
                format!("take over {}", card_name(g, rv))
            }
        }
        CHOICE_LUCKY => rv.to_string(),
        CHOICE_START => format!(
            "start with {}; discard {}",
            or_nothing(names(g, s)),
            or_nothing(names(g, l))
        ),
        CHOICE_PAYMENT | CHOICE_DEFEND | CHOICE_UPGRADE => {
            let mut t = or_nothing(names(g, l));
            if !s.is_empty() {
                t.push_str(&format!("; using {}", names(g, s)));
            }
            t
        }
        CHOICE_TRADE | CHOICE_WINDFALL | CHOICE_GOOD => {
            if l.is_empty() {
                "nothing".into()
            } else {
                format!("good on {}", names(g, l))
            }
        }
        CHOICE_DISCARD_PRODUCE => {
            if l.is_empty() {
                "nothing".into()
            } else {
                format!("discard {} to produce on {}", names(g, l), names(g, s))
            }
        }
        _ => {
            let mut all = l.to_vec();
            all.extend_from_slice(s);
            or_nothing(names(g, &all))
        }
    }
}

/// The options offered, in words.
pub fn describe_options(req: &DecisionRequest) -> Vec<String> {
    let g = &req.game;
    match &req.widget {
        Widget::Actions {
            buttons,
            prestige_toggle,
            ..
        } => {
            let mut v: Vec<String> = buttons
                .iter()
                .map(|&a| {
                    ACTION_LABEL
                        .get(a as usize)
                        .copied()
                        .unwrap_or("?")
                        .to_string()
                })
                .collect();
            if *prestige_toggle {
                v.push("(may boost one action with prestige)".into());
            }
            v
        }
        Widget::Options { labels } => labels.clone(),
        Widget::Number => (1..=7).map(|n| n.to_string()).collect(),
        Widget::Cards => {
            let mut v = card_options(req, g);
            let none = Selection {
                cards: Vec::new(),
                ..req.initial.clone()
            };
            if req.is_legal(&none) {
                v.push("nothing".into());
            }
            v
        }
    }
}

fn card_options(req: &DecisionRequest, g: &Game) -> Vec<String> {
    req.eligible
        .iter()
        .map(|e| {
            let n = card_name(g, e.card);
            match e.zone {
                Zone::Hand => n,
                Zone::Table if e.extra => format!("{n} (offered)"),
                Zone::Table => format!("{n} (your tableau)"),
                Zone::Opponent => {
                    let owner = g.deck[e.card as usize].owner as i32;
                    format!("{n} ({}'s tableau)", g.name(owner))
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::GameSetup;
    use crate::decision::DecisionRequest;

    #[test]
    fn describe_action_answer() {
        let g = GameSetup::default().make_game();
        let mut list = [0i32; 2];
        let mut special = [0i32; 0];
        let req = DecisionRequest::new(
            g,
            0,
            CHOICE_ACTION,
            &mut list,
            Some(1),
            &mut special,
            None,
            0,
            0,
            0,
        );
        assert_eq!(
            describe_answer(&req, 0, Some(&[ACT_DEVELOP]), None),
            "Develop"
        );
        assert_eq!(
            describe_answer(&req, 0, Some(&[ACT_DEVELOP | ACT_PRESTIGE]), None),
            "Prestige Develop"
        );
        assert_eq!(
            describe_answer(&req, 0, Some(&[ACT_DEVELOP, ACT_SETTLE2]), None),
            "Develop + Settle"
        );
        assert_eq!(decision_kind(CHOICE_ACTION), "Choose action");
    }
}
