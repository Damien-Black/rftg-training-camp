//! Port of `ai.c` lines 5217-6610.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// Slim replacement for the C `struct sample_score scores[MAX_DECK]` array
/// in `ai_choose_place_opp` (only `list[0]` and `score` are used there).
#[derive(Clone, Copy, Debug, Default)]
struct PlaceScore {
    which: i32,
    score: f64,
}

/// ai.c:3198 `cmp_place_score`.
fn cmp_place_score(s1: &PlaceScore, s2: &PlaceScore) -> i32 {
    /* Compare scores */
    if s1.score > s2.score {
        return 1;
    }
    if s1.score < s2.score {
        return -1;
    }
    0
}

/// Move a lost world (and any goods on it) to the opponent
/// (shared by both branches of `ai_choose_defend_aux2`).
fn defend_lose_world(sim: &mut Game, who: i32, which: i32, opponent: i32) {
    /* Move card to opponent */
    move_card(sim, which, opponent, WHERE_ACTIVE);

    /* Check for good on card (C reads through c_ptr after the move) */
    if sim.deck[which as usize].num_goods != 0 {
        /* Start at first good */
        let mut x = sim.p[who as usize].head[WHERE_GOOD as usize];

        /* Loop over goods */
        while x != -1 {
            /* Check for covering good */
            if sim.deck[x as usize].covering as i32 == which {
                /* Move good as well */
                move_card(sim, x, opponent, WHERE_GOOD);
            }

            /* Advance (reads next after a possible move, as in C) */
            x = sim.deck[x as usize].next as i32;
        }
    }
}

/// ai.c:5217
pub fn ai_choose_place_opp_aux(ai: &mut Ai, g: &mut Game, who: i32, which: i32, phase: i32, special: i32) -> f64 {
    /* Place given card */
    g.p[who as usize].placing = which;

    /* Check for card to place */
    if which != -1 {
        /* Place card */
        place_card(g, ai, who, which);
    }

    /* Check for Develop phase */
    if phase == PHASE_DEVELOP {
        if which != -1 {
            develop_action(g, ai, who, which);
        } else {
            g.p[who as usize].skip_develop = 1;
        }
    }

    /* Check for Settle phase */
    if phase == PHASE_SETTLE {
        /* Check for takeovers or placement */
        if which != -1 || settle_check_takeover(g, ai, who, -1, 0) != 0 {
            /* Pay for world */
            settle_finish(g, ai, who, which, 0, special, 0);

            /* Use rest of settle powers */
            settle_extra(g, ai, who, which);

            /* Resolve takeovers */
            resolve_takeovers(g, ai);
        } else {
            g.p[who as usize].skip_settle = 1;
        }
    }

    /* Finish placement and check for game over */
    complete_turn(ai, g, COMPLETE_CHECK);

    /* Determine score for placing this card */
    let sim_who = g.sim_who;
    eval_game(ai, g, sim_who)
}

