//! Port of `engine.c` lines 12907-14759.
//!
//! The C `actname` / `plain_actname` tables in this range live in `game.rs`
//! (`ACTNAME`, `PLAIN_ACTNAME`).

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// C `RELEASE` (rftg.h: `VERSION ""`, with `VERSION` "0.9.5").
const RELEASE: &str = "0.9.5";

/// engine.c:12907
pub fn start_callback(g: &mut Game, ctl: &mut dyn Control, who: i32, list: &mut [i32], n: i32, special: &mut [i32], ns: i32) -> i32 {
    let w = who as usize;

    /* Ensure exactly one start world chosen */
    if ns != 1 {
        return 0;
    }

    /* Remember start card */
    g.p[w].start = special[0];

    /* Check for 2 cards discarded */
    if n != 2 {
        return 0;
    }

    /* Message */
    if g.simulation == 0 && ctl.has_private_message(who) {
        /* Format message */
        let msg = format!("{} discards the start world {}.\n", g.name(who), g.d(special[1]).name);

        /* Send message */
        ctl.private_message(g, who, &msg, FORMAT_DISCARD);
    }

    /* Discard chosen cards */
    discard_callback(g, ctl, who, list, n);

    /* Place start card */
    place_card(g, ctl, who, special[0]);

    /* Choice is good */
    1
}

/// engine.c:12946
pub fn start_chosen(g: &mut Game, ctl: &mut dyn Control) {
    let mut hand = [0i32; ND];
    let mut discarding = [0i32; NP];
    let mut n: i32;
    let mut j: i32;

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Assume not discarding */
        discarding[iu] = 0;

        /* Skip players who have not yet chosen start world */
        if g.p[iu].start < 0 {
            continue;
        }

        /* Get list of cards in hand */
        n = get_player_area(g, i, &mut hand, WHERE_HAND);

        /* Assume player gets four cards */
        j = 4;

        /* Get player's start world */
        let start = g.p[iu].start;

        /* Check for starting with less */
        if g.d(start).flags & FLAG_STARTHAND_3 != 0 {
            j = 3;
        }

        /* Check for nothing to discard */
        if n == j {
            continue;
        }

        /* Ask player to discard to initial handsize */
        let arg1 = n - j;
        send_choice(g, ctl, i, CHOICE_DISCARD, &mut hand, Some(&mut n), &mut [], None, arg1, 0, 0);

        /* Player is discarding */
        discarding[iu] = 1;

        /* Check for aborted game */
        if g.game_over != 0 {
            return;
        }
    }

    /* Wait for all decisions */
    wait_for_all(g, ctl);

    /* Loop over players */
    for i in 0..g.num_players {
        /* Skip players who were not asked to discard */
        if discarding[i as usize] == 0 {
            continue;
        }

        /* Get discard choice */
        n = 0;
        extract_choice(g, ctl, i, CHOICE_DISCARD, &mut hand, Some(&mut n), &mut [], None);

        /* Make discards */
        discard_callback(g, ctl, i, &mut hand, n);
    }

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Skip players who have not yet chosen start world */
        if g.p[iu].start < 0 {
            continue;
        }

        /* Get player's start world */
        let start = g.p[iu].start;

        /* Check for starting with saved card */
        if g.d(start).flags & FLAG_START_SAVE != 0 {
            /* Get cards in hand */
            n = get_player_area(g, i, &mut hand, WHERE_HAND);

            /* Ask player to save one card */
            ask_player(g, ctl, i, CHOICE_SAVE, &mut hand, Some(&mut n), &mut [], None, 0, 0, 0);

            /* Check for aborted game */
            if g.game_over != 0 {
                return;
            }

            /* Check for fake card returned */
            if hand[0] == -1 {
                continue;
            }

            /* Move card to saved area */
            move_card(g, hand[0], i, WHERE_SAVED);

            /* Message */
            if g.simulation == 0 {
                /* Format message */
                let msg = format!("{} saves 1 card under Galactic Scavengers.\n", g.name(i));

                /* Send message */
                message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);

                /* Private message */
                if ctl.has_private_message(i) {
                    /* Format message */
                    let msg = format!("{} saves {}.\n", g.name(i), g.d(hand[0]).name);

                    /* Send message */
                    ctl.private_message(g, i, &msg, FORMAT_DISCARD);
                }
            }
        }
    }
}

/// engine.c:13068
pub fn game_information(g: &mut Game, ctl: &mut dyn Control) {
    /* Send game information header */
    message_add_formatted(g, ctl, "=== Game information ===\n", FORMAT_EM);

    /* Format message */
    let msg = format!("Race for the Galaxy {}: {}.\n", RELEASE, exp_info(g).name);

    /* Send message */
    message_add(g, ctl, &msg);

    /* Check for campaign game */
    if let Some(camp) = g.campaign() {
        /* Format campaign message */
        let msg = format!("Campaign: {}.\n", camp.name);

        /* Send message */
        message_add(g, ctl, &msg);
    }

    /* Format num players and advanced message */
    let msg = if g.advanced == 0 {
        format!("{}.\n", PLAYER_LABELS[(g.num_players - 2) as usize])
    } else {
        format!("{}, advanced game.\n", PLAYER_LABELS[(g.num_players - 2) as usize])
    };

    /* Send message */
    message_add(g, ctl, &msg);

    /* Check for expansion with goals */
    if exp_info(g).has_goals {
        /* Check for disabled goals */
        if g.goal_disabled != 0 {
            message_add(g, ctl, "Goals disabled.\n");
        } else {
            message_add_formatted(g, ctl, "Goals enabled.\n", FORMAT_GOAL);
        }
    }

    /* Check for expansion with takeovers */
    if exp_info(g).has_takeovers {
        /* Check for disabled takeovers */
        if g.takeover_disabled != 0 {
            message_add(g, ctl, "Takeovers disabled.\n");
        } else {
            message_add_formatted(g, ctl, "Takeovers enabled.\n", FORMAT_TAKEOVER);
        }
    }
}

