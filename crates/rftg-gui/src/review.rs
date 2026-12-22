//! What the replay viewer works out from a recorded decision: which cards a
//! choice names, which cards could have been picked, and the game's course
//! for the timeline. The record stores choices as text, so cards are found
//! by their names among the cards the player could see.

use crate::record::{Decision, GameRecord, Step};

/// A piece of text; `card` is set when the text is a card's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seg {
    pub text: String,
    pub card: Option<String>,
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\''
}

/// Split `text` so that every occurrence of one of `names` is its own piece.
/// Where names overlap the longest wins; a name only counts as a whole word.
pub fn split_names(text: &str, names: &[String]) -> Vec<Seg> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let starts_word = !text[..i].chars().next_back().is_some_and(word_char);
        let hit = starts_word
            .then(|| {
                names
                    .iter()
                    .filter(|n| !n.is_empty() && rest.starts_with(n.as_str()))
                    .filter(|n| !rest[n.len()..].chars().next().is_some_and(word_char))
                    .max_by_key(|n| n.len())
            })
            .flatten();
        match hit {
            Some(n) => {
                if !plain.is_empty() {
                    out.push(Seg {
                        text: std::mem::take(&mut plain),
                        card: None,
                    });
                }
                out.push(Seg {
                    text: n.clone(),
                    card: Some(n.clone()),
                });
                i += n.len();
            }
            None => {
                let c = rest.chars().next().expect("not at the end");
                plain.push(c);
                i += c.len_utf8();
            }
        }
    }
    if !plain.is_empty() {
        out.push(Seg {
            text: plain,
            card: None,
        });
    }
    out
}

/// The cards named in `segs`, in order, repeats kept.
pub fn cards_in(segs: &[Seg]) -> Vec<String> {
    segs.iter().filter_map(|s| s.card.clone()).collect()
}

/// An option's card, without where it was ("X (your tableau)" is X).
fn option_card(o: &str) -> &str {
    match o.rfind(" (") {
        Some(at) if o.ends_with(')') => &o[..at],
        _ => o,
    }
}

/// Cards that were offered without being in the hand or a tableau, such as
/// start worlds, followed by cards only shown.
pub fn extra_cards(d: &Decision) -> Vec<String> {
    let mut v: Vec<String> = d
        .options
        .iter()
        .filter(|o| o.ends_with(" (offered)"))
        .map(|o| option_card(o).to_string())
        .collect();
    for s in &d.shown {
        if !v.contains(s) {
            v.push(s.clone());
        }
    }
    v
}

/// Every card name the player could see at `step`.
pub fn visible_names(step: &Step) -> Vec<String> {
    let v = &step.view;
    let mut names: Vec<String> = v.you.hand.iter().flatten().cloned().collect();
    names.extend(v.you.tableau.iter().cloned());
    for p in &v.players {
        names.extend(p.tableau.iter().cloned());
    }
    if let Some(d) = &step.decision {
        names.extend(extra_cards(d));
    }
    names.sort();
    names.dedup();
    names
}

/// What the cards on screen should show about the step's decision.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picks {
    /// Cards you picked.
    pub you: Vec<String>,
    /// Cards the AI would have picked.
    pub ai: Vec<String>,
    /// Cards you could pick from.
    pub choosable: Vec<String>,
}

pub fn picks(step: &Step) -> Picks {
    let Some(d) = &step.decision else {
        return Picks::default();
    };
    let names = visible_names(step);
    let cards = |t: &str| cards_in(&split_names(t, &names));
    Picks {
        you: cards(&d.you_chose),
        ai: d.ai_would_choose.as_deref().map(cards).unwrap_or_default(),
        choosable: d
            .options
            .iter()
            .map(|o| option_card(o))
            .filter(|n| names.iter().any(|m| m == n))
            .map(str::to_string)
            .collect(),
    }
}

/// How much lower the AI rated your role choice than its own, in points of
/// its rating (0–100). Only role choices are rated.
pub fn role_gap(d: &Decision) -> Option<f64> {
    let scores = d.option_scores.as_ref()?;
    let ai = d.ai_would_choose.as_ref()?;
    let score = |o: &str| scores.iter().find(|s| s.option == o).map(|s| s.score);
    let gap = (score(ai)? - score(&d.you_chose)?) * 100.0;
    (gap > 0.0).then_some(gap)
}

/// A decision on the timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    /// Step index.
    pub step: usize,
    pub agree: Option<bool>,
    pub win_prob: Option<f64>,
}

pub fn decision_points(rec: &GameRecord) -> Vec<Point> {
    rec.steps
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            s.decision.as_ref().map(|d| Point {
                step: i,
                agree: d.agree,
                win_prob: d.win_prob,
            })
        })
        .collect()
}

