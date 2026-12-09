//! Helpers shared by the GUI integration tests: a scripted "human" that
//! answers through the GUI's decision logic, engine runners and checks.
#![allow(dead_code)]

use rftg_core::Control;
use rftg_core::engine::*;
use rftg_core::game::Game;
use rftg_gui::control::{AI_STACK, Human};
use rftg_gui::decision::{Answer, DecisionRequest, Rule, Selection, Widget, Zone};

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
    pub fn subset(&mut self, v: &[i32], k: usize) -> Vec<i32> {
        let mut v = v.to_vec();
        for i in 0..v.len() {
            let j = i + self.below(v.len() - i);
            v.swap(i, j);
        }
        v.truncate(k);
        v
    }
}

/// Candidate selections for a request (a superset of the plausible answers).
pub fn candidates(req: &DecisionRequest, rng: &mut Rng) -> Vec<Selection> {
    let mut out = vec![req.initial.clone()];
    match &req.widget {
        Widget::Options { labels } => {
            for i in 0..labels.len() {
                out.push(Selection {
                    option: i,
                    ..Default::default()
                });
            }
            return out;
        }
        Widget::Number => {
            for n in 1..=7 {
                out.push(Selection {
                    number: n,
                    ..Default::default()
                });
            }
            return out;
        }
        Widget::Actions {
            num,
            buttons,
            prestige_toggle,
            ..
        } => {
            let mut combos = Vec::new();
            for &a in buttons {
                if *num == 1 {
                    combos.push([a, -1]);
                } else {
                    for &b in buttons {
                        if b != a {
                            combos.push([a, b]);
                        }
                    }
                }
            }
            for c in combos {
                let mut s = req.initial.clone();
                for &a in c.iter().filter(|&&a| a >= 0) {
                    req.click_action(&mut s, a);
                }
                out.push(s.clone());
                if *prestige_toggle {
                    req.click_prestige(&mut s);
                    out.push(s.clone());
                    req.click_prestige(&mut s);
                    out.push(s);
                }
            }
            return out;
        }
        Widget::Cards => {}
    }
    let pick = |z: Zone| {
        req.eligible
            .iter()
            .filter(|e| e.zone == z)
            .map(|e| e.card)
            .collect::<Vec<_>>()
    };
    let (hand, table, opp) = (pick(Zone::Hand), pick(Zone::Table), pick(Zone::Opponent));
    if matches!(req.rule, Rule::Takeover) {
        out.push(Selection::default());
        for &t in &opp {
            for &s in &table {
                out.push(Selection {
                    cards: vec![t, s],
                    ..Default::default()
                });
            }
        }
        return out;
    }
    let mut hand_sets = vec![Vec::new()];
    for k in 1..=hand.len() {
        hand_sets.push(hand[..k].to_vec());
        hand_sets.push(rng.subset(&hand, k));
    }
    let mut table_sets = Vec::new();
    if table.len() <= 6 {
        for m in 0u32..(1 << table.len()) {
            table_sets.push(
                (0..table.len())
                    .filter(|i| m & (1 << i) != 0)
                    .map(|i| table[i])
                    .collect::<Vec<_>>(),
            );
        }
    } else {
        table_sets.push(Vec::new());
        for &t in &table {
            table_sets.push(vec![t]);
        }
        for k in 2..=table.len() {
            table_sets.push(rng.subset(&table, k));
        }
    }
    for h in &hand_sets {
        for t in &table_sets {
            let mut cards = h.clone();
            cards.extend(t);
            out.push(Selection {
                cards,
                ..Default::default()
            });
        }
    }
    out
}

#[derive(Default)]
pub struct Stats {
    pub by_type: [usize; 25],
    pub total: usize,
}

/// Choose a random legal answer, exercising the click logic on the way.
pub fn decide(req: &DecisionRequest, rng: &mut Rng, stats: &mut Stats) -> Answer {
    if let Some(a) = &req.auto {
        return a.clone();
    }
    let legal: Vec<Selection> = candidates(req, rng)
        .into_iter()
        .filter(|s| req.is_legal(s))
        .collect();
    assert!(
        !legal.is_empty(),
        "no legal answer found for choice type {} ({}) list {:?} special {:?} args {} {} {}",
        req.type_,
        req.prompt,
        req.list,
        req.special,
        req.arg1,
        req.arg2,
        req.arg3
    );
    let mut sel = legal[rng.below(legal.len())].clone();
    // Clicking the selected cards from scratch must reproduce a selection
    // (greedy cards are clicked first so they do not clear the others).
    if matches!(req.widget, Widget::Cards) && !sel.cards.is_empty() {
        let mut s = Selection::default();
        let mut order = sel.cards.clone();
        order.sort_by_key(|c| !req.eligible_for(*c).map(|e| e.greedy).unwrap_or(false));
        for c in order {
            req.click(&mut s, c);
        }
        if req.is_legal(&s) {
            sel = s;
        }
    }
    stats.by_type[req.type_.clamp(0, 24) as usize] += 1;
    stats.total += 1;
    req.answer(&sel)
}

/// Replays a game from its logs only; any new decision is an error.
pub struct Replay;

impl Control for Replay {
    fn make_choice(
        &mut self,
        _: &mut Game,
        who: i32,
        t: i32,
        _: &mut [i32],
        _: Option<&mut i32>,
        _: &mut [i32],
        _: Option<&mut i32>,
        _: i32,
        _: i32,
        _: i32,
    ) {
        panic!("replay asked player {who} for a new choice of type {t}");
    }
}

pub fn run_engine(g: &mut Game, ctl: &mut dyn Control) {
    begin_game(g, ctl);
    while game_round(g, ctl) != 0 {}
    score_game(g, ctl);
    declare_winner(g, ctl);
}

pub fn check_final(g: &Game) {
    assert!(g.game_over != 0, "game did not end");
    let mut where_count = [0usize; 8];
    for i in 0..g.deck_size as usize {
        let w = g.deck[i].where_ as usize;
        assert!(w < 8);
        where_count[w] += 1;
    }
    assert_eq!(where_count.iter().sum::<usize>(), g.deck_size as usize);
    assert!(
        (0..g.num_players as usize).any(|i| g.p[i].winner != 0),
        "no winner"
    );
}

pub fn big_stack<F: FnOnce() + Send + 'static>(f: F) {
    std::thread::Builder::new()
        .stack_size(AI_STACK)
        .spawn(f)
        .expect("spawn")
        .join()
        .expect("test thread panicked");
}

/// Scripted human behind the real `GuiControl`, AI opponents.
pub struct ScriptedHuman {
    pub rng: Rng,
    pub stats: Stats,
}

impl Human for ScriptedHuman {
    fn decide(&mut self, req: DecisionRequest) -> Option<Answer> {
        Some(decide(&req, &mut self.rng, &mut self.stats))
    }
}

pub fn net_dirs() -> Vec<std::path::PathBuf> {
    vec![std::path::PathBuf::from(rftg_gui::SOURCE_NET_DIR)]
}
