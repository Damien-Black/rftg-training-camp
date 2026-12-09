//! Training parity: with learning enabled, the nets are updated online after
//! every decision and game. If the Rust training differs from the C in any
//! way, the decisions of later games diverge. (Separate test binary: the C
//! nets are process-global.)

use rftg_parity::{c_play_ai, rust_play_ai, rust_play_ai_with};

#[test]
fn training_sequence_matches() {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/network"));
    let mut ai = rftg_ai::Ai::new(rftg_ai::NetConfig { dirs: vec![dir], save_dir: None });
    // Large factor so that training visibly changes the nets between games.
    let factor = 100.0;
    let mut changed = false;
    for seed in 1..9u32 {
        let c = c_play_ai(0, 3, false, seed, factor);
        let r = rust_play_ai_with(&mut ai, 0, 3, false, seed, factor);
        assert_eq!(c.logs, r.logs, "decisions diverged in training game {seed}");
        assert_eq!(c.digest, r.digest, "state diverged in training game {seed}");
        changed |= rust_play_ai(0, 3, false, seed, 0.0).logs != r.logs;
    }
    assert!(changed, "training never changed a decision; test is not exercising learning");
}