/// ai.c:5278
pub fn ai_choose_place_opp(ai: &mut Ai, g: &mut Game, who: i32, phase: i32, special: i32) -> i32 {
    let w = who as usize;
    let mut n: usize = 0;
    let mut type_: i32 = -1;
    let mut mil_only = 0;
    let mut max = 0;
    let mut extra_count = 0;
    let mut windfall_only = 0;
    let mut force_place = 0;
    let mut unknown = [0i32; ND];
    let mut num_unknown: i32 = 0;
    let mut scores: Vec<PlaceScore> = Vec::new();

    /* Determine type of card to look for */
    if phase == PHASE_DEVELOP {
        type_ = TYPE_DEVELOPMENT;
    }
    if phase == PHASE_SETTLE {
        type_ = TYPE_WORLD;
    }

    /* Check for skipped last phase */
    if phase == PHASE_DEVELOP && g.p[w].skip_develop != 0 {
        let cur = g.cur_action;
        if player_chose(g, who, cur) == 0 {
            return -1;
        }
    }
    if phase == PHASE_SETTLE && g.p[w].skip_settle != 0 {
        return -1;
    }

    /* Assume players who trade without goods will settle a windfall */
    if phase == PHASE_SETTLE
        && player_chose(g, who, ACT_CONSUME_TRADE) != 0
        && count_player_area(g, who, WHERE_GOOD) == 0
    {
        windfall_only = 1;
        force_place = 1;
    }

    /* Compute hand size */
    let mut hand_size = count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards;

    /* Check for empty hand */
    if hand_size == 0 {
        return -1;
    }

    /* Check for placement due to "military only" power */
    if special != -1 {
        let d = g.deck[special as usize].d();
        for o in d.powers.iter() {
            /* Skip non-settle powers */
            if o.phase != PHASE_SETTLE {
                continue;
            }

            /* Check for place military world power */
            if o.code & P3_PLACE_MILITARY != 0 {
                mil_only = 1;
            }

            /* Check for place with leftover power */
            if o.code & P3_PLACE_LEFTOVER != 0 {
                /* XXX Assume no second placement */
                return -1;
            }
        }
    }

    /* Check for development phase */
    if phase == PHASE_DEVELOP {
        /* Get maximum discount */
        let reduce = develop_discount(g, who);

        /* Compute max cost */
        max = count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards + reduce - 1;
    }

    /* Loop over cards in deck */
    for i in 0..g.deck_size {
        let c = &g.deck[i as usize];

        /* Skip cards with known locations */
        if c.misc & (1 << g.sim_who) != 0 {
            continue;
        }

        /* Check for incorrect type */
        if c.d().type_ != type_ {
            continue;
        }

        /* Check for only windfall worlds */
        if windfall_only != 0 && c.d().flags & FLAG_WINDFALL == 0 {
            continue;
        }

        /* Add card to unknown list */
        unknown[num_unknown as usize] = i;
        num_unknown += 1;
    }

    /* Check for no cards available to play */
    if num_unknown == 0 {
        return -1;
    }

    /* Compute number of cards seen by this player this turn */
    hand_size = count_player_area(g, who, WHERE_HAND) + g.p[w].drawn_round;

    /* Check for no cards to play */
    if hand_size == 0 {
        return -1;
    }

    /* Check more samples if player chose this action */
    let cur = g.cur_action;
    if player_chose(g, who, cur) != 0 {
        hand_size += 2;
        force_place = 1;
    }

    /* Cap maximum hand size */
    if hand_size > 20 {
        hand_size = 20;
    }

    /* Use fake random seed */
    let mut seed: u32 = 0;

    /* Loop over number of cards seen */
    let mut i: i32 = 0;
    while i < hand_size {
        /* XXX Check for forced placement */
        if force_place != 0 && n == 0 && extra_count < 20 {
            /* Keep trying */
            i -= 1;
            extra_count += 1;
        }

        /* Choose card at random */
        let j = (simple_rand(&mut seed) % num_unknown) as usize;
        let uj = unknown[j];

        /* Check for development */
        if phase == PHASE_DEVELOP {
            let d = g.deck[uj as usize].d();

            /* Check for too expensive */
            if d.cost > max {
                i += 1;
                continue;
            }

            /* Check for duplicate development */
            let di = g.deck[uj as usize].d as usize;
            if player_has(g, who, di) != 0 {
                i += 1;
                continue;
            }
        }

        /* Check for world */
        if phase == PHASE_SETTLE {
            /* Check for illegal world */
            if settle_legal(g, who, uj, 0, mil_only, 0, 0) == 0 {
                i += 1;
                continue;
            }
        }

        /* Get pointer to cache entry */
        let sim_who = g.sim_who;
        let key = lookup_opp_place(ai, g, sim_who, who, uj, special);
        let cached = ai.opp_place_hash[&key];

        /* Check for entry in cache */
        if cached != -1.0 {
            scores.push(PlaceScore { which: uj, score: cached });
            n += 1;
            i += 1;
            continue;
        }

        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Claim world */
        if claim_card(ai, &mut sim, who, uj) != 0 {
            /* Add a discard to make up for taken card */
            sim.p[w].fake_discards += 1;
        }

        /* Get score for playing this card */
        let score = ai_choose_place_opp_aux(ai, &mut sim, who, uj, phase, special);

        /* Remember card played and resulting score */
        scores.push(PlaceScore { which: uj, score });
        n += 1;

        /* Add score to cache */
        ai.opp_place_hash.insert(key, score);

        i += 1;
    }

    /* Check for no legal placements made */
    if n == 0 {
        return -1;
    }

    /* Get pointer to cache score */
    let sim_who = g.sim_who;
    let key = lookup_opp_place(ai, g, sim_who, who, -1, special);
    let cached = ai.opp_place_hash[&key];
    let no_place;

    /* Check for score in no-placement cache */
    if cached != -1.0 {
        no_place = cached;
    } else {
        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Get score for placing no card */
        no_place = ai_choose_place_opp_aux(ai, &mut sim, who, -1, phase, special);

        /* Store score in cache */
        ai.opp_place_hash.insert(key, no_place);
    }

    /* Skip adding no place scores if placement is forced */
    if force_place == 0 {
        for _ in 0..5 {
            scores.push(PlaceScore { which: -1, score: no_place });
            n += 1;
        }
    }

    /* Sort list of scores */
    qsort(&mut scores[..n], |a, b| cmp_place_score(a, b));

    /* Use fourth-best score */
    let mut i: i32 = 3;

    /* Check for this player called this phase */
    let cur = g.cur_action;
    if player_chose(g, who, cur) != 0 {
        i = 0;
    }

    /* Check for end of list */
    if i > n as i32 - 1 {
        i = n as i32 - 1;
    }

    let chosen = scores[i as usize].which;

    /* Check for card to play */
    if chosen != -1 {
        /* Claim card for ourself */
        if claim_card(ai, g, who, chosen) != 0 {
            /* Discard one card to make up for taken card */
            g.p[w].fake_discards += 1;
        }

        /* Mark card as known to everyone */
        g.deck[chosen as usize].misc |= MISC_KNOWN_MASK;
    }

    /* Return card played */
    chosen
}

