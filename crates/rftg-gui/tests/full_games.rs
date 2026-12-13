//! Drive complete games where a scripted "human" answers every decision
//! through the GUI's decision logic (only answers the legality checks accept),
//! then replay the logged choices to confirm the engine accepted them.

mod common;

use std::sync::Arc;

use common::*;

use rftg_core::consts::*;
use rftg_core::game::{EXP_INFO, Game, ND};
use rftg_core::{Control, library};
use rftg_gui::control::{GameSetup, GuiControl, ToUi, spawn_game};
use rftg_gui::decision::DecisionRequest;

/// Every seat answered by the scripted human (no AI): fast, and exercises
/// all decision types heavily.
struct Scripted {
    rng: Rng,
    stats: Stats,
    rotations: i32,
}

impl Control for Scripted {
    fn notify_rotation(&mut self, _g: &mut Game, who: i32) {
        if who == 0 {
            self.rotations += 1;
        }
    }
    fn make_choice(
        &mut self,
        g: &mut Game,
        who: i32,
        type_: i32,
        list: &mut [i32],
        nl: Option<&mut i32>,
        special: &mut [i32],
        ns: Option<&mut i32>,
        arg1: i32,
        arg2: i32,
        arg3: i32,
    ) {
        let req = DecisionRequest::new(
            g.clone(),
            who,
            type_,
            list,
            nl.as_deref().copied(),
            special,
            ns.as_deref().copied(),
            arg1,
            arg2,
            arg3,
        );
        let a = decide(&req, &mut self.rng, &mut self.stats);
        g.log_choice(who, type_, a.rv, a.list.as_deref(), a.special.as_deref());
    }
}

/// Play one fully scripted game and replay it from the logs.
fn scripted_game(setup: &GameSetup, seed: u64) -> Stats {
    let mut g = setup.make_game();
    let start = g.clone();
    let mut ctl = Scripted {
        rng: Rng(seed),
        stats: Stats::default(),
        rotations: 0,
    };
    run_engine(&mut g, &mut ctl);
    check_final(&g);

    // Replay: the same logs (un-rotated) must reproduce the same game.
    let n = g.num_players;
    let mut r = start;
    for j in 0..n {
        let src = (j - ctl.rotations).rem_euclid(n) as usize;
        let data = g.logs[src].as_slice().to_vec();
        r.set_log(j as usize, &data);
    }
    run_engine(&mut r, &mut Replay);
    for i in 0..n as usize {
        assert_eq!(
            r.p[i].end_vp, g.p[i].end_vp,
            "replay VP differs for seat {i}"
        );
        assert_eq!(r.p[i].winner, g.p[i].winner);
    }
    for i in 0..g.deck_size as usize {
        assert_eq!(
            (r.deck[i].owner, r.deck[i].where_),
            (g.deck[i].owner, g.deck[i].where_),
            "card {i} differs"
        );
    }
    ctl.stats
}

#[test]
fn scripted_games_all_expansions() {
    big_stack(|| {
        let mut totals = [0usize; 25];
        let mut games = 0;
        for exp in 0..MAX_EXPANSION {
            let max = EXP_INFO[exp as usize].max_players;
            let mut counts = vec![2, 3, max];
            counts.dedup();
            for &players in &counts {
                for (k, advanced) in [false, true].into_iter().enumerate() {
                    if advanced && players != 2 {
                        continue;
                    }
                    for rep in 0..3u32 {
                        let setup = GameSetup {
                            players,
                            expansion: exp,
                            advanced,
                            seed: 1000
                                + exp as u32 * 97
                                + players as u32 * 13
                                + k as u32
                                + rep * 7919,
                            ..Default::default()
                        };
                        let st = scripted_game(&setup, setup.seed as u64);
                        for t in 0..25 {
                            totals[t] += st.by_type[t];
                        }
                        games += 1;
                    }
                }
            }
        }
        // Variants: goals/takeovers disabled, promo start worlds.
        for exp in [2, 3] {
            let setup = GameSetup {
                players: 3,
                expansion: exp,
                disable_goals: true,
                disable_takeovers: true,
                promo: true,
                seed: 77,
                ..Default::default()
            };
            scripted_game(&setup, 5);
            games += 1;
        }
        eprintln!("{games} scripted games; decisions by type: {totals:?}");
        // Every common decision type was exercised.
        for t in [
            CHOICE_ACTION,
            CHOICE_START,
            CHOICE_DISCARD,
            CHOICE_PLACE,
            CHOICE_PAYMENT,
            CHOICE_TRADE,
            CHOICE_CONSUME,
            CHOICE_GOOD,
            CHOICE_WINDFALL,
            CHOICE_TAKEOVER,
            CHOICE_SEARCH_TYPE,
            CHOICE_SEARCH_KEEP,
        ] {
            assert!(totals[t as usize] > 0, "choice type {t} never exercised");
        }
    });
}

