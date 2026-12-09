//! The game record built while playing: steps, decisions, redaction,
//! replayability and size.

mod common;

use std::collections::HashSet;
use std::sync::Arc;

use common::*;
use rftg_core::consts::*;
use rftg_core::game::Game;
use rftg_gui::control::{GameSetup, GuiControl, Human};
use rftg_gui::decision::{Answer, DecisionRequest};
use rftg_gui::record::{GameRecord, StepKind};

/// Scripted human that also keeps what each (non-auto) request showed.
struct Watching {
    inner: ScriptedHuman,
    seen: Vec<(Game, HashSet<String>)>,
}

impl Human for Watching {
    fn decide(&mut self, req: DecisionRequest) -> Option<Answer> {
        let g = &req.game;
        let mut vis: HashSet<String> = req
            .eligible
            .iter()
            .map(|e| e.card)
            .chain(req.shown.iter().copied())
            .map(|c| g.deck[c as usize].d().name.clone())
            .collect();
        for i in 0..g.deck_size as usize {
            let c = &g.deck[i];
            let mine = c.owner as i32 == req.who;
            if c.where_ as i32 == WHERE_ACTIVE || (mine && c.where_ as i32 == WHERE_HAND) {
                vis.insert(c.d().name.clone());
            }
        }
        self.seen.push((g.clone(), vis));
        self.inner.decide(req)
    }
}

fn play(setup: &GameSetup, rng: u64) -> (GameRecord, Game, Watching) {
    let mut g = setup.make_game();
    let mut ai = rftg_ai::Ai::new(rftg_ai::NetConfig {
        dirs: net_dirs(),
        save_dir: None,
    });
    ai.factor = 0.0;
    let human = Watching {
        inner: ScriptedHuman {
            rng: Rng(rng),
            stats: Stats::default(),
        },
        seen: Vec::new(),
    };
    let mut ctl = GuiControl::new(ai, human, None, Arc::new(|| {}), &g, setup.clone());
    assert!(
        rftg_gui::control::play_game(&mut g, &mut ctl),
        "game aborted"
    );
    let rec = ctl.recorder.lock().unwrap().record();
    (rec, g, ctl.human)
}

fn setup(exp: i32, players: i32, advanced: bool, seed: u32) -> GameSetup {
    GameSetup {
        players,
        expansion: exp,
        advanced,
        seed,
        ..Default::default()
    }
}

#[test]
fn records_full_game() {
    big_stack(|| {
        for (exp, players, advanced) in [(0, 2, false), (2, 4, false), (3, 2, true)] {
            let (rec, g, human) = play(&setup(exp, players, advanced, 77 + exp as u32), 5);
            assert_eq!(rec.steps.first().unwrap().kind, StepKind::Start);
            assert_eq!(rec.steps.last().unwrap().kind, StepKind::End);
            let res = rec.result.as_ref().expect("result");
            assert_eq!(res.scores.len(), players as usize);
            let decisions: Vec<_> = rec
                .steps
                .iter()
                .filter(|s| s.kind == StepKind::Decision)
                .collect();
            assert_eq!(decisions.len(), human.inner.stats.total);
            assert!(rec.steps.iter().any(|s| s.kind == StepKind::Phase));
            for (k, s) in decisions.iter().enumerate() {
                let d = s.decision.as_ref().expect("decision");
                assert_eq!(d.index, k);
                assert!(!d.you_chose.is_empty());
                assert!(!d.options.is_empty(), "no options for {}", d.kind);
            }
            for (i, s) in rec.steps.iter().enumerate() {
                assert_eq!(s.i, i);
                assert!(s.view.you.you);
                assert_eq!(s.view.you.name, rec.you);
            }
            // Final score in the record matches the game.
            let me = (0..g.num_players)
                .find(|&i| g.p[i as usize].ai == 0)
                .unwrap();
            let mine = res.scores.iter().find(|(n, _)| *n == rec.you).unwrap().1;
            assert_eq!(mine, g.p[me as usize].end_vp);
        }
    });
}

#[test]
fn record_never_leaks_hidden_cards() {
    big_stack(|| {
        let (rec, _, human) = play(&setup(1, 3, false, 4321), 8);
        let decisions: Vec<_> = rec
            .steps
            .iter()
            .filter(|s| s.kind == StepKind::Decision)
            .collect();
        assert_eq!(decisions.len(), human.seen.len());
        for (s, (g, vis)) in decisions.iter().zip(&human.seen) {
            let json = serde_json::to_string(&s.view).unwrap();
            for i in 0..g.deck_size as usize {
                let n = &g.deck[i].d().name;
                if !vis.contains(n) {
                    assert!(
                        !json.contains(&format!("\"{n}\"")),
                        "hidden card {n} leaked into step {}",
                        s.i
                    );
                }
            }
        }
    });
}

#[test]
fn replay_logs_reproduce_game() {
    big_stack(|| {
        for (exp, players) in [(0, 2), (1, 3), (2, 4)] {
            let (rec, _, _) = play(&setup(exp, players, false, 900 + players as u32), 3);
            let mut r = rec.replay.setup.make_game();
            for (j, l) in rec.replay.logs.iter().enumerate() {
                r.set_log(j, l);
            }
            run_engine(&mut r, &mut Replay);
            let res = rec.result.unwrap();
            for i in 0..players {
                let (name, vp) = &res.scores.iter().find(|(n, _)| n == r.name(i)).unwrap();
                assert_eq!(
                    *vp, r.p[i as usize].end_vp,
                    "replayed VP differs for {name}"
                );
            }
        }
    });
}

#[test]
fn size_budget() {
    big_stack(|| {
        let (rec, _, _) = play(&setup(2, 4, false, 31), 2);
        let n = rec.to_json().len();
        eprintln!("4-player record: {n} bytes, {} steps", rec.steps.len());
        assert!(n < 350_000, "record too large: {n} bytes");
    });
}
