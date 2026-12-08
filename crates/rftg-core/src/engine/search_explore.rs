//! Port of `engine.c` lines 1925-2618.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// engine.c:1925
pub fn search_match(g: &mut Game, which: i32, category: i32) -> i32 {
    // Get card design
    let d_ptr = g.d(which);

    match category {
        // Development that provides 1 or 2 military
        SEARCH_DEV_MILITARY => {
            if d_ptr.type_ != TYPE_DEVELOPMENT {
                return 0;
            }
            for o_ptr in d_ptr.powers.iter() {
                if o_ptr.phase != PHASE_SETTLE {
                    continue;
                }
                if o_ptr.code == P3_EXTRA_MILITARY && (o_ptr.value == 1 || o_ptr.value == 2) {
                    return 1;
                }
            }
            0
        }

        // 1 or 2 defense military windfall
        SEARCH_MILITARY_WINDFALL => {
            if d_ptr.type_ != TYPE_WORLD {
                return 0;
            }
            if d_ptr.flags & FLAG_WINDFALL == 0 {
                return 0;
            }
            if d_ptr.flags & FLAG_MILITARY == 0 {
                return 0;
            }
            if d_ptr.cost < 1 || d_ptr.cost > 2 {
                return 0;
            }
            1
        }

        // 1 or 2 cost non-military windfall
        SEARCH_PEACEFUL_WINDFALL => {
            if d_ptr.type_ != TYPE_WORLD {
                return 0;
            }
            if d_ptr.flags & FLAG_WINDFALL == 0 {
                return 0;
            }
            if d_ptr.flags & FLAG_MILITARY != 0 {
                return 0;
            }
            if d_ptr.cost < 1 || d_ptr.cost > 2 {
                return 0;
            }
            1
        }

        // World with chromosome symbol
        SEARCH_CHROMO_WORLD => {
            if d_ptr.type_ != TYPE_WORLD {
                return 0;
            }
            // C returns the raw flag bit (non-zero on match)
            (d_ptr.flags & FLAG_CHROMO) as i32
        }

        // World that produces Alien good
        SEARCH_ALIEN_WORLD => {
            if d_ptr.type_ != TYPE_WORLD {
                return 0;
            }
            (d_ptr.good_type == GOOD_ALIEN || d_ptr.good_type == GOOD_ANY) as i32
        }

        // Card that can consume multiple goods
        SEARCH_CONSUME_TWO => {
            for o_ptr in d_ptr.powers.iter() {
                if o_ptr.phase != PHASE_CONSUME {
                    continue;
                }
                if (o_ptr.times > 1 || o_ptr.code & P4_CONSUME_TWO != 0)
                    && (o_ptr.code
                        & (P4_CONSUME_ANY
                            | P4_CONSUME_NOVELTY
                            | P4_CONSUME_RARE
                            | P4_CONSUME_GENE
                            | P4_CONSUME_ALIEN))
                        != 0
                {
                    return 1;
                }
                if o_ptr.code & (P4_CONSUME_ALL | P4_CONSUME_3_DIFF | P4_CONSUME_N_DIFF) != 0 {
                    return 1;
                }
            }
            0
        }

        // Military world with 5 or more defense
        SEARCH_MILITARY_5 => {
            if d_ptr.type_ != TYPE_WORLD {
                return 0;
            }
            if d_ptr.flags & FLAG_MILITARY == 0 {
                return 0;
            }
            if d_ptr.cost < 5 {
                return 0;
            }
            1
        }

        // Six-cost development (with variable points)
        SEARCH_6_DEV => {
            if d_ptr.type_ != TYPE_DEVELOPMENT {
                return 0;
            }
            if d_ptr.cost != 6 {
                return 0;
            }
            if d_ptr.bonuses.is_empty() {
                return 0;
            }
            1
        }

        // Card with takeover power
        SEARCH_TAKEOVER => {
            for o_ptr in d_ptr.powers.iter() {
                if o_ptr.phase != PHASE_SETTLE {
                    continue;
                }
                if o_ptr.code
                    & (P3_TAKEOVER_REBEL
                        | P3_TAKEOVER_IMPERIUM
                        | P3_TAKEOVER_MILITARY
                        | P3_TAKEOVER_PRESTIGE
                        | P3_TAKEOVER_DEFENSE
                        | P3_PREVENT_TAKEOVER)
                    != 0
                {
                    return 1;
                }
            }
            0
        }

        // XXX
        _ => 0,
    }
}

