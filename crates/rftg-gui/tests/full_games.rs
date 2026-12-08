//! Drive complete games where a scripted "human" answers every decision
//! through the GUI's decision logic (only answers the legality checks accept),
//! then replay the logged choices to confirm the engine accepted them.

use std::sync::Arc;

use rftg_core::consts::*;
use rftg_core::engine::*;
use rftg_core::game::{EXP_INFO, Game, ND};
use rftg_core::{Control, library};
use rftg_gui::control::{AI_STACK, GameSetup, GuiControl, Human, ToUi, spawn_game};
use rftg_gui::decision::{Answer, DecisionRequest, Rule, Selection, Widget, Zone};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
    fn subset(&mut self, v: &[i32], k: usize) -> Vec<i32> {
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
fn candidates(req: &DecisionRequest, rng: &mut Rng) -> Vec<Selection> {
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
struct Stats {
    by_type: [usize; 25],
    total: usize,
}

/// Choose a random legal answer, exercising the click logic on the way.
fn decide(req: &DecisionRequest, rng: &mut Rng, stats: &mut Stats) -> Answer {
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

/// Replays a game from its logs only; any new decision is an error.
struct Replay;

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

fn run_engine(g: &mut Game, ctl: &mut dyn Control) {
    begin_game(g, ctl);
    while game_round(g, ctl) != 0 {}
    score_game(g, ctl);
    declare_winner(g, ctl);
}

fn check_final(g: &Game) {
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

fn big_stack<F: FnOnce() + Send + 'static>(f: F) {
    std::thread::Builder::new()
        .stack_size(AI_STACK)
        .spawn(f)
        .expect("spawn")
        .join()
        .expect("test thread panicked");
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

/// Scripted human behind the real `GuiControl`, AI opponents.
struct ScriptedHuman {
    rng: Rng,
    stats: Stats,
}

impl Human for ScriptedHuman {
    fn decide(&mut self, req: DecisionRequest) -> Option<Answer> {
        Some(decide(&req, &mut self.rng, &mut self.stats))
    }
}

fn net_dirs() -> Vec<std::path::PathBuf> {
    vec![std::path::PathBuf::from(rftg_gui::SOURCE_NET_DIR)]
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
            let mut ctl = GuiControl::new(ai, human, None, Arc::new(|| {}), &g);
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
