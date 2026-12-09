//! Port of `ai.c` lines 6611-8198.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// ai.c:6611
pub fn good_better(ai: &mut Ai, g: &mut Game, good1: i32, good2: i32) -> i32 {
    let mut w1: u32;
    let mut w2: u32;
    let mut d1 = 0;
    let mut d2 = 0;
    let mut t1 = 0;
    let mut t2 = 0;

    /* Get design pointers */
    let dp1 = g.d(good1);
    let dp2 = g.d(good2);

    /* Check for different good type */
    if dp1.good_type != dp2.good_type {
        return 0;
    }

    /* Get windfall status */
    w1 = dp1.flags & FLAG_WINDFALL;
    w2 = dp2.flags & FLAG_WINDFALL;

    /* Loop over powers on first card */
    for o in dp1.powers.iter() {
        /* Look for "trade this good" power */
        if o.phase == PHASE_CONSUME && (o.code & P4_TRADE_THIS) != 0 {
            t1 = o.value;
        }

        /* Look for "draw if produced" power */
        if o.phase == PHASE_PRODUCE && (o.code & P5_DRAW_IF) != 0 {
            d1 = o.value;
        }
    }

    /* Loop over powers on second card */
    for o in dp2.powers.iter() {
        if o.phase == PHASE_CONSUME && (o.code & P4_TRADE_THIS) != 0 {
            t2 = o.value;
        }

        if o.phase == PHASE_PRODUCE && (o.code & P5_DRAW_IF) != 0 {
            d2 = o.value;
        }
    }

    /* Check for preferred second good */
    if w1 == w2 && d2 > d1 {
        return 2;
    }
    if w1 != 0 && w2 == 0 && d1 <= d2 && t1 == t2 {
        return 2;
    }

    /* Check for difference */
    if w1 != w2 || t1 != t2 || d1 != d2 {
        return 0;
    }

    /* Goods are identical */
    1
}

/// ai.c:6691
pub fn condense_goods(ai: &mut Ai, g: &mut Game, list: &mut [i32], num: i32) -> i32 {
    let mut num = num;
    let mut skip = [0i32; ND];

    /* Clear skip list (already zeroed) */

    /* Loop over goods */
    for i in 0..num {
        for j in 0..num {
            /* Don't compare good with itself */
            if i == j {
                continue;
            }

            /* Compare goods */
            let result = good_better(ai, g, list[i as usize], list[j as usize]);

            /* Check for better good */
            if result == 2 {
                skip[i as usize] = 1;
            }

            /* Check for identical earlier good */
            if i < j && result == 1 {
                skip[i as usize] = 1;
            }
        }
    }

    /* Loop over goods */
    let mut i: i32 = 0;
    while i < num {
        /* Check for skipped good */
        if skip[i as usize] != 0 {
            /* Copy last good to current spot */
            list[i as usize] = list[(num - 1) as usize];

            /* Copy skip flag */
            skip[i as usize] = skip[(num - 1) as usize];

            /* One less good */
            num -= 1;

            /* Recheck current spot */
            i -= 1;
        }
        i += 1;
    }

    /* Return new length of list */
    num
}

/// ai.c:6746
pub fn ai_choose_trade(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: &mut i32, no_bonus: i32) {
    let mut best = -1;
    let mut b_s: f64 = -1.0;
    let mut score: f64;

    /* Condense good list */
    *num = condense_goods(ai, g, list, *num);

    /* Loop over choices */
    for i in 0..*num as usize {
        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Try trading this good */
        trade_chosen(&mut sim, ai, who, list[i], no_bonus);

        /* Check for simulated opponent's turn */
        if g.simulation != 0 && g.sim_who != who {
            /* Score based on cards received */
            score = sim.p[who as usize].fake_hand as f64;
        } else {
            /* Check for real trade */
            if g.simulation == 0 {
                /* Use remaining consume powers */
                while consume_action(&mut sim, ai, who) != 0 {}

                /* Simulate rest of turn */
                complete_turn(ai, &mut sim, COMPLETE_ROUND);
            }

            /* Get score */
            score = eval_game(ai, &mut sim, who);
        }

        /* Check for better */
        if score_better(score, b_s) != 0 {
            b_s = score;
            best = list[i];
        }
    }

    /* No good play */
    if best == -1 {
        panic!("Could not find trade\n");
    }

    /* Set best choice */
    list[0] = best;
    *num = 1;
}

