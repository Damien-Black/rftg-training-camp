# Coach notes research prompt

This is the prompt given to each research agent that produced the coach notes in
`crates/rftg-gui/data/coach/`. Reuse it to add notes for more card sets.
`{BATCH_FILE}` and `{OUT_FILE}` are filled in per agent. Each batch file lists
about 10 cards with their raw `cards.txt` entries.

---

You are researching strategy notes for cards in the board game **Race for the
Galaxy** (RftG). The notes appear in a "Coach" panel inside a desktop app
when the player right-clicks a card during a game against an AI.

## Your cards

Read `{BATCH_FILE}`. Each card has a header `### <name> (set: <set>)`, followed
by its raw entry from the game engine's `cards.txt`:

- `T:type:cost:vp`: type 1 = world, 2 = development.
- `G:` is the good type (NOVELTY blue, RARE brown, GENE green, ALIEN yellow, ANY).
- `F:` lists flags: MILITARY world, WINDFALL, REBEL, IMPERIUM, ALIEN, UPLIFT,
  START (start world), etc.
- `P:phase:codes:value:times`: phase 1 Explore, 2 Develop, 3 Settle,
  4 Consume (trade and consume powers), 5 Produce, 0 = start-of-game. Codes are
  OR'ed engine flags.
- `V:points:type:name`: 6-cost development end-game bonus.

**The engine entry is the truth about what the card does.** Use it so your
advice matches the engine. If a source describes the card differently (for
example a different printing), follow the engine.

## The player

An intermediate player: they know the rules and are learning strategy. They
usually play **Rebel vs Imperium expansion level (includes The Gathering
Storm), takeovers DISABLED, promo start worlds ("New Worlds") included, with
goals on**, mostly against 1 to 3 AI opponents.

## Research

For each card, search the web for how strong players use it. Good sources:
BoardGameGeek forums (card-specific threads, strategy threads, "card of the
day"/card discussion series), published RftG strategy guides and articles,
Tom Lehmann's designer comments, and statistics from online play (e.g. Keldon AI
or BGA win-rate discussion). Run several searches per card. Cards with little
discussion can rely on general strategy sources plus your own analysis from the
engine entry; say so in the source title (e.g. "General RftG strategy guide").

## Writing rules

- Write in **your own words**. Never paste or closely paraphrase forum posts,
  articles, or printed card text. Short, concrete, practical.
- Every `combos[].card` must be the **exact name** of a real RftG card. Prefer
  cards from the base game, The Gathering Storm, and Rebel vs Imperium. Cards
  from later expansions are allowed only if clearly worth it.
- Don't invent facts. If unsure, leave it out.
- Takeovers are off for this player. If a card has takeover-related powers
  (TAKEOVER_*, DESTROY, TAKEOVER_DEFENSE, PREVENT_TAKEOVER) or is mainly valued
  for takeovers, say what's left of its value in `setup_notes`.
- `strategies` tags must come from this list only: `military`,
  `produce-consume`, `trade`, `develop`, `explore`, `six-cost`, `prestige`,
  `alien`, `rebel`, `imperium`, `uplift`, `genes`, `novelty`, `rare`,
  `start-world`.

## Output

Write `{OUT_FILE}` as a JSON array, one object per card, in batch order:

```json
[
  {
    "name": "Exact card name",
    "set": "base",
    "summary": "1-2 sentences: what job this card does in a tableau.",
    "strategies": ["develop"],
    "how_to_play": ["2-4 bullets: when to play it, what to pair it with, timing (early/mid/late), roles it rewards."],
    "combos": [{ "card": "Exact card name", "why": "One short sentence." }],
    "synergies": ["0-3 bullets about classes of cards, e.g. 'any Rebel military world'."],
    "skip_when": ["1-3 bullets: when to discard it instead."],
    "setup_notes": ["Optional: anything specific to takeovers-off, goals, 2-player, etc."],
    "sources": [{ "title": "Descriptive title", "url": "https://..." }]
  }
]
```

Aim for 2 to 5 combos per card. Every card needs at least one source with a real
URL you actually visited or saw in search results. Validate your file with
`python3 -c "import json,sys; json.load(open(sys.argv[1]))" {OUT_FILE}` before
finishing. Your final reply: just the number of cards written and anything you
were unsure about (one line each).
