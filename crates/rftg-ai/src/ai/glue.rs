//! Port of `ai.c` lines 8199-8899.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// ai.c:8199
pub fn ai_make_choice(ai: &mut Ai, g: &mut Game, who: i32, type_: i32, list: &mut [i32], mut nl: Option<&mut i32>, special: &mut [i32], mut ns: Option<&mut i32>, arg1: i32, arg2: i32, arg3: i32) {
    let rv: i32;

    /* Check for real game */
    if g.simulation == 0 {
        /* Prepare quick discard list */
        ai_prepare_discard(ai, g, who);

        /* Set current hand size as low */
        g.p[who as usize].low_hand = count_player_area(g, who, WHERE_HAND);
    }

    /* Determine type of choice */
    match type_ {
        CHOICE_ACTION => {
            ai_choose_action(ai, g, who, list, arg1);
            rv = 0;
        }
        CHOICE_START => {
            ai_choose_start(ai, g, who, list, nl.as_deref_mut().unwrap(), special, ns.as_deref_mut());
            rv = 0;
        }
        CHOICE_DISCARD => {
            ai_choose_discard(ai, g, who, list, nl.as_deref_mut().unwrap(), arg1);
            rv = 0;
        }
        CHOICE_SAVE => {
            ai_choose_save(ai, g, who, list, nl.as_deref_mut().unwrap());
            rv = 0;
        }
        CHOICE_DISCARD_PRESTIGE => {
            ai_choose_discard_prestige(ai, g, who, list, nl.as_deref_mut().unwrap());
            rv = 0;
        }
        CHOICE_PLACE => {
            let n = *nl.as_deref().unwrap();
            rv = ai_choose_place(ai, g, who, list, n, arg1, arg2, arg3);
        }
        CHOICE_PAYMENT => {
            ai_choose_pay(ai, g, who, arg1, list, nl.as_deref_mut().unwrap(), special, ns.as_deref_mut().unwrap(), arg2, arg3);
            rv = 0;
        }
        CHOICE_SETTLE => {
            ai_choose_settle(ai, g, who, list, special, nl.as_deref_mut().unwrap());
            rv = 0;
        }
        CHOICE_TAKEOVER => {
            rv = ai_choose_takeover(ai, g, who, list, nl.as_deref_mut().unwrap(), special, ns.as_deref_mut().unwrap());
        }
        CHOICE_DEFEND => {
            ai_choose_defend(ai, g, who, arg1, arg2, arg3, list, nl.as_deref_mut().unwrap(), special, ns.as_deref_mut().unwrap());
            rv = 0;
        }
        CHOICE_TAKEOVER_PREVENT => {
            ai_choose_takeover_prevent(ai, g, who, list, nl.as_deref_mut().unwrap(), special);
            rv = 0;
        }
        CHOICE_UPGRADE => {
            ai_choose_upgrade(ai, g, who, list, nl.as_deref_mut().unwrap(), special, ns.as_deref_mut().unwrap());
            rv = 0;
        }
        CHOICE_TRADE => {
            ai_choose_trade(ai, g, who, list, nl.as_deref_mut().unwrap(), arg1);
            rv = 0;
        }
        CHOICE_CONSUME => {
            ai_choose_consume(ai, g, who, list, special, nl.as_deref_mut().unwrap(), arg1);
            rv = 0;
        }
        CHOICE_CONSUME_HAND => {
            ai_choose_consume_hand(ai, g, who, arg1, arg2, list, nl.as_deref_mut().unwrap());
            rv = 0;
        }
        CHOICE_GOOD => {
            let (s0, s1) = (special[0], special[1]);
            ai_choose_good(ai, g, who, s0, s1, list, nl.as_deref_mut().unwrap(), arg1, arg2);
            rv = 0;
        }
        CHOICE_LUCKY => {
            rv = ai_choose_lucky(ai, g, who);
        }
        CHOICE_ANTE => {
            let n = *nl.as_deref().unwrap();
            rv = ai_choose_ante(ai, g, who, list, n);
        }
        CHOICE_KEEP => {
            let n = *nl.as_deref().unwrap();
            rv = ai_choose_keep(ai, g, who, list, n);
        }
        CHOICE_WINDFALL => {
            ai_choose_windfall(ai, g, who, list, nl.as_deref_mut().unwrap(), arg1, arg2);
            rv = 0;
        }
        CHOICE_PRODUCE => {
            let n = *nl.as_deref().unwrap();
            ai_choose_produce(ai, g, who, list, special, n);
            rv = 0;
        }
        CHOICE_DISCARD_PRODUCE => {
            ai_choose_discard_produce(ai, g, who, list, nl.as_deref_mut().unwrap(), special, ns.as_deref_mut().unwrap(), arg1, arg2);
            rv = 0;
        }
        CHOICE_SEARCH_TYPE => {
            rv = ai_choose_search_type(ai, g, who);
        }
        CHOICE_SEARCH_KEEP => {
            rv = ai_choose_search_keep(ai, g, who, arg1, arg2);
        }
        CHOICE_OORT_KIND => {
            rv = ai_choose_oort_kind(ai, g, who);
        }
        _ => {
            panic!("Unknown choice type!\n");
        }
    }

    /* In C the engine passes the same count pointer as both `nl` and `ns`
     * for these choices, so the special count always equals the list count. */
    if rftg_core::engine::choice_counts_aliased(type_) {
        if let (Some(n), Some(s)) = (nl.as_deref(), ns.as_deref_mut()) {
            *s = *n;
        }
    }

    /* Append choice to log: [type, rv, nl, list..., ns, special...] */
    let l = nl.as_deref().map(|&n| &list[..n as usize]);
    let s = ns.as_deref().map(|&n| &special[..n as usize]);
    g.log_choice(who, type_, rv, l, s);
}

