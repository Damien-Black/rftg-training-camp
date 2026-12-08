//! Port of `engine.c` lines 2619-3591.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// engine.c:2619
pub fn place_card(g: &mut Game, ctl: &mut dyn Control, who: i32, which: i32) {
    let w = which as usize;

    /* Move card to player */
    move_card(g, which, who, WHERE_ACTIVE);

    /* Location is known to all */
    g.deck[w].misc |= MISC_KNOWN_MASK;

    /* Count order played */
    g.deck[w].order = g.p[who as usize].table_order as i8;
    g.p[who as usize].table_order += 1;

    /* Add a good to windfall worlds */
    if g.d(which).flags & FLAG_WINDFALL != 0 {
        add_good(g, ctl, which);
    }

    /* Check for third expansion */
    if exp_info(g).has_prestige {
        /* Check for prestige from card */
        if g.d(which).flags & FLAG_PRESTIGE != 0 {
            /* Format reason */
            let reason = format!("placing {}", g.d(which).name);

            /* Add prestige to player */
            gain_prestige(g, ctl, who, 1, Some(&reason));
        }
    }

    /* Card is as-yet unpaid for */
    g.deck[w].misc |= MISC_UNPAID;
}

/// engine.c:2665
pub fn develop_needed(g: &mut Game, who: i32, which: i32, special: &mut [i32], num_special: i32) -> i32 {
    let mut w_list = power_buf();
    let mut reduce = 0;

    /* Get card cost */
    let mut cost = g.d(which).cost;

    /* Get list of develop powers */
    let n = get_powers(g, who, PHASE_DEVELOP, &mut w_list);

    /* Check for develop action chosen */
    if player_chose(g, who, g.cur_action) != 0 {
        reduce += 1;
    }

    /* Check for prestige develop */
    if player_chose(g, who, ACT_PRESTIGE | g.cur_action) != 0 {
        reduce += 2;
    }

    /* Loop over develop powers */
    for i in 0..n as usize {
        let o = w_list[i].o;

        /* Check for reduce power */
        if o.code & P2_REDUCE != 0 {
            reduce += o.value;
        }
    }

    /* Loop over special cards used */
    for i in 0..num_special as usize {
        let d = g.d(special[i]);

        /* Loop over card's powers */
        for o in d.powers.iter() {
            /* Skip non-Develop power */
            if o.phase != PHASE_DEVELOP {
                continue;
            }

            /* Check for discard to reduce cost power */
            if o.code & P2_DISCARD_REDUCE != 0 {
                reduce += o.value;
            }

            /* Check for consume good to reduce cost */
            if o.code & P2_CONSUME_RARE != 0 {
                reduce += o.value;
            }
        }
    }

    /* (C reads g->deck[p_ptr->placing] here but never uses it.) */

    /* Reduce cost */
    cost -= reduce;

    /* Do not reduce below zero */
    if cost < 0 {
        cost = 0;
    }

    cost
}

/// engine.c:2750
pub fn devel_cost(g: &mut Game, who: i32, which: i32) -> i32 {
    let mut w_list = power_buf();

    /* Start with card cost */
    let mut cost = g.d(which).cost;

    /* Check for develop action chosen */
    if player_chose(g, who, g.cur_action) != 0 {
        cost -= 1;
    }

    /* Check for prestige develop */
    if player_chose(g, who, ACT_PRESTIGE | g.cur_action) != 0 {
        cost -= 2;
    }

    /* Get list of develop powers */
    let n = get_powers(g, who, PHASE_DEVELOP, &mut w_list);

    /* Loop over develop powers */
    for i in 0..n as usize {
        let o = w_list[i].o;

        /* Check for reduce power */
        if o.code & P2_REDUCE != 0 {
            cost -= o.value;
        }
    }

    /* Cost cannot be less than zero */
    if cost < 0 {
        cost = 0;
    }

    cost
}