/// ai.c:5547
pub fn ai_choose_place(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: i32, phase: i32, special: i32, additional: i32) -> i32 {
    let mut best = -1;

    /* Check for real game */
    if g.simulation == 0 {
        /* Clear placement cache */
        clear_opp_place_cache(ai);
    }

    /* Check for simulated game for opponent */
    if g.simulation != 0 && g.sim_who != who {
        return ai_choose_place_opp(ai, g, who, phase, special);
    }

    /* Check for all known cards placed or discarded */
    if g.simulation != 0 && g.p[g.sim_who as usize].low_hand == 0 {
        return -1;
    }

    /* Check for no choices */
    if num == 0 {
        return -1;
    }

    let mut sim;

    /* Check for additional placement */
    if additional == 0 {
        /* Simulate game */
        sim = simulate_game(g, who);

        /* Loop over opponents */
        for i in 0..g.num_players {
            /* Skip ourself */
            if i == who {
                continue;
            }

            let which;

            /* Check for choice already made */
            if g.simulation != 0 {
                /* Get presaved choice */
                which = g.p[i as usize].placing;
            } else {
                /* Select card for opponent to play */
                which = ai_choose_place_opp(ai, &mut sim, i, phase, special);

                /* Save choice */
                sim.p[i as usize].placing = which;
            }

            /* Check for card to place */
            if which != -1 {
                /* Place card */
                place_card(&mut sim, ai, i, which);

                /* Pay for choice */
                if phase == PHASE_DEVELOP {
                    develop_action(&mut sim, ai, i, which);
                } else {
                    settle_finish(&mut sim, ai, i, which, 0, special, 0);
                }
            } else if phase == PHASE_DEVELOP {
                sim.p[i as usize].skip_develop = 1;
            } else {
                sim.p[i as usize].skip_settle = 1;
            }
        }
    } else {
        /* Copy game */
        sim = simulate_game(g, who);
    }

    /* Simulate game */
    let mut sim2 = simulate_game(&sim, who);

    /* Check for Settle phase */
    if phase == PHASE_SETTLE {
        /* Check for takeovers */
        if settle_check_takeover(&mut sim2, ai, who, -1, 0) != 0 {
            /* Take no-place action */
            settle_finish(&mut sim2, ai, who, -1, 0, special, 0);
            settle_extra(&mut sim2, ai, who, -1);

            /* Resolve takeovers */
            resolve_takeovers(&mut sim2, ai);
        }
    }

    /* Mark us as skipped */
    if phase == PHASE_DEVELOP {
        sim2.p[who as usize].skip_develop = 1;
    } else {
        sim2.p[who as usize].skip_settle = 1;
    }

    /* Finish turn without placing */
    complete_turn(ai, &mut sim2, COMPLETE_ROUND);

    /* Get score for doing nothing */
    let mut b_s = eval_game(ai, &mut sim2, who);

    /* Loop over choices */
    for i in 0..num as usize {
        /* Check for fake card and we called phase */
        let cur = g.cur_action;
        if player_chose(g, who, cur) != 0 && (g.deck[list[i] as usize].misc & MISC_FAKE) != 0 {
            /* Skip choice */
            continue;
        }

        /* Simulate game */
        let mut sim2 = simulate_game(&sim, who);

        /* Set placement option */
        sim2.p[who as usize].placing = list[i];

        /* Place card */
        place_card(&mut sim2, ai, who, list[i]);

        /* Try current choice */
        if phase == PHASE_DEVELOP {
            develop_action(&mut sim2, ai, who, list[i]);
        } else {
            settle_finish(&mut sim2, ai, who, list[i], 0, special, 0);
            settle_extra(&mut sim2, ai, who, list[i]);
        }

        /* Simulate rest of turn */
        complete_turn(ai, &mut sim2, COMPLETE_ROUND);

        /* Get score */
        let score = eval_game(ai, &mut sim2, who);

        /* Check for better */
        if score_better(score, b_s) != 0 {
            b_s = score;
            best = list[i];
        }
    }

    /* Return best choice */
    best
}