/// ai.c:8479
pub fn ai_game_over(ai: &mut Ai, g: &mut Game, who: i32) {
    let mut result = [0.0f64; NP];
    let mut sum = 0.0f64;
    let mut scores = [0i32; NP];
    let mut max = 0;

    /* Find maximum score */
    for i in 0..g.num_players as usize {
        /* Copy score */
        scores[i] = g.p[i].end_vp;

        /* Give extra reward to winner */
        if g.p[i].winner != 0 {
            scores[i] += 1;
        }

        /* Check for more */
        if scores[i] > max {
            max = scores[i];
        }
    }

    /* Compute probability sum */
    for i in 0..g.num_players as usize {
        sum += (0.3 * (scores[i] - max) as f64).exp();
    }

    /* Compute our personal victory ratio */
    result[0] = (0.3 * (scores[who as usize] - max) as f64).exp() / sum;

    /* Start other players at slot 1 */
    let mut n = 1usize;

    /* Go to next player */
    let mut i = (who + 1) % g.num_players;

    /* Compute other player victory ratios */
    while i != who {
        result[n] = (0.3 * (scores[i as usize] - max) as f64).exp() / sum;
        n += 1;

        i = (i + 1) % g.num_players;
    }

    /* Perform final training */
    perform_training(ai, g, who, &mut result);

    /* Check for training done for all players */
    if who == g.num_players - 1 {
        /* Clear stored past inputs */
        ai.eval.clear_store();
        ai.role.clear_store();

        /* Mark training iterations */
        ai.eval.num_training += 1;
        ai.role.num_training += 1;
    }
}

/// Format a double like C `printf("%f")`.
fn c_fmt_f(x: f64) -> String {
    if x.is_nan() {
        if x.is_sign_negative() { "-nan".to_string() } else { "nan".to_string() }
    } else if x.is_infinite() {
        if x < 0.0 { "-inf".to_string() } else { "inf".to_string() }
    } else {
        format!("{:.6}", x)
    }
}