/// engine.c:2794
pub fn devel_callback(g: &mut Game, ctl: &mut dyn Control, who: i32, which: i32, list: &mut [i32], num: i32, special: &mut [i32], num_special: i32) -> i32 {
    let mut num = num;
    let mut w_list = power_buf();
    let mut g_list = [0i32; ND];
    let mut num_goods: i32 = 0;
    let mut consume = 0;
    let mut consume_special = [0i32; 2];
    let mut num_consume_special: i32 = 0;
    let wu = who as usize;

    /* Get cost */
    let mut cost = devel_cost(g, who, which);

    /* Loop over special cards used */
    for i in 0..num_special as usize {
        let d = g.d(special[i]);

        /* Loop over card's powers */
        for (j, o) in d.powers.iter().enumerate() {
            /* Skip non-Develop power */
            if o.phase != PHASE_DEVELOP {
                continue;
            }

            /* Check for discard to reduce cost power */
            if o.code & P2_DISCARD_REDUCE != 0 {
                /* Discard card */
                move_card(g, special[i], -1, WHERE_DISCARD);

                /* Message */
                if g.simulation == 0 {
                    let msg = format!("{} discards {}.\n", g.name(who), d.name);
                    message_add(g, ctl, &msg);
                }

                /* Check goal losses */
                check_goal_loss(g, ctl, who, GOAL_MOST_CONSUME);

                /* Reduce cost by value */
                cost -= o.value;
            }

            /* Check for consume good to reduce cost */
            if o.code & P2_CONSUME_RARE != 0 {
                /* Ask player to consume a good later */
                consume = 1;

                /* Reduce cost by value */
                cost -= o.value;

                /* Track location of consume power */
                consume_special[0] = special[i];
                consume_special[1] = j as i32;
                num_consume_special = 2;

                /* Message */
                if g.simulation == 0 {
                    let msg = format!("{} discards a Rare good to reduce cost.\n", g.name(who));
                    message_add(g, ctl, &msg);
                }
            }
        }
    }

    /* Do not reduce below zero */
    if cost < 0 {
        cost = 0;
    }

    /* Check for incorrect payment */
    if cost != num {
        return 0;
    }

    /* Check for good to consume */
    if consume != 0 {
        /* Get good list */
        num_goods = get_goods(g, who, &mut g_list, GOOD_RARE);

        /* Check for multiple choices */
        if num_goods > 1 {
            /* Ask player to consume good */
            ask_player(
                g,
                ctl,
                who,
                CHOICE_GOOD,
                &mut g_list,
                Some(&mut num_goods),
                &mut consume_special,
                Some(&mut num_consume_special),
                1,
                1,
                0,
            );

            /* Check for aborted game */
            if g.game_over != 0 {
                return 0;
            }
        }

        /* Consume chosen good */
        good_chosen(g, ctl, who, consume_special[0], consume_special[1], 1, 1, &mut g_list, 1);
    }

    /* Message */
    if g.simulation == 0 {
        /* Private message */
        if ctl.has_private_message(who) {
            /* Loop over choices */
            for i in 0..num as usize {
                let msg = format!("{} discards {}.\n", g.name(who), g.d(list[i]).name);
                ctl.private_message(g, who, &msg, FORMAT_DISCARD);
            }
        }

        /* Get pointer to card being played */
        let placing = g.p[wu].placing;

        let msg = format!("{} pays {} for {}.\n", g.name(who), num, g.d(placing).name);
        message_add(g, ctl, &msg);
    }

    /* Loop over cards chosen as payment */
    for i in 0..num as usize {
        /* Check for fake card passed in as payment */
        if list[i] < 0 {
            g.p[wu].fake_discards += 1;
            continue;
        }

        /* Move to discard */
        move_card(g, list[i], -1, WHERE_DISCARD);
    }

    /* Count player hand size */
    let hs = count_player_area(g, who, WHERE_HAND) + g.p[wu].fake_hand - g.p[wu].fake_discards;

    /* Track lowest hand size */
    if hs < g.p[wu].low_hand {
        g.p[wu].low_hand = hs;
    }

    /* Get list of develop powers */
    let n = get_powers(g, who, PHASE_DEVELOP, &mut w_list);

    /* Loop over develop powers */
    for i in 0..n as usize {
        let o = w_list[i].o;

        /* Check for "save cost" power */
        if o.code & P2_SAVE_COST != 0 {
            /* Check for no cards spent */
            if num == 0 {
                continue;
            }

            /* Check for more than one card to choose */
            if num > 1 {
                /* Ask player which to save */
                ask_player(g, ctl, who, CHOICE_SAVE, list, Some(&mut num), &mut [], None, 0, 0, 0);

                /* Check for aborted game */
                if g.game_over != 0 {
                    return 0;
                }
            }

            /* Check for fake card returned */
            if list[0] == -1 {
                continue;
            }

            /* Move saved card */
            move_card(g, list[0], who, WHERE_SAVED);

            /* Message */
            if g.simulation == 0 {
                let msg = format!("{} saves 1 card under Galactic Scavengers.\n", g.name(who));
                message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);

                /* Private message */
                if ctl.has_private_message(who) {
                    let msg = format!("{} saves {}.\n", g.name(who), g.d(list[0]).name);
                    ctl.private_message(g, who, &msg, FORMAT_DISCARD);
                }
            }
        }
    }

    /* Card is now paid for */
    g.deck[which as usize].misc &= !MISC_UNPAID;

    /* Payment is good */
    1
}