/// With promo cards on, the six "New Worlds" promo start worlds are dealt as
/// start worlds (and played through without errors).
#[test]
fn promo_start_worlds_are_dealt() {
    big_stack(|| {
        let lib = rftg_core::library();
        let promo: std::collections::HashSet<i32> = (0..lib.designs.len() as i32)
            .filter(|&d| lib.designs[d as usize].flags & FLAG_PROMO != 0)
            .collect();
        assert_eq!(promo.len(), 6);
        for &d in &promo {
            assert!(lib.designs[d as usize].flags & FLAG_START != 0);
        }
        let mut seen = std::collections::HashSet::new();
        for seed in 0..30u32 {
            let setup = GameSetup {
                players: 4,
                expansion: 2,
                disable_takeovers: true,
                promo: true,
                seed: 500 + seed,
                ..Default::default()
            };
            let mut g = setup.make_game();
            let mut ctl = Scripted {
                rng: Rng(seed as u64),
                stats: Stats::default(),
                rotations: 0,
            };
            run_engine(&mut g, &mut ctl);
            check_final(&g);
            for i in 0..g.num_players as usize {
                let d = g.deck[g.p[i].start as usize].d as i32;
                if promo.contains(&d) {
                    seen.insert(d);
                }
            }
        }
        assert_eq!(
            seen, promo,
            "every promo start world should be kept by someone"
        );
    });
}

#[test]
fn scripted_campaign_games() {
    big_stack(|| {
        let mut played = 0;
        for (i, c) in library().campaigns.iter().enumerate() {
            if c.name.starts_with("===") || c.name.starts_with("---") {
                continue;
            }
            let setup = GameSetup {
                players: c.min_num_players.max(2),
                campaign: Some(i),
                seed: 31 + i as u32,
                ..Default::default()
            };
            scripted_game(&setup, i as u64 + 1);
            played += 1;
        }
        eprintln!("{played} campaign games");
    });
}

#[test]
fn human_vs_ai_games() {
    big_stack(|| {
        for (exp, players, advanced) in [(0, 2, false), (3, 2, true), (5, 3, false), (2, 4, false)]
        {
            let setup = GameSetup {
                players,
                expansion: exp,
                advanced,
                seed: 4242 + exp as u32,
                ..Default::default()
            };
            let mut g = setup.make_game();
            let mut ai = rftg_ai::Ai::new(rftg_ai::NetConfig {
                dirs: net_dirs(),
                save_dir: None,
            });
            ai.factor = 0.0;
            let human = ScriptedHuman {
                rng: Rng(exp as u64 + 9),
                stats: Stats::default(),
            };
            let mut ctl = GuiControl::new(ai, human, None, Arc::new(|| {}), &g, setup.clone());
            assert!(
                rftg_gui::control::play_game(&mut g, &mut ctl),
                "game aborted"
            );
            check_final(&g);
            assert!(ctl.decisions > 0);
            eprintln!(
                "exp {exp} {players}p: human seat {} made {} decisions; VP {:?}",
                ctl.human_seat,
                ctl.human.stats.total,
                (0..players as usize)
                    .map(|i| g.p[i].end_vp)
                    .collect::<Vec<_>>()
            );
        }
    });
}

#[test]
fn threaded_game_and_cancel() {
    // A complete game through the channels the UI uses.
    let setup = GameSetup {
        players: 2,
        expansion: 1,
        seed: 99,
        ..Default::default()
    };
    let h = spawn_game(
        setup.clone(),
        net_dirs(),
        Default::default(),
        Arc::new(|| {}),
    )
    .expect("spawn");
    let mut rng = Rng(3);
    let mut stats = Stats::default();
    let mut logs = 0;
    let over = loop {
        match h
            .rx
            .recv_timeout(std::time::Duration::from_secs(300))
            .expect("game thread silent")
        {
            ToUi::Decision(r) => h.tx.send(decide(&r, &mut rng, &mut stats)).expect("send"),
            ToUi::Log(..) => logs += 1,
            ToUi::Snapshot(_) => {}
            ToUi::GameOver(g) => break g,
            ToUi::Error(e) => panic!("game thread error: {e}"),
        }
    };
    check_final(&over);
    assert!(logs > 10 && stats.total > 10);

    // Closing the UI mid-game lets the worker exit.
    let mut h = spawn_game(setup, net_dirs(), Default::default(), Arc::new(|| {})).expect("spawn");
    loop {
        if let ToUi::Decision(_) =
            h.rx.recv_timeout(std::time::Duration::from_secs(300))
                .expect("silent")
        {
            break;
        }
    }
    let thread = h.thread.take().expect("thread");
    drop(h);
    let t0 = std::time::Instant::now();
    while !thread.is_finished() {
        assert!(
            t0.elapsed().as_secs() < 120,
            "worker did not exit after cancel"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    thread.join().expect("worker panicked");
    let _ = ND;
}
