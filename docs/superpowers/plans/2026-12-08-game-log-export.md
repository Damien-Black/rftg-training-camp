# Game Log Export, AI Coach Analysis & Replay Viewer — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Record each human-vs-AI GUI game as one self-contained JSON file (human's view only), analyze it after the fact with the neural-net AI, and step through it in a replay viewer.

**Architecture:** A `Recorder` (shared `Arc<Mutex<_>>` between the game thread's `GuiControl` and the UI) builds a `GameRecord` of steps (redacted view + log lines + decision). Analysis replays the recorded choice logs through the engine with a feeder `Control`; at each human decision a dedicated analyst `Ai` answers on a clone and evaluates win probability. The egui app gets Export / Open replay menu items, autosave to `/tmp/rftg-coach/`, and a replay mode with navigation.

**Tech Stack:** Rust 2024, egui/eframe 0.33, serde + serde_json, rfd (native dialogs).

**Spec:** `docs/superpowers/specs/2026-12-08-game-log-export-design.md`

## Global Constraints

- `rftg-core` / `rftg-ai` behavior must not change; `cargo test -p rftg-parity` must still pass.
- Snapshots contain only what the human could see: never opponents' hand contents, deck, or discard contents.
- Target export size ≤ ~350 KB for a typical game (steps written one compact JSON object per line).
- Autosave directory: `/tmp/rftg-coach/`; file name `rftg-YYYYMMDD-HHMMSS-seed<seed>.json`.
- Format identifier `"format": "rftg-training-log"`, `"version": 1`.
- Build mismatch does not refuse analysis (deviation from spec, agreed rationale: every rebuild would otherwise orphan saved games); divergence during replay is an error whose message names both builds.
- All AI/engine work runs on threads with `AI_STACK` stack size.

## Review Focus

1. Mid-game export / abandoned game → file loads, viewer works, Analyze analyzes the decisions present and marks `analysis.partial = true` (test in Task 4).
2. Human seat rotated away from seat 0 at game start (lowest start world rule) → the human is still "you" in every view and replay logs map back to original seats (test in Task 3, 2–4 players).
3. Opponent hand / explore-draw cards leaking into a `view` → redaction test (Task 2) and full-game scan (Task 3).
4. Analyze on a file whose replay diverges (edited file or engine change) → clear error, file not overwritten (test in Task 4).
5. Opening a non-RFTG / corrupt JSON in the viewer → error message in the UI, app keeps running (test in Task 3 `load` error path).

---

### Task 1: Read-only role-score capture in the AI

**Files:**
- Modify: `crates/rftg-ai/src/ai/mod.rs` (Ai struct + `Ai::new`)
- Modify: `crates/rftg-ai/src/ai/choose_a.rs` (`ai_choose_action`, after the best-score loop)
- Modify: `crates/rftg-ai/src/ai/predict.rs` (`ai_choose_action_advanced`, where `b_a` is final)
- Test: `crates/rftg-parity/tests/ai.rs` (add test; existing tests unchanged)

**Interfaces:**
- Produces:
  ```rust
  #[derive(Clone, Copy, Debug, PartialEq)]
  pub struct RoleScore { pub actions: [i32; 2], pub score: f64 } // actions[1] == -1 unless advanced
  // on Ai:
  pub capture_role_scores: bool,       // default false
  pub role_scores: Vec<RoleScore>,     // filled by ai_choose_action when capture is on
  ```
  Scores are normalized to win-probability scale: non-advanced `scores[i] / prob_used`, advanced `scores[i] / used` (verify the accumulator in `ai_choose_action_aux` / `_advanced_aux` and divide by whatever total probability weight was summed). Entries only for outputs that were actually evaluated (score > 0). Advanced actions from `ai.adv_combo[i]`; non-advanced from `ai.role_out[i]`.

- [ ] **Step 1: Failing test** `role_scores_capture_matches_choice` in `crates/rftg-parity/tests/ai.rs`: play a Rust AI game (base, 3p, seed 7) with a wrapping `Control` that, on `CHOICE_ACTION`, sets `ai.capture_role_scores = true`, calls the AI, then asserts `!ai.role_scores.is_empty()`, every `score` in `0.0..=1.0`, and the max-score entry's `actions[0]` equals the action written to the log. Repeat for advanced 2p (seed 11), comparing both actions.
- [ ] **Step 2:** `cargo test -p rftg-parity role_scores` → FAIL (field missing).
- [ ] **Step 3:** Implement capture (copy only; no change to control flow or training).
- [ ] **Step 4:** `cargo test -p rftg-parity` → all PASS (new test + existing parity).
- [ ] **Step 5:** Commit `AI: optional read-only capture of per-role scores`.

### Task 2: Record types, redacted view, answer descriptions

**Files:**
- Modify: `crates/rftg-gui/Cargo.toml` (add `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`)
- Modify: `crates/rftg-gui/src/control.rs` (`GameSetup`: derive `Serialize, Deserialize, PartialEq`)
- Modify: `crates/rftg-gui/src/labels.rs` (move `action_name` + `ACTION_LABEL` here from `app.rs`, `pub(crate)`)
- Create: `crates/rftg-gui/src/record.rs` (types, README const, `view_of`, save/load)
- Create: `crates/rftg-gui/src/describe.rs` (`describe_answer`, `describe_options`, `decision_kind`)
- Modify: `crates/rftg-gui/src/lib.rs` (`pub mod record; pub mod describe; pub mod recorder; pub mod analyze;` as tasks land)
- Test: unit tests in `record.rs` / `describe.rs`

**Interfaces (produces):**
```rust
// record.rs — all derive Serialize, Deserialize, Clone, Debug, PartialEq
pub struct GameRecord { format: String, version: u32, readme: String, setup: GameSetup, you: String,
    players: Vec<String>, steps: Vec<Step>, result: Option<GameResult>, analysis: Option<AnalysisInfo>, replay: ReplayInfo }
pub struct Step { i: usize, round: i32, phase: String, kind: StepKind, log: Vec<String>, view: View, decision: Option<Decision> }
pub enum StepKind { Start, Phase, Decision, End }            // serde rename_all = "snake_case"
pub struct View { you: PlayerView, players: Vec<PlayerView>, vp_pool: i32, deck: usize, discard: usize, goals: Vec<GoalView> }
pub struct PlayerView { name: String, you: bool, hand: Option<Vec<String>>, hand_count: usize, tableau: Vec<String>,
    goods_on: Vec<String>, vp_chips: i32, score: i32, military: i32, prestige: Option<i32>, actions: Vec<String>, goals: Vec<String> }
pub struct GoalView { name: String, claimed_by: Vec<String>, available: bool }
pub struct Decision { index: usize, kind: String, prompt: String, options: Vec<String>, shown: Vec<String>, you_chose: String,
    ai_would_choose: Option<String>, agree: Option<bool>, win_prob: Option<f64>, option_scores: Option<Vec<OptionScore>> }
pub struct OptionScore { option: String, score: f64 }
pub struct GameResult { scores: Vec<(String, i32)>, winners: Vec<String> }
pub struct AnalysisInfo { done: bool, partial: bool, decisions: usize, agreed: usize, at_unix: u64, nets: Vec<String>, build: String }
pub struct ReplayInfo { build: String, setup: GameSetup, logs: Vec<Vec<i32>> }   // logs by ORIGINAL seat
pub const BUILD: &str;            // env!("CARGO_PKG_VERSION") + "+" + option_env!("RFTG_GIT_HASH").unwrap_or("dev")
pub const README: &str;           // LLM-facing explanation of every field (see Step 3)
pub fn view_of(g: &Game, human_seat: i32) -> View;
pub fn phase_name(g: &Game) -> String;   // same mapping as app.rs status_line
impl GameRecord { pub fn to_json(&self) -> String; pub fn from_json(s: &str) -> anyhow::Result<GameRecord>;
                  pub fn save(&self, path: &Path) -> anyhow::Result<()>; pub fn load(path: &Path) -> anyhow::Result<GameRecord> }
// describe.rs
pub fn decision_kind(type_: i32) -> &'static str;                         // "Choose action", "Discard", ...
pub fn describe_answer(req: &DecisionRequest, rv: i32, list: Option<&[i32]>, special: Option<&[i32]>) -> String;
pub fn describe_options(req: &DecisionRequest) -> Vec<String>;
```
Fields are `pub`. Card text = design name, e.g. `"Alpha Centauri"`. `view_of` mirrors `app.rs` (`table_area`/`player_area`/`status_line`): tableau = `WHERE_ACTIVE` sorted by `order`; `goods_on` = tableau cards with `num_goods > 0`; `score` from a `score_game_player` clone; `actions` only when `g.cur_action >= ACT_SEARCH`; `hand` = `Some` only for the human; `players` lists opponents in seat order after the human. `describe_answer` encodes per type exactly as `DecisionRequest::answer` decodes: `CHOICE_ACTION` → action names joined " + "; Options-widget types (SETTLE, TAKEOVER_PREVENT, CONSUME, PRODUCE, SEARCH_*, OORT_KIND) → the label of the matching `req.options` entry (`Pair(list[0], special[0])`, `Rv(rv)`, or `Nothing` when list empty), fallback card names; PLACE/ANTE/KEEP → card `rv` or "nothing"; TAKEOVER → "<target> using <power card>" or "no takeover"; LUCKY → number; other types → card names of `list` then `special`, or "nothing".
`to_json`: pretty top level, but each element of `steps` serialized compact on its own line.

- [ ] **Step 1: Failing tests:** `view_hides_opponent_hands` (play a scripted 3p game to round 3 using `GameSetup::make_game` + an all-random `Control` copied from `tests/full_games.rs` `Scripted`, stop at the first `make_choice` in round ≥ 3 by setting `g.game_over = 1`; then for human seat 0: `view.you.hand` has exactly the human's hand names; no `PlayerView` other than `you` has `hand: Some`; every name in all `tableau`s is a `WHERE_ACTIVE` card of that player); `json_round_trip` (build a record with two steps → `from_json(to_json())` == original; each step on one line); `describe_action_answer` (`CHOICE_ACTION` answer `[ACT_DEVELOP, -1]` → "Develop"; prestige flag → "Prestige Develop").
- [ ] **Step 2:** `cargo test -p rftg-gui --lib` → FAIL.
- [ ] **Step 3:** Implement. README must say: you are the player named in `you`; steps are chronological; `view` is exactly what the player could see; `log` lines are what happened after that snapshot; `decision.win_prob` is the AI's estimated chance the player wins at that moment (before choosing); `ai_would_choose`/`agree` come from the AI playing the same seat with the same info; `option_scores` are per-role win estimates; absent analysis fields mean "not analyzed yet"; ignore `replay` (opaque numbers used by the program; it implicitly encodes hidden cards).
- [ ] **Step 4:** `cargo test -p rftg-gui --lib` → PASS.
- [ ] **Step 5:** Commit `GUI: game record format, redacted views, decision descriptions`.

### Task 3: Recorder wired into GuiControl

**Files:**
- Create: `crates/rftg-gui/src/recorder.rs`
- Modify: `crates/rftg-gui/src/control.rs` (`GuiControl` gets `pub recorder: Arc<Mutex<Recorder>>`; `GameHandle` gets `pub recorder: Arc<Mutex<Recorder>>`; hooks in `make_choice`, `message`, `private_message`, `notify_rotation`; `play_game` calls `recorder.finish(g)` after `declare_winner`)
- Create: `crates/rftg-gui/build.rs` (sets `RFTG_GIT_HASH` from `git rev-parse --short HEAD`, silently skipped on failure; `rerun-if-changed=../../.git/HEAD`)
- Test: `crates/rftg-gui/tests/game_record.rs`; move shared helpers (`Rng`, `candidates`, `decide`, `Stats`, `ScriptedHuman`, `net_dirs`, `big_stack`) to `crates/rftg-gui/tests/common/mod.rs` and `mod common;` from both test files.

**Interfaces:**
- Consumes: Task 2 types, `describe_*`, `view_of`.
- Produces:
  ```rust
  pub struct Recorder { /* setup, steps, rotations, num_players, latest logs by original seat, result */ }
  impl Recorder {
      pub fn new(setup: GameSetup, g: &Game) -> Recorder;      // pushes a Start step
      pub fn on_message(&mut self, g: &Game, human_seat: i32, msg: &str, tag: &str); // tag==FORMAT_PHASE → new Phase step (view_of(g)) then the line; else append line to last step
      pub fn on_decision(&mut self, req: &DecisionRequest, answer: &Answer, human_seat: i32); // only called for non-auto; Decision step, index = count so far
      pub fn on_rotation(&mut self);                            // who==0 rotation
      pub fn sync_logs(&mut self, g: &Game);                    // copy g.logs → original-seat order: orig j ← seat (j - rotations).rem_euclid(n)
      pub fn finish(&mut self, g: &Game);                       // End step (final view), result, sync_logs
      pub fn record(&self) -> GameRecord;                       // snapshot usable mid-game
      pub fn decisions(&self) -> usize;
  }
  pub fn autosave_dir() -> PathBuf;                              // /tmp/rftg-coach
  pub fn autosave(rec: &GameRecord) -> anyhow::Result<PathBuf>;  // creates dir, file name per Global Constraints
  ```
  Log lines are trimmed of trailing newlines. `sync_logs` is called after every decision and in `finish`. Auto-answered decisions are not recorded as steps.

- [ ] **Step 1: Failing tests** in `tests/game_record.rs` (all inside `big_stack`):
  - `records_full_game` for (exp 0, 2p), (exp 2, 4p), (exp 3, 2p advanced): play with `GuiControl` + scripted human + AI; `rec = ctl.recorder.lock().record()`; assert first step `Start`, last `End`, `result.is_some()`, number of `Decision` steps == number of non-auto requests the scripted human saw, every decision has non-empty `you_chose` and `options`, every step's `view.you.you == true` and its name equals `rec.you`.
  - `record_never_leaks_hidden_cards`: in the scripted human's `decide`, capture `req.game` and the step count; for each captured game compute the set of design names that are ONLY in opponents' hands / deck / discard (not visible anywhere: not in any tableau, not in the human's hand, not in `req.eligible`/`req.shown`); assert none of those names appears in the JSON of the matching step's `view`.
  - `replay_logs_reproduce_game`: build `Game` from `rec.replay.setup.make_game()`, `set_log(j, &rec.replay.logs[j])` for all seats, run engine with the panicking `Replay` control → same `end_vp` per original seat as `rec.result`.
  - `size_budget`: exp 2, 4p game → `rec.to_json().len() < 350_000`.
  - `load_rejects_garbage`: `GameRecord::from_json("{}")` and `from_json("not json")` → `Err`, and a record with `format != "rftg-training-log"` → `Err`.
- [ ] **Step 2:** `cargo test -p rftg-gui --test game_record` → FAIL.
- [ ] **Step 3:** Implement recorder + hooks.
- [ ] **Step 4:** `cargo test -p rftg-gui` → PASS (incl. existing `full_games`).
- [ ] **Step 5:** Commit `GUI: record every game (views, log, decisions)`.

### Task 4: Retrospective analysis

**Files:**
- Create: `crates/rftg-gui/src/analyze.rs`
- Test: `crates/rftg-gui/tests/game_record.rs` (add)

**Interfaces:**
- Consumes: Task 1 `capture_role_scores`/`role_scores`; Task 2/3 types.
- Produces:
  ```rust
  pub struct Progress { pub done: AtomicUsize, pub total: AtomicUsize, pub cancel: AtomicBool }
  pub fn analyze(rec: &GameRecord, net_dirs: &[PathBuf], progress: &Progress) -> anyhow::Result<GameRecord>; // returns analyzed copy
  ```
  Algorithm: `g = rec.replay.setup.make_game()`; `set_log` for every AI original seat; human (original seat 0) log NOT preloaded. Analyst `Ai::new(NetConfig{dirs, save_dir: None})`, `factor = 0.0`, `ai_initialize(&mut analyst, &mut g, 0, 0.0)`. Run `begin_game`/`game_round` loop/`score_game`/`declare_winner` with a feeder `Control`:
  - AI seat asks for a choice (its log ran out) → mark partial, `g.game_over = 1`.
  - Human seat: build `DecisionRequest::new(g.clone(), …)`. If not `auto`: k-th decision → on `g.clone()`: `analyst.capture_role_scores = type_ == CHOICE_ACTION`; call `analyst.make_choice` on copies of list/special/counts; parse the record appended to the clone's `logs[who]` (format `[type, rv, nl, list…, ns, special…]`) → `describe_answer`; `win_prob = eval_game(&mut analyst, &mut g.clone(), who)`; `option_scores` from `role_scores` (labels via `action_name`, joined " + " for advanced pairs), sorted descending; `agree` = AI's answer text == step's `you_chose`... compare the raw answers (rv/list/special, list order-insensitive) not text. Write into the k-th `Decision` step; bump `progress.done`. Then append the next recorded human record via `g.log_choice`; if the recorded record's type ≠ `type_` → `bail!("replay diverged at decision {k} (recorded with {rec build}, this is {BUILD})")`. If the human log is exhausted → partial, `g.game_over = 1`.
  - `cancel` set → `bail!("cancelled")`.
  - `total` = number of Decision steps. After a full (non-partial) replay, compare final `end_vp` per original seat with `rec.result`; mismatch → divergence error.
  - Fill `analysis = AnalysisInfo{done: true, partial, decisions, agreed, at_unix, nets: dir list, build: BUILD}`.
  Must run on an `AI_STACK` thread (callers' responsibility; document it).

- [ ] **Step 1: Failing tests:** `analyze_full_game` (2p base and 2p advanced): every Decision step gets `ai_would_choose`, `agree`, `win_prob` in `0.0..=1.0`; every "Choose action" step has non-empty `option_scores`; `analysis.done && !analysis.partial`. `analyze_partial_game`: record, then truncate `steps` after the 10th decision and truncate the human log in `replay.logs[0]` to the length synced at that decision (use a recorder clone taken mid-game via the scripted human callback) → `analysis.partial`, first 10 decisions analyzed. `analyze_detects_divergence`: flip the type of one human log record → `Err` containing "diverged". `analyze_cancel`: `cancel` pre-set → `Err("cancelled")`.
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test -p rftg-gui` → PASS.
- [ ] **Step 5:** Commit `Coach: retrospective AI analysis of recorded games`.

### Task 5: `rftg analyze` CLI

**Files:** Modify `crates/rftg/src/main.rs` (new `Analyze { file: PathBuf, #[arg(long, env="RFTG_NET_DIR")] net_dir: Option<PathBuf> }` subcommand; runs on the existing `AI_STACK` worker; prints `analyzing k/n` to stderr every decision; writes result back to the same file; prints summary "agreed with AI on A of N decisions").

- [ ] **Step 1:** Implement. **Step 2:** Verify manually: produce a record via a test helper or the GUI export, then `cargo run -- analyze /tmp/rftg-coach/<file>.json` → file updated, `analysis.done: true`. **Step 3:** Commit `CLI: rftg analyze`.

### Task 6: GUI export, open, autosave

**Files:** Modify `crates/rftg-gui/Cargo.toml` (`rfd = "0.15"`), `crates/rftg-gui/src/app.rs`.

- Game menu: **Export game log…** (enabled when a game or replay is loaded; `rfd::FileDialog::new().set_directory(autosave_dir()).set_file_name(default name).add_filter("JSON", &["json"]).save_file()`), **Open replay…**, **Close replay** (in replay mode).
- Autosave via `recorder::autosave` when: `ToUi::GameOver` arrives; a new game starts while one is in progress with ≥ 1 decision; app exits (`eframe::App::on_exit`) mid-game with ≥ 1 decision. Show the saved path in the log panel / status ("Saved to …").
- Errors (save/load) shown via the existing `self.error` display.

- [ ] **Step 1:** Implement. **Step 2:** `cargo build` clean (no warnings); manual check with `cargo run`: play a few decisions, Export → file exists; start a new game → autosave file appears in `/tmp/rftg-coach/`. **Step 3:** Commit `GUI: export game log, autosave to /tmp/rftg-coach`.

### Task 7: Replay viewer

**Files:**
- Create: `crates/rftg-gui/src/replay.rs` (pure navigation + analysis job state)
- Modify: `crates/rftg-gui/src/app.rs` (replay mode rendering)

**Interfaces:**
```rust
pub struct ReplayNav { pub idx: usize, pub len: usize }
impl ReplayNav { pub fn start(&mut self); pub fn end(&mut self); pub fn step(&mut self, delta: isize); // clamped
                 pub fn next_disagreement(&mut self, rec: &GameRecord) -> bool; }  // first step > idx with decision.agree == Some(false); wraps? no — returns false if none
pub struct AnalysisJob { pub progress: Arc<Progress>, pub result: Arc<Mutex<Option<anyhow::Result<GameRecord>>>>, pub thread: JoinHandle<()> }
pub fn spawn_analysis(rec: GameRecord, net_dirs: Vec<PathBuf>) -> std::io::Result<AnalysisJob>; // AI_STACK thread
```
App: `replay: Option<ReplayState { path: Option<PathBuf>, rec: GameRecord, nav: ReplayNav, job: Option<AnalysisJob> }>`. In replay mode:
- Top nav bar: `⏮ Start`, `−5`, `◀ Prev`, `Step i+1 / n · Round r · Phase`, `Next ▶`, `+5`, `End ⏭`, `⚑ Next disagreement` (disabled until analyzed). Keys: ←/→ = ∓1, Shift+←/→ = ∓5, Home/End.
- Central area: for each `PlayerView` (opponents then you) a header line (name, Score, VP chips, Hand count, Military, Prestige, Actions, Goals — same labels as `player_area`) and the tableau drawn with `self.card(ui, design, look)` where design is looked up by name in `library().designs` (fallback: text label) and `look.goods = 1` for names in `goods_on`; your hand below.
- Log panel shows the current step's `log` lines (same tag colouring is not available — plain text).
- Bottom panel: if `decision`: kind + prompt, options list, "You chose: …", and when analyzed "AI would choose: …" (red if `agree == Some(false)`, green otherwise), "Win chance: NN%", and a two-column role-score table with your pick and the AI's pick highlighted. If not analyzed: **Analyze game** button → `spawn_analysis`; while running a progress bar `done/total` and **Cancel**; on completion replace `rec`, and if `path` is set save back to it (else keep in memory; Export saves).
- Live-game decision UI is untouched; starting a new game exits replay mode.

- [ ] **Step 1: Failing tests** (unit, `replay.rs`): `nav_clamps` (len 10: `step(-5)` at 2 → 0; `step(5)` at 8 → 9; `end()` → 9); `next_disagreement_finds_and_stops` (steps with agree [None, Some(true), Some(false), Some(false)], idx 0 → 2 → 3 → returns false, stays 3).
- [ ] **Step 2:** run → FAIL. **Step 3:** Implement `replay.rs` + app rendering. **Step 4:** `cargo test -p rftg-gui` → PASS; `cargo build` without warnings.
- [ ] **Step 5:** Manual check via `cargo run`: open an exported file, navigate with buttons and keys, Analyze shows progress and then AI picks / win chance / role scores; Next disagreement jumps.
- [ ] **Step 6:** Commit `GUI: replay viewer with AI coach analysis`.

### Task 8: Docs and final verification

- [ ] Add a "Reviewing your games" section to `readme.md` (export, `/tmp/rftg-coach/`, Analyze, `rftg analyze`, giving the JSON to Claude).
- [ ] `cargo test --workspace` → PASS; `cargo build` → no warnings.
- [ ] Commit `Docs: reviewing games with the coach`.