/// ai.c:8566
pub fn ai_shutdown(ai: &mut Ai, g: &mut Game, who: i32) {
    /* Check for already saved */
    if ai.saved != 0 {
        return;
    }

    if let Some(dir) = ai.config.save_dir.clone() {
        let adv = if g.advanced != 0 { "a" } else { "" };

        /* Create evaluator filename */
        let fname = dir.join(format!("rftg.eval.{}.{}{}.net", g.expanded, g.num_players, adv));

        /* Save weights to disk */
        if let Err(e) = ai.eval.save_net(&fname) {
            eprintln!("Error saving {}: {:?}", fname.display(), e);
        }

        /* Create predictor filename */
        let fname = dir.join(format!("rftg.role.{}.{}{}.net", g.expanded, g.num_players, adv));

        /* Save weights to disk */
        if let Err(e) = ai.role.save_net(&fname) {
            eprintln!("Error saving {}: {:?}", fname.display(), e);
        }
    }

    println!("Role hit: {}, Role miss: {}", ai.role_hit, ai.role_miss);
    println!("Role avg: {}", c_fmt_f(ai.role_avg / (ai.role_hit + ai.role_miss) as f64));
    println!("Role error: {}", c_fmt_f(ai.role.error / ai.role.num_error));
    println!("Eval error: {}", c_fmt_f(ai.eval.error / ai.eval.num_error));

    /* Mark weights as saved */
    ai.saved = 1;
}

/// ai.c:8616
pub fn ai_debug(ai: &mut Ai, g: &mut Game, win_prob: &mut [[f64; NP]; NP], role: &mut [Vec<f64>], action_score: &mut [Vec<f64>], num_action: &mut i32) {
    let np = g.num_players;
    let mut used: f64 = 0.0;

    /* Loop over point-of-view players */
    for i in 0..np {
        /* Evaluate game state from this point of view */
        win_prob[i as usize][i as usize] = eval_game(ai, g, i);

        /* Start with left opponent */
        let mut n = (i + 1) % np;

        /* Copy probabilities */
        for j in 1..np {
            win_prob[i as usize][n as usize] = ai.eval.win_prob[j as usize];
            n = (n + 1) % np;
        }
    }

    /* Create role probability and action score arrays */
    if g.advanced != 0 {
        for i in 0..np as usize {
            role[i] = vec![0.0; ROLE_OUT_ADV_EXP3 as usize];
            action_score[i] = vec![0.0; ROLE_OUT_ADV_EXP3 as usize];
            *num_action = ROLE_OUT_ADV_EXP3;
        }
    } else {
        for i in 0..np as usize {
            role[i] = vec![0.0; ROLE_OUT_EXP3 as usize];
            action_score[i] = vec![0.0; ROLE_OUT_EXP3 as usize];
            *num_action = ROLE_OUT_EXP3;
        }
    }

    /* Loop over players */
    for i in 0..np {
        /* Predict action choices */
        predict_action(ai, g, i, &mut role[i as usize], 0);
    }

    /* Compute action scores for the advanced game */
    if g.advanced != 0 {
        for who in 0..np {
            /* Clear scores */
            for i in 0..ROLE_OUT_ADV_EXP3 as usize {
                action_score[who as usize][i] = 0.0;
            }

            /* Simulate game */
            let sim = simulate_game(g, who);

            /* Set initial thresholds */
            let mut threshold_h = 1.0f64;
            let mut threshold_l = 0.5f64;

            /* No probability space checked */
            used = 0.0;

            /* Check action combinations */
            while used < 0.8 {
                /* Loop over opponent's actions */
                for oa in 0..ROLE_OUT_ADV_EXP3 as usize {
                    /* Get probability of this combo (C: role[!who]) */
                    let prob = role[if who == 0 { 1 } else { 0 }][oa];

                    if prob < threshold_l {
                        continue;
                    }
                    if prob >= threshold_h {
                        continue;
                    }

                    /* (ai_choose_action_advanced_aux call is #if 0'd in C) */

                    /* Track amount of probability space */
                    used += prob;
                }

                /* Lower high threshold */
                threshold_h = threshold_l;

                /* Lower bottom threshold */
                threshold_l /= 2.0;
            }
        }

        /* Done */
        return;
    }

    /* Loop over players */
    for who in 0..np {
        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Start with high threshold */
        let mut threshold = 1.0f64;

        /* Clear amount of probability space searched */
        used = 0.0;

        /* Loop over players */
        for i in 0..np {
            if i == who {
                continue;
            }

            /* Clear biggest probability */
            let mut most_prob = 0.0f64;

            /* Loop over actions */
            for j in 0..ROLE_OUT_EXP3 as usize {
                if role[i as usize][j] > most_prob {
                    most_prob = role[i as usize][j];
                }
            }

            /* Lower threshold */
            threshold *= most_prob;
        }

        /* Reduce threshold to check similar events */
        threshold /= 8.0;

        /* Always check everything with two players */
        if np == 2 {
            threshold = 0.0;
        }

        /* Increase threshold with large numbers of players */
        if np == 4 {
            threshold *= 3.0;
        }
        if np >= 5 {
            threshold *= 6.0;
        }

        /* Clear scores */
        for i in 0..ROLE_OUT_EXP3 as usize {
            action_score[who as usize][i] = 0.0;
        }

        /* Clear active actions */
        for i in 0..MAX_ACTION as usize {
            sim.action_selected[i] = 0;
        }

        /* (ai_choose_action_aux call is #if 0'd in C) */

        /* Normalize action scores */
        for i in 0..ROLE_OUT_EXP3 as usize {
            action_score[who as usize][i] /= used;
        }
    }
}

