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

### Reviewing your games
Every game you play in the GUI is recorded from your point of view: your hand, every tableau and score, the game log, and each decision you made along with the options you had. Opponents' hidden cards are never recorded.

- **Game ▸ Export game log…** saves it as JSON. Finished or abandoned games are also saved automatically to `/tmp/rftg-coach/` (macOS clears `/tmp` on restart, so export the games you want to keep).
- **Game ▸ Open game log…** (or `cargo run -- play --replay <file>`) opens the replay viewer. Step with ←/→ (Shift for ±5), Home/End, or the buttons.
- **Analyze game** (in the viewer, or `cargo run -- analyze <file>`) replays the game and asks the AI, at each of your decisions, what it would have done from your seat with the same information. It also estimates your win chance and rates every role when you chose an action. The results are written back into the file; **⚑ Next disagreement** (D; Shift+D or ◀ ⚑ for the previous one) jumps to the next spot where you and the AI differed. A file replays exactly only with the build that recorded it; if it doesn't, analysis stops with an explanation.
- At each decision the cards you picked are raised with a green outline and a **You** tag, the AI's picks have a blue outline and an **AI** tag, and the cards you could choose from are outlined in white. Hover over **You chose** or **AI would choose** to light up those cards, or over a single underlined name to light up that one card (this also works in the log). For role choices the viewer shows how much lower the AI rates your pick than its own.
- The strip under the buttons is the whole game: rounds, a tick for each decision (green where you matched the AI, red where you didn't) and the AI's estimate of your win chance. Hover over it to see a step, and click or drag to go there.
- **? Guide** (or the ? key) opens a legend that explains every mark, color and number on the review screen.
- The JSON starts with a `readme` field explaining every field, so you can hand the file straight to an AI assistant and ask for coaching.

### Coach mode
Right-click any card (in a game or in the replay viewer) to see what it does in plain English, generated from the engine's card data, plus strategy notes: how to play it, combos (marked ★ when you hold them), when to skip it, and sources. The notes cover every card in a Rebel vs Imperium game with promo cards and live in `crates/rftg-gui/data/coach/*.json`; see `docs/coach/research-prompt.md` for how they were researched.

### Changing the interface
The game screen, the replay viewer and the pop-ups share one small design system. `crates/rftg-gui/src/theme.rs` names colors by what they mean (green is yours, blue is the coach, gold is points, red is a loss) and holds text sizes and spacing. `crates/rftg-gui/src/app/widgets.rs` has the shared pieces: stats, tags, player headers, card rows, outlines and panels. Use those instead of writing colors or sizes where something is drawn.

Plain `cargo run`/`cargo build` produce optimized builds; `cargo run --release` adds whole-program optimization (about 15% faster). For an unoptimized debugging build with overflow checks, use `cargo debug` (for example `cargo debug -- sim -g 1`).

Design notes are in [docs/rust-port](docs/rust-port).