/// engine.c:13142
pub fn begin_game(g: &mut Game, ctl: &mut dyn Control) {
    let mut start = [0i32; ND];
    let mut start_red = [0i32; ND];
    let mut start_blue = [0i32; ND];
    let mut start_picks = [[0i32; 2]; NP];
    let mut original_start_picks = [[0i32; 2]; NP];
    let mut hand = [0i32; ND];
    let mut n: i32 = 0;
    let mut ns: i32 = 0;
    let cards: i32;
    let mut lowest = MAX_DECK;
    let mut low_i: i32 = -1;
    let mut num_start: usize = 0;
    let mut num_start_red: usize = 0;
    let mut num_start_blue: usize = 0;

    /* Send game information */
    game_information(g, ctl);

    /* Start game */
    g.cur_action = ACT_GAME_START;

    /* Send start of game message */
    message_add_formatted(g, ctl, "=== Start of game ===\n", FORMAT_EM);

    /* Loop over cards in deck */
    for i in 0..g.deck_size {
        let c = g.deck[i as usize];

        /* Skip cards not in draw pile */
        if c.where_ as i32 != WHERE_DECK {
            continue;
        }

        let flags = c.d().flags;

        /* Check for start world */
        if flags & FLAG_START != 0 {
            start[num_start] = i;
            num_start += 1;
        }

        /* Check for red start world */
        if flags & FLAG_START_RED != 0 {
            start_red[num_start_red] = i;
            num_start_red += 1;
        }

        /* Check for blue start world */
        if flags & FLAG_START_BLUE != 0 {
            start_blue[num_start_blue] = i;
            num_start_blue += 1;
        }
    }

    /* Check expansion with start world choice */
    if (exp_info(g).has_start_world_choice || g.promo != 0) && g.camp.is_none() {
        /* Loop over players */
        for i in 0..g.num_players {
            let iu = i as usize;

            /* Choose a Red start world */
            let r = (game_rand(g) % num_start_red as i32) as usize;

            /* Add to start world choices */
            start_picks[iu][0] = start_red[r];

            /* Collapse list */
            num_start_red -= 1;
            start_red[r] = start_red[num_start_red];

            /* Choose a Blue start world */
            let b = (game_rand(g) % num_start_blue as i32) as usize;

            /* Add to start world choices */
            start_picks[iu][1] = start_blue[b];

            /* Collapse list */
            num_start_blue -= 1;
            start_blue[b] = start_blue[num_start_blue];

            /* Remember original picks */
            original_start_picks[iu][0] = start_picks[iu][0];
            original_start_picks[iu][1] = start_picks[iu][1];

            for k in 0..2 {
                let x = start_picks[iu][k] as usize;

                /* XXX Move card to discard */
                g.deck[x].owner = -1;
                g.deck[x].where_ = WHERE_DISCARD as i8;

                /* Card is known to player */
                g.deck[x].misc |= 1 << i;

                /* Message */
                if ctl.has_private_message(i) {
                    /* Format message */
                    let msg = format!("{} draws the start world {}.\n", g.name(i), g.deck[x].d().name);

                    /* Send message */
                    ctl.private_message(g, i, &msg, FORMAT_DRAW);
                }
            }
        }

        /* Loop over players again */
        for i in 0..g.num_players {
            /* Give player six cards */
            draw_cards(g, ctl, i, 6, None);

            /* Set low hand size */
            g.p[i as usize].low_hand = 6;
        }

        /* Loop over players again */
        for i in 0..g.num_players {
            /* Reset list of cards in hand */
            n = 0;

            /* Loop over cards */
            for j in 0..g.deck_size {
                let c = &g.deck[j as usize];

                /* Skip unowned cards */
                if c.owner as i32 != i {
                    continue;
                }

                /* Skip cards not in hand */
                if c.where_ as i32 != WHERE_HAND {
                    continue;
                }

                /* Add card to list */
                hand[n as usize] = j;
                n += 1;
            }

            /* Two choices for homeworld */
            ns = 2;

            /* Ask player which start world they want */
            send_choice(
                g,
                ctl,
                i,
                CHOICE_START,
                &mut hand,
                Some(&mut n),
                &mut start_picks[i as usize],
                Some(&mut ns),
                0,
                0,
                0,
            );

            /* Check for aborted game */
            if g.game_over != 0 {
                return;
            }
        }

        /* Wait for answers from all players before revealing choices */
        wait_for_all(g, ctl);

        /* Loop over players */
        for i in 0..g.num_players {
            let iu = i as usize;

            /* Get answer */
            extract_choice(g, ctl, i, CHOICE_START, &mut hand, Some(&mut n), &mut start_picks[iu], Some(&mut ns));

            /* XXX Check for selecting second start world */
            if original_start_picks[iu][0] != start_picks[iu][0] {
                /* Remember other world */
                start_picks[iu][1] = original_start_picks[iu][0];
            }

            /* Apply choice */
            start_callback(g, ctl, i, &mut hand, n, &mut start_picks[iu], ns);
        }
    } else {
        /* Loop over start worlds */
        for &x in start.iter().take(num_start) {
            /* Temporarily move card to discard pile */
            g.deck[x as usize].where_ = WHERE_DISCARD as i8;
        }

        /* Loop over players */
        for i in 0..g.num_players {
            let iu = i as usize;

            if g.camp.is_some() {
                let cs = g.camp_status.as_mut().expect("campaign game without campaign status");

                /* Check for campaign start world */
                if cs.size[iu] >= 1 {
                    /* Advance position */
                    cs.pos[iu] = 1;
                }

                /* Check for non-random campaign start world */
                if cs.size[iu] >= 1 && cs.index[iu][0] >= 0 {
                    let which = cs.index[iu][0];

                    /* Place start world */
                    place_card(g, ctl, i, which);

                    /* Remember start world */
                    let which = g.camp_status.as_ref().expect("campaign game without campaign status").index[iu][0];
                    g.p[iu].start = which;
                    continue;
                }
            }

            /* Choose a start world number */
            let k = (game_rand(g) % num_start as i32) as usize;

            /* Chosen world to player */
            place_card(g, ctl, i, start[k]);

            /* Remember start world */
            g.p[iu].start = start[k];

            /* Collapse list */
            num_start -= 1;
            start[k] = start[num_start];
        }

        /* Loop over remaining start worlds */
        for &x in start.iter().take(num_start) {
            /* Move card back to deck */
            g.deck[x as usize].where_ = WHERE_DECK as i8;
        }

        /* Check for "draw four" campaign flag */
        if g.campaign().is_some_and(|c| c.flags & CAMP_DRAW_FOUR != 0) {
            /* Give players four cards */
            cards = 4;
        } else {
            /* Give players six cards */
            cards = 6;
        }

        /* Loop over players again */
        for i in 0..g.num_players {
            /* Give player cards */
            draw_cards(g, ctl, i, cards, None);

            /* Set low hand size */
            g.p[i as usize].low_hand = cards;
        }
    }

    /* Find lowest numbered start world */
    for i in 0..g.num_players {
        /* Check for lower number */
        if g.p[i as usize].start < lowest {
            /* Remember lowest number */
            lowest = g.p[i as usize].start;
            low_i = i;
        }
    }

    /* Loop over players */
    for i in 0..g.num_players {
        /* Format message */
        let msg = format!("{} starts with {}.\n", g.name(i), g.d(g.p[i as usize].start).name);

        /* Send message */
        message_add(g, ctl, &msg);
    }

    /* Start worlds are chosen */
    start_chosen(g, ctl);

    /* Check for aborted game */
    if g.game_over != 0 {
        return;
    }

    /* Rotate players until player 0 holds lowest start world */
    for _ in 0..low_i {
        rotate_players(g, ctl);
    }

    /* Format message */
    let msg = format!("{} is the first player.\n", g.name(0));

    /* Send message */
    message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);

    /* Check for "draw extra" campaign flag */
    if g.campaign().is_some_and(|c| c.flags & CAMP_DRAW_EXTRA != 0) {
        /* Loop over players */
        for i in 0..g.num_players {
            /* Draw one card */
            let j = draw_card(g, ctl, i, None);

            /* Format message */
            let msg = format!("{} is given {}.\n", g.name(i), g.d(j).name);

            /* Send message */
            message_add(g, ctl, &msg);
        }
    }

    /* Clear temporary flags on drawn cards */
    clear_temp(g);

    /* XXX Pretend settle phase to set goal progress properly */
    g.cur_action = ACT_SETTLE;
    check_goals(g, ctl);
    g.cur_action = ACT_ROUND_START;

    /* Game is starting */
    g.round = 0;
}