/// ai.c:5754
pub fn ai_choose_pay_aux2(ai: &mut Ai, g: &mut Game, who: i32, which: i32, list: &mut [i32], special: &mut [i32], num_special: i32, mil_only: i32, mil_bonus: i32, n: i32, c: i32, chosen: i32, chosen_special: i32, best: &mut i32, best_special: &mut i32, b_s: &mut f64) {
    let mut payment = [0i32; ND];
    let mut num_payment = 0;
    let mut used = [0i32; ND];
    let mut n_used = 0;

    /* Check for too few choices */
    if c > n {
        return;
    }

    /* Check for no more cards to try */
    if n == 0 {
        /* Loop over chosen special cards */
        for i in 0..num_special {
            if chosen_special & (1 << i) != 0 {
                used[n_used as usize] = special[i as usize];
                n_used += 1;
            }
        }

        /* Loop over chosen payment cards */
        let mut i = 0;
        while (1 << i) <= chosen {
            if chosen & (1 << i) != 0 {
                payment[num_payment as usize] = list[i as usize];
                num_payment += 1;
            }
            i += 1;
        }

        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Attempt to pay */
        if payment_callback(&mut sim, ai, who, which, &mut payment, num_payment, &mut used, n_used, mil_only, mil_bonus) == 0 {
            /* Illegal payment */
            return;
        }

        /* Simulate most of rest of turn */
        complete_turn(ai, &mut sim, COMPLETE_ROUND);

        /* Evaluate result */
        let score = eval_game(ai, &mut sim, who);

        /* Check for better */
        if score_better(score, *b_s) != 0 {
            *b_s = score;
            *best = chosen;
            *best_special = chosen_special;
        }

        /* Done */
        return;
    }

    /* Try without current card */
    ai_choose_pay_aux2(ai, g, who, which, list, special, num_special, mil_only, mil_bonus, n - 1, c, chosen << 1, chosen_special, best, best_special, b_s);

    /* Try with current card */
    if c != 0 {
        ai_choose_pay_aux2(ai, g, who, which, list, special, num_special, mil_only, mil_bonus, n - 1, c - 1, (chosen << 1) + 1, chosen_special, best, best_special, b_s);
    }
}