/// engine.c:3028
pub fn pay_devel(g: &mut Game, ctl: &mut dyn Control, who: i32, cost: i32) {
    let mut w_list = power_buf();
    let mut list = [0i32; ND];
    let mut special = [0i32; ND];
    let mut num_special: i32 = 0;
    let wu = who as usize;

    /* Get develop phase powers */
    let mut n = get_powers(g, who, PHASE_DEVELOP, &mut w_list);

    /* Loop over powers */
    for i in 0..n as usize {
        let o = w_list[i].o;

        /* Check for discard to reduce cost */
        if o.code & P2_DISCARD_REDUCE != 0 {
            special[num_special as usize] = w_list[i].c_idx;
            num_special += 1;
        }

        /* Check for consume good to reduce cost */
        if o.code & P2_CONSUME_RARE != 0 {
            /* Add card to special if goods available */
            if has_good(g, who, GOOD_RARE) != 0 {
                special[num_special as usize] = w_list[i].c_idx;
                num_special += 1;
            }
        }
    }

    /* Get cards in hand */
    n = get_player_area(g, who, &mut list, WHERE_HAND);

    /* Add fake cards to list */
    let mut i = 0;
    while i < g.p[wu].fake_hand - g.p[wu].fake_discards {
        list[n as usize] = -1;
        n += 1;
        i += 1;
    }

    /* Check for more fake discards than drawn */
    if g.p[wu].fake_discards > g.p[wu].fake_hand {
        n -= g.p[wu].fake_discards - g.p[wu].fake_hand;
    }

    /* Do not ask for payment if not needed or allowed */
    if cost == 0 && num_special == 0 {
        /* Message */
        if g.simulation == 0 {
            let msg = format!("{} pays 0 for {}.\n", g.name(who), g.d(g.p[wu].placing).name);
            message_add(g, ctl, &msg);
        }

        return;
    }

    /* Ask player to decide how to pay */
    let placing = g.p[wu].placing;
    ask_player(
        g,
        ctl,
        who,
        CHOICE_PAYMENT,
        &mut list,
        Some(&mut n),
        &mut special,
        Some(&mut num_special),
        placing,
        0,
        0,
    );

    /* Check for aborted game */
    if g.game_over != 0 {
        return;
    }

    /* Apply payment */
    let placing = g.p[wu].placing;
    devel_callback(g, ctl, who, placing, &mut list, n, &mut special, num_special);
}

/// engine.c:3116
pub fn develop_action(g: &mut Game, ctl: &mut dyn Control, who: i32, placing: i32) {
    let mut w_list = power_buf();

    /* Get card placed */
    let cd = g.d(placing);

    /* Get cost */
    let mut cost = cd.cost;

    /* Get list of develop powers */
    let n = get_powers(g, who, PHASE_DEVELOP, &mut w_list);

    /* Look for reduce cost powers */
    for i in 0..n as usize {
        let o = w_list[i].o;

        /* Check for reduce cost */
        if o.code & P2_REDUCE != 0 {
            cost -= o.value;
        }
    }

    /* Check for develop action chosen */
    if player_chose(g, who, g.cur_action) != 0 {
        cost -= 1;
    }

    /* Check for prestige develop */
    if player_chose(g, who, ACT_PRESTIGE | g.cur_action) != 0 {
        cost -= 2;
    }

    /* Do not reduce cost below zero */
    if cost < 0 {
        cost = 0;
    }

    /* Have player pay cost */
    pay_devel(g, ctl, who, cost);

    /* Check for aborted game */
    if g.game_over != 0 {
        return;
    }

    /* Loop over powers */
    for i in 0..n as usize {
        let o = w_list[i].o;

        /* Get name of card with power */
        let name: &'static str = g.d(w_list[i].c_idx).name.as_str();

        /* Check for "draw after developing" power */
        if o.code & P2_DRAW_AFTER != 0 {
            draw_cards(g, ctl, who, o.value, Some(name));
        }

        /* Check for "earn prestige after Rebel" power */
        if o.code & P2_PRESTIGE_REBEL != 0 {
            /* Check for Rebel flag on played card */
            if cd.flags & FLAG_REBEL != 0 {
                gain_prestige(g, ctl, who, o.value, Some(name));
            }
        }

        /* Check for "earn prestige after 6 dev" power */
        if o.code & P2_PRESTIGE_SIX != 0 {
            /* Check for six-cost development */
            if cd.cost == 6 {
                gain_prestige(g, ctl, who, o.value, Some(name));
            }
        }

        /* Check for "earn prestige" power */
        if o.code & P2_PRESTIGE != 0 {
            gain_prestige(g, ctl, who, o.value, Some(name));
        }
    }
}