/// ai.c:6812
pub fn score_consume(ai: &mut Ai, g: &mut Game, who: i32, c_idx: i32, o_idx: i32) -> i32 {
    let mut vp = 0;
    let mut card = 0;
    let mut goods = 1;
    let mut score: i32;

    /* Check for bonus power from prestige trade */
    if c_idx < 0 {
        return 0;
    }

    /* Get power pointer */
    let o = g.d(c_idx).powers[o_idx as usize];

    /* Always discard from hand last */
    if o.code & P4_DISCARD_HAND != 0 {
        return 0;
    }

    /* Check for VP awarded */
    if o.code & P4_GET_VP != 0 {
        vp += o.value;
    }

    /* Check for card awarded */
    if o.code & P4_GET_CARD != 0 {
        card += 1;
    }

    /* Check for cards awarded */
    if o.code & P4_GET_2_CARD != 0 {
        card += 2;
    }
    if o.code & P4_GET_3_CARD != 0 {
        card += 3;
    }

    /* Assume trade will earn 4 cards */
    if o.code & P4_TRADE_ACTION != 0 {
        card += 4;
    }

    /* Assume trade without bonus will earn fewer cards */
    if o.code & P4_TRADE_NO_BONUS != 0 {
        card -= 1;
    }

    /* Check for consuming two goods */
    if o.code & P4_CONSUME_TWO != 0 {
        goods = 2;
    }

    /* Check for consuming three goods */
    if o.code & P4_CONSUME_3_DIFF != 0 {
        goods = 3;
    }

    /* Check for consuming all goods */
    if o.code & P4_CONSUME_ALL != 0 {
        goods = 4;
    }

    /* Check for "Consume x2" chosen */
    if player_chose(g, who, ACT_CONSUME_X2) != 0 {
        vp *= 2;
    }

    /* Compute score */
    score = (vp * 110 + card * 50) / goods;

    /* Use specific consume powers first */
    if o.code & P4_CONSUME_ANY == 0 {
        score += 6 * o.times;
    }

    /* Use multi-use powers later */
    if o.times > 1 {
        score -= 5 * o.times;
    }

    score
}

/// Mask of consume good type flags.
const CONSUME_TYPE_MASK: u64 =
    P4_CONSUME_ANY | P4_CONSUME_NOVELTY | P4_CONSUME_RARE | P4_CONSUME_GENE | P4_CONSUME_ALIEN;

