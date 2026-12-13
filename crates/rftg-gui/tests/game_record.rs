//! The game record built while playing: steps, decisions, redaction,
//! replayability and size.

mod common;

use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use common::*;
use rftg_core::consts::*;
use rftg_core::game::Game;
use rftg_gui::analyze::{Progress, analyze};
use rftg_gui::control::{GameSetup, GuiControl, Human};
use rftg_gui::decision::{Answer, DecisionRequest};
use rftg_gui::record::{GameRecord, StepKind};
use rftg_gui::recorder::Recorder;

/// Scripted human that also keeps what each (non-auto) request showed, and
/// a mid-game copy of the record (taken before decision `snap_at`).
struct Watching {
    inner: ScriptedHuman,
    seen: Vec<(Game, HashSet<String>)>,
    recorder: Option<Arc<Mutex<Recorder>>>,
    snap_at: usize,
    snapshot: Option<GameRecord>,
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
        if self.seen.len() == self.snap_at {
            if let Some(r) = &self.recorder {
                self.snapshot = Some(r.lock().unwrap().record());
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
        recorder: None,
        snap_at: 10,
        snapshot: None,
    };
    let mut ctl = GuiControl::new(ai, human, None, Arc::new(|| {}), &g, setup.clone());
    ctl.human.recorder = Some(ctl.recorder.clone());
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
        // Handy for trying the CLI / viewer on a real record.
        if let Ok(path) = std::env::var("RFTG_SAVE_RECORD") {
            rec.save(std::path::Path::new(&path)).expect("save");
        }
    });
}

fn decision_steps(rec: &GameRecord) -> Vec<&rftg_gui::record::Decision> {
    rec.steps
        .iter()
        .filter_map(|s| s.decision.as_ref())
        .collect()
}

#[test]
fn analyze_full_game() {
    big_stack(|| {
        for (exp, players, advanced) in [(0, 2, false), (3, 2, true), (1, 3, false)] {
            let (rec, _, _) = play(&setup(exp, players, advanced, 600 + exp as u32), 4);
            let progress = Progress::default();
            let out = analyze(&rec, &net_dirs(), &progress).expect("analysis");
            let info = out.analysis.as_ref().expect("analysis info");
            assert!(info.done && !info.partial);
            let ds = decision_steps(&out);
            assert_eq!(info.decisions, ds.len());
            assert_eq!(progress.done.load(Ordering::Relaxed), ds.len());
            assert_eq!(
                info.agreed,
                ds.iter().filter(|d| d.agree == Some(true)).count()
            );
            let mut roles = 0;
            for d in &ds {
                assert!(d.ai_would_choose.as_deref().is_some_and(|t| !t.is_empty()));
                assert!(d.agree.is_some());
                let w = d.win_prob.expect("win prob");
                assert!((0.0..=1.0).contains(&w), "win prob {w}");
                if d.kind == "Choose action" {
                    let sc = d.option_scores.as_ref().expect("role scores");
                    assert!(!sc.is_empty());
                    assert!(sc.windows(2).all(|p| p[0].score >= p[1].score));
                    roles += 1;
                } else {
                    assert!(d.option_scores.is_none());
                }
            }
            assert!(roles > 3);
            // Everything else is unchanged.
            assert_eq!(out.steps.len(), rec.steps.len());
            assert_eq!(out.replay, rec.replay);
        }
    });
}

/// Rebel vs Imperium, 4 players, takeovers off, promo start worlds on: a game
/// saved to JSON and loaded again replays and analyzes without diverging.
#[test]
fn promo_game_round_trips_through_file_and_analysis() {
    big_stack(|| {
        for seed in [11u32, 12, 13] {
            let s = GameSetup {
                players: 4,
                expansion: 2,
                disable_takeovers: true,
                promo: true,
                seed,
                ..Default::default()
            };
            let (rec, _, _) = play(&s, seed as u64);
            let json = serde_json::to_string(&rec).unwrap();
            let rec: GameRecord = serde_json::from_str(&json).unwrap();

            let mut r = rec.replay.setup.make_game();
            for (j, l) in rec.replay.logs.iter().enumerate() {
                r.set_log(j, l);
            }
            run_engine(&mut r, &mut Replay);
            let res = rec.result.as_ref().unwrap();
            for i in 0..r.num_players {
                let vp = res.scores.iter().find(|(n, _)| n == r.name(i)).unwrap().1;
                assert_eq!(vp, r.p[i as usize].end_vp, "replayed VP differs");
            }

            let out = analyze(&rec, &net_dirs(), &Progress::default()).expect("analysis");
            let info = out.analysis.as_ref().expect("analysis info");
            assert!(
                info.done && !info.partial,
                "seed {seed}: analysis incomplete"
            );
        }
    });
}