/// engine.c:2127
pub fn phase_search(g: &mut Game, ctl: &mut dyn Control) {
    // Loop over players
    for i in 0..g.num_players {
        let iu = i as usize;

        // Skip players who did not choose Search
        if player_chose(g, i, ACT_SEARCH) == 0 {
            continue;
        }

        // Check for simulated game
        if g.simulation != 0 {
            // Just give player a card
            draw_card(g, ctl, i, None);
            continue;
        }

        // Ask player for a search category
        let category = ask_player(g, ctl, i, CHOICE_SEARCH_TYPE, &mut [], None, &mut [], None, 0, 0, 0);

        // Check for aborted game
        if g.game_over != 0 {
            return;
        }

        // Clear second/third chance flag
        let mut second = 0;
        let mut third = 0;

        // Message
        if g.simulation == 0 {
            let msg = format!("{} searches for {}.\n", g.name(i), SEARCH_NAME[category as usize]);
            message_add(g, ctl, &msg);
        }

        // Loop until match is found or search failed
        loop {
            // Choose random (or campaign) card
            let which = campaign_draw(g, ctl, i);

            // Check for failure
            if which == -1 {
                if g.simulation == 0 {
                    let msg = format!("Search fails for {}.\n", g.name(i));
                    message_add(g, ctl, &msg);
                }

                // Restore prestige/search action to player
                g.p[iu].prestige_action_used = 0;

                break;
            }

            let wu = which as usize;

            // Move card to limbo
            move_card(g, which, -1, WHERE_ASIDE);

            // Location is known to everyone
            g.deck[wu].misc |= MISC_KNOWN_MASK;

            // Check for match
            let is_match = search_match(g, which, category);

            // Message
            if g.simulation == 0 {
                if is_match != 0 {
                    let msg = format!("{} reveals {} (match).\n", g.name(i), g.d(which).name);
                    message_add_formatted(g, ctl, &msg, FORMAT_PRESTIGE);
                } else {
                    let msg = format!("{} reveals {} (no match).\n", g.name(i), g.d(which).name);
                    message_add(g, ctl, &msg);
                }
            }

            // Check for just-emptied draw pile
            if draw_empty(g) != 0 {
                refresh_draw(g, ctl);
            }

            // Keep looking if no match
            if is_match == 0 {
                continue;
            }

            // XXX Check for any good type and Alien category
            if second != 0 && g.d(which).good_type == GOOD_ANY && category == SEARCH_ALIEN_WORLD {
                second = 0;
                third = 1;
            }

            // Check for choice to keep
            if second == 0 {
                // Ask player to keep/decline
                let keep = ask_player(
                    g,
                    ctl,
                    i,
                    CHOICE_SEARCH_KEEP,
                    &mut [],
                    None,
                    &mut [],
                    None,
                    which,
                    category,
                    0,
                );

                // Check for aborted game
                if g.game_over != 0 {
                    return;
                }

                // Check for declined
                if keep == 0 {
                    if g.simulation == 0 {
                        let msg = format!("{} declines {}.\n", g.name(i), g.d(which).name);
                        message_add(g, ctl, &msg);
                    }

                    // Must keep next card
                    second = 1;

                    // XXX Check for any good type
                    if third == 0 && g.d(which).good_type == GOOD_ANY && category == SEARCH_ALIEN_WORLD {
                        second = 0;
                    }

                    // Keep looking
                    continue;
                }
            }

            // Give card to player
            move_card(g, which, i, WHERE_HAND);

            // Card is known to player
            g.deck[wu].misc &= !MISC_KNOWN_MASK;
            g.deck[wu].misc |= 1 << i;

            // Message
            if g.simulation == 0 {
                let msg = format!("{} takes {}.\n", g.name(i), g.d(which).name);
                message_add(g, ctl, &msg);
            }

            break;
        }

        // Loop over cards
        for j in 0..g.deck_size {
            // Check for card set aside
            if g.deck[j as usize].where_ as i32 == WHERE_ASIDE {
                // Move to discard
                move_card(g, j, -1, WHERE_DISCARD);
            }
        }

        // Check for just-emptied draw pile
        // TODO, game breaking change
        // if (draw_empty(g)) refresh_draw(g);
    }

    // Clear any temp flags on cards
    clear_temp(g);
}

