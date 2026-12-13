#!/usr/bin/env python3
"""Per-card statistics from real online games, for the coach modal.

Input: the game records published with RFTGStats (Apache-2.0,
https://github.com/jburnim/rftgstats): condensed_keldon.json.gz (Keldon's
server) and condensed_flex.json.gz. Download them into a directory, e.g.

    mkdir -p /tmp/rftgstats && cd /tmp/rftgstats && for f in condensed_keldon condensed_flex; do
      curl -sLO https://raw.githubusercontent.com/jburnim/rftgstats/master/$f.json.gz; done

then run:

    python3 tools/coach/card_stats.py /tmp/rftgstats > crates/rftg-gui/data/coach/stats-rvi.json

Only Rebel vs Imperium games (expansion 2) are used. Each player's final
tableau is one record; its start world is the card with the START flag in
cards.txt (a tableau may have none, e.g. after Doomed World discards itself).

Metrics, per card (start worlds are counted only as start worlds):
- tableaux: tableaux the card ended up in.
- win_rate: share of those tableaux that won (ties split).
- expected: average 1/players over the same tableaux (what a random card
  would get).
- skill_adjusted: win_rate divided by what the same players usually achieve
  (each player's overall win rate relative to 1/players, from all their RvI
  games), so a card that strong players favour isn't credited for their skill.
  1.0 = no better than those players' average; 1.10 = 10% more wins.
Pairs ("partners"): for two cards in the same tableau (start world included),
the interaction  wr(both) - wr(only A) - wr(only B) + wr(neither).  It is
positive when the pair wins more than each card's own strength explains, so
generally strong cards (Galactic Bankers, ...) don't top every list. Pairs are
listed only when the interaction is at least twice its standard error.
"""
import collections
import gzip
import json
import math
import os
import sys
from itertools import combinations

CARDS_TXT = os.path.join(os.path.dirname(__file__), "../../crates/rftg-core/data/cards.txt")


def start_worlds():
    names, name = set(), None
    for line in open(CARDS_TXT):
        if line.startswith("N:"):
            name = line[2:].strip()
        elif line.startswith("F:") and "START" in line[2:].replace(" ", "").split("|"):
            names.add(name)
    return names

ALIASES = {
    "Earths Lost Colony": "Earth's Lost Colony",
    "Galactic Survey SETI": "Galactic Survey: SETI",
    "Last Uplift Gnarssh": "The Last of the Uplift Gnarssh",
    "Bio-hazard Mining World": "Bio-Hazard Mining World",
    "Pan Galactic League": "Pan-Galactic League",
    "R and D Crash Program": "R&D Crash Program",
}
MIN_CARD = 200      # tableaux needed to report a card
MIN_PAIR = 300      # tableaux with both cards needed to report a pair
MIN_PLAYER = 20     # games needed to estimate a player's skill
TOP_PAIRS = 6
MIN_SYNERGY = 0.03  # interaction needed to list a partner


def load(d):
    games = []
    for f in ("condensed_keldon.json.gz", "condensed_flex.json.gz"):
        for g in json.load(gzip.open(f"{d}/{f}")):
            if g.get("expansion") != 2 or len(g["player_list"]) < 2:
                continue
            players = g["player_list"]
            if "winners" in g:
                winners = set(g["winners"])
            else:
                top = max(p["points"] for p in players)
                winners = {p["name"] for p in players if p["points"] == top}
            n = len(players)
            recs = []
            for p in players:
                cards = [ALIASES.get(c, c) for c in p["cards"]]
                if not cards:
                    continue
                won = 1.0 / len(winners) if p["name"] in winners else 0.0
                recs.append((p["name"], n, won, cards))
            if recs:
                games.append(recs)
    return games


