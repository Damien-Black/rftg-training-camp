//! Layer 4 parity: the Rust AI must make exactly the same decisions as the
//! C AI (same choice logs, same final state).

use rftg_parity::{c_play_ai, rust_play_ai};

fn check(expanded: i32, players: i32, advanced: bool, seeds: std::ops::Range<u32>) {
    for seed in seeds {
        let c = c_play_ai(expanded, players, advanced, seed, 0.0);
        let r = rust_play_ai(expanded, players, advanced, seed, 0.0);
        for p in 0..players as usize {
            if c.logs[p] != r.logs[p] {
                let first = c.logs[p].iter().zip(&r.logs[p]).position(|(a, b)| a != b);
                panic!(
                    "log mismatch exp={expanded} p={players} adv={advanced} seed={seed} player {p} at {first:?} (len c={} r={})\nC:    {:?}\nRust: {:?}",
                    c.logs[p].len(),
                    r.logs[p].len(),
                    &c.logs[p][first.unwrap_or(0).saturating_sub(12)..(first.unwrap_or(0) + 12).min(c.logs[p].len())],
                    &r.logs[p][first.unwrap_or(0).saturating_sub(12)..(first.unwrap_or(0) + 12).min(r.logs[p].len())],
                );
            }
        }
        assert_eq!(c.digest, r.digest, "state mismatch exp={expanded} p={players} seed={seed}");
    }
}

#[test]
fn ai_base_2p() {
    check(0, 2, false, 1..4);
}

#[test]
fn ai_base() {
    check(0, 2, false, 4..12);
    check(0, 3, false, 1..5);
    check(0, 4, false, 1..4);
}

#[test]
fn ai_advanced() {
    check(0, 2, true, 1..5);
    check(1, 2, true, 1..4);
    check(3, 2, true, 1..4);
}

#[test]
fn ai_tgs() {
    check(1, 2, false, 1..4);
    check(1, 5, false, 1..3);
}

#[test]
fn ai_rvi() {
    check(2, 3, false, 1..4);
    check(2, 6, false, 1..3);
}

#[test]
fn ai_bow() {
    check(3, 2, false, 1..4);
    check(3, 4, false, 1..4);
}

#[test]
fn ai_aa_xi_rvio() {
    check(4, 3, false, 1..4);
    check(5, 3, false, 1..4);
    check(6, 2, false, 1..4);
}

/// Wraps the AI and checks the optional role-score capture on every action
/// choice: scores are win-probability sized and their best entry is the
/// action the AI actually chose.
struct CaptureCheck {
    ai: rftg_ai::Ai,
    checked: usize,
}

impl rftg_core::Control for CaptureCheck {
    fn make_choice(
        &mut self,
        g: &mut rftg_core::game::Game,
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
        let is_action = type_ == rftg_core::consts::CHOICE_ACTION && g.simulation == 0;
        self.ai.capture_role_scores = is_action;
        self.ai.role_scores.clear();
        let before = g.p[who as usize].choice_size as usize;
        rftg_core::Control::make_choice(&mut self.ai, g, who, type_, list, nl, special, ns, arg1, arg2, arg3);
        self.ai.capture_role_scores = false;
        if !is_action {
            return;
        }
        // Log record: [type, rv, nl, list..., ns, special...]
        let rec = &g.logs[who as usize].as_slice()[before..];
        let n = rec[2] as usize;
        let chosen = [rec[3], if n > 1 { rec[4] } else { -1 }];
        let scores = &self.ai.role_scores;
        assert!(!scores.is_empty(), "no role scores captured");
        for s in scores {
            // eval_game rating: win prob + 0.1 + tie-breakers (+0.2 if won).
            assert!((0.0..=1.4).contains(&s.score), "score out of range: {s:?}");
        }
        let best = scores
            .iter()
            .max_by(|a, b| a.score.partial_cmp(&b.score).unwrap())
            .unwrap();
        if g.advanced != 0 && n == 1 {
            // Advanced first-of-two pick: per-role scores are the best
            // combination including that role (the AI ranks by sums).
        } else if g.advanced != 0 {
            let mut b = best.actions;
            let mut c = chosen;
            b.sort();
            c.sort();
            assert_eq!(b, c, "best captured combo differs from chosen");
        } else {
            assert_eq!(best.actions[0], chosen[0], "best captured role differs from chosen");
            assert_eq!(best.actions[1], -1);
        }
        self.checked += 1;
    }
}

fn capture_game(expanded: i32, players: i32, advanced: bool, seed: u32) -> usize {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/network"));
    let mut ai = rftg_ai::Ai::new(rftg_ai::NetConfig { dirs: vec![dir], save_dir: None });
    let mut g = rftg_core::game::Game::new(players, expanded, advanced, seed);
    for i in 0..players {
        rftg_ai::ai::ai_initialize(&mut ai, &mut g, i, 0.0);
    }
    let mut ctl = CaptureCheck { ai, checked: 0 };
    rftg_parity::play_game(&mut g, &mut ctl);
    ctl.checked
}

#[test]
fn role_scores_capture_matches_choice() {
    assert!(capture_game(0, 3, false, 7) > 0);
    assert!(capture_game(0, 2, true, 11) > 0);
}
