//! Layer 3 parity: C AI games replayed through the Rust engine must end in
//! exactly the same state.

use rftg_parity::{c_play_ai, rust_replay};

fn check(expanded: i32, players: i32, advanced: bool, seeds: std::ops::Range<u32>) {
    for seed in seeds {
        let c = c_play_ai(expanded, players, advanced, seed, 0.0);
        let r = rust_replay(expanded, players, advanced, seed, &c.logs);
        assert_eq!(c.vp, r.vp, "VP mismatch exp={expanded} p={players} adv={advanced} seed={seed}");
        if c.digest != r.digest {
            let diff: Vec<_> = c
                .digest
                .lines()
                .zip(r.digest.lines())
                .filter(|(a, b)| a != b)
                .take(10)
                .collect();
            panic!("state mismatch exp={expanded} p={players} adv={advanced} seed={seed}: {diff:?}");
        }
        assert_eq!(c.logs, r.logs, "logs consumed differently");
    }
}

#[test]
fn replay_base_2p() {
    check(0, 2, false, 1..21);
}

#[test]
fn replay_base_4p() {
    check(0, 4, false, 1..11);
}

#[test]
fn replay_advanced_2p() {
    check(0, 2, true, 1..11);
    check(2, 2, true, 1..6);
}

#[test]
fn replay_tgs() {
    check(1, 3, false, 1..11);
    check(1, 5, false, 1..6);
}

#[test]
fn replay_rvi() {
    check(2, 4, false, 1..11);
    check(2, 6, false, 1..6);
}

#[test]
fn replay_bow() {
    check(3, 2, false, 1..6);
    check(3, 4, false, 1..11);
    check(3, 6, false, 1..6);
}

#[test]
fn replay_aa_xi_rvio() {
    check(4, 3, false, 1..8);
    check(5, 3, false, 1..8);
    check(6, 3, false, 1..8);
}