def main():
    games = load(sys.argv[1])
    start_names = start_worlds()
    recs = [r for g in games for r in g]

    # Player skill: wins relative to 1/players over all their games.
    tot = collections.defaultdict(lambda: [0.0, 0.0, 0])
    for name, n, won, _ in recs:
        t = tot[name]
        t[0] += won
        t[1] += 1.0 / n
        t[2] += 1
    skill = {k: (v[0] / v[1] if v[2] >= MIN_PLAYER and v[1] > 0 else 1.0) for k, v in tot.items()}

    cards = collections.defaultdict(lambda: [0, 0.0, 0.0, 0.0])   # n, won, expected, skill-expected
    starts = collections.defaultdict(lambda: [0, 0.0, 0.0, 0.0])
    pair = collections.defaultdict(lambda: [0, 0.0])
    single = collections.defaultdict(lambda: [0, 0.0])
    for name, n, won, cs in recs:
        exp = 1.0 / n
        sexp = min(exp * skill[name], 1.0)
        st = {c for c in cs if c in start_names}
        for table, keys in ((starts, st), (cards, set(cs) - st)):
            for c in keys:
                t = table[c]
                t[0] += 1
                t[1] += won
                t[2] += exp
                t[3] += sexp
        uniq = sorted(set(cs))
        for c in uniq:
            single[c][0] += 1
            single[c][1] += won
        for a, b in combinations(uniq, 2):
            p = pair[(a, b)]
            p[0] += 1
            p[1] += won

    def summary(t):
        n, won, exp, sexp = t
        return {
            "tableaux": n,
            "win_rate": round(won / n, 3),
            "expected": round(exp / n, 3),
            "skill_adjusted": round(won / sexp, 2) if sexp else None,
        }

    out_cards = {c: summary(t) for c, t in cards.items() if t[0] >= MIN_CARD}
    out_starts = {c: summary(t) for c, t in starts.items() if t[0] >= MIN_CARD}

    total_n = len(recs)
    total_w = sum(r[2] for r in recs)
    partners = collections.defaultdict(list)
    for (a, b), (n, won) in pair.items():
        if n < MIN_PAIR:
            continue
        an, aw = single[a]
        bn, bw = single[b]
        a_only = (an - n, aw - won)
        b_only = (bn - n, bw - won)
        neither = (total_n - an - bn + n, total_w - aw - bw + won)
        if min(a_only[0], b_only[0], neither[0]) < MIN_PAIR:
            continue
        cells = [(n, won), a_only, b_only, neither]
        rates = [w / k for k, w in cells]
        wr = rates[0]
        syn = rates[0] - rates[1] - rates[2] + rates[3]
        se = math.sqrt(sum(r * (1 - r) / k for r, (k, _) in zip(rates, cells)))
        if syn < 2 * se:
            continue
        for x, y, x_only in ((a, b, a_only), (b, a, b_only)):
            partners[x].append({
                "card": y,
                "together": n,
                "win_rate": round(wr, 3),
                "without": round(x_only[1] / x_only[0], 3),
                "synergy": round(syn, 3),
            })
    for x in partners:
        partners[x].sort(key=lambda p: -p["synergy"])
        partners[x] = [p for p in partners[x] if p["synergy"] >= MIN_SYNERGY][:TOP_PAIRS]

    result = {
        "about": (
            "Statistics from Rebel vs Imperium games played online on Keldon's server and "
            "the Flex server (2009-2012), as published by RFTGStats "
            "(https://github.com/jburnim/rftgstats, Apache-2.0). The records don't say whether "
            "takeovers were on. "
            "Computed by tools/coach/card_stats.py."
        ),
        "games": len(games),
        "tableaux": len(recs),
        "players_by_count": dict(sorted(collections.Counter(len(g) for g in games).items())),
        "cards": dict(sorted(out_cards.items())),
        "start_worlds": dict(sorted(out_starts.items())),
        "partners": dict(sorted(partners.items())),
    }
    json.dump(result, sys.stdout, indent=1, ensure_ascii=False)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