/// engine.c:13541
pub fn action_name(act: i32) -> &'static str {
    /* Check for no action */
    if act < 0 {
        return "(none)";
    }

    /* Check for prestige */
    if act & ACT_PRESTIGE != 0 {
        /* Return prestige name */
        ACTNAME[((act & ACT_MASK) + MAX_ACTION - 1) as usize]
    } else {
        /* Just return regular name */
        ACTNAME[act as usize]
    }
}

/// engine.c:13562
pub fn note_actions(g: &mut Game, ctl: &mut dyn Control) {
    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Clear count of drawn cards */
        g.p[iu].drawn_round = 0;

        /* Loop over actions */
        for j in 0..2 {
            let a = g.p[iu].action[j];

            /* Skip empty action */
            if a == -1 {
                continue;
            }

            /* Set action as selected */
            g.action_selected[(a & ACT_MASK) as usize] = 1;

            /* Check for prestige action selected */
            if a & ACT_PRESTIGE != 0 {
                /* Mark prestige action as taken */
                g.p[iu].prestige_action_used = 1;

                /* Spend a prestige */
                spend_prestige(g, ctl, i, 1);
            }

            /* Check for search action selected */
            if g.p[iu].action[j] == ACT_SEARCH {
                /* Mark prestige/search as taken */
                g.p[iu].prestige_action_used = 1;
            }
        }
    }

    /* Collapse explore actions */
    if g.action_selected[ACT_EXPLORE_1_1 as usize] != 0 {
        g.action_selected[ACT_EXPLORE_5_0 as usize] = 1;
        g.action_selected[ACT_EXPLORE_1_1 as usize] = 0;
    }

    /* Collapse consume actions */
    if g.action_selected[ACT_CONSUME_X2 as usize] != 0 {
        g.action_selected[ACT_CONSUME_TRADE as usize] = 1;
        g.action_selected[ACT_CONSUME_X2 as usize] = 0;
    }
}