/// ai.c:6881
pub fn ai_choose_consume(ai: &mut Ai, g: &mut Game, who: i32, cidx: &mut [i32], oidx: &mut [i32], num: &mut i32, optional: i32) {
    let mut code1: u64;
    let mut code2: u64;
    let mut type1: u64;
    let mut type2: u64;
    let mut cards1: i32;
    let mut cards2: i32;
    let mut best: i32 = -1;
    let mut skip = [0i32; 100];
    let mut score: f64;
    let mut b_s: f64 = -1.0;

    /* Check for simple powers */
    for i in 0..*num as usize {
        /* Skip special prestige bonus power */
        if cidx[i] < 0 {
            continue;
        }

        let o = g.d(cidx[i]).powers[oidx[i] as usize];

        /* Check for powers that should always be used first */
        if (o.code & P4_DRAW) != 0 || (o.code & P4_DRAW_LUCKY) != 0 || (o.code & P4_VP) != 0 {
            /* Select power */
            cidx[0] = cidx[i];
            oidx[0] = oidx[i];

            /* Done */
            return;
        }
    }

    /* Check for simulated opponent's turn */
    if g.simulation != 0 && who != g.sim_who {
        /* Loop over choices */
        for i in 0..*num as usize {
            /* Get score */
            score = score_consume(ai, g, who, cidx[i], oidx[i]) as f64;

            /* Check for better */
            if score > b_s {
                b_s = score;
                best = i as i32;
            }
        }

        /* Use best option */
        cidx[0] = cidx[best as usize];
        oidx[0] = oidx[best as usize];

        /* Done */
        return;
    }

    /* Clear skip array (already zeroed) */

    /* Loop over powers */
    for i in 0..*num as usize {
        /* Do not check for skippable powers in simulated games */
        if g.simulation != 0 {
            break;
        }

        /* Skip bonus power from prestige trade */
        if cidx[i] < 0 {
            continue;
        }

        let o = g.d(cidx[i]).powers[oidx[i] as usize];

        /* Do not compare unusual powers */
        if o.code
            & (P4_DISCARD_HAND
                | P4_ANTE_CARD
                | P4_CONSUME_PRESTIGE
                | P4_CONSUME_ALL
                | P4_CONSUME_3_DIFF
                | P4_CONSUME_N_DIFF)
            != 0
        {
            continue;
        }

        /* Loop over other powers */
        for j in 0..*num as usize {
            /* Skip first power */
            if i == j {
                continue;
            }

            /* Ignore already skipped powers */
            if skip[j] != 0 {
                continue;
            }

            /* Skip bonus power from prestige trade */
            if cidx[j] < 0 {
                continue;
            }

            let n = g.d(cidx[j]).powers[oidx[j] as usize];

            /* Do not compare unusual powers */
            if n.code
                & (P4_DISCARD_HAND
                    | P4_ANTE_CARD
                    | P4_CONSUME_PRESTIGE
                    | P4_CONSUME_ALL
                    | P4_CONSUME_3_DIFF
                    | P4_CONSUME_N_DIFF)
                != 0
            {
                continue;
            }

            /* Get power codes (C stores them in int; all P4 codes fit) */
            code1 = o.code;
            code2 = n.code;

            /* Check for identical powers */
            if code1 == code2 && o.value == n.value && o.times == n.times {
                skip[i] = 1;
                break;
            }

            /* Check for better trade power */
            if (code1 & P4_TRADE_ACTION) != 0 && (code2 & P4_TRADE_ACTION) != 0 && (code1 & P4_TRADE_NO_BONUS) != 0 {
                skip[i] = 1;
                break;
            }

            /* Stop looking at trade actions */
            if code1 & P4_TRADE_ACTION != 0 {
                continue;
            }
            if code2 & P4_TRADE_ACTION != 0 {
                continue;
            }

            /* Check for more reward */
            if code1 == code2 && o.times == n.times && o.value < n.value {
                skip[i] = 1;
                break;
            }

            /* Check for identical reward but more times */
            if code1 == code2 && o.value == n.value && o.times > n.times {
                skip[i] = 1;
                break;
            }

            /* Stop looking if times and value not identical */
            if o.times != n.times || o.value != n.value {
                continue;
            }

            /* Get consume types */
            type1 = code1 & CONSUME_TYPE_MASK;
            type2 = code2 & CONSUME_TYPE_MASK;

            /* Strip out consume types */
            code1 &= !CONSUME_TYPE_MASK;
            code2 &= !CONSUME_TYPE_MASK;

            /* Assume no cards rewards */
            cards1 = 0;
            cards2 = 0;

            /* Check for 1 card reward */
            if code1 & P4_GET_CARD != 0 {
                cards1 = 1;
            }
            if code2 & P4_GET_CARD != 0 {
                cards2 = 1;
            }

            /* Check for 2 card reward */
            if code1 & P4_GET_2_CARD != 0 {
                cards1 = 2;
            }
            if code2 & P4_GET_2_CARD != 0 {
                cards2 = 2;
            }

            /* Check for 3 card reward */
            if code1 & P4_GET_3_CARD != 0 {
                cards1 = 3;
            }
            if code2 & P4_GET_3_CARD != 0 {
                cards2 = 3;
            }

            /* Strip card rewards from codes */
            code1 &= !(P4_GET_CARD | P4_GET_2_CARD | P4_GET_3_CARD);
            code2 &= !(P4_GET_CARD | P4_GET_2_CARD | P4_GET_3_CARD);

            /* Check for better card reward */
            if code1 == code2 && type1 == type2 && cards1 < cards2 {
                skip[i] = 1;
                break;
            }

            /* Check for better reward */
            if type1 == type2
                && cards1 == cards2
                && (code2 == (code1 | P4_GET_VP) || code2 == (code1 | P4_GET_PRESTIGE))
            {
                skip[i] = 1;
                break;
            }
        }
    }

    /* Loop over choices */
    for i in 0..*num as usize {
        /* Check for skip */
        if skip[i] != 0 {
            continue;
        }

        /* Check for bonus power from prestige trade */
        if cidx[i] < 0 {
            continue;
        }

        let o = g.d(cidx[i]).powers[oidx[i] as usize];

        /* Save optional powers for last */
        if o.code & P4_DISCARD_HAND != 0 {
            continue;
        }
        if o.code & P4_CONSUME_PRESTIGE != 0 {
            continue;
        }

        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Try using current consume power */
        consume_chosen(&mut sim, ai, who, cidx[i], oidx[i]);

        /* Check for real game */
        if g.simulation == 0 {
            /* Use remaining consume powers */
            while consume_action(&mut sim, ai, who) != 0 {}

            /* Simulate rest of turn */
            complete_turn(ai, &mut sim, COMPLETE_ROUND);
        }

        /* Evaluate end state */
        score = eval_game(ai, &mut sim, who);

        /* Check for better */
        if score_better(score, b_s) != 0 {
            b_s = score;
            best = i as i32;
        }
    }

    /* Check for nothing tried */
    if b_s == -1.0 {
        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Check for real game */
        if g.simulation == 0 {
            /* Simulate rest of turn */
            complete_turn(ai, &mut sim, COMPLETE_ROUND);
        }

        /* Get score for choosing no power */
        b_s = eval_game(ai, &mut sim, who);

        /* Loop over choices */
        for i in 0..*num as usize {
            /* Simulate game */
            let mut sim = simulate_game(g, who);

            /* Try using current consume power */
            consume_chosen(&mut sim, ai, who, cidx[i], oidx[i]);

            /* Check for real game */
            if g.simulation == 0 {
                /* Use remaining consume powers */
                while consume_action(&mut sim, ai, who) != 0 {}

                /* Simulate rest of turn */
                complete_turn(ai, &mut sim, COMPLETE_ROUND);
            }

            /* Evaluate end state */
            score = eval_game(ai, &mut sim, who);

            /* Check for better */
            if score_better(score, b_s) != 0 {
                b_s = score;
                best = i as i32;
            }
        }
    }

    /* Check for no power */
    if best == -1 {
        if optional == 0 {
            panic!("Selected no power, but some are mandatory!\n");
        }

        /* Select nothing */
        *num = 0;
        return;
    }

    /* Select best option */
    cidx[0] = cidx[best as usize];
    oidx[0] = oidx[best as usize];
    *num = 1;
}