/// ai.c:5859
pub fn ai_choose_pay_aux1(ai: &mut Ai, g: &mut Game, who: i32, which: i32, list: &mut [i32], num: i32, special: &mut [i32], num_special: i32, mil_only: i32, mil_bonus: i32, next: i32, chosen_special: i32, best: &mut i32, best_special: &mut i32, b_s: &mut f64) {
    let mut used = [0i32; ND];
    let mut n_used = 0;

    /* Check for no more special abilities to try */
    if next == num_special {
        /* Loop over chosen special cards */
        for i in 0..num_special {
            if chosen_special & (1 << i) != 0 {
                used[n_used as usize] = special[i as usize];
                n_used += 1;
            }
        }

        /* Determine cards needed */
        let need = needed_callback(g, who, which, &mut used, n_used, mil_only, mil_bonus);

        /* Check for illegal combination */
        if need < 0 {
            return;
        }

        /* Check for more cards needed than available */
        if need > num {
            return;
        }

        /* Check for simulated game */
        if g.simulation != 0 {
            /* Add payment to list */
            let k = ai.num_legal_payment as usize;
            ai.payment_list[k].chosen_special = chosen_special;
            ai.payment_list[k].needed = need;
            ai.num_legal_payment += 1;

            /* (ai.c `#if 0` block omitted) */

            /* Done with simulated game */
            return;
        }

        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Loop over players who have not yet paid */
        for i in (who + 1)..g.num_players {
            let placing = g.p[i as usize].placing;

            /* Check for no placement */
            if placing == -1 {
                continue;
            }

            /* Check for develop phase */
            if g.deck[which as usize].d().type_ == TYPE_DEVELOPMENT {
                develop_action(&mut sim, ai, i, placing);
            } else {
                settle_finish(&mut sim, ai, i, placing, 0, -1, 0);
                settle_extra(&mut sim, ai, i, placing);
            }
        }

        /* Try payment with different card combinations */
        ai_choose_pay_aux2(ai, &mut sim, who, which, list, special, num_special, mil_only, mil_bonus, num, need, 0, chosen_special, best, best_special, b_s);

        /* Done */
        return;
    }

    /* Try without current ability */
    ai_choose_pay_aux1(ai, g, who, which, list, num, special, num_special, mil_only, mil_bonus, next + 1, chosen_special, best, best_special, b_s);

    /* Try with current ability */
    ai_choose_pay_aux1(ai, g, who, which, list, num, special, num_special, mil_only, mil_bonus, next + 1, chosen_special | (1 << next), best, best_special, b_s);
}