/// Is action `a` a search or prestige action (for message coloring)?
#[inline]
fn is_prestige_act(a: i32) -> bool {
    a == ACT_SEARCH || a & ACT_PRESTIGE != 0
}

/// Emit "%s chooses %s.\n" (one action) with coloring.
fn chooses_one(g: &Game, ctl: &mut dyn Control, i: i32) {
    let a = g.p[i as usize].action;

    /* Format message */
    let msg = format!("{} chooses {}.\n", g.name(i), action_name(a[0]));

    if is_prestige_act(a[0]) {
        /* Send colored message */
        message_add_formatted(g, ctl, &msg, FORMAT_PRESTIGE);
    } else {
        /* Send non-colored message */
        message_add(g, ctl, &msg);
    }
}

/// Emit "%s chooses %s/%s.\n" (two actions) with coloring.
fn chooses_two(g: &Game, ctl: &mut dyn Control, i: i32) {
    let a = g.p[i as usize].action;

    /* Format message */
    let msg = format!("{} chooses {}/{}.\n", g.name(i), action_name(a[0]), action_name(a[1]));

    if is_prestige_act(a[0]) || is_prestige_act(a[1]) {
        /* Send colored message */
        message_add_formatted(g, ctl, &msg, FORMAT_PRESTIGE);
    } else {
        /* Send non-colored message */
        message_add(g, ctl, &msg);
    }
}