/// ai.c:7219
pub fn ai_choose_consume_hand_aux(ai: &mut Ai, g: &mut Game, who: i32, c_idx: i32, o_idx: i32, list: &mut [i32], n: i32, c: i32, chosen: i32, best: &mut i32, b_s: &mut f64) {
    /* Check for too few choices */
    if c > n {
        return;
    }

    /* Check for end */
    if n == 0 {
        let mut discards = [0i32; ND];
        let mut num_discards: i32 = 0;

        /* Loop over chosen cards */
        let mut i = 0;
        while (1 << i) <= chosen {
            /* Check for bit set */
            if chosen & (1 << i) != 0 {
                /* Add card to list */
                discards[num_discards as usize] = list[i as usize];
                num_discards += 1;
            }
            i += 1;
        }

        /* Copy game */
        let mut sim = simulate_game(g, who);

        /* Apply choice */
        consume_hand_chosen(&mut sim, ai, who, c_idx, o_idx, &mut discards, num_discards);

        /* Use remaining consume powers */
        while consume_action(&mut sim, ai, who) != 0 {}

        /* Simulate rest of turn */
        complete_turn(ai, &mut sim, COMPLETE_ROUND);

        /* Evaluate result */
        let score = eval_game(ai, &mut sim, who);

        /* Check for better score */
        if score_better(score, *b_s) != 0 {
            *b_s = score;
            *best = chosen;
        }

        /* Done */
        return;
    }

    /* Try without current card */
    ai_choose_consume_hand_aux(ai, g, who, c_idx, o_idx, list, n - 1, c, chosen << 1, best, b_s);

    /* Try with current card (if more can be chosen) */
    if c != 0 {
        ai_choose_consume_hand_aux(ai, g, who, c_idx, o_idx, list, n - 1, c - 1, (chosen << 1) + 1, best, b_s);
    }
}

/// ai.c:7285
pub fn ai_choose_consume_hand(ai: &mut Ai, g: &mut Game, who: i32, c_idx: i32, o_idx: i32, list: &mut [i32], num: &mut i32) {
    let mut b_s: f64 = -1.0;
    let mut n: i32 = 0;
    /* C leaves best uninitialized; it is always set when b_s != -1 */
    let mut best: i32 = 0;

    let o: Power;

    /* XXX Check for prestige trade power */
    if c_idx < 0 {
        /* Make fake power */
        o = Power {
            phase: PHASE_CONSUME,
            code: P4_DISCARD_HAND | P4_GET_VP,
            value: 1,
            times: 2,
        };
    } else {
        /* Get power pointer */
        o = g.d(c_idx).powers[o_idx as usize];
    }

    /* Check for simulation */
    if g.simulation != 0 {
        /* Compute hand size */
        n = count_player_area(g, who, WHERE_HAND) + g.p[who as usize].fake_hand - g.p[who as usize].fake_discards;

        /* Maximum number of discards */
        if n > o.times {
            n = o.times;
        }

        /* Discard from hand */
        g.p[who as usize].fake_discards += n;

        /* Get reward */
        if o.code & P4_GET_VP != 0 {
            /* Award VPs */
            g.p[who as usize].vp += n;
            g.vp_pool -= n;
        } else if o.code & P4_GET_CARD != 0 {
            /* Draw cards */
            draw_cards(g, ai, who, n, None);
        }

        /* Done */
        *num = 0;
        return;
    }

    /* XXX - Check for more than 30 cards to choose from */
    if *num > 30 {
        /* XXX - Just discard first cards */
        *num = o.times;

        /* Done */
        return;
    }

    /* Loop over number of cards discardable */
    for i in 0..=o.times {
        /* Find best set of cards */
        ai_choose_consume_hand_aux(ai, g, who, c_idx, o_idx, list, *num, i, 0, &mut best, &mut b_s);
    }

    /* Check for failure */
    if b_s == -1.0 {
        panic!("Failed to find good discard set!\n");
    }

    /* Loop over set of chosen cards */
    let mut i = 0;
    while (1 << i) <= best {
        /* Check for bit set */
        if best & (1 << i) != 0 {
            /* Add card to list */
            list[n as usize] = list[i as usize];
            n += 1;
        }
        i += 1;
    }

    /* Record number of cards chosen */
    *num = n;
}

