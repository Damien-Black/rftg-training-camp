# RFTG Training Camp → Rust: Architecture & Migration Plan

Status: **Phase 1 (audit + proposal)**. No Rust code yet.

---

## 0. TL;DR

- The original is about 30k lines of C that matter (engine 14.7k, AI 8.9k, net 0.7k, init 1.4k, loadsave 0.9k, learner 0.25k), plus a 15.5k-line GTK2 GUI and a 5k-line MySQL multiplayer server.
- Cards are **data-driven** (`cards.txt`, 280 designs). Their *effects* are hard-coded against 64-bit power-code bitmasks in `engine.c`.
- **The C engine is fully deterministic.** I compiled the headless `learner` on this Mac and ran it twice with `-r 7`. Both runs produced byte-identical game output **and byte-identical trained `.net` files**. We can therefore do **bit-exact golden-master parity testing** against the original C, compiled automatically by `cargo test`.
- **Measured baseline:** 2-player base game, full neural AI with online training, about **17 games/s on one core** (10 games in 0.58 s user time). There is no threading anywhere in the C code.
- **"Easy to launch":** a single self-contained `rftg` binary.
  - Cards, campaigns and nets are embedded (nets converted to compressed binary).
  - The GUI is native (egui).
  - `cargo run --release` or double-clicking the binary opens the game. No GTK, autotools, MySQL or data directories are needed.

---

## 1. Domain & feature inventory

### 1.1 Game content (`src/cards.txt`, `src/campaign.txt`, parsed in `init.c`)

| Item | Detail |
|---|---|
| Designs | 280 (exactly `MAX_DESIGN`); 499 power lines (`P:`), 133 six-dev bonus lines (`V:`) |
| Line types | `N:` name · `T:type:cost:vp` · `E@exp:count…` (counts carry forward along an expansion "arc", `succ_in_arc`, init.c:318) · `G:` good · `F:` flags · `P:phase:CODE\|CODE:value:times` · `V:pts:TYPE:name` |
| Power codes | 83 distinct names. Each is a per-phase 64-bit mask, and **the same bit means different things in different phases**. |
| Expansions (`exp_info`, engine.c:29) | 0 Base (≤4p) · 1 The Gathering Storm (5p, goals) · 2 Rebel vs Imperium (6p, takeovers) · 3 Brink of War (prestige/search) · 4 Alien Artifacts (no Orb game, only cards) · 5 Xeno Invasion (cards only, no invasion game) · 6 RvI-without-TGS |
| Variants | 2-player advanced (two actions), goals on/off, takeovers on/off, promo start worlds, campaigns (stacked decks, preset goals, `DRAW_EXTRA/DRAW_FOUR`) |
| Campaigns | 40 entries / 36 playable. `O:` options, `C:` stacked cards per player, `G:` goals |

### 1.2 Engine (`engine.c`, `rftg.h`)

- **Flow:** `init_game` → `begin_game` → `while game_round()` → `score_game` → `declare_winner`.
- **Round:**
  1. Prestige start
  2. Simultaneous action selection (`send_choice` / `wait_for_all`, plus a `SELECT_LAST` special case)
  3. Phases Search → Explore (×2 variants) → Develop (×2) → Settle (×2) → Consume (trade/VP) → Produce
  4. Discard, `clear_temp`, `check_goals`
  5. End checks: VP pool, 12/14 tableau, 15 prestige, round 30
- **Decisions:** the engine calls a `decisions` vtable (`make_choice(g, who, CHOICE_*, list, special, args…)`). The answer is **appended to the player's choice log** and then read back (`extract_choice`). Replaying a choice log reproduces a game exactly. This one mechanism provides save/load, undo/redo, the network protocol and the AI's opponent model.
- **25 choice types** (`CHOICE_ACTION … CHOICE_OORT_KIND`), plus negative debug choices.
- **State:**
  - `game` is about 10 KB of fixed-size arrays (328 cards, 6 players, 20 goals, 12 takeovers).
  - Card zones are **intrusive linked lists** threaded through `card.next`. The `start_*` snapshot gives simultaneous resolution.
  - The `misc` field packs known-to-player, unpaid, fake, used-power and produced bits.