/// engine.c:13628
pub fn game_round(g: &mut Game, ctl: &mut dyn Control) -> i32 {
    let mut act = [0i32; 2];
    let mut j: i32 = 0;

    /* Increment round counter */
    g.round += 1;

    /* Set current phase to start of round */
    g.cur_action = ACT_ROUND_START;

    /* Check for aborted game */
    if g.game_over != 0 {
        return 0;
    }

    /* Message */
    if g.simulation == 0 {
        let msg = format!("=== Round {} begins ===\n", g.round);
        message_add_formatted(g, ctl, &msg, FORMAT_EM);
    }

    /* Award prestige bonuses */
    start_prestige(g, ctl);

    /* Loop over players */
    for i in 0..g.num_players {
        /* Set current turn */
        g.turn = i;

        /* Check for "select last" (C stores this in a char) */
        let last = count_active_flags(g, i, FLAG_SELECT_LAST) as i8 as i32;

        /* Skip players with select last except in advanced game */
        if g.advanced == 0 && last != 0 {
            continue;
        }

        /* Set number of choices to present */
        j = 2;

        /* Ask for player's role choice(s) */
        send_choice(g, ctl, i, CHOICE_ACTION, &mut act, Some(&mut j), &mut [], None, last, 0, 0);

        /* Check for aborted game */
        if g.game_over != 0 {
            return 0;
        }
    }

    /* Wait for all responses */
    wait_for_all(g, ctl);

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Check for "select last" */
        let last = count_active_flags(g, i, FLAG_SELECT_LAST) as i8 as i32;

        /* Do not print anything in non-advanced game if last */
        if last != 0 && g.advanced == 0 {
            continue;
        }

        /* Get chosen actions */
        let mut action = g.p[iu].action;
        extract_choice(g, ctl, i, CHOICE_ACTION, &mut action, Some(&mut j), &mut [], None);
        g.p[iu].action = action;

        /* Check for real game */
        if g.simulation == 0 && (g.advanced == 0 || last != 0) {
            chooses_one(g, ctl, i);
        }
        /* Check for real advanced game */
        else if g.simulation == 0 {
            chooses_two(g, ctl, i);
        }
    }

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Set current turn */
        g.turn = i;

        /* Only do players with "select last" */
        if count_active_flags(g, i, FLAG_SELECT_LAST) == 0 {
            continue;
        }

        /* Set number of choices to present */
        j = 2;

        /* Get player's role choice(s) */
        let mut action = g.p[iu].action;
        ask_player(g, ctl, i, CHOICE_ACTION, &mut action, Some(&mut j), &mut [], None, 2, 0, 0);
        g.p[iu].action = action;

        /* Check for aborted game */
        if g.game_over != 0 {
            return 0;
        }
    }

    /* Loop over players */
    for i in 0..g.num_players {
        /* Only do player with "select last" */
        if count_active_flags(g, i, FLAG_SELECT_LAST) == 0 {
            continue;
        }

        /* Check for real game */
        if g.simulation == 0 && g.advanced == 0 {
            chooses_one(g, ctl, i);
        }

        /* Check for real game */
        if g.simulation == 0 && g.advanced != 0 {
            chooses_two(g, ctl, i);
        }
    }

    /* Note actions selected by players */
    note_actions(g, ctl);

    /* Loop over actions in order */
    for i in ACT_SEARCH..=ACT_PRODUCE {
        /* Set current action */
        g.cur_action = i;

        /* Skip unchosen phases */
        if g.action_selected[i as usize] == 0 {
            continue;
        }

        /* Check for rotation */
        check_debug_rotate(g, ctl);

        /* Check for real game */
        if g.simulation == 0 {
            let msg = format!("--- {} phase ---\n", PLAIN_ACTNAME[i as usize]);
            message_add_formatted(g, ctl, &msg, FORMAT_PHASE);
        }

        /* Handle phase */
        match i {
            ACT_SEARCH => phase_search(g, ctl),
            ACT_EXPLORE_5_0 => phase_explore(g, ctl),
            ACT_DEVELOP | ACT_DEVELOP2 => phase_develop(g, ctl),
            ACT_SETTLE | ACT_SETTLE2 => phase_settle(g, ctl),
            ACT_CONSUME_TRADE => phase_consume(g, ctl),
            ACT_PRODUCE => phase_produce(g, ctl),
            _ => {}
        }

        /* Check for aborted game */
        if g.game_over != 0 {
            return 0;
        }
    }

    /* Set current phase to end of round */
    g.cur_action = ACT_ROUND_END;

    /* Check for rotation */
    check_debug_rotate(g, ctl);

    /* Handle discard phase */
    phase_discard(g, ctl);

    /* Check for aborted game */
    if g.game_over != 0 {
        return 0;
    }

    /* Clear temp flags */
    clear_temp(g);

    /* Check intermediate goals */
    check_goals(g, ctl);

    /* Check for out of VPs */
    if g.vp_pool <= 0 {
        g.game_over = 1;
    }

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Assume player needs 12 cards to end game */
        let mut target = 12;

        /* Check for "game ends at 14" flag */
        if count_active_flags(g, i, FLAG_GAME_END_14) != 0 {
            target = 14;
        }

        /* Check for 12 or more cards played */
        if count_player_area(g, i, WHERE_ACTIVE) >= target {
            g.game_over = 1;
        }

        /* Check for 15 or more prestige */
        if g.p[iu].prestige >= 15 {
            g.game_over = 1;
        }

        /* Copy actions to previous */
        g.p[iu].prev_action[0] = g.p[iu].action[0];
        g.p[iu].prev_action[1] = g.p[iu].action[1];
    }

    /* Check for too many rounds */
    if g.round >= 30 {
        g.game_over = 1;
    }

    /* Clear phases */
    for i in 0..MAX_ACTION as usize {
        g.action_selected[i] = 0;
    }

    /* Clear action choices */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Clear both choices */
        g.p[iu].action[0] = -1;
        g.p[iu].action[1] = -1;

        /* Set low hand size */
        g.p[iu].low_hand = count_player_area(g, i, WHERE_HAND);
    }

    /* Check for finished game */
    if g.game_over != 0 {
        return 0;
    }

    /* Continue game */
    1
}

/// engine.c:13964
pub fn total_military(g: &mut Game, who: i32) -> i32 {
    let mut w_list = power_buf();
    let mut amt = 0;

    /* Get list of settle powers */
    let n = get_powers(g, who, PHASE_SETTLE, &mut w_list);

    /* Loop over powers */
    for pw in w_list.iter().take(n as usize) {
        let o = pw.o;

        /* Check for non-specific military */
        if o.code == P3_EXTRA_MILITARY {
            amt += o.value;
        }

        /* Check for non-specific military per military world */
        if o.code == (P3_EXTRA_MILITARY | P3_PER_MILITARY) {
            amt += count_active_flags(g, who, FLAG_MILITARY);
        }

        /* Check for non-specific military per chromosome flag */
        if o.code == (P3_EXTRA_MILITARY | P3_PER_CHROMO) {
            amt += count_active_flags(g, who, FLAG_CHROMO);
        }

        /* Check for non-specific military per imperium flag */
        if o.code == (P3_EXTRA_MILITARY | P3_PER_IMPERIUM) {
            amt += count_active_flags(g, who, FLAG_IMPERIUM);
        }

        /* Check for non-specific military per rebel military world */
        if o.code == (P3_EXTRA_MILITARY | P3_PER_REBEL_MILITARY) {
            amt += count_active_flags(g, who, FLAG_MILITARY | FLAG_REBEL);
        }

        /* Check for only if Imperium card active */
        if o.code == (P3_EXTRA_MILITARY | P3_IF_IMPERIUM) && count_active_flags(g, who, FLAG_IMPERIUM) != 0 {
            amt += o.value;
        }
    }

    /* Return amount of military */
    amt
}

