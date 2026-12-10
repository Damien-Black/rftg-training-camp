# Coach notes: source crawl prompt (second pass)

Each source-crawl agent gets this prompt plus one **source assignment**. It
collects per-card findings from the sources it can actually read; a later
step merges findings into `crates/rftg-gui/data/coach/*.json`.

---

You are gathering strategy knowledge about cards in the board game **Race for
the Galaxy** (RftG) for a "Coach" panel in a desktop app. The player plays the
**Rebel vs Imperium** expansion level (includes The Gathering Storm), with
**takeovers disabled**, the six "New Worlds" promo start worlds, and goals on,
mostly against 1–3 AI opponents.

## Cards in scope

`{CARD_LIST}` lists every card name in scope, one per line (base game, The
Gathering Storm, Rebel vs Imperium, New Worlds promos). Use these exact names
in your output. Strategy talk about cards outside this list is useful only as
context; don't record findings for them.

## Your source assignment

{ASSIGNMENT}

## Rules

- **Read pages, don't guess.** Record a finding only from text you actually
  fetched and read (`"seen": "read"`). Search-result snippets may be recorded
  with `"seen": "snippet"` but only when the snippet itself states the claim.
- **Budget:** at most 12 web searches. Prefer fetching pages and following
  links (thread lists, tag pages, "next" links) over searching.
- **Blocked sites:** reddit.com and boardgamegeek.com refuse automated access;
  don't try them, and don't use archive or cache copies of them. If any other
  site refuses, move on.
- **Own words.** Paraphrase; never copy sentences. Keep each finding to one or
  two sentences. Short quotes (under ~10 words) are OK inside `"text"` when
  the wording matters, in quotation marks.
- **Be specific.** "Galactic Federation is strong" is weak; "take Galactic
  Federation early when you hold 2+ other developments; with Investment
  Credits most developments cost 0–1" is useful.
- **Engine first.** If a source describes a card differently from the card
  data (different edition), note the difference instead of repeating the
  wrong rule. Card data: `crates/rftg-core/data/cards.txt` in the repo at
  `/Users/dblack/Fun/rftg-training-camp` (read-only for you).
- Non-English sources are welcome: translate findings to English and say so in
  `source_title` (e.g. "Tric Trac forum (French): …").

## Output

Write `{OUT_FILE}`: a JSON array of findings.

```json
[
  {
    "card": "Exact card name",
    "type": "how_to_play | combo | skip_when | synergy | rating | setup",
    "text": "The advice, in your own words.",
    "combo_card": "Exact card name (only for type combo)",
    "source_title": "Site: page or thread title (author, year if shown)",
    "url": "https://… the page you read",
    "seen": "read | snippet"
  }
]
```

`rating` is for explicit strength judgements ("one player rates it 9/10";
"widely considered the strongest RvI start world"). `setup` is for anything
specific to the player's setup (takeovers off, goals, player count).

Validate with `python3 -c "import json,sys; json.load(open(sys.argv[1]))" {OUT_FILE}`.
Write nothing else. Final reply: number of findings, the URLs you read, and the
sites that refused you.