/// engine.c:2345
pub fn phase_explore(g: &mut Game, ctl: &mut dyn Control) {
    let mut w_list = power_buf();
    let mut drawn = [0i32; MAX_PLAYER as usize];
    let mut kept = [0i32; MAX_PLAYER as usize];
    let mut any = [0i32; MAX_PLAYER as usize];
    let mut list = [0i32; MAX_DECK as usize];
    let mut num: i32;
    let mut discard_any: i32;

    // Loop over players
    for i in 0..g.num_players {
        let iu = i as usize;

        // Get list of explore powers
        let n = get_powers(g, i, PHASE_EXPLORE, &mut w_list);

        // Loop over powers
        for j in 0..n as usize {
            let o = w_list[j].o;

            // Skip powers that aren't "discard for prestige"
            if o.code & P1_DISCARD_PRESTIGE == 0 {
                continue;
            }

            // Get list of cards in hand
            num = get_player_area(g, i, &mut list, WHERE_HAND);

            // Reduce cards by number already discarded
            if g.simulation != 0 {
                num -= g.p[iu].fake_discards;
            }

            // Check for no cards to discard
            if num == 0 {
                continue;
            }

            // Ask player to discard one
            ask_player(g, ctl, i, CHOICE_DISCARD_PRESTIGE, &mut list, Some(&mut num), &mut [], None, 0, 0, 0);

            // Check for aborted game
            if g.game_over != 0 {
                return;
            }

            // Check for no discard made
            if num == 0 {
                continue;
            }

            // Discard chosen card
            discard_callback(g, ctl, i, &mut list, num);

            // Gain prestige
            gain_prestige(g, ctl, i, o.value, None);

            // Message
            if g.simulation == 0 {
                let msg = format!(
                    "{} discards to gain prestige from {}.\n",
                    g.name(i),
                    g.d(w_list[j].c_idx).name
                );
                message_add(g, ctl, &msg);
            }
        }
    }

    // Loop over players
    for i in 0..g.num_players {
        let iu = i as usize;

        // Assume we draw 2 cards
        let mut draw = 2;

        // Check for chosen "+5 draw" explore
        if player_chose(g, i, ACT_EXPLORE_5_0) != 0 {
            draw += 5;
        }

        // Check for chosen "+1 draw" explore
        if player_chose(g, i, ACT_EXPLORE_1_1) != 0 {
            draw += 1;
        }

        // Check for prestige explore
        if player_chose(g, i, ACT_PRESTIGE | ACT_EXPLORE_5_0) != 0
            || player_chose(g, i, ACT_PRESTIGE | ACT_EXPLORE_1_1) != 0
        {
            draw += 6;
        }

        // Get list of explore powers
        let n = get_powers(g, i, PHASE_EXPLORE, &mut w_list);

        // Loop over powers
        for j in 0..n as usize {
            let o = w_list[j].o;

            // Skip powers that do not have extra draw
            if o.code & P1_DRAW == 0 {
                continue;
            }

            // Add value special case : draw per rebel military
            if o.code & P1_PER_REBEL_MILITARY != 0 {
                draw += o.value * count_active_flags(g, i, FLAG_REBEL | FLAG_MILITARY);
                continue;
            }

            // Add value
            draw += o.value;
        }

        // Draw cards
        draw_cards(g, ctl, i, draw, Some("Explore"));

        // Remember cards drawn
        drawn[iu] = draw;
    }

    // Loop over players
    for i in 0..g.num_players {
        let iu = i as usize;

        // Assume we keep one card
        let mut keep = 1;

        // "discard any" always applies in XI
        discard_any = if g.expanded == EXP_XI { 1 } else { 0 };

        // Check for chosen "+1 keep" explore
        if player_chose(g, i, ACT_EXPLORE_1_1) != 0 {
            keep += 1;
        }

        // Check for prestige explore
        if player_chose(g, i, ACT_PRESTIGE | ACT_EXPLORE_5_0) != 0
            || player_chose(g, i, ACT_PRESTIGE | ACT_EXPLORE_1_1) != 0
        {
            keep += 1;
            discard_any = 1;
        }

        // Get list of explore powers
        let n = get_powers(g, i, PHASE_EXPLORE, &mut w_list);

        // Loop over powers
        for j in 0..n as usize {
            let o = w_list[j].o;

            // Check for extra keep
            if o.code & P1_KEEP != 0 {
                keep += o.value;
            }

            // Check for "discard any" power
            if o.code & P1_DISCARD_ANY != 0 {
                discard_any = 1;
            }
        }

        // Keep track of cards kept
        kept[iu] = keep;

        // Keep track of discard any power
        any[iu] = discard_any;

        // Check for no need to discard any
        if kept[iu] == drawn[iu] {
            continue;
        }

        // Clear list of cards
        num = 0;

        // Start at beginning of hand
        let mut x = g.p[iu].head[WHERE_HAND as usize];

        // Loop over cards
        while x != -1 {
            let c = &g.deck[x as usize];

            // Skip cards already in hand unless discarding any
            if !(c.start_where as i32 == WHERE_HAND && c.start_owner as i32 == i && discard_any == 0) {
                list[num as usize] = x;
                num += 1;
            }

            x = g.deck[x as usize].next as i32;
        }

        // Ask player to discard
        send_choice(
            g,
            ctl,
            i,
            CHOICE_DISCARD,
            &mut list,
            Some(&mut num),
            &mut [],
            None,
            drawn[iu] - kept[iu],
            0,
            0,
        );

        // Check for aborted game
        if g.game_over != 0 {
            return;
        }
    }

    // Wait for all players to finish choosing
    wait_for_all(g, ctl);

    // Loop over players
    for i in 0..g.num_players {
        let iu = i as usize;

        // Check for need to discard
        if kept[iu] != drawn[iu] {
            num = 0;

            // Get cards to discard
            extract_choice(g, ctl, i, CHOICE_DISCARD, &mut list, Some(&mut num), &mut [], None);

            // Discard chosen cards
            discard_callback(g, ctl, i, &mut list, num);
        }

        // Message
        if g.simulation == 0 {
            let msg = if any[iu] != 0 {
                format!("{} draws {} and discards {}.\n", g.name(i), drawn[iu], drawn[iu] - kept[iu])
            } else {
                format!("{} draws {} and keeps {}.\n", g.name(i), drawn[iu], kept[iu])
            };
            message_add(g, ctl, &msg);
        }

        // Check for our simulated game
        if g.simulation != 0
            && g.sim_who == i
            && ctl.has_explore_sample(i)
            && (player_chose(g, i, ACT_EXPLORE_5_0) != 0 || player_chose(g, i, ACT_EXPLORE_1_1) != 0)
        {
            // Place "sample" cards in hand
            ctl.explore_sample(g, i, drawn[iu], kept[iu], any[iu]);
        }
    }

    // Check intermediate goals
    check_goals(g, ctl);

    // Check prestige leader
    check_prestige(g);

    // Clear leftover temp flags
    clear_temp(g);
}