/// engine.c:14033
pub fn bonus_match(g: &mut Game, v: &VpBonus, d: usize) -> i32 {
    let d_ptr: &'static Design = design(d);
    let type_: u64 = v.type_;

    /* C switches on the uint64_t; all case labels are small ints */
    if type_ > i32::MAX as u64 {
        return 0;
    }
    let t = type_ as i32;

    /* Switch on bonus type */
    match t {
        /* Production */
        VP_NOVELTY_PRODUCTION | VP_RARE_PRODUCTION | VP_GENE_PRODUCTION | VP_ALIEN_PRODUCTION => {
            if d_ptr.good_type == 0 {
                return 0;
            }
            if d_ptr.flags & FLAG_WINDFALL != 0 {
                return 0;
            }
            if d_ptr.flags & FLAG_NO_PRODUCE != 0 {
                return 0;
            }
            (type_ == (d_ptr.good_type + VP_NOVELTY_PRODUCTION - GOOD_NOVELTY) as u64) as i32
        }

        /* Windfall */
        VP_NOVELTY_WINDFALL | VP_RARE_WINDFALL | VP_GENE_WINDFALL | VP_ALIEN_WINDFALL => {
            if d_ptr.good_type == 0 {
                return 0;
            }
            if d_ptr.flags & FLAG_WINDFALL == 0 {
                return 0;
            }

            /* Check for "any" kind */
            if d_ptr.good_type == GOOD_ANY {
                return (type_ == (g.oort_kind + VP_NOVELTY_WINDFALL - GOOD_NOVELTY) as u64) as i32;
            }

            (type_ == (d_ptr.good_type + VP_NOVELTY_WINDFALL - GOOD_NOVELTY) as u64) as i32
        }

        /* Explore powers */
        VP_DEVEL_EXPLORE | VP_WORLD_EXPLORE => {
            if d_ptr.type_ == TYPE_WORLD && t == VP_DEVEL_EXPLORE {
                return 0;
            }
            if d_ptr.type_ == TYPE_DEVELOPMENT && t == VP_WORLD_EXPLORE {
                return 0;
            }

            for o in &d_ptr.powers {
                if o.phase == PHASE_EXPLORE && o.code != P1_ORB_MOVEMENT {
                    return 1;
                }
            }

            0
        }

        /* Trade/Consume powers */
        VP_DEVEL_TRADE | VP_WORLD_TRADE | VP_DEVEL_CONSUME | VP_WORLD_CONSUME => {
            if d_ptr.type_ == TYPE_WORLD && (t == VP_DEVEL_TRADE || t == VP_DEVEL_CONSUME) {
                return 0;
            }
            if d_ptr.type_ == TYPE_DEVELOPMENT && (t == VP_WORLD_TRADE || t == VP_WORLD_CONSUME) {
                return 0;
            }

            for o in &d_ptr.powers {
                if o.phase != PHASE_CONSUME {
                    continue;
                }
                if (o.code & P4_TRADE_MASK) != 0 && (t == VP_DEVEL_TRADE || t == VP_WORLD_TRADE) {
                    return 1;
                }
                if (o.code & P4_TRADE_MASK) == 0 && (t == VP_DEVEL_CONSUME || t == VP_WORLD_CONSUME) {
                    return 1;
                }
            }

            0
        }

        /* Six-cost development */
        VP_SIX_DEVEL => {
            if d_ptr.type_ == TYPE_WORLD {
                return 0;
            }
            (d_ptr.cost == 6) as i32
        }

        /* Development */
        VP_DEVEL => (d_ptr.type_ == TYPE_DEVELOPMENT) as i32,

        /* World */
        VP_WORLD => (d_ptr.type_ == TYPE_WORLD) as i32,

        /* Non-military world */
        VP_NONMILITARY_WORLD => {
            if d_ptr.type_ != TYPE_WORLD {
                return 0;
            }
            (d_ptr.flags & FLAG_MILITARY == 0) as i32
        }

        /* Non-military world with trade power */
        VP_NONMILITARY_TRADE => {
            if d_ptr.type_ != TYPE_WORLD {
                return 0;
            }
            if d_ptr.flags & FLAG_MILITARY != 0 {
                return 0;
            }
            for o in &d_ptr.powers {
                if o.phase != PHASE_CONSUME {
                    continue;
                }
                if o.code & P4_TRADE_MASK != 0 {
                    return 1;
                }
            }
            0
        }

        VP_REBEL_FLAG => (d_ptr.flags & FLAG_REBEL) as i32,
        VP_ALIEN_FLAG => (d_ptr.flags & FLAG_ALIEN) as i32,
        VP_TERRAFORMING_FLAG => (d_ptr.flags & FLAG_TERRAFORMING) as i32,
        VP_UPLIFT_FLAG => (d_ptr.flags & FLAG_UPLIFT) as i32,
        VP_IMPERIUM_FLAG => (d_ptr.flags & FLAG_IMPERIUM) as i32,
        VP_CHROMO_FLAG => (d_ptr.flags & FLAG_CHROMO) as i32,
        VP_MILITARY => (d_ptr.flags & FLAG_MILITARY) as i32,

        /* Rebel military world */
        VP_REBEL_MILITARY => {
            if d_ptr.flags & FLAG_MILITARY == 0 {
                return 0;
            }
            (d_ptr.flags & FLAG_REBEL) as i32
        }

        /* Specific name */
        VP_NAME => (v.name == d_ptr.name) as i32,

        /* Anti-Xeno flag */
        VP_ANTI_XENO_FLAG => (d_ptr.flags & FLAG_ANTI_XENO) as i32,

        VP_ANTI_XENO_WORLD => (d_ptr.type_ == TYPE_WORLD && d_ptr.flags & FLAG_ANTI_XENO != 0) as i32,

        VP_ANTI_XENO_DEVEL => (d_ptr.type_ == TYPE_DEVELOPMENT && d_ptr.flags & FLAG_ANTI_XENO != 0) as i32,

        VP_XENO_MILITARY => {
            (d_ptr.type_ == TYPE_WORLD && (d_ptr.flags & FLAG_XENO) != 0 && (d_ptr.flags & FLAG_MILITARY) != 0) as i32
        }

        /* Other types never match */
        _ => 0,
    }
}