/// ai.c:5984
pub fn ai_choose_pay(ai: &mut Ai, g: &mut Game, who: i32, which: i32, list: &mut [i32], num: &mut i32, special: &mut [i32], num_special: &mut i32, mil_only: i32, mil_bonus: i32) {
    let mut b_s: f64 = -1.0;
    let mut n = 0usize;
    let mut n_used;
    let mut best = 0;
    let mut best_special = 0;
    let mut payment = [0i32; ND];
    let mut used = [0i32; ND];

    /* XXX Don't look at more than 15 cards to pay with */
    if *num > 15 {
        *num = 15;
    }

    /* Clear list of legal payments */
    ai.num_legal_payment = 0;

    /* Find best set of special abilities */
    ai_choose_pay_aux1(ai, g, who, which, list, *num, special, *num_special, mil_only, mil_bonus, 0, 0, &mut best, &mut best_special, &mut b_s);

    /* Check for only one payment strategy */
    if b_s == -1.0 && ai.num_legal_payment == 1 {
        b_s = 0.0;
        best_special = ai.payment_list[0].chosen_special;
        best = (1 << ai.payment_list[0].needed) - 1;
    }

    /* Check for multiple payment strategies */
    if b_s == -1.0 && ai.num_legal_payment > 0 {
        /* Fill payment array with fake cards */
        for i in 0..*num as usize {
            payment[i] = -1;
        }

        /* Loop over strategies */
        for i in 0..ai.num_legal_payment as usize {
            /* Get chosen special cards */
            let cs = ai.payment_list[i].chosen_special;
            let needed = ai.payment_list[i].needed;

            /* Clear number of special cards used */
            n_used = 0;

            /* Loop over set of chosen special cards */
            let mut j = 0;
            while (1 << j) <= cs {
                if cs & (1 << j) != 0 {
                    used[n_used] = special[j as usize];
                    n_used += 1;
                }
                j += 1;
            }

            /* Simulate game */
            let mut sim = simulate_game(g, who);

            /* Attempt to pay */
            if payment_callback(&mut sim, ai, who, which, &mut payment, needed, &mut used, n_used as i32, mil_only, mil_bonus) == 0 {
                panic!("Payment failed!\n");
            }

            /* Check for game end */
            complete_turn(ai, &mut sim, COMPLETE_CHECK);

            /* Evaluate result */
            let score = eval_game(ai, &mut sim, who);

            /* Check for better */
            if score_better(score, b_s) != 0 {
                b_s = score;
                best = (1 << needed) - 1;
                best_special = cs;
            }
        }
    }

    if b_s == -1.0 {
        panic!("Couldn't find valid payment!\n");
    }

    /* Clear number of special cards used */
    n_used = 0;

    /* Loop over set of chosen special cards */
    let mut i = 0;
    while (1 << i) <= best_special {
        if best_special & (1 << i) != 0 {
            special[n_used] = special[i as usize];
            n_used += 1;
        }
        i += 1;
    }

    /* Set number of special cards used */
    *num_special = n_used as i32;

    /* Check for all cards needed */
    if best == (1 << *num) - 1 {
        return;
    }

    /* Loop over set of chosen payment cards */
    let mut i = 0;
    while (1 << i) <= best {
        if best & (1 << i) != 0 {
            if g.simulation != 0 {
                /* Add fake card to list */
                list[n] = -1;
            } else {
                /* Select card */
                list[n] = list[i as usize];
            }
            n += 1;
        }
        i += 1;
    }

    /* Set number of cards paid */
    *num = n as i32;
}

/// ai.c:6124
pub fn ai_choose_settle(ai: &mut Ai, g: &mut Game, who: i32, cidx: &mut [i32], oidx: &mut [i32], num: &mut i32) {
    /* XXX Just use first power */
    *num = 1;
}

/// ai.c:6133
pub fn ai_choose_takeover(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: &mut i32, special: &mut [i32], num_special: &mut i32) -> i32 {
    let mut best = -1;
    let mut best_special = 0;

    /* Simulate game */
    let mut sim = simulate_game(g, who);

    /* Complete turn without choosing a takeover */
    complete_turn(ai, &mut sim, COMPLETE_ROUND);

    /* Score game */
    let mut b_s = eval_game(ai, &mut sim, who);

    /* Loop over special cards (takeover powers) to use */
    for i in 0..*num_special as usize {
        /* Loop over eligible takeover targets */
        for j in 0..*num as usize {
            /* Assume no match */
            let mut matched = 0;

            /* Loop over previous takeover targets */
            for k in 0..g.num_takeover as usize {
                if list[j] == g.takeover_target[k] {
                    matched = 1;
                }
            }

            /* Skip world if already chosen for takeover */
            if matched != 0 {
                continue;
            }

            /* Simulate game */
            let mut sim = simulate_game(g, who);

            /* Ensure this power can be used against this world */
            if takeover_callback(&mut sim, ai, special[i], list[j]) == 0 {
                continue;
            }

            /* Mark takeover */
            let t = sim.num_takeover as usize;
            sim.takeover_target[t] = list[j];
            sim.takeover_who[t] = who;
            sim.takeover_power[t] = special[i];
            sim.takeover_defeated[t] = 0;
            sim.num_takeover += 1;

            /* Pay for extra military for this takeover */
            settle_finish(&mut sim, ai, who, -1, 0, -1, 0);

            /* Complete turn */
            complete_turn(ai, &mut sim, COMPLETE_ROUND);

            /* Score game */
            let score = eval_game(ai, &mut sim, who);

            /* Check for better than before */
            if score_better(score, b_s) != 0 {
                best = list[j];
                best_special = special[i];
                b_s = score;
            }
        }
    }

    /* Use best special */
    special[0] = best_special;

    /* Return best world */
    best
}

