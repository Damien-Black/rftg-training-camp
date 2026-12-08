## GENERAL
This is a project to create artificial intelligence opponent(s) for the card game [Race for the Galaxy](https://boardgamegeek.com/boardgame/28143/race-galaxy), designed by [Tom Lehmann](http://boardgamegeek.com/boardgamedesigner/150/thomas-lehmann). The program was originally developed by [Keldon Jones](http://keldon.net/rftg), and later improved by B. Nordli and J.-R. Reinhard.

To download a copy of the program, go to the [downloads section](../../wiki/Downloads) of the wiki. See the [main page](../../wiki) of the wiki for more information.

This repository was uploaded to GitHub on April, 2016, and is based on B. Nordli's patch repository. Keldon's original versions are included in the '[keldon](../../tree/keldon)' branch, as single commits attributed to Keldon Jones.

## LEGAL
The original game Race for the Galaxy is designed by Tom Lehmann and published by Rio Grande Games.

The source code is copyrighted and is placed under the GNU General Public License, version 2 (GPLv2). For details, see the file [COPYING](src/COPYING).

Rio Grande Games holds the copyrights for the images. Permission to distribute the card and goal images has been granted by Rio Grande Games. The image files may not be unpacked or redistributed without this notice, or used for any other purpose.

## README
For more information, see [README](src/README).

## RUST VERSION
`crates/` contains a Rust port of the engine, the neural-network AI and the training loop. Tests check it bit-for-bit against the original C: with the same seed, games, AI decisions and trained network files come out identical. You need only a Rust toolchain ([rustup.rs](https://rustup.rs)): no GTK and no autotools.

```sh
cargo run                    # play against the AI (desktop GUI)
cargo run -- sim -e 2 -p 4 -g 200  # AI-vs-AI simulation on all cores
cargo run -- train -e 0 -p 2 -n 1000 -o my-nets  # self-play training
cargo run -- --help
```

Networks are searched for in `--net-dir` / `$RFTG_NET_DIR`, then `network/` next to the executable, then `./network`, then `src/network`. The first folder that has them wins, so running `train` repeatedly from the same folder continues training the nets it wrote there. Card images come from `src/images.data` (or `--images`). Layout:

| crate | contents |
|---|---|
| `rftg-core` | rules engine, card database (embedded `cards.txt`/`campaign.txt`) |
| `rftg-ai` | neural nets and AI decision making/training |
| `rftg-gui` | desktop GUI (egui) |
| `rftg` | the `rftg` executable |
| `rftg-parity` | compiles the original C and checks that it matches the Rust version (`cargo test -p rftg-parity`) |

Plain `cargo run`/`cargo build` produce optimized builds; `cargo run --release` adds whole-program optimization (about 15% faster). For an unoptimized debugging build with overflow checks, use `cargo debug` (for example `cargo debug -- sim -g 1`).

Design notes are in [docs/rust-port](docs/rust-port).
