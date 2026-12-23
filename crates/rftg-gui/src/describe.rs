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

/// A piece of a description; `card` or `action` is set when the text is that
/// card's or action's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextPart {
    pub text: String,
    /// Deck index of the named card.
    pub card: Option<i32>,
    /// The named action, without its prestige flag.
    pub action: Option<i32>,
}

impl TextPart {
    pub fn plain(text: impl Into<String>) -> TextPart {
        TextPart {
            text: text.into(),
            card: None,
            action: None,
        }
    }
}

/// Builds a description, keeping track of the cards it names.
struct Parts<'a> {
    g: &'a Game,
    out: Vec<TextPart>,
}

impl Parts<'_> {
    fn text(mut self, t: &str) -> Self {
        if !t.is_empty() {
            self.out.push(TextPart::plain(t));
        }
        self
    }

    fn card(mut self, c: i32) -> Self {
        self.out.push(TextPart {
            text: card_name(self.g, c),
            card: (0..self.g.deck_size).contains(&c).then_some(c),
            action: None,
        });
        self
    }

    fn action(mut self, a: i32) -> Self {
        self.out.push(TextPart {
            text: action_name(a),
            card: None,
            action: Some(a & ACT_MASK),
        });
        self
    }

    /// Comma-separated names, or "nothing".
    fn cards(mut self, cards: &[i32]) -> Self {
        if cards.is_empty() {
            return self.text("nothing");
        }
        for (i, &c) in cards.iter().enumerate() {
            if i > 0 {
                self = self.text(", ");
            }
            self = self.card(c);
        }
        self
    }

    /// Text that may mention `cards` by name.
    fn mentions(mut self, t: &str, cards: &[i32]) -> Self {
        let mut rest = t;
        for &c in cards {
            let name = card_name(self.g, c);
            if let Some(at) = rest.find(&name) {
                self = self.text(&rest[..at]).card(c);
                rest = &rest[at + name.len()..];
            }
        }
        self.text(rest)
    }
}

/// The answer `(rv, list, special)` (as written to the choice log) in words.
pub fn describe_answer(
    req: &DecisionRequest,
    rv: i32,
    list: Option<&[i32]>,
    special: Option<&[i32]>,
) -> String {
    answer_parts(req, rv, list, special)
        .into_iter()
        .map(|p| p.text)
        .collect()
}