/// ai.c:6217
pub fn ai_choose_defend_aux2(ai: &mut Ai, g: &mut Game, who: i32, which: i32, opponent: i32, deficit: i32, list: &mut [i32], num: i32, special: &mut [i32], num_special: i32, next: i32, chosen: i32, chosen_special: i32, best: &mut i32, best_special: &mut i32, b_s: &mut f64) {
    let mut payment = [0i32; ND];
    let mut used = [0i32; ND];
    let mut n = 0;
    let mut n_used = 0;

    /* Check for simulated game */
    if g.simulation != 0 {
        /* Fill payment array with fake cards */
        for i in 0..num as usize {
            payment[i] = -1;
        }

        /* Loop over chosen special cards */
        for i in 0..num_special {
            if chosen_special & (1 << i) != 0 {
                used[n_used as usize] = special[i as usize];
                n_used += 1;
            }
        }

        /* Try varying number of payment cards */
        for i in 0..=num {
            /* Simulate game */
            let mut sim = simulate_game(g, who);

            /* Attempt to defend */
            let rv = defend_callback(&mut sim, ai, who, deficit, &mut payment, i, &mut used, n_used);

            /* Skip illegal combinations */
            if rv == 0 {
                continue;
            }

            /* Check for failure to defend */
            if rv == 1 {
                defend_lose_world(&mut sim, who, which, opponent);
            }

            /* Evaluate result */
            let score = eval_game(ai, &mut sim, who);

            /* Check for better */
            if score_better(score, *b_s) != 0 {
                *b_s = score;
                *best = (1 << i) - 1;
                *best_special = chosen_special;
            }
        }

        /* Done */
        return;
    }

    /* Check for no more cards to try */
    if next == num {
        /* Loop over chosen special cards */
        for i in 0..num_special {
            if chosen_special & (1 << i) != 0 {
                used[n_used as usize] = special[i as usize];
                n_used += 1;
            }
        }

        /* Loop over chosen payment cards */
        for i in 0..num {
            if chosen & (1 << i) != 0 {
                payment[n as usize] = list[i as usize];
                n += 1;
            }
        }

        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Attempt to defend */
        let rv = defend_callback(&mut sim, ai, who, deficit, &mut payment, n, &mut used, n_used);

        /* Skip illegal combinations */
        if rv == 0 {
            return;
        }

        /* Check for failure to defend */
        if rv == 1 {
            defend_lose_world(&mut sim, who, which, opponent);
        }

        /* Evaluate result */
        let score = eval_game(ai, &mut sim, who);

        /* Check for better */
        if score_better(score, *b_s) != 0 {
            *b_s = score;
            *best = chosen;
            *best_special = chosen_special;
        }

        /* Done */
        return;
    }

    /* Try without current card */
    ai_choose_defend_aux2(ai, g, who, which, opponent, deficit, list, num, special, num_special, next + 1, chosen, chosen_special, best, best_special, b_s);

    /* Try with current card */
    ai_choose_defend_aux2(ai, g, who, which, opponent, deficit, list, num, special, num_special, next + 1, chosen | (1 << next), chosen_special, best, best_special, b_s);
}

/// ai.c:6406
pub fn ai_choose_defend_aux1(ai: &mut Ai, g: &mut Game, who: i32, which: i32, opponent: i32, deficit: i32, list: &mut [i32], num: i32, special: &mut [i32], num_special: i32, next: i32, chosen_special: i32, best: &mut i32, best_special: &mut i32, b_s: &mut f64) {
    /* Check for no more special abilities to try */
    if next == num_special {
        /* Try payment with different card combinations */
        ai_choose_defend_aux2(ai, g, who, which, opponent, deficit, list, num, special, num_special, 0, 0, chosen_special, best, best_special, b_s);

        /* Done */
        return;
    }

    /* Try without current ability */
    ai_choose_defend_aux1(ai, g, who, which, opponent, deficit, list, num, special, num_special, next + 1, chosen_special, best, best_special, b_s);

    /* Try with current ability */
    ai_choose_defend_aux1(ai, g, who, which, opponent, deficit, list, num, special, num_special, next + 1, chosen_special | (1 << next), best, best_special, b_s);
}