- **RNG:** an LCG (`seed*1664525+1013904223`, return `(seed>>16)%32768`). Simulations reset the seed to 1 and draw "fake" cards.
- **Porting hazards:**
  - Raw pointers in `game` (`d_ptr`, `control`, `choice_log`, `camp`).
  - AI simulations `memcpy` the game and **share the choice-log buffer**, writing past the real end.
  - Flags declared `1ULL<<n` are stored in `uint32`.
  - `int8` arithmetic.
  - `exit()` on bad data.
  - Fixed 4096-int choice logs with no bounds checks.

### 1.3 AI (`ai.c`, `net.c`)

- **Nets:** one hidden layer (50 tanh units) with softmax outputs. The **forward pass is incremental**: only rows for inputs that changed are re-added to a cached hidden sum, so floating-point summation order matters for parity.
- **Eval net:** state → win probability per player. Inputs are ±1 thermometer encodings, from 704 (base 2p) to 1824 (6.5). Score = P(win) + 0.001·VP + …
- **Role net:** predicts each player's action choice. Its "Raw" inputs come from **simulating every legal action** to the end of the round and evaluating it, so every prediction costs about 7–15 simulations.
- **Action search:** opponents' action distributions → enumerate likely combinations (pruned by probability) → for each of our candidate actions, simulate to the end of the round, evaluate, and take the expectation.
- **Other decisions:** 24 `ai_choose_*` functions, each of which enumerates options, simulates (`memcpy` + `complete_turn`) and keeps the best `eval_game`.
- **Eval cache:** a 65536-bucket hash, one `malloc` per entry, cleared on every training step.
- **Hidden information:** sampled opponent placements, fake draws, precomputed discard ordering.

### 1.4 Training (`learner.c`, `do_train`, `dumpnet.c`)

- **Self-play:** all seats share one global eval net and one role net, which **learn online during play**.
- **Eval update:** TD(λ)-style, λ=0.7, over a ring of up to 120 past inputs. At game end the target is softmax(0.3·ΔVP).
- **Role update:** imitation of the search, with target softmax(20·score/best).
- **Learning rates:** α_eval = 1e-4·factor, α_role = 5e-4·factor.
- **`do_train`:** 250 × `learner -n 100`, with factor 100 for the first 100 iterations and 1 after that. Each iteration dumps per-input sensitivities with `dumpnet`.
- **Shipped nets:** 74 nets (`rftg.{eval,role}.<exp>.<players>[a].net`, 92 MB of text, `%.12le` doubles). Each file includes named inputs, which must match the code's generated names on load.
- If no net exists, `initial_training` bootstraps from 5000 fake end states.

### 1.5 Front-ends & infrastructure

| Component | Notes | Port decision |
|---|---|---|
| `gui.c` (GTK2) | Engine blocks inside nested `gtk_main()` per decision; undo by replay; prefs; campaigns; save/load/export | **Replace** with egui (see §2) |
| `loadsave.c` | Text save = seed + setup + choice logs. XML export (`<RftgExport>`) with embedded save | **Port**, keeping file compatibility (read and write) |
| `xslt/*.xsl` | Export → HTML / replay / BGG text | Keep as-is (they consume our XML) |
| `server.c` + MySQL + `ai_client` (fork/exec) + `replay.c` | Custom TCP protocol, thread per game, SQL built with sprintf | **Deferred** (optional slice 6; would be axum + WebSocket + SQLite/Postgres via sqlx) |
| `images.data` | 14 MB: `RFTG` magic + typed records of JPEG blobs | Read directly. **Copyright Rio Grande Games**: redistribution only with notice, so keep it as a separate data file, not baked into source |
| Build | autotools, MSVC sln, Xcode, vendored GTK DLLs | **Replace** with Cargo |

---

## 2. Key design decisions

1. **Keep the choice-log architecture, and port it as a synchronous `Decider` trait.**
   ```rust
   pub trait Decider {
       fn make_choice(&mut self, g: &Game, who: PlayerId, req: &ChoiceRequest, out: &mut ChoiceLog);
       // notify_rotation, prepare_phase, explore_sample, game_over …
   }
   ```
   Deciders live **outside** `Game`, in a `Seats` table passed alongside it. `Game` is plain data and cheaply `Clone`.

   *Why not a resumable/async state machine?* It would mean restructuring 14.7k lines of deeply nested phase code. Bit-exact parity would then be very hard, and a rollout would gain nothing: the AI runs synchronously inside the engine call stack anyway.

   The GUI gets the inverted control it needs by running the engine on a worker thread. A `HumanDecider` sends the `ChoiceRequest` over a channel and blocks on the reply. Undo works the same way as in C: truncate the log and replay.