/// [`describe_answer`], split so that every card or action name is its own
/// part.
pub fn answer_parts(
    req: &DecisionRequest,
    rv: i32,
    list: Option<&[i32]>,
    special: Option<&[i32]>,
) -> Vec<TextPart> {
    let g = &req.game;
    let l = list.unwrap_or(&[]);
    let s = special.unwrap_or(&[]);
    let mut p = Parts { g, out: Vec::new() };
    if req.type_ == CHOICE_ACTION {
        for &a in l.iter().filter(|&&a| a >= 0) {
            if !p.out.is_empty() {
                p = p.text(" + ");
            }
            p = p.action(a);
        }
        return if p.out.is_empty() {
            p.text("nothing").out
        } else {
            p.out
        };
    }
    if let Widget::Options { labels } = &req.widget {
        let hit = req.options.iter().position(|o| match *o {
            OptVal::Pair(c, p) => l.first() == Some(&c) && s.first() == Some(&p),
            OptVal::Rv(v) => rv == v,
            OptVal::Nothing => l.is_empty(),
        });
        if let Some(i) = hit {
            if let Some(t) = labels.get(i) {
                let cards = match req.options[i] {
                    // Both halves are cards here; elsewhere the second one
                    // is a power number.
                    OptVal::Pair(c, b) if req.type_ == CHOICE_TAKEOVER_PREVENT => vec![c, b],
                    OptVal::Pair(c, _) => vec![c],
                    _ => Vec::new(),
                };
                return p.mentions(t, &cards).out;
            }
        }
    }
    match req.type_ {
        CHOICE_PLACE | CHOICE_ANTE | CHOICE_KEEP => {
            if rv >= 0 {
                p.card(rv)
            } else {
                p.text("nothing")
            }
        }
        CHOICE_TAKEOVER => {
            if rv < 0 {
                p.text("no takeover")
            } else if let Some(&by) = s.first() {
                p.text("take over ").card(rv).text(" using ").card(by)
            } else {
                p.text("take over ").card(rv)
            }
        }
        CHOICE_LUCKY => p.text(&rv.to_string()),
        CHOICE_START => p.text("start with ").cards(s).text("; discard ").cards(l),
        CHOICE_PAYMENT | CHOICE_DEFEND | CHOICE_UPGRADE => {
            let p = p.cards(l);
            if s.is_empty() {
                p
            } else {
                p.text("; using ").cards(s)
            }
        }
        CHOICE_TRADE | CHOICE_WINDFALL | CHOICE_GOOD => {
            if l.is_empty() {
                p.text("nothing")
            } else {
                p.text("good on ").cards(l)
            }
        }
        CHOICE_DISCARD_PRODUCE => {
            if l.is_empty() {
                p.text("nothing")
            } else if s.is_empty() {
                p.text("discard ").cards(l).text(" to produce on ")
            } else {
                p.text("discard ").cards(l).text(" to produce on ").cards(s)
            }
        }
        _ => {
            let mut all = l.to_vec();
            all.extend_from_slice(s);
            p.cards(&all)
        }
    }
    .out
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
        // The parts know the plain action, so that its card can be marked.
        let l = [ACT_DEVELOP | ACT_PRESTIGE, ACT_SETTLE2];
        let p = answer_parts(&req, 0, Some(&l), None);
        let acts: Vec<i32> = p.iter().filter_map(|p| p.action).collect();
        assert_eq!(acts, [ACT_DEVELOP, ACT_SETTLE2]);
        assert_eq!(decision_kind(CHOICE_ACTION), "Choose action");
    }

    #[test]
    fn answers_know_their_cards() {
        let g = GameSetup::default().make_game();
        // Two copies of one design: the parts must tell them apart.
        let (a, b) = (0..g.deck_size)
            .flat_map(|i| (i + 1..g.deck_size).map(move |j| (i, j)))
            .find(|&(i, j)| g.deck[i as usize].d == g.deck[j as usize].d)
            .expect("a duplicated card");
        let name = g.d(a).name.clone();
        let request = |type_: i32, cards: &[i32], arg1: i32| {
            let mut list = cards.to_vec();
            let n = list.len() as i32;
            DecisionRequest::new(
                g.clone(),
                0,
                type_,
                &mut list,
                Some(n),
                &mut [],
                Some(0),
                arg1,
                0,
                0,
            )
        };
        let ids = |p: &[TextPart]| p.iter().filter_map(|p| p.card).collect::<Vec<_>>();

        let req = request(CHOICE_DISCARD, &[a, b], 1);
        let p = answer_parts(&req, 0, Some(&[b, a]), None);
        assert_eq!(ids(&p), [b, a]);
        assert_eq!(
            describe_answer(&req, 0, Some(&[b, a]), None),
            format!("{name}, {name}")
        );
        let p = answer_parts(&req, 0, Some(&[]), None);
        assert_eq!(p, [TextPart::plain("nothing")]);

        let req = request(CHOICE_TRADE, &[a, b], 0);
        let p = answer_parts(&req, 0, Some(&[b]), None);
        assert_eq!(ids(&p), [b]);
        assert_eq!(p[0], TextPart::plain("good on "));

        let parts = Parts {
            g: &g,
            out: Vec::new(),
        }
        .mentions(&format!("Use {name} now"), &[b]);
        assert_eq!(ids(&parts.out), [b]);
        let text: String = parts.out.into_iter().map(|p| p.text).collect();
        assert_eq!(text, format!("Use {name} now"));
    }
}