/// ai.c:6438
pub fn ai_choose_defend(ai: &mut Ai, g: &mut Game, who: i32, which: i32, opponent: i32, deficit: i32, list: &mut [i32], num: &mut i32, special: &mut [i32], num_special: &mut i32) {
    let mut b_s: f64 = -1.0;
    let mut n = 0usize;
    let mut n_used = 0usize;
    let mut best = 0;
    let mut best_special = 0;

    /* XXX Don't look at more than 30 cards to pay with */
    if *num > 30 {
        *num = 30;
    }

    /* Find best set of special abilities */
    ai_choose_defend_aux1(ai, g, who, which, opponent, deficit, list, *num, special, *num_special, 0, 0, &mut best, &mut best_special, &mut b_s);

    if b_s == -1.0 {
        panic!("Couldn't find valid payment!\n");
    }

    /* Loop over set of chosen special cards */
    let mut i = 0;
    while (1 << i) <= best_special {
        if best_special & (1 << i) != 0 {
            special[n_used] = special[i as usize];
            n_used += 1;
        }
        i += 1;
    }

    /* Set number of special cards used */
    *num_special = n_used as i32;

    /* Loop over set of chosen payment cards */
    let mut i = 0;
    while (1 << i) <= best {
        if best & (1 << i) != 0 {
            list[n] = list[i as usize];
            n += 1;
        }
        i += 1;
    }

    /* Set number of cards used */
    *num = n as i32;
}

/// ai.c:6492
pub fn ai_choose_takeover_prevent(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: &mut i32, special: &mut [i32]) {
    let mut b_i: i32 = -1;

    /* Simulate game */
    let mut sim = simulate_game(g, who);

    /* Resolve takeovers as-is */
    resolve_takeovers(&mut sim, ai);

    /* Get score */
    let mut b_s = eval_game(ai, &mut sim, who);

    /* Loop over choices */
    for i in 0..*num {
        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Defeat this takeover */
        sim.takeover_defeated[i as usize] = 1;

        /* Spend a prestige */
        sim.p[who as usize].prestige -= 1;

        /* Resolve takeovers */
        resolve_takeovers(&mut sim, ai);

        /* Get score */
        let score = eval_game(ai, &mut sim, who);

        /* Check for better than before */
        if score_better(score, b_s) != 0 {
            b_s = score;
            b_i = i;
        }
    }

    /* Check for no defeat */
    if b_i == -1 {
        *num = 0;
        return;
    }

    /* Set takeover to defeat */
    list[0] = list[b_i as usize];
    special[0] = special[b_i as usize];
    *num = 1;
}

/// ai.c:6552
pub fn ai_choose_upgrade(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: &mut i32, special: &mut [i32], num_special: &mut i32) {
    let mut b_i: i32 = -1;
    let mut b_j: i32 = -1;

    /* Get score for no upgrade */
    let mut b_s = eval_game(ai, g, who);

    /* Loop over choices of active cards */
    for i in 0..*num_special {
        /* Loop over choices of cards in hand */
        for j in 0..*num {
            /* Simulate game */
            let mut sim = simulate_game(g, who);

            /* Attempt upgrade */
            if upgrade_chosen(&mut sim, ai, who, list[j as usize], special[i as usize]) == 0 {
                continue;
            }

            /* Get score of this upgrade */
            let score = eval_game(ai, &mut sim, who);

            /* Check for better */
            if score_better(score, b_s) != 0 {
                b_s = score;
                b_i = i;
                b_j = j;
            }
        }
    }

    /* Check for no upgrade chosen */
    if b_i == -1 {
        *num = 0;
        *num_special = 0;
        return;
    }

    /* Set choice */
    list[0] = list[b_j as usize];
    special[0] = special[b_i as usize];
    *num = 1;
    *num_special = 1;
}