/// ai.c:8820
pub fn initial_training(ai: &mut Ai, g: &mut Game) {
    /* Stand-in for C stdlib rand(): a local LCG (see report) */
    let mut rand_seed: u32 = 1;

    /* Increase learning rate */
    ai.eval.alpha *= 10.0;

    /* Clear some important game fields that may yet be uninitialized */
    g.simulation = 0;
    g.vp_pool = 0;
    g.deck_size = 0;
    g.cur_action = 0;
    g.deck = [Card::default(); ND];
    g.goal_active = [0; NG];
    g.goal_avail = [0; NG];

    /* Clear some uninitialized player information */
    for i in 0..g.num_players as usize {
        g.p[i].goal_claimed = [0; NG];
        g.p[i].fake_hand = 0;
        g.p[i].drawn_round = 0;
        g.p[i].fake_discards = 0;
        g.p[i].winner = 0;
        g.p[i].vp = 0;
        g.p[i].prestige = 0;
        g.p[i].prestige_action_used = 0;

        /* Clear player's card stacks */
        for j in 0..NW {
            g.p[i].head[j] = -1;
        }
        for j in 0..NW {
            g.p[i].start_head[j] = -1;
        }
    }

    /* Perform several training iterations */
    for _n in 0..5000 {
        /* Simulate end-game */
        let mut sim = simulate_game(g, 0);

        /* Make game as over */
        sim.game_over = 1;

        /* Create random scores for players */
        for i in 0..g.num_players as usize {
            sim.p[i].vp = simple_rand(&mut rand_seed) % 50;
            sim.p[i].end_vp = sim.p[i].vp;
        }

        /* Clear best score */
        let mut most = -1;

        /* Find best score */
        for i in 0..g.num_players as usize {
            if sim.p[i].vp > most {
                most = sim.p[i].vp;
            }
        }

        /* Award winner flag to player(s) with most */
        for i in 0..g.num_players as usize {
            if sim.p[i].vp == most {
                sim.p[i].winner = 1;
            }
        }

        /* Train network for each player */
        for i in 0..g.num_players {
            ai_game_over(ai, &mut sim, i);
        }
    }

    /* Reset learning rate */
    ai.eval.alpha /= 10.0;
}
