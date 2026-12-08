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