2. **State representation (performance).**
   - **Card zones:**
     - `Game` holds `cards: [Card; MAX_DECK]` plus `players: [Player; MAX_PLAYER]`.
     - Zone lists use `Option<CardIdx>` (`u16` newtype) links, keeping the C list semantics and iteration order. Order matters for parity.
     - Design data is `&'static`-like via `DesignId` → `Library` (read-only, shared by `Arc` / reference).
     - No pointers in state, so `Game: Clone` is a single memcpy-equivalent of about 10 KB with **zero heap allocation**.
   - **Choice log:** a per-player growable `Vec<i32>`, replacing the fixed 4096 buffer. Simulations need the shared-buffer behaviour (a sim appends past the real end and later restores the position). This becomes an explicit "sim log arena" per search: a scratch log reused across rollouts and owned by the AI, so it allocates nothing in steady state.
   - **Power codes:** per-phase `bitflags` types (`P1Code`, `P2Code`, …), so the type system stops a phase-3 bit from being tested against a phase-4 power. `Power` becomes an enum keyed on phase.
   - **Newtypes:** `PlayerId(u8)`, `CardIdx(u16)`, `DesignId(u16)`, `Vp(i16)`, `GoodType`, `Action`, `Phase`, `Expansion`, `ChoiceKind`.

3. **Bit-exact parity mode first, then optimize behind it.**
   - Keep the LCG as the engine RNG. A `GameRng` trait allows swapping in `rand_xoshiro` for non-parity experiments.
   - Keep the incremental net forward pass with f64, in the same summation order.
   - Once parity is locked in by tests, add a fast path gated by a feature or option: f32 SIMD dense recompute, a better eval cache, and parallel self-play. It is benchmarked separately and **not** bit-exact.

4. **Throughput via parallelism outside the game loop.** C has none.
   - `rftg sim` / `rftg bench`: `rayon` over independent games. Nets are read-only (`Arc<Net>`); each thread has its own eval cache and scratch buffers.
   - `rftg train`:
     - `--parity` mode is sequential and reproduces C exactly.
     - Default mode is **parallel self-play**: N workers play with a snapshot of the nets, send their gradient/trajectory batches to a learner thread, and pick up refreshed weights every K games. This is a deliberate algorithmic change, documented and opt-out.

5. **Nets: binary at runtime, text for compatibility.**
   - Load and save the original `.net` text format, so we interoperate with existing nets and the C tools.
   - Convert the 74 shipped nets with `build.rs` (or a one-time `rftg net convert`) into a compact binary form: little-endian f64 plus an input-name table, zstd-compressed. The estimate is about 12 MB, compared with 92 MB of text. It is embedded in the binary with `include_bytes!`.
   - A `--net-dir` override loads from disk instead.

6. **`no_std` for core: no.** `rftg-core` will be `#![forbid(unsafe_code)]`, do no I/O (it parses from `&str`), and depend only on `bitflags`, `arrayvec`, `thiserror` and optional `serde`. True `no_std` buys nothing for this project (no embedded/WASM-without-std target), and `alloc`-only would be easy to add later if needed.

7. **Licensing.** The C source is GPL-2.0-or-later, and a translation is a derivative work. The Rust workspace will be `license = "GPL-2.0-or-later"`, keeping original copyright notices. The image bundle keeps the Rio Grande notice.

---

## 3. Workspace layout