/// engine.c:3208
pub fn develop_discount(g: &mut Game, who: i32) -> i32 {
    let mut w_list = power_buf();
    let mut reduce = 0;

    /* Get list of develop powers */
    let n = get_powers(g, who, PHASE_DEVELOP, &mut w_list);

    /* Check for develop action chosen */
    if (g.cur_action == ACT_DEVELOP || g.cur_action == ACT_DEVELOP2) && player_chose(g, who, g.cur_action) != 0 {
        reduce += 1;
    }

    /* Check for prestige develop */
    if (g.cur_action == ACT_DEVELOP || g.cur_action == ACT_DEVELOP2)
        && player_chose(g, who, ACT_PRESTIGE | g.cur_action) != 0
    {
        reduce += 2;
    }

    /* Look for cost reduction powers */
    for i in 0..n as usize {
        let o = w_list[i].o;

        /* Check for reduce power */
        if o.code & P2_REDUCE != 0 {
            reduce += o.value;
        }

        /* Check for discard to reduce */
        if o.code & P2_DISCARD_REDUCE != 0 {
            reduce += o.value;
        }

        /* Check for consume Rare to reduce */
        if o.code & P2_CONSUME_RARE != 0 {
            if has_good(g, who, GOOD_RARE) != 0 {
                reduce += o.value;
            }
        }
    }

    reduce
}

