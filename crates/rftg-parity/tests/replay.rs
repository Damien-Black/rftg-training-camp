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
    check(0, 2, false, 1..4);
}