```
Cargo.toml                 # [workspace], shared deps, release profile (lto="fat", codegen-units=1, panic="abort")
rust-toolchain.toml        # pin stable (1.91), edition 2024
crates/
  rftg-core/               # pure, deterministic rules engine — no I/O, no threads
    src/ids.rs             #   newtypes
    src/cards/{parse,library,power}.rs   # cards.txt parser → Library (embedded via include_str!)
    src/campaign.rs
    src/state.rs           #   Game, Player, Card, zones
    src/rng.rs             #   LCG (parity) + GameRng trait
    src/choice.rs          #   ChoiceKind, ChoiceRequest, ChoiceLog, replay cursor
    src/decider.rs         #   Decider trait, Seats
    src/engine/{round,explore,develop,settle,consume,produce,search,goals,takeover,score}.rs
    src/legal.rs           #   devel_callback/payment/settle_legal… as pure fns
  rftg-ai/                 # agents + learning
    src/net/{mod,io_text,io_bin,train}.rs   # incremental fwd pass, backprop, .net compat
    src/features/{eval,role}.rs             # input encoding + generated input names
    src/search/{action,advanced,choices}.rs # ai_choose_* family
    src/sim.rs             #   simulate_game / complete_turn, scratch arenas
    src/agents/{neural,random,greedy}.rs    # Decider impls
    src/train/{td,selfplay,parallel}.rs
  rftg-io/                 # save/load (RFTG Save text), XML export (quick-xml), images.data reader, net embedding
  rftg-gui/                # eframe/egui front-end (HumanDecider over channels)
  rftg/                    # THE binary: `rftg` with clap subcommands
  rftg-parity/             # dev-only: build.rs compiles original C (via `cc`) + FFI harness; golden tests
  (rftg-py/)               # optional later: pyo3 bindings for external RL (gym-like step API)
benches/                   # divan benchmarks: clone, round rollout, eval_game, full game
```

**One binary, subcommands:**

```
rftg                      # no args → launches GUI (double-clickable)
rftg play  [-e 3 -p 4 -a --no-goals --campaign NAME --load file]
rftg sim   -e 2 -p 4 -n 10000 [--seed 1] [--threads N] [--agents neural,random,…] [--json]
rftg train -e 0 -p 2 [--games 25000 --factor-schedule 100x100,1] [--parity] [--out nets/]
rftg bench [--quick]
rftg net   dump|convert|diff <file>
rftg replay <save|export.xml> [--to xml|json|text] [--stylesheet …]
```

Distribution: `cargo install --path crates/rftg`, plus GitHub-Actions release binaries for macOS/Linux/Windows (via cargo-dist). `images.data` sits next to the binary or in the platform data dir (`directories` crate). If it is missing, the GUI falls back to text-rendered cards, so the game always launches.

---

## 4. Dependency stack

| Purpose | Crate | Where |
|---|---|---|
| Bitmasks | `bitflags` 2 | core |
| Fixed-capacity collections | `arrayvec` (choice lists, per-player small arrays), `smallvec` where spills are rare | core, ai |
| Errors | `thiserror` 2 (libs), `anyhow` (bin) | all |
| Serialization | `serde` + `serde_json` (sim/bench reports, JSON export), `quick-xml` (RftgExport compatibility) | io, bin |
| Compression | `zstd` (embedded nets) | io/build |
| CLI | `clap` 4 (derive) | bin |
| Logging | `tracing` + `tracing-subscriber` (env-filter). Game log messages go through a `GameLog` sink trait in core, not via tracing | bin, gui |
| Parallelism | `rayon` (sims), `crossbeam-channel` (GUI↔engine, train workers) | ai, bin, gui |
| RNG (non-parity) | `rand_core` + `rand_xoshiro` | core (feature), ai |
| Hashing | `rustc-hash` (FxHashMap for eval cache) | ai |
| GUI | `eframe`/`egui`, `image` (jpeg feature only) | gui |
| Paths/prefs | `directories`, `toml` (prefs file replacing GKeyFile) | gui, bin |
| Testing | `proptest`, `insta` (snapshots), `cc` (build C oracle), `divan` (benches) | dev |
| Optional | `pyo3` + `maturin` (Python RL bindings), `axum`+`tokio`+`sqlx` (online server rewrite) | later |

Deliberately **not** used: async in core/AI (pure CPU work, so rayon is the right tool), ECS frameworks (the state is small and fixed), and `ndarray`/BLAS (a 50-unit hidden layer is too small for them; hand-written loops autovectorize).

---

## 5. Testing & parity strategy

The original builds headless with just `gcc engine.c init.c ai.c learner.c net.c -lm`. I verified this on this machine. `rftg-parity`'s `build.rs` compiles that same C (renaming symbols where needed) into a static lib, together with a small C test harness. Every `cargo test` therefore runs against the real reference. Four layers:

1. **Card-library parity.** C `read_cards` vs Rust parser. Dump every design field (name, type, cost, vp, per-expansion counts, flags, powers, bonuses) from both and assert equality for all 280 designs × 7 expansions.

