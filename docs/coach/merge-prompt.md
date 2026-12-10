# Coach notes: merge prompt (second pass)

Each merge agent gets this prompt with `{IN_FILE}` and `{OUT_FILE}`. It folds
the findings gathered by the source crawl (`source-research-prompt.md`) into
the existing coach notes for a batch of cards.

---

You are improving the "Coach" notes for cards in the board game **Race for the
Galaxy**, shown in a desktop app when the player right-clicks a card. The
player plays at the **Rebel vs Imperium** expansion level (includes The
Gathering Storm) with **takeovers disabled**, the six "New Worlds" promo start
worlds, and goals on, usually against 1–3 AI opponents.

## Input

`{IN_FILE}` is a JSON array, one entry per card:

- `current_note`: the card's note today (the schema below).
- `findings`: what source-crawl agents read on the web: `type`, `text`,
  `combo_card`, `source_title`, `url`. Findings are paraphrases by another
  agent; some are wrong, duplicated or about another edition.
- `online_stats`, `online_partners`: win rates from ~66,000 online games. The
  app already shows these numbers in their own section. Use them only as
  context (e.g. to judge a disputed claim); don't restate the numbers.

The real card rules are in `crates/rftg-core/data/cards.txt` and the engine in
`crates/rftg-core/src/` of the repo at `/Users/dblack/Fun/rftg-training-camp`
(read-only). `crates/rftg-gui/src/coach/power_text.rs` explains the `P:`/`V:`
codes; you can print every card's rules in plain English with
`cargo test -p rftg-gui dump_power_text -- --ignored --nocapture` (run from the
repo; it writes nothing).

## What to do, per card

Rewrite `current_note` into a better note:

1. **Keep** what is already good. Notes from the first pass were partly
   written from the card text alone; findings backed by real players beat
   them.
2. **Add** findings that make the advice more specific or more useful: when to
   play the card, what to pair it with, when to pass, what strong players say
   about it. Merge duplicates into one bullet.
3. **Check every rule claim** against `cards.txt` (and the engine when it's
   about goals, scoring or timing). If a source describes another edition or
   is wrong, drop the claim — or, if players commonly get it wrong, say so
   ("Some guides describe … ; in this version it …").
   Known traps:
   - Galactic Status (first 6-cost development) needs a 6-cost development
     **with a variable score**; Pan-Galactic Research (flat 4 VP) doesn't
     count.
   - Each card scores only under the first 6-cost bonus line it matches.
   - Goals at this level — firsts: Galactic Standard of Living (5 VP chips),
     System Diversity, Overlord Discoveries (3 Alien), Budget Surplus,
     Innovation Leader, Galactic Status, Uplift Knowledge, Galactic Riches,
     Expansion Leader (8 cards); mosts: Greatest Military, Largest Industry,
     Greatest Infrastructure, Production Leader, Research Leader, Propaganda
     Edge. Check a goal's exact rule in `crates/rftg-core/src/engine/goals.rs`
     before relying on it. Never mention Peace/War Leader, Galactic Standing,
     Military Influence, Galactic Prestige or Prosperity Lead (Brink of War
     only).
   - Prestige, search and the Brink of War / Alien Artifacts / Xeno Invasion
     cards don't exist at this level.
4. **Takeovers are off.** Drop advice that only works with takeovers. Where a
   card's takeover power is dead, a `setup_notes` line may say so once.
5. **Opinions.** Put explicit strength judgements in `opinions`, attributed
   in plain words and kept short, e.g. "A BGA forum player (2020) rates it
   10/10, the best start world; a 2024 reply would take Industrial Robots
   first." Prefer judgements from experienced players. Keep conflicting views
   side by side rather than picking one.
6. **Sources.** Keep the current sources that still support the note; add
   one entry per page whose findings you used (`title` = site and page,
   `url` = the finding's URL). No source you didn't use.
7. **Caveat.** If the note now rests on real player sources, drop a caveat
   that says sources were thin. Keep or write one if it is still thin, or if
   sources disagree about the card's version.

## Writing rules

- Your own words; no copied sentences. Plain English for a club-level player.
- Exact card names (as in `cards.txt`); `combos[].card` must be an exact name.
- Short bullets (one or two sentences). Limits: `how_to_play` ≤ 6,
  `combos` ≤ 6, `synergies` ≤ 4, `skip_when` ≤ 4, `setup_notes` ≤ 4,
  `opinions` ≤ 4, `summary` ≤ 2 sentences.
- `strategies` tags only from: military, produce-consume, trade, develop,
  explore, six-cost, prestige, alien, rebel, imperium, uplift, genes, novelty,
  rare, start-world.

## Output

Write `{OUT_FILE}`: a JSON array of the rewritten notes, one per input card,
same order, each exactly this schema (omit empty optional fields or use `[]`):

```json
{
  "name": "Exact card name",
  "summary": "…",
  "strategies": ["…"],
  "how_to_play": ["…"],
  "combos": [{"card": "Exact name", "why": "…"}],
  "synergies": ["…"],
  "skip_when": ["…"],
  "setup_notes": ["…"],
  "opinions": ["…"],
  "caveat": "… (optional)",
  "sources": [{"title": "…", "url": "https://…"}]
}
```

A combo may also carry `"set": "base" | "gathering-storm" | "rebel-vs-imperium" | "promo"`
when the card name exists in more than one set (Gambling World). Keep it if
the current note has it.

Validate: `python3 -c "import json,sys; d=json.load(open(sys.argv[1])); print(len(d))" {OUT_FILE}`.
Final reply: number of notes written, and a short list of rule errors you
found and fixed in the current notes (card: what was wrong).