/// Index of the first step of each round, with the round.
pub fn round_starts(rec: &GameRecord) -> Vec<(usize, i32)> {
    let mut out: Vec<(usize, i32)> = Vec::new();
    for (i, s) in rec.steps.iter().enumerate() {
        if out.last().is_none_or(|&(_, r)| r != s.round) {
            out.push((i, s.round));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{OptionScore, PlayerView, StepKind, View};

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn splits_out_card_names() {
        let n = names(&["Old Earth", "Earth", "New Military Tactics"]);
        let s = split_names("discard New Military Tactics to produce on Old Earth", &n);
        assert_eq!(cards_in(&s), names(&["New Military Tactics", "Old Earth"]));
        let text: String = s.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(text, "discard New Military Tactics to produce on Old Earth");
        assert_eq!(
            s[0],
            Seg {
                text: "discard ".into(),
                card: None
            }
        );
    }

    #[test]
    fn names_are_whole_words() {
        let n = names(&["Earth"]);
        assert!(cards_in(&split_names("Earthlings", &n)).is_empty());
        assert!(cards_in(&split_names("NewEarth", &n)).is_empty());
        assert_eq!(
            cards_in(&split_names("Earth, Earth", &n)),
            names(&["Earth", "Earth"])
        );
        assert_eq!(cards_in(&split_names("Earth's", &n)), Vec::<String>::new());
    }

    #[test]
    fn plain_text_and_unicode_survive() {
        let s = split_names("Explore +1,+1 — nothing", &names(&["Gem World"]));
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].text, "Explore +1,+1 — nothing");
    }

    fn player(name: &str, you: bool, hand: &[&str], tableau: &[&str]) -> PlayerView {
        PlayerView {
            name: name.into(),
            you,
            hand: you.then(|| names(hand)),
            hand_count: hand.len(),
            tableau: names(tableau),
            goods_on: vec![],
            vp_chips: 0,
            score: 0,
            military: 0,
            prestige: None,
            actions: vec![],
            goals: vec![],
        }
    }

    fn step(d: Decision) -> Step {
        Step {
            i: 0,
            round: 1,
            phase: String::new(),
            kind: StepKind::Decision,
            log: vec![],
            view: View {
                you: player("Me", true, &["Gem World", "Space Port"], &["Old Earth"]),
                players: vec![player("Red", false, &[], &["Rebel Base"])],
                vp_pool: 24,
                deck: 100,
                discard: 0,
                goals: vec![],
            },
            decision: Some(d),
        }
    }

    fn decision(options: &[&str], you: &str, ai: Option<&str>) -> Decision {
        Decision {
            index: 0,
            kind: "Discard".into(),
            prompt: String::new(),
            options: names(options),
            shown: vec![],
            you_chose: you.into(),
            ai_would_choose: ai.map(Into::into),
            agree: ai.map(|a| a == you),
            win_prob: None,
            option_scores: None,
        }
    }

    #[test]
    fn picks_find_both_choices_and_the_options() {
        let d = decision(
            &[
                "Gem World",
                "Space Port",
                "Old Earth (your tableau)",
                "Ancient Race (offered)",
            ],
            "Gem World, Space Port",
            Some("take over Rebel Base using Old Earth"),
        );
        let p = picks(&step(d));
        assert_eq!(p.you, names(&["Gem World", "Space Port"]));
        assert_eq!(p.ai, names(&["Rebel Base", "Old Earth"]));
        assert_eq!(
            p.choosable,
            names(&["Gem World", "Space Port", "Old Earth", "Ancient Race"])
        );
    }

    #[test]
    fn offered_and_shown_cards_are_extra() {
        let mut d = decision(
            &["Ancient Race (offered)", "Gem World"],
            "Ancient Race",
            None,
        );
        d.shown = names(&["Alien Rosetta Stone World", "Ancient Race"]);
        assert_eq!(
            extra_cards(&d),
            names(&["Ancient Race", "Alien Rosetta Stone World"])
        );
        let p = picks(&step(d));
        assert_eq!(p.you, names(&["Ancient Race"]));
        assert!(p.ai.is_empty());
    }

    #[test]
    fn no_decision_no_picks() {
        let mut s = step(decision(&[], "", None));
        s.decision = None;
        assert_eq!(picks(&s), Picks::default());
    }

    #[test]
    fn role_gap_compares_the_two_picks() {
        let mut d = decision(&[], "Produce", Some("Develop"));
        assert_eq!(role_gap(&d), None);
        d.option_scores = Some(vec![
            OptionScore {
                option: "Develop".into(),
                score: 0.52,
            },
            OptionScore {
                option: "Produce".into(),
                score: 0.41,
            },
        ]);
        let gap = role_gap(&d).unwrap();
        assert!((gap - 11.0).abs() < 1e-9);
        d.you_chose = "Develop".into();
        assert_eq!(role_gap(&d), None);
    }
}
