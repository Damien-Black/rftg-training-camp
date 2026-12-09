# Game log export, AI coach analysis, and replay viewer

Date: 2026-12-08 · Branch: `rust-port` · Crates touched: `rftg-gui`, `rftg-ai` (read-only hooks)

## Intent

The player wants to get better at Race for the Galaxy by reviewing games they
played against the neural-net AI in the desktop GUI. Two consumers of the same
record:

1. **Claude, as a coach.** The player hands the exported file to Claude and asks
   for a critique. The file must be self-explanatory to an LLM and small enough
   to fit comfortably in context.
2. **The player, in the app.** Load a saved game and step through it: next /
   previous step, ±5 steps, jump to start / end.

At every one of the player's decisions the record shows what the player could
see and what they chose. On demand ("Analyze"), the AI replays the recorded game
and adds, at each of those decisions, what it would have chosen from the same
seat and its estimate of the player's win probability. Analysis cost is paid at
review time, never during play.

## Goals

- Record every human decision with: the information visible to the human at
  that moment, the options offered, the human's answer, the AI's preferred
  answer, and win probability.
- For role (action) selection, record the AI's score for **every** role
  option, so "you picked Explore (31%), AI preferred Develop (36%)" is possible.
- Record what happened between decisions (opponents' plays, phase results) via
  the existing game log lines and phase-boundary snapshots.
- Export everything as **one self-contained JSON file** (approach chosen by the
  player).
- A replay viewer in the GUI that renders from that file alone.

## Non-goals

- Per-option scores for non-role decisions (settle/develop placement, discards,
  payment, consume, …). These only get "AI's pick" + win probability. Possible
  follow-up; it would require changing each `ai_choose_*` routine.
- Revealing hidden information (opponents' hands, deck order) in the export or
  viewer, even after the game ends.
- Resuming play from a replay, or a "what if I'd chosen differently" branch.
- Importing C-version saves / the old XML export.

## Anti-goals (failure even if it "works")

- **Leaking hidden info.** Anything the human could not have known at that
  moment (opponent hand contents, deck, AI's private explore draws) must not be
  in a snapshot. A coach working from leaked info gives wrong advice.
- **Changing AI opponent behavior.** Turning analysis on must not change what
  the AI opponents do. Keep C parity of `rftg-ai` intact (existing parity tests
  must keep passing).
- **Export too big for Claude.** Target ≤ ~100k tokens for a typical 2–4 player
  game (roughly ≤ 350 KB of JSON).

## Approaches considered

Analysis timing: **retrospective (chosen by the player)** over live. The file
stores the seed and all players' choice logs; Analyze replays the game through
the engine and runs the analyst at each human decision. Same results as live
analysis, no delay while playing, and old games can be re-analyzed with better
networks. Trade-off: replay is only guaranteed with the build that recorded the
game (store the build version; refuse with a clear message on mismatch).


1. **Self-contained JSON with redacted snapshots (chosen).** Each step stores the
   human's view, log lines, and decision/analysis. Claude reads it directly; the
   viewer loads the same file. Also stores setup + seed + choice logs so a future
   tool could re-simulate/re-analyze. Trade-off: size must be managed by
   choosing snapshot points carefully.
2. Seed + choice logs only, rebuild on load. Tiny files, re-analyzable, but
   depends on deterministic replay staying exact across versions, and needs a
   separate export step for Claude. Rejected: more fragile, less direct.

Scoring: AI pick + win probability on every decision, full per-option scores on
role selection (player agreed). Other per-option scores deferred.

## Design

### When data is captured

All capture happens on the game thread in `GuiControl`
(`crates/rftg-gui/src/control.rs`), which already sees every decision
(`make_choice`), every public/private message (`message`, `private_message`),
and the game state.

A **step** is created:

- at every human decision (before the human answers; the answer and analysis are
  filled in after),
- at the start of each phase / round boundary (snapshot of the visible state, so
  opponents' moves between decisions are visible in the replay),
- at game end (final scores).

Log lines are attached to the step during which they arrived. Auto-answered
decisions (`req.auto`, no real choice) are recorded as log context only, not as
decisions.

### Redacted view ("what I could see")

Built from `&Game` for the human seat:

- Round, phase, actions selected by each player (once revealed), VP pool
  remaining, deck/discard sizes.
- Per player: name, is-you, tableau (card name + design id + goods on it, in
  order), hand **count**, VP chips, prestige, current score, goals claimed /
  progress (when goals are on).
- For the human: hand contents (names + design ids).
- Cards shown to the human during the decision (e.g. explore draws, start-world
  choices) come from the decision request's eligible cards.

Seat rotation (`notify_rotation`) must be handled: the record uses stable player
identities (the human is always "you"; AIs keep their colour names).

### AI analysis ("coach") — retrospective

- Triggered by **Analyze** (button in the replay viewer; also a CLI subcommand,
  e.g. `rftg analyze <file.json>`, for convenience). Runs on a background thread
  with `AI_STACK`, shows progress (decision k / n), can be cancelled, and writes
  the results back into the same JSON file (and the viewer refreshes).
- Replays the recorded game: a replay `Control` feeds every player's recorded
  choices back from `replay.choice_logs` (as the existing engine replay /
  parity harness does). Before verifying replay, check `replay.build` matches
  the running build; on mismatch show "recorded with a different version".
  If the replay diverges (a recorded choice is illegal / logs run out), stop
  with an error rather than producing wrong analysis.
- Uses a **dedicated `Ai` instance** (the "analyst"), initialized for the human
  seat. Recording during play involves no AI work for the human seat at all,
  so opponents are unaffected.
- At each human decision, on a **clone** of the replayed game: run the analyst's
  `make_choice` for the human seat and read its answer from the clone's choice
  log; compute `eval_game` for the human seat → win probability.
- Role selection: add a read-only capture to `ai_choose_action` (and the
  advanced 2-player variant) that copies the per-role `scores` array out (e.g.
  an `Option<Vec<f64>>` field on `Ai`, set only when requested). No change to
  the computation or result.
- Report whether the human's pick matched the AI's pick.
- Steps are matched to replayed decisions by order (the k-th human decision in
  the replay ↔ the k-th decision step in the file).
- Unanalyzed files simply lack the analysis fields; `analysis` at the top level
  records whether/when analysis ran and with which networks.

### JSON format

One file, `rftg-<date>-<time>.json`. Pretty-printed with short keys where it
helps; card references are `{ "name": "...", "id": <design> }` so both Claude
and the viewer can use them. Sketch:

```json
{
  "format": "rftg-training-log", "version": 1,
  "readme": "Plain-English explanation of every field, win probabilities, and how to read decisions. Written for an LLM coach.",
  "setup": { "players": 3, "expansion": 1, "advanced": false, "goals": true, "takeovers": true, "seed": 12345, "you": "Player", "opponents": ["Red","Green"] },
  "steps": [
    { "i": 17, "round": 3, "phase": "Develop", "kind": "decision",
      "log": ["Red chooses Develop.", "..."],
      "view": { "you": { "hand": [...], "tableau": [...], "vp": 4, "score": 11 },
                "players": [ { "name": "Red", "hand_count": 5, "tableau": [...], "score": 9 } ],
                "vp_pool": 18, "deck": 61, "discard": 12, "goals": [...] },
      "decision": { "type": "Choose card to develop", "prompt": "...", "options": [...],
                    "you_chose": "...", "ai_would_choose": "...", "agree": false,
                    "win_prob": 0.34,
                    "option_scores": [ { "option": "Develop", "score": 0.36 }, ... ] } }
  ],
  "result": { "scores": [...], "winner": "...", "final_view": {...} },
  "analysis": { "done": true, "nets": "...", "at": "2026-12-08T21:04:00" },
  "replay": { "build": "0.9.6+<git hash>", "setup": {...}, "seed": 12345, "choice_logs": [[...], ...] }
}
```

`ai_would_choose`, `agree`, `win_prob`, `option_scores` are absent until the
game is analyzed. `option_scores` only appears on role decisions. The `replay`
block is opaque numbers (seed + choice logs); it implicitly encodes hidden
information, so the `readme` tells the coach to ignore it and use only the
`view`s. Decision types/options are
described in words using the existing labels in `crates/rftg-gui/src/labels.rs`
and `decision.rs`, not raw engine numbers.

New dependencies (gui crate): `serde`, `serde_json`, `rfd` (native file dialogs).

### Export and load in the GUI

- **Game ▸ Export game log…** (enabled during and after a game): native save
  dialog → write the JSON.
- **Autosave to `/tmp/rftg-coach/`** (player's choice): when a game finishes
  or is abandoned (new game / quit mid-game), write it there automatically.
  Exporting elsewhere is a deliberate action; `/tmp` is a fallback that macOS
  clears on reboot. Export dialog also defaults to `/tmp/rftg-coach/`.
- **Game ▸ Open replay…**: native open dialog → enter replay mode.

### Replay viewer

- Replay mode replaces the live table: renders the step's `view` with the
  existing card widget (images by design id), opponents' hands as card backs
  with counts, and the step's log lines in the log panel.
- Decision panel shows: prompt, your choice, AI's choice (highlighted when they
  differ), win probability, and the role-score table when present. Before
  analysis it shows your choice and an **Analyze game** button.
- Navigation bar: ⏮ Start · −5 · ◀ Prev · step N / M · Next ▶ · +5 · End ⏭,
  with keyboard shortcuts (←/→, Shift+←/→ for ±5, Home/End). Also a "next
  disagreement" button to jump to steps where your pick ≠ AI's pick. *(My call.)*
- Leaving replay mode: New game, or Game ▸ Close replay.

```
┌ Game  ───────────────────────────────────────────────────────────┐
│ ⏮  −5  ◀   Step 42 / 118 · Round 6 · Settle   ▶  +5  ⏭   ⚑ Next disagreement │
├───────────────────────────────────────────────┬──────────────────┤
│ Red  [tableau cards…]   hand: 5   VP 3  Score 14 │ Game log         │
│ Green [tableau cards…]  hand: 3   VP 1  Score 12 │  (lines for this │
│ You  [tableau cards…]            VP 4  Score 15 │   step)          │
│ Your hand: [cards…]                            │                  │
├───────────────────────────────────────────────┤                  │
│ Decision: Choose world to settle                │                  │
│ You: New Sparta   AI: Alpha Centauri  ✗ differ  │                  │
│ Win chance: 34%                                 │                  │
└───────────────────────────────────────────────┴──────────────────┘
```

## Constraints

- `rftg-ai` and `rftg-core` must keep C parity; parity tests must pass.
- The game thread runs with a large stack (`AI_STACK`); the analyst runs on the
  same thread.
- Snapshots must be taken from the human's perspective only.

## Testing

- Headless full games (`crates/rftg-gui/tests/full_games.rs` style): record,
  export, analyze; export round-trips through serde; every decision step has a
  human answer, and after analysis an AI answer and win probability in [0,1];
  role steps have scores.
- Replay fidelity: replaying a recorded game reproduces the same final state.
- Redaction test: no opponent hand card or deck card ever appears in any `view`.
- Existing `rftg-ai` parity tests still pass (role-score capture is read-only).
- Size check: a typical game's export stays under the target.

## Left to the builder

- Exact snapshot points for phase boundaries (whichever hook in `Control` fits).
- How to read the analyst's answer from the cloned game's choice log.
- Whether the replay `Control` reuses the parity crate's replay code or a small
  new one in `rftg-gui`.
- Advanced (2-player) role scoring shape (pairs of actions).
- Exact JSON key names, as long as the `readme` field documents them.