/// engine.c:3267
pub fn phase_develop(g: &mut Game, ctl: &mut dyn Control) {
    let mut w_list = power_buf();
    let mut list = [0i32; ND];
    let mut asked = [0i32; NP];
    let mut n: i32 = 0;

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Set current turn */
        g.turn = i;

        /* Get list of develop powers */
        n = get_powers(g, i, PHASE_DEVELOP, &mut w_list);

        /* Clear count of explore powers */
        let mut explore = 0;

        /* Look for beginning of phase powers */
        for j in 0..n as usize {
            let o = w_list[j].o;

            /* Get name of card with power */
            let name: &'static str = g.d(w_list[j].c_idx).name.as_str();

            /* Check for draw */
            if o.code & P2_DRAW != 0 {
                draw_cards(g, ctl, i, o.value, Some(name));
                continue;
            }

            /* Check for "explore" */
            if o.code & P2_EXPLORE != 0 {
                draw_cards(g, ctl, i, o.value, Some(name));

                /* Discard one later */
                explore += 1;
                continue;
            }
        }

        /* Check for unfinished "explore" power */
        if explore != 0 {
            /* Ask player to discard one per explore */
            player_discard(g, ctl, i, explore);

            /* Message */
            if g.simulation == 0 {
                let msg = format!("{} discards {} card{}.\n", g.name(i), explore, plural(explore));
                message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
            }

            /* Check for aborted game */
            if g.game_over != 0 {
                return;
            }
        }
    }

    /* Check for simulated game */
    if g.simulation != 0 {
        /* Loop over players */
        for i in 0..g.num_players {
            let iu = i as usize;

            /* Skip simulating player */
            if i == g.sim_who {
                continue;
            }

            /* Set current turn */
            g.turn = i;

            /* Clear placing selection */
            g.p[iu].placing = -1;

            /* Assume player not asked */
            asked[iu] = 0;

            /* Get best reduction possible */
            let reduce = develop_discount(g, i);

            /* Compute maximum cost */
            let max = count_player_area(g, i, WHERE_HAND) + g.p[iu].fake_hand - g.p[iu].fake_discards + reduce - 1;

            /* Check for no cards available */
            if max <= 0 {
                continue;
            }

            /* Give no choices */
            n = 0;

            /* Ask AI to simulate opponent's choice */
            g.p[iu].placing =
                ask_player(g, ctl, i, CHOICE_PLACE, &mut list, Some(&mut n), &mut [], None, PHASE_DEVELOP, -1, 0);
        }
    }

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Check for simulated game */
        if g.simulation != 0 {
            /* Skip all but simulating player */
            if i != g.sim_who {
                continue;
            }
        }

        /* Set current turn */
        g.turn = i;

        /* Clear placing selection */
        g.p[iu].placing = -1;

        /* Assume player not asked */
        asked[iu] = 0;

        /* Get best reduction possible */
        let reduce = develop_discount(g, i);

        /* Compute hand size */
        let mut max = count_player_area(g, i, WHERE_HAND) + g.p[iu].fake_hand - g.p[iu].fake_discards;

        /* Check for empty hand */
        if g.simulation != 0 && max == 0 {
            continue;
        }

        /* Apply development discounts to maximum cost */
        max += reduce - 1;

        /* No cards in list */
        n = 0;

        /* Start at first card in hand */
        let mut x = g.p[iu].head[WHERE_HAND as usize];

        /* Loop over cards in hand */
        while x != -1 {
            let d = g.d(x);

            /* Skip non-developments / too-expensive / duplicate designs */
            if d.type_ == TYPE_DEVELOPMENT && d.cost <= max && player_has(g, i, g.deck[x as usize].d as usize) == 0 {
                /* Add card to list */
                list[n as usize] = x;
                n += 1;
            }

            x = g.deck[x as usize].next as i32;
        }

        /* Check for no choices */
        if g.simulation != 0 && n == 0 {
            continue;
        }

        /* Ask player to choose */
        send_choice(g, ctl, i, CHOICE_PLACE, &mut list, Some(&mut n), &mut [], None, PHASE_DEVELOP, -1, 0);

        /* Player was asked to place */
        asked[iu] = 1;

        /* Check for aborted game */
        if g.game_over != 0 {
            return;
        }
    }

    /* Wait for all players to finish choosing */
    wait_for_all(g, ctl);

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Skip players who were not asked */
        if asked[iu] == 0 {
            /* Message */
            if g.simulation == 0 {
                let msg = format!("{} does not place a development.\n", g.name(i));
                message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
            }

            continue;
        }

        /* Get player's answer about placement */
        g.p[iu].placing = extract_choice(g, ctl, i, CHOICE_PLACE, &mut list, Some(&mut n), &mut [], None);
    }

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Skip players who are not placing anything */
        if g.p[iu].placing == -1 {
            /* Mark player as skipping development */
            g.p[iu].skip_develop = 1;

            /* Message */
            if g.simulation == 0 {
                let msg = format!("{} does not place a development.\n", g.name(i));
                message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
            }

            continue;
        }

        /* Message */
        if g.simulation == 0 {
            let msg = format!("{} places {}.\n", g.name(i), g.d(g.p[iu].placing).name);
            message_add(g, ctl, &msg);
        }

        /* Clear skip flags */
        g.p[iu].skip_develop = 0;
        g.p[iu].skip_settle = 0;

        /* Place card */
        let placing = g.p[iu].placing;
        place_card(g, ctl, i, placing);
    }

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Skip players who are not placing anything */
        if g.p[iu].placing == -1 {
            continue;
        }

        /* Ask player to prepare answers for payment */
        let placing = g.p[iu].placing;
        ctl.prepare_phase(g, i, PHASE_DEVELOP, placing);
    }

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Skip players who are not placing anything */
        if g.p[iu].placing == -1 {
            continue;
        }

        /* Handle choice */
        let placing = g.p[iu].placing;
        develop_action(g, ctl, i, placing);

        /* Clear placing choice */
        g.p[iu].placing = -1;

        /* Check for aborted game */
        if g.game_over != 0 {
            return;
        }
    }

    /* Clear any temp flags on cards */
    clear_temp(g);

    /* Check intermediate goals */
    check_goals(g, ctl);

    /* Check prestige leader */
    check_prestige(g);
}