/// ai.c:7394
pub fn ai_choose_good_aux(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], n: i32, c: i32, chosen: i32, c_idx: i32, o_idx: i32, min: i32, max: i32, best: &mut i32, b_s: &mut f64) {
    /* Check for too few choices */
    if c > n {
        return;
    }

    /* Check for end */
    if n == 0 {
        let mut consume = [0i32; ND];
        let mut num_consume: i32 = 0;

        /* Loop over chosen cards */
        let mut i = 0;
        while (1 << i) <= chosen {
            /* Check for bit set */
            if chosen & (1 << i) != 0 {
                /* Add card to list */
                consume[num_consume as usize] = list[i as usize];
                num_consume += 1;
            }
            i += 1;
        }

        /* Copy game */
        let mut sim = simulate_game(g, who);

        /* Apply choice */
        if good_chosen(&mut sim, ai, who, c_idx, o_idx, min, max, &mut consume, num_consume) == 0 {
            /* Illegal choice */
            return;
        }

        /* Evaluate result */
        let score = eval_game(ai, &mut sim, who);

        /* Check for better score */
        if score_better(score, *b_s) != 0 {
            *b_s = score;
            *best = chosen;
        }

        /* Done */
        return;
    }

    /* Try without current good */
    ai_choose_good_aux(ai, g, who, list, n - 1, c, chosen << 1, c_idx, o_idx, min, max, best, b_s);

    /* Try with current good (if more can be chosen) */
    if c != 0 {
        ai_choose_good_aux(ai, g, who, list, n - 1, c - 1, (chosen << 1) + 1, c_idx, o_idx, min, max, best, b_s);
    }
}

/// ai.c:7460
pub fn ai_choose_good(ai: &mut Ai, g: &mut Game, who: i32, c_idx: i32, o_idx: i32, goods: &mut [i32], num: &mut i32, min: i32, max: i32) {
    let mut b_s: f64 = -1.0;
    let mut n: i32 = 0;
    /* C leaves best uninitialized; it is always set when b_s != -1 */
    let mut best: i32 = 0;

    /* Check for simulated game and opponent's turn */
    if g.simulation != 0 && who != g.sim_who {
        /* Use first goods */
        *num = max;

        /* Done */
        return;
    }

    /* Remove identical goods from list if only needing one */
    if max == 1 {
        /* Condense good list */
        *num = condense_goods(ai, g, goods, *num);
    }

    /* Check for needing all goods */
    if *num == min && *num == max {
        /* Done */
        return;
    }

    /* Loop over allowed number of goods */
    for c in min..=max {
        /* Find best set of goods */
        ai_choose_good_aux(ai, g, who, goods, *num, c, 0, c_idx, o_idx, min, max, &mut best, &mut b_s);
    }

    /* Check for failure */
    if b_s == -1.0 {
        panic!("Failed to find consume set!\n");
    }

    /* Loop over set of chosen cards */
    let mut i = 0;
    while (1 << i) <= best {
        /* Check for bit set */
        if best & (1 << i) != 0 {
            /* Add card to list */
            goods[n as usize] = goods[i as usize];
            n += 1;
        }
        i += 1;
    }

    /* Set number of goods used */
    *num = n;
}