2. **Engine-only parity (rules), with no AI involved.**
   - The harness plays games with a **seeded random decider** in both languages. It picks uniformly among the legal options the engine offers, using a separate LCG stream.
   - After each phase it compares a canonical state digest: every card's owner/where/goods/misc, each player's VP, prestige, goals, and the action vector.
   - On mismatch, the test prints the first diverging phase and both states (via `insta`).
   - Run thousands of seeds × every expansion × player count × advanced/goal/takeover flags. This is the main rules guarantee.

3. **Choice-log replay parity.**
   - Generate C games with the full AI (`learner -r SEED`), record each player's choice log, start seed and final scores, and store a corpus under `tests/golden/`.
   - Rust replays each log and must reach identical final scores and state digests. This also proves save-file compatibility.
   - Real `RFTG Save` and XML-export files go into the corpus too.

4. **AI and training parity (bit-exact).**
   - Load a shipped net and compare `eval_game` and `predict_action` outputs on a corpus of states, exactly or within ≤1 ULP.
   - Run `rftg train --parity -e 0 -p 2 -n 5 --seed 7`. The resulting `.net` must be **byte-identical** to the C learner's (already confirmed deterministic).

Plus:

- **proptest invariants** (on random legal play):
  - Card conservation: 328 cards across zones, each exactly once.
  - The VP pool never goes negative except at the end trigger.
  - Goods only sit on worlds.
  - Clone-then-step equals step on the original.
  - Replaying the log always equals live play.
  - Legal-move generators never offer an option the engine then rejects.
- **Fuzzing** (`cargo fuzz`, later) of the cards/campaign/save parsers.
- **Benchmarks (divan), tracked in CI:**
  - `Game::clone`
  - Rollout to the end of the round
  - `eval_game`
  - Full AI game (2p base / 4p RvI)
  - Games per second with N threads
- **Targets:**
  - At least 1× C single-threaded in parity mode.
  - At least 2× C single-threaded in the optimized path.
  - Near-linear scaling with cores for `sim`.

---

## 6. Delivery plan (vertical slices)

Each slice ends with green tests and a working CLI command.

| # | Slice | Done when |
|---|---|---|
| 0 | **Scaffold**: workspace, toolchain pin, CI (fmt, clippy `-D warnings`, test), `rftg-parity` building the C oracle | `cargo test` compiles and calls into C |
| 1 | **Data models & card loading**: newtypes, power bitflags, `cards.txt` + `campaign.txt` parsers, `Library` | Layer-1 parity green; `rftg cards list -e 3` |
| 2 | **Core state machine**: state, LCG, choice log, `Decider`, all phases, goals, takeovers, prestige/search, scoring, campaigns; random decider | Layer-2 parity green on all configs; proptest invariants; `rftg sim --agents random` |
| 3 | **Save/load/export**: `RFTG Save` read/write, XML export (works with the existing XSLTs), replay | Layer-3 parity green; `rftg replay` |
| 4 | **AI**: net I/O (text + embedded binary), features, incremental forward pass, eval cache, simulation, all 24 `ai_choose_*`, role prediction, action search | Layer-4 eval/role parity; AI-vs-AI results identical to C for fixed seeds; `rftg sim --agents neural` |
| 5 | **Training & benchmark runner**: parity trainer, parallel self-play trainer, `net dump/convert/diff`, `bench` | Byte-identical nets in `--parity`; throughput report vs C baseline |
| 6 | **GUI**: egui table view, hand/tableau, choice prompts for all 25 choice kinds, undo/redo, save/load, options/campaign picker, images.data rendering | `rftg` launches and plays a full game vs AI |
| 7 | *(optional)* pyo3 bindings; online server (axum/WebSocket) replacing the MySQL server | — |

The order matches the requested slices (data → state machine → agents → runner). Save/load moved earlier because the replay corpus is the cheapest strong parity check, and the GUI comes after the headless parts are proven.

**Biggest risks:**

- **Engine size and implicit ordering.** The 14.7k-line engine relies on ordering, such as linked-list iteration order and `start_*` snapshots. Layer-2 parity, which diffs per phase, is designed to localize these divergences fast.
- **AI simulation tricks.** The AI writes past the shared log, and `simulation`-flag behaviour is spread across about 126 sites. These are ported faithfully first and cleaned up later.
- **Float parity in the nets.** This is mitigated by mirroring the incremental summation order exactly in parity mode.