#[test]
fn analyze_partial_game() {
    big_stack(|| {
        let (_, _, human) = play(&setup(0, 2, false, 81), 6);
        let snap = human.snapshot.expect("mid-game snapshot");
        assert!(snap.result.is_none());
        assert_eq!(decision_steps(&snap).len(), 10);
        let out = analyze(&snap, &net_dirs(), &Progress::default()).expect("analysis");
        let info = out.analysis.clone().unwrap();
        assert!(info.partial);
        assert_eq!(info.decisions, 10);
        for d in decision_steps(&out) {
            assert!(d.win_prob.is_some());
        }
    });
}

#[test]
fn analyze_detects_divergence() {
    big_stack(|| {
        let (mut rec, _, _) = play(&setup(0, 2, false, 82), 6);
        // Corrupt the human's 5th logged choice type.
        let log = &mut rec.replay.logs[0];
        let mut pos = 0;
        for _ in 0..4 {
            let nl = log[pos + 2] as usize;
            let ns = log[pos + 3 + nl] as usize;
            pos += 4 + nl + ns;
        }
        log[pos] = if log[pos] == CHOICE_LUCKY {
            CHOICE_ANTE
        } else {
            CHOICE_LUCKY
        };
        let err = analyze(&rec, &net_dirs(), &Progress::default()).unwrap_err();
        assert!(format!("{err:#}").contains("diverged"), "{err:#}");
    });
}

#[test]
fn analyze_cancel() {
    big_stack(|| {
        let (rec, _, _) = play(&setup(0, 2, false, 83), 6);
        let p = Progress::default();
        p.cancel.store(true, Ordering::Relaxed);
        let err = analyze(&rec, &net_dirs(), &p).unwrap_err();
        assert!(format!("{err:#}").contains("cancelled"));
    });
}

/// A "human" whose answers come from the AI itself.
struct AiHuman(rftg_ai::Ai);

impl Human for AiHuman {
    fn decide(&mut self, req: DecisionRequest) -> Option<Answer> {
        let mut g = req.game.clone();
        let mut list = req.list.clone();
        list.resize(list.len().max(64), 0);
        let mut special = req.special.clone();
        special.resize(special.len().max(64), 0);
        let (mut nl, mut ns) = (req.nl, req.ns);
        let before = g.p[req.who as usize].choice_size as usize;
        rftg_core::Control::make_choice(
            &mut self.0,
            &mut g,
            req.who,
            req.type_,
            &mut list,
            nl.as_mut(),
            &mut special,
            ns.as_mut(),
            req.arg1,
            req.arg2,
            req.arg3,
        );
        let log = &g.logs[req.who as usize].as_slice()[before..];
        let n = log[2] as usize;
        let m = log[3 + n] as usize;
        Some(Answer {
            rv: log[1],
            list: req.nl.map(|_| log[3..3 + n].to_vec()),
            special: req.ns.map(|_| log[4 + n..4 + n + m].to_vec()),
        })
    }
}

#[test]
fn analysis_agrees_with_the_ai_itself() {
    big_stack(|| {
        let setup = setup(0, 2, false, 555);
        let mut g = setup.make_game();
        let new_ai = || {
            let mut a = rftg_ai::Ai::new(rftg_ai::NetConfig {
                dirs: net_dirs(),
                save_dir: None,
            });
            a.factor = 0.0;
            a
        };
        let mut me = new_ai();
        rftg_ai::ai::ai_initialize(&mut me, &mut g, 0, 0.0);
        let mut ctl = GuiControl::new(
            new_ai(),
            AiHuman(me),
            None,
            Arc::new(|| {}),
            &g,
            setup.clone(),
        );
        assert!(rftg_gui::control::play_game(&mut g, &mut ctl));
        let rec = ctl.recorder.lock().unwrap().record();
        let out = analyze(&rec, &net_dirs(), &Progress::default()).expect("analysis");
        let info = out.analysis.unwrap();
        eprintln!("AI-as-human: agreed {} of {}", info.agreed, info.decisions);
        assert!(
            info.agreed * 10 >= info.decisions * 8,
            "agreed {} of {}",
            info.agreed,
            info.decisions
        );
    });
}