/// ai.c:7525
pub fn ai_choose_lucky(ai: &mut Ai, g: &mut Game, who: i32) -> i32 {
    let mut score: f64;
    let base: f64;
    let mut b_s: f64 = -1.0;
    let mut b_c = -1;
    let mut count: i32 = 0;

    /* Don't check probabilities in simulated game */
    if g.simulation != 0 {
        return 1;
    }

    /* Count unknown cards in deck */
    for i in 0..g.deck_size as usize {
        /* Skip known cards */
        if g.deck[i].misc & (1 << who) != 0 {
            continue;
        }

        /* Count card */
        count += 1;
    }

    /* Get base score if we choose wrong */
    base = eval_game(ai, g, who);

    /* Loop over legal cost choices */
    for i in 1..=7 {
        /* Clear score */
        score = 0.0;

        /* Loop over cards */
        for j in 0..g.deck_size {
            /* Skip known cards */
            if g.deck[j as usize].misc & (1 << who) != 0 {
                continue;
            }

            /* Check for wrong cost */
            if g.d(j).cost != i {
                /* Add base score */
                score += base / count as f64;

                /* Next card */
                continue;
            }

            /* Simulate game */
            let mut sim = simulate_game(g, who);

            /* Add card to hand */
            move_card(&mut sim, j, who, WHERE_HAND);

            /* Add score */
            score += eval_game(ai, &mut sim, who) / count as f64;
        }

        /* Check for better score */
        if score_better(score, b_s) != 0 {
            b_s = score;
            b_c = i;
        }
    }

    /* Return best cost chance */
    b_c
}

/// ai.c:7602
pub fn choose(n: i32, k: i32) -> u64 {
    let mut k = k;
    let mut r: u64 = 1;

    /* Degenerate case */
    if k > n {
        return 0;
    }

    /* Pick smaller symmetry */
    if k > n / 2 {
        k = n - k;
    }

    /* Loop over k's */
    for i in 1..=k {
        /* Accumulate combinations */
        r = r.wrapping_mul((n - k + i) as u64) / (i as u64);
    }

    /* Return result */
    r
}

/// ai.c:7627
pub fn ai_choose_ante(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: i32) -> i32 {
    let mut score: f64;
    let mut chance: f64;
    let mut b_s: f64;
    let mut b_i = -1;
    let mut count: i32 = 0;
    let mut num_win: i32;
    let mut cost: i32;

    /* Don't ante in simulated game */
    if g.simulation != 0 {
        return -1;
    }

    /* Count unknown cards in deck */
    for i in 0..g.deck_size as usize {
        /* Skip known cards */
        if g.deck[i].misc & (1 << who) != 0 {
            continue;
        }

        /* Count card */
        count += 1;
    }

    /* Get base score if we choose nothing */
    b_s = eval_game(ai, g, who);

    /* Loop over card choices */
    for i in 0..num as usize {
        /* Get card cost */
        cost = g.d(list[i]).cost;

        /* Assume no more expensive cards available */
        num_win = 0;

        /* Count unknown cards in deck */
        for j in 0..g.deck_size {
            /* Skip known cards */
            if g.deck[j as usize].misc & (1 << who) != 0 {
                continue;
            }

            /* Check for more expensive card */
            if g.d(j).cost > cost {
                num_win += 1;
            }
        }

        /* Get chance of losing */
        chance = 1.0 * choose(count - num_win, cost) as f64 / choose(count, cost) as f64;

        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Assume we lose the card */
        move_card(&mut sim, list[i], -1, WHERE_DISCARD);

        /* Start with losing chance */
        score = chance * eval_game(ai, &mut sim, who);

        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Assume we win a card */
        draw_card(&mut sim, ai, who, None);

        /* Accumulate score */
        score += (1.0 - chance) * eval_game(ai, &mut sim, who);

        /* Check for better score */
        if score_better(score, b_s) != 0 {
            b_s = score;
            b_i = list[i];
        }
    }

    /* Return best chance */
    b_i
}

/// ai.c:7714
pub fn ai_choose_keep(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: i32) -> i32 {
    let mut b_s: f64 = -1.0;
    let mut b_i = -1;

    /* Loop over choices */
    for i in 0..num as usize {
        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Take card and put it in hand */
        move_card(&mut sim, list[i], who, WHERE_HAND);

        /* Score game */
        let score = eval_game(ai, &mut sim, who);

        /* Check for better */
        if score_better(score, b_s) != 0 {
            b_s = score;
            b_i = list[i];
        }
    }

    /* Return best choice */
    b_i
}