/// engine.c:14299
pub fn get_score_bonus(g: &mut Game, who: i32, which: i32) -> i32 {
    let w = who as usize;
    let mut types = [0i32; MAX_GOOD as usize];
    let mut count = 0;
    let mut amt = 0;

    /* Get scoring card design */
    let score: &'static Design = g.d(which);

    /* Loop over bonuses */
    for v in &score.bonuses {
        /* Check for simple bonuses */
        if v.type_ == VP_THREE_VP as u64 {
            amt += g.p[w].vp / 3;
        } else if v.type_ == VP_TOTAL_MILITARY as u64 {
            amt += total_military(g, who);
        } else if v.type_ == VP_NEGATIVE_MILITARY as u64 {
            amt -= total_military(g, who);
        } else if v.type_ == VP_PRESTIGE as u64 {
            amt += g.p[w].prestige;
        } else if v.type_ == VP_KIND_GOOD as u64 {
            /* Clear type flags */
            for t in types.iter_mut() {
                *t = 0;
            }

            /* Loop over active cards */
            let mut x = g.p[w].head[WHERE_ACTIVE as usize];
            while x != -1 {
                let cd = g.d(x);

                /* Skip developments */
                if cd.type_ != TYPE_DEVELOPMENT {
                    /* Check for "any" kind */
                    if cd.good_type == GOOD_ANY {
                        types[g.oort_kind as usize] = 1;
                    } else {
                        types[cd.good_type as usize] = 1;
                    }
                }

                x = g.deck[x as usize].next as i32;
            }

            /* Count types */
            for t in GOOD_NOVELTY..=GOOD_ALIEN {
                if types[t as usize] != 0 {
                    count += 1;
                }
            }

            /* Award points based on number of types */
            match count {
                1 => amt += 1,
                2 => amt += 3,
                3 => amt += 6,
                4 => amt += 10,
                _ => {}
            }
        }
    }

    /* Loop over active cards */
    let mut x = g.p[w].head[WHERE_ACTIVE as usize];
    while x != -1 {
        let cd = g.deck[x as usize].d as usize;

        /* Loop over scoring card's bonuses */
        for v in &score.bonuses {
            /* Check for match against current power */
            if bonus_match(g, v, cd) != 0 {
                /* Add score */
                amt += v.point;

                /* Skip remaining bonuses */
                break;
            }
        }

        x = g.deck[x as usize].next as i32;
    }

    /* Return total bonus */
    amt
}

/// engine.c:14423
pub fn score_game_player(g: &mut Game, who: i32) {
    let w = who as usize;

    /* Reset goal vp */
    g.p[w].goal_vp = 0;

    /* Start with VP chips */
    g.p[w].end_vp = g.p[w].vp;

    /* Loop over active cards */
    let mut x = g.p[w].head[WHERE_ACTIVE as usize];
    while x != -1 {
        let cd = g.d(x);

        /* Add points from card */
        g.p[w].end_vp += cd.vp;

        /* Check for VP bonuses */
        if !cd.bonuses.is_empty() {
            let b = get_score_bonus(g, who, x);
            g.p[w].end_vp += b;
        }

        x = g.deck[x as usize].next as i32;
    }

    /* Loop over "first" goals */
    for i in GOAL_FIRST_5_VP..=GOAL_FIRST_4_MILITARY {
        let iu = i as usize;

        if g.goal_active[iu] == 0 {
            continue;
        }

        if g.p[w].goal_claimed[iu] != 0 {
            g.p[w].goal_vp += 3;
        }
    }

    /* Loop over "most" goals */
    for i in GOAL_MOST_MILITARY..=GOAL_MOST_CONSUME {
        let iu = i as usize;

        if g.goal_active[iu] == 0 {
            continue;
        }

        /* Get progress toward goal */
        let count = g.p[w].goal_progress[iu] as i32;

        /* Check for insufficient progress */
        if count < goal_minimum(i) {
            continue;
        }

        if g.p[w].goal_claimed[iu] != 0 {
            /* Award most points */
            g.p[w].goal_vp += 5;
        } else if count == g.goal_most[iu] {
            /* Award tie points */
            g.p[w].goal_vp += 3;
        }
    }

    /* Add goal points to end score */
    g.p[w].end_vp += g.p[w].goal_vp;

    /* Add prestige to end score */
    g.p[w].end_vp += g.p[w].prestige;
}

