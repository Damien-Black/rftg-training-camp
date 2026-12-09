//! Play Race for the Galaxy against the AI: `cargo run --release -p rftg-gui --example play`.

use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let mut net_dirs = vec![PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src/network"
    ))];
    for d in rftg_gui::default_net_dirs() {
        if !net_dirs.contains(&d) {
            net_dirs.push(d);
        }
    }
    let images = std::env::args().nth(1).map(PathBuf::from);
    rftg_gui::run(rftg_gui::GuiOptions {
        net_dirs,
        images,
        setup: None,
        replay: None,
    })
}