/// ai.c:7748
pub fn ai_choose_windfall(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: &mut i32, c_idx: i32, o_idx: i32) {
    let mut best = -1;
    let mut b_s: f64 = -1.0;

    /* Condense good list */
    *num = condense_goods(ai, g, list, *num);

    /* Check for only one remaining choice */
    if *num == 1 {
        return;
    }

    /* Loop over choices */
    for i in 0..*num as usize {
        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Try producing on this world */
        produce_world(&mut sim, ai, who, list[i], c_idx, o_idx);

        /* Use remaining produce powers */
        while produce_action(&mut sim, ai, who) != 0 {}

        /* Simulate rest of turn */
        complete_turn(ai, &mut sim, COMPLETE_ROUND);

        /* Get score */
        let score = eval_game(ai, &mut sim, who);

        /* Check for better */
        if score_better(score, b_s) != 0 {
            b_s = score;
            best = list[i];
        }
    }

    /* No good play */
    if best == -1 {
        panic!("Could not find windfall production\n");
    }

    /* Use best choice */
    list[0] = best;
    *num = 1;
}

/// ai.c:7808
pub fn ai_choose_produce(ai: &mut Ai, g: &mut Game, who: i32, cidx: &mut [i32], oidx: &mut [i32], num: i32) {
    let mut best: i32 = -1;
    let mut b_s: f64 = -1.0;

    /* Loop over choices */
    for i in 0..num as usize {
        /* Check for produce bonuses */
        if cidx[i] < 0 {
            continue;
        }

        let o = g.d(cidx[i]).powers[oidx[i] as usize];

        /* Skip powers needing discard */
        if o.code & P5_DISCARD != 0 {
            continue;
        }

        /* Check for specific windfall production */
        if o.code & (P5_WINDFALL_NOVELTY | P5_WINDFALL_RARE | P5_WINDFALL_GENE | P5_WINDFALL_ALIEN) != 0 {
            /* Choose power first */
            cidx[0] = cidx[i];
            oidx[0] = oidx[i];
            return;
        }
    }

    /* Loop over choices */
    for i in 0..num as usize {
        /* Check for produce bonuses */
        if cidx[i] < 0 {
            /* Choose produce bonus next if available */
            cidx[0] = cidx[i];
            oidx[0] = oidx[i];
            return;
        }

        let o = g.d(cidx[i]).powers[oidx[i] as usize];

        /* Skip powers needing discard */
        if o.code & P5_DISCARD != 0 {
            continue;
        }

        /* Check for windfall production */
        if o.code & P5_WINDFALL_ANY != 0 {
            /* Choose power */
            cidx[0] = cidx[i];
            oidx[0] = oidx[i];
            return;
        }
    }

    /* Loop over choices */
    for i in 0..num as usize {
        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Try using current produce power */
        produce_chosen(&mut sim, ai, who, cidx[i], oidx[i]);

        /* Use remaining produce powers */
        while produce_action(&mut sim, ai, who) != 0 {}

        /* Simulate rest of turn */
        complete_turn(ai, &mut sim, COMPLETE_ROUND);

        /* Evaluate end state */
        let score = eval_game(ai, &mut sim, who);

        /* Check for better */
        if score_better(score, b_s) != 0 {
            b_s = score;
            best = i as i32;
        }
    }

    /* Select best option */
    cidx[0] = cidx[best as usize];
    oidx[0] = oidx[best as usize];
}

/// ai.c:7909
pub fn ai_choose_discard_produce(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: &mut i32, special: &mut [i32], num_special: &mut i32, c_idx: i32, o_idx: i32) {
    let mut b_s: f64;
    let mut b_i: i32 = -1;
    let mut b_j: i32 = -1;

    /* Simulate game */
    let mut sim = simulate_game(g, who);

    /* Use remaining produce powers without discarding */
    while produce_action(&mut sim, ai, who) != 0 {}

    /* Simulate rest of turn */
    complete_turn(ai, &mut sim, COMPLETE_ROUND);

    /* Get score without doing anything */
    b_s = eval_game(ai, &mut sim, who);

    /* Condense list of windfall worlds */
    *num_special = condense_goods(ai, g, special, *num_special);

    /* Check for simulation */
    if g.simulation != 0 {
        /* Check for at no cards in hand */
        if count_player_area(g, who, WHERE_HAND) + g.p[who as usize].fake_hand - g.p[who as usize].fake_discards == 0 {
            /* Do nothing */
            *num = 0;
            return;
        }

        /* Loop over world choices */
        for i in 0..*num_special {
            /* Simulate game */
            let mut sim = simulate_game(g, who);

            /* Discard from hand */
            sim.p[who as usize].fake_discards += 1;

            /* Produce */
            produce_world(&mut sim, ai, who, special[i as usize], c_idx, o_idx);

            /* Simulate rest of turn */
            complete_turn(ai, &mut sim, COMPLETE_ROUND);

            /* Get score */
            let score = eval_game(ai, &mut sim, who);

            /* Check for better */
            if score_better(score, b_s) != 0 {
                b_i = i;
                b_s = score;
            }
        }

        /* Check for no choice */
        if b_i == -1 {
            *num = 0;
            return;
        }

        /* Discard */
        g.p[who as usize].fake_discards += 1;

        /* Produce on best world */
        produce_world(g, ai, who, special[b_i as usize], c_idx, o_idx);

        /* Do not discard any specific card */
        *num = 0;

        /* Done */
        return;
    }

    /* Loop over world choices */
    for i in 0..*num_special {
        /* Loop over choices of cards to discard */
        for j in 0..*num {
            /* Simulate game */
            let mut sim = simulate_game(g, who);

            /* Try discard */
            discard_produce_chosen(&mut sim, ai, who, special[i as usize], list[j as usize], c_idx, o_idx);

            /* Use remaining produce powers */
            while produce_action(&mut sim, ai, who) != 0 {}

            /* Simulate rest of turn */
            complete_turn(ai, &mut sim, COMPLETE_ROUND);

            /* Get score */
            let score = eval_game(ai, &mut sim, who);

            /* Check for better */
            if score_better(score, b_s) != 0 {
                b_i = i;
                b_j = j;
                b_s = score;
            }
        }
    }

    /* Check for card chosen */
    if b_i > -1 {
        /* Select card */
        special[0] = special[b_i as usize];
        list[0] = list[b_j as usize];
        *num = 1;
    } else {
        /* No card selected */
        *num = 0;
    }
}