/// Owner of the active "any" good type card (C loop in score_game /
/// declare_winner, including its early `break`).
fn find_oort_owner(g: &Game) -> i32 {
    let mut oort_owner = -1;

    for i in 0..g.deck_size as usize {
        let c = &g.deck[i];

        /* Skip cards that don't have "any" good type */
        if c.d().good_type != GOOD_ANY {
            continue;
        }

        /* Skip the card if it is not active */
        if c.where_ as i32 != WHERE_ACTIVE {
            break;
        }

        /* Remember owner of card */
        oort_owner = c.owner as i32;
    }

    oort_owner
}

/// engine.c:14504
pub fn score_game(g: &mut Game, ctl: &mut dyn Control) {
    let mut b_s = -999;

    let oort_owner = find_oort_owner(g);

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Start with no goal points */
        g.p[iu].goal_vp = 0;

        /* Check for owner of "any" good type */
        if i == oort_owner {
            /* Loop over available good types */
            for j in GOOD_NOVELTY..=GOOD_ALIEN {
                /* Simulate game */
                let mut sim = g.sim_copy();

                /* Mark game as simulation */
                sim.simulation = 1;

                /* Try this kind of world */
                sim.oort_kind = j;

                /* Check goal loss */
                check_goal_loss(&mut sim, ctl, i, GOAL_MOST_BLUE_BROWN);

                /* Score game for this player */
                score_game_player(&mut sim, i);

                /* Check for better score than before */
                if sim.p[iu].end_vp > b_s {
                    b_s = sim.p[iu].end_vp;
                    g.best_oort_kind = j;
                    g.p[iu].goal_vp = sim.p[iu].goal_vp;
                }
            }

            /* Set score to score from best type */
            g.p[iu].end_vp = b_s;
        } else {
            /* Score points for active cards */
            score_game_player(g, i);
        }
    }
}

/// engine.c:14586
pub fn declare_winner(g: &mut Game, ctl: &mut dyn Control) {
    let mut b_s = -1;
    let mut b_t = -1;
    let mut num_b_s = 0;

    /* Check for simulation */
    if g.simulation == 0 {
        message_add_formatted(g, ctl, "=== End of game ===\n", FORMAT_EM);
    }

    /* Score game */
    score_game(g, ctl);

    let oort_owner = find_oort_owner(g);

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Check for bigger score */
        if g.p[iu].end_vp > b_s {
            b_s = g.p[iu].end_vp;
        }

        /* Check for real game and owner of "any" good type */
        if g.simulation == 0 && i == oort_owner {
            let msg = format!(
                "{} changes Alien Oort Cloud Refinery's kind to {}.\n",
                g.name(i),
                GOOD_PRINTABLE[g.best_oort_kind as usize]
            );
            message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
        }
    }

    /* Loop over players */
    for i in 0..g.num_players {
        /* Skip players who do not have best score */
        if g.p[i as usize].end_vp < b_s {
            continue;
        }

        /* Add one to number of players with best score */
        num_b_s += 1;

        /* Get tiebreaker */
        let th = count_player_area(g, i, WHERE_HAND) + count_player_area(g, i, WHERE_GOOD);

        /* Track biggest tiebreaker */
        if th > b_t {
            b_t = th;
        }
    }

    /* Loop over players */
    for i in 0..g.num_players {
        let iu = i as usize;

        /* Check for simulation */
        if g.simulation == 0 {
            let vp = g.p[iu].end_vp;
            let msg = format!("{} ends with {} VP{}.\n", g.name(i), vp, plural(vp));
            message_add(g, ctl, &msg);
        }

        /* Skip players who do not have best score */
        if g.p[iu].end_vp < b_s {
            continue;
        }

        /* Get tiebreaker (hand cards) */
        let th = count_player_area(g, i, WHERE_HAND);

        /* Get tiebreaker (goods) */
        let tg = count_player_area(g, i, WHERE_GOOD);

        /* Check for simulation */
        if g.simulation == 0 && num_b_s > 1 {
            let msg = format!(
                "{} has {} card{} in hand and {} good{} on worlds.\n",
                g.name(i),
                th,
                plural(th),
                tg,
                plural(tg)
            );
            message_add(g, ctl, &msg);
        }

        /* Skip players who do not have best tiebreaker */
        if th + tg < b_t {
            continue;
        }

        /* Set winner flag */
        g.p[iu].winner = 1;
    }

    /* Check for simulation */
    if g.simulation == 0 {
        /* Loop over players */
        for i in 0..g.num_players {
            let iu = i as usize;

            /* Check for winner */
            if g.p[iu].winner != 0 {
                let vp = g.p[iu].end_vp;
                let msg = if num_b_s > 1 {
                    format!("{} wins with {} VP{} and {} as tie breaker.\n", g.name(i), vp, plural(vp), b_t)
                } else {
                    format!("{} wins with {} VP{}.\n", g.name(i), vp, plural(vp))
                };
                message_add_formatted(g, ctl, &msg, FORMAT_EM);
            }
        }

        /* Send game information */
        game_information(g, ctl);

        /* Check for offline game */
        if g.session_id < 0 {
            let msg = format!("The seed for this game was {}.\n", g.start_seed);
            message_add(g, ctl, &msg);
        }

        /* Check for debug game */
        if g.debug_game != 0 {
            message_add_formatted(g, ctl, "Debug game.\n", FORMAT_DEBUG);
        }
    }
}