/// ai.c:8048
pub fn ai_choose_search_type(ai: &mut Ai, g: &mut Game, who: i32) -> i32 {
    let mut num: i32;
    let mut b_i: i32 = -1;
    let mut score: f64;
    let mut b_s: f64 = -1.0;

    /* Loop over search categories */
    for i in 0..MAX_SEARCH {
        /* Skip takeover category if disabled */
        if g.takeover_disabled != 0 && i == SEARCH_TAKEOVER {
            continue;
        }

        /* No score for this type */
        score = 0.0;
        num = 0;

        /* Loop over cards in deck */
        for j in 0..g.deck_size {
            /* Skip cards with known location */
            if g.deck[j as usize].misc & (1 << who) != 0 {
                continue;
            }

            /* Skip cards that do not match search category */
            if search_match(g, j, i) == 0 {
                continue;
            }

            /* Simulate game */
            let mut sim = simulate_game(g, who);

            /* Claim matching card */
            claim_card(ai, &mut sim, who, j);

            /* Score game */
            score += eval_game(ai, &mut sim, who);

            /* Add to number of scores */
            num += 1;
        }

        /* Skip categories that have no matches */
        if num == 0 {
            continue;
        }

        /* Compute average score */
        score /= num as f64;

        /* Check for better */
        if score_better(score, b_s) != 0 {
            b_s = score;
            b_i = i;
        }
    }

    /* Check for no good category found */
    if b_i < 0 {
        /* Choose six-cost development category */
        return SEARCH_6_DEV;
    }

    /* Return best choice */
    b_i
}

/// ai.c:8119
pub fn ai_choose_search_keep(ai: &mut Ai, g: &mut Game, who: i32, which: i32, category: i32) -> i32 {
    let mut num: i32 = 0;
    let mut score: f64 = 0.0;
    let b_s: f64;

    /* Always keep card in simulated game */
    if g.simulation != 0 {
        return 1;
    }

    /* Simulate game */
    let mut sim = simulate_game(g, who);

    /* Take offered card */
    claim_card(ai, &mut sim, who, which);

    /* Finish turn with card */
    complete_turn(ai, &mut sim, COMPLETE_ROUND);

    /* Score game */
    b_s = eval_game(ai, &mut sim, who);

    /* Loop over cards in deck */
    for i in 0..g.deck_size {
        /* Skip cards with known location */
        if g.deck[i as usize].misc & (1 << who) != 0 {
            continue;
        }

        /* Skip cards that do not match search category */
        if search_match(g, i, category) == 0 {
            continue;
        }

        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Claim matching card */
        claim_card(ai, &mut sim, who, i);

        /* Finish turn */
        complete_turn(ai, &mut sim, COMPLETE_ROUND);

        /* Score game */
        score += eval_game(ai, &mut sim, who);

        /* Add to number of scores */
        num += 1;
    }

    /* Check for no other matches */
    if num == 0 {
        return 1;
    }

    /* Compute average score */
    score /= num as f64;

    /* Check for better */
    if score_better(score, b_s) != 0 {
        /* Decline card */
        return 0;
    }

    /* Accept card */
    1
}

/// ai.c:8189
pub fn ai_choose_oort_kind(ai: &mut Ai, g: &mut Game, who: i32) -> i32 {
    /* XXX */
    GOOD_ALIEN
}
