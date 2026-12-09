//! Port of `ai.c` lines 3979-5216.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// ai.c:3422 `cmp_action_prob` (private copy for qsort parity).
fn cmp_action_prob(a1: &ActionProb, a2: &ActionProb) -> i32 {
    /* Compare scores */
    if a1.prob < a2.prob {
        return 1;
    }
    if a1.prob > a2.prob {
        return -1;
    }
    0
}

/// ai.c:3808 `cmp_opponent_act` (never returns 0).
fn cmp_opponent_act(o1: &OpponentAct, o2: &OpponentAct) -> i32 {
    if o1.prob > o2.prob {
        -1
    } else {
        1
    }
}

/// ai.c:3172 `cmp_sample_score`.
fn cmp_sample_score(s1: &SampleScore, s2: &SampleScore) -> i32 {
    /* Compare scores */
    if s1.score > s2.score + 0.000001 {
        return 1;
    }
    if s1.score < s2.score - 0.000001 {
        return -1;
    }

    for i in 0..s1.drawn.max(0) as usize {
        if s1.list[i] > s2.list[i] {
            return 1;
        }
        if s1.list[i] < s2.list[i] {
            return -1;
        }
    }
    for i in 0..(s1.drawn - s1.keep).max(0) as usize {
        if s1.discards[i] > s2.discards[i] {
            return 1;
        }
        if s1.discards[i] < s2.discards[i] {
            return -1;
        }
    }
    0
}

/// ai.c:3979
pub fn ai_choose_action(ai: &mut Ai, g: &mut Game, who: i32, action: &mut [i32], one: i32) {
    let mut scores = [0.0f64; ROLE_OUT_EXP3 as usize];
    let mut prob_used: f64 = 0.0;
    let mut b_s: f64 = -1.0;
    let mut b_p: f64;
    let mut most_prob: f64;
    let mut threshold: f64 = 1.0;
    let mut desired = [0.0f64; ROLE_OUT_EXP3 as usize];
    let mut sum: f64 = 0.0;
    let mut best: i32 = -1;
    let mut b_i: i32;
    let mut acts = [0i32; NP];
    let mut no_act = [0i32; NP];

    /* Perform training at beginning of each round */
    perform_training(ai, g, who, &mut []);

    /* Clear sample results */
    ai_sample_clear(ai);

    /* Clear placement cache */
    clear_opp_place_cache(ai);

    /* Handle "advanced" game differently */
    if g.advanced != 0 {
        return ai_choose_action_advanced(ai, g, who, action, one);
    }

    let num_output = ai.role.num_output as usize;

    /* Clear scores */
    for i in 0..num_output {
        scores[i] = 0.0;
    }

    /* Create rows of probabilities */
    let np = g.num_players as usize;
    let mut choice_prob: Vec<Vec<f64>> = vec![vec![0.0; num_output]; np];
    let mut action_order: Vec<Vec<ActionProb>> = vec![vec![ActionProb::default(); num_output]; np];

    /* Get action predictions */
    for current in 0..g.num_players {
        /* Skip given player */
        if current == who {
            continue;
        }
        let cu = current as usize;

        /* Predict opponent's actions */
        predict_action(ai, g, current, &mut choice_prob[cu], who);

        /* Loop over actions */
        for i in 0..num_output {
            /* Check for legal action */
            if action_legal(g, current, ai.role_out[i]) == 0 {
                /* Clear probability */
                choice_prob[cu][i] = 0.0;
            }
        }

        /* Clear biggest probability */
        most_prob = 0.0;

        /* Loop over actions */
        for i in 0..num_output {
            /* Check for bigger */
            if choice_prob[cu][i] > most_prob {
                /* Track biggest */
                most_prob = choice_prob[cu][i];
            }
        }

        /* Lower threshold */
        threshold *= most_prob;
    }

    /* Check for "select last" flag */
    if count_active_flags(g, who, FLAG_SELECT_LAST) != 0 {
        /* Set probabilities to 1 of selected actions */
        for current in 0..g.num_players {
            /* Skip given player */
            if current == who {
                continue;
            }
            let cu = current as usize;

            /* Clear action probabilities */
            for i in 0..num_output {
                /* Clear probability */
                choice_prob[cu][i] = 0.0;

                /* Check for action chosen */
                if ai.role_out[i] == g.p[cu].action[0] {
                    /* Set probability to certain */
                    choice_prob[cu][i] = 1.0;
                }
            }
        }

        /* Clear threshold */
        threshold = 0.0;
    }

    /* Copy probabilities to action order table */
    for current in 0..g.num_players {
        /* Skip given player */
        if current == who {
            continue;
        }
        let cu = current as usize;

        /* Copy action probabilities */
        for i in 0..num_output {
            /* Copy to action order table */
            action_order[cu][i].prob = choice_prob[cu][i];

            /* Set choice */
            action_order[cu][i].choice = i as i32;
        }

        /* Sort actions by probability */
        qsort(&mut action_order[cu][..num_output], |a, b| cmp_action_prob(a, b));
    }

    /* Reduce threshold to check similar events */
    threshold /= 8.0;

    /* Always check everything with two players */
    if g.num_players == 2 {
        threshold = 0.0;
    }

    /* Increase threshold with large numbers of players */
    if g.num_players == 4 {
        threshold *= 5.0;
    }
    if g.num_players >= 5 {
        threshold *= 7.0;
    }

    /* Clear opponent action combo list */
    ai.opponent_combo_len = 0;

    /* Compute opponent combination probabilities */
    ai_choose_action_combo(ai, g, who, 0, 1.0, &mut action_order, &mut acts, threshold);

    /* Sort opponent combinations by probability */
    let len = ai.opponent_combo_len as usize;
    qsort(&mut ai.opponent_combos[..len], |a, b| cmp_opponent_act(a, b));

    /* Simulate game */
    let mut sim = simulate_game(g, who);

    /* Clear active actions */
    for i in 0..MAX_ACTION as usize {
        sim.action_selected[i] = 0;
    }

    /* Create "no action" array */
    for i in 0..NP {
        no_act[i] = -1;
    }

    /* Evaluate our actions without any opponent actions */
    ai_choose_action_aux(ai, &mut sim, who, &mut no_act, threshold, &mut prob_used, &mut scores);

    /* Loop over opponent combos */
    let mut i = 0;
    while i < ai.opponent_combo_len as usize {
        let mut combo = ai.opponent_combos[i];

        /* Evaluate our actions */
        let r = ai_choose_action_aux(ai, &mut sim, who, &mut combo.act, combo.prob, &mut prob_used, &mut scores);
        ai.opponent_combos[i].act = combo.act;
        if r == 0 {
            /* Only checked one action, done */
            break;
        }
        i += 1;
    }

    /* Free rows of probabilities */
    drop(choice_prob);

    /* Loop over possible actions */
    for i in 0..num_output {
        /* Check for better */
        if scores[i] > b_s {
            /* Track best */
            b_s = scores[i];
            best = i as i32;
        }
    }

    /* Check for no action selected */
    if b_s < 0.0 {
        /* Error */
        panic!("No action selected!\n");
    }

    /* Optional read-only copy of the scores (coach analysis) */
    if ai.capture_role_scores && prob_used > 0.0 {
        ai.role_scores = (0..num_output)
            .filter(|&i| scores[i] > 0.0)
            .map(|i| RoleScore { actions: [ai.role_out[i], -1], score: scores[i] / prob_used })
            .collect();
    }

    /* Select best action */
    action[0] = ai.role_out[best as usize];

    /* No second action */
    action[1] = -1;

    /* Predict our own action */
    predict_action(ai, g, who, &mut desired, who);

    /* Track stats on predicted actions */
    ai.role_avg += desired[best as usize];

    /* Clear best score */
    b_p = -1.0;
    b_i = -1;

    /* Find most predicted action */
    for i in 0..num_output {
        /* Check for higher than before */
        if desired[i] > b_p {
            /* Track best score */
            b_p = desired[i];
            b_i = i as i32;
        }
    }

    /* Check for chosen action matching prediction */
    if b_i == best {
        /* Count hits */
        ai.role_hit += 1;
    } else {
        /* Count miss */
        ai.role_miss += 1;
    }

    /* Compute probability sum */
    for i in 0..num_output {
        /* Add this action's portion */
        sum += (20.0 * (scores[i] / b_s)).exp();
    }

    /* Compute actual action probabilities */
    for i in 0..num_output {
        /* Compute probability ratio */
        desired[i] = (20.0 * (scores[i] / b_s)).exp() / sum;
    }

    /* Train network */
    ai.role.train_net(1.0, &desired);

    /* Apply training */
    ai.role.apply_training();

    /* Clear placement cache */
    clear_opp_place_cache(ai);
}

/// ai.c:4272
pub fn score_better(s1: f64, s2: f64) -> i32 {
    (s1 >= s2 - 0.000001) as i32
}

/// Collect the cards whose bit is set in `chosen` (C idiom used by the
/// discard/start helpers).
fn collect_chosen(list: &[i32], chosen: i32, out: &mut [i32]) -> i32 {
    let mut num = 0usize;
    let mut i = 0;
    while (1i32 << i) <= chosen {
        /* Check for bit set */
        if chosen & (1 << i) != 0 {
            /* Add card to list */
            out[num] = list[i as usize];
            num += 1;
        }
        i += 1;
    }
    num as i32
}

/// ai.c:4280
pub fn ai_choose_discard_aux(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], n: i32, c: i32, chosen: i32, best: &mut i32, b_s: &mut f64) {
    let mut discards = [0i32; ND];

    /* Check for too few choices */
    if c > n {
        return;
    }

    /* Check for end */
    if n == 0 {
        /* Loop over chosen cards */
        let num_discards = collect_chosen(list, chosen, &mut discards);

        /* Copy game */
        let mut sim = simulate_game(g, who);

        /* Apply choice */
        discard_callback(&mut sim, ai, who, &mut discards, num_discards);

        /* Check for explore phase */
        if sim.cur_action == ACT_EXPLORE_5_0 {
            /* Simulate most rest of turn */
            complete_turn(ai, &mut sim, COMPLETE_ROUND);
        }

        /* Evaluate result */
        let score = eval_game(ai, &mut sim, who);

        /* Check for better score */
        if score_better(score, *b_s) != 0 {
            /* Save better choice */
            *b_s = score;
            *best = chosen;
        }

        /* Done */
        return;
    }

    /* Try without current card */
    ai_choose_discard_aux(ai, g, who, list, n - 1, c, chosen << 1, best, b_s);

    /* Try with current card (if more can be chosen) */
    if c != 0 {
        ai_choose_discard_aux(ai, g, who, list, n - 1, c - 1, (chosen << 1) + 1, best, b_s);
    }
}

/// Shared first-turn evaluation of ai_choose_discard_aux_action and
/// ai_choose_start_aux (ai.c:4387-4432 / 5106-5148).
fn eval_first_turn(ai: &mut Ai, g: &Game, sim: &Game, who: i32, chosen: i32, best: &mut i32, b_s: &mut f64) {
    /* Loop over possible action choices for first turn */
    for i in 0..ai.role.num_output as usize {
        /* Simulate game */
        let mut sim2 = simulate_game(sim, who);

        /* Check for advanced game */
        if g.advanced == 0 {
            /* Disallow prestige actions */
            if ai.role_out[i] & ACT_PRESTIGE != 0 {
                continue;
            }

            /* Set actions */
            sim2.p[who as usize].action[0] = ai.role_out[i];
            sim2.p[who as usize].action[1] = -1;
        } else {
            /* Disallow prestige actions */
            if ai.adv_combo[i][0] & ACT_PRESTIGE != 0 {
                continue;
            }
            if ai.adv_combo[i][1] & ACT_PRESTIGE != 0 {
                continue;
            }

            /* Set actions */
            sim2.p[who as usize].action[0] = ai.adv_combo[i][0];
            sim2.p[who as usize].action[1] = ai.adv_combo[i][1];
        }

        /* Note actions */
        note_actions(&mut sim2, ai);

        /* Start at beginning of first turn */
        sim2.cur_action = ACT_ROUND_START;

        /* Complete turn */
        complete_turn(ai, &mut sim2, COMPLETE_ROUND);

        /* Evaluate results of first turn */
        let score = eval_game(ai, &mut sim2, who);

        /* Check for better score */
        if score_better(score, *b_s) != 0 {
            /* Save better choice */
            *b_s = score;
            *best = chosen;
        }
    }
}

/// ai.c:4344
pub fn ai_choose_discard_aux_action(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], n: i32, c: i32, chosen: i32, best: &mut i32, b_s: &mut f64) {
    let mut discards = [0i32; ND];

    /* Check for too few choices */
    if c > n {
        return;
    }

    /* Check for end */
    if n == 0 {
        /* Loop over chosen cards */
        let num_discards = collect_chosen(list, chosen, &mut discards);

        /* Copy game */
        let mut sim = simulate_game(g, who);

        /* Apply choice */
        discard_callback(&mut sim, ai, who, &mut discards, num_discards);

        /* Loop over other players */
        for i in 0..g.num_players {
            /* Skip ourself */
            if i == who {
                continue;
            }

            /* Make starting discards */
            sim.p[i as usize].fake_discards = 2;
        }

        eval_first_turn(ai, g, &sim, who, chosen, best, b_s);

        /* Done */
        return;
    }

    /* Try without current card */
    ai_choose_discard_aux_action(ai, g, who, list, n - 1, c, chosen << 1, best, b_s);

    /* Try with current card (if more can be chosen) */
    if c != 0 {
        ai_choose_discard_aux_action(ai, g, who, list, n - 1, c - 1, (chosen << 1) + 1, best, b_s);
    }
}

/// ai.c:4450
pub fn ai_choose_discard(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: &mut i32, discard: i32) {
    let mut discard = discard;
    let mut b_s: f64 = -1.0;
    let mut score: f64;
    let mut percard = [0.0f64; ND];
    let mut discards = [0i32; ND];
    let mut n: usize = 0;
    /* C leaves `best` uninitialized */
    let mut best: i32 = 0;
    let mut b_i: i32;
    let wu = who as usize;

    /* Check for simulated game */
    if g.simulation != 0 {
        /* Track cards discarded */
        g.p[wu].fake_discards += discard;

        /* Don't actually discard anything */
        *num = 0;

        /* Done */
        return;
    }

    /* XXX - Check for more than 20 cards to choose from */
    if *num > 20 {
        /* Get score of discarding each card */
        for i in 0..*num as usize {
            /* Simulate game */
            let mut sim = simulate_game(g, who);

            /* Discard one */
            discard_callback(&mut sim, ai, who, &mut list[i..i + 1], 1);

            /* Evaluate game */
            percard[i] = eval_game(ai, &mut sim, who);
        }

        /* Loop over number of cards to discard */
        for i in 0..discard.max(0) as usize {
            /* Clear best score */
            b_i = -1;
            b_s = -1.0;

            /* Loop over per-card scores */
            for j in 0..*num as usize {
                /* Check for better than other score */
                if percard[j] > b_s {
                    /* Track best */
                    b_s = percard[j];
                    b_i = j as i32;
                }
            }

            /* Add card to list */
            discards[i] = list[b_i as usize];

            /* Move last card into spot */
            *num -= 1;
            list[b_i as usize] = list[*num as usize];
            percard[b_i as usize] = percard[*num as usize];
        }

        /* Copy discards into list */
        for i in 0..discard.max(0) as usize {
            list[i] = discards[i];
        }

        /* Set number of cards discarded */
        *num = discard;

        /* Done */
        return;
    }

    /* XXX - Check for lots of cards and discards */
    while *num > 5 && discard > 2 && *num - discard > 2 {
        /* Clear best score */
        b_i = -1;
        b_s = -1.0;

        /* Discard worst card */
        for i in 0..*num as usize {
            /* Simulate game */
            let mut sim = simulate_game(g, who);

            /* Discard previously discarded cards */
            discard_callback(&mut sim, ai, who, &mut discards, n as i32);

            /* Discard one */
            discard_callback(&mut sim, ai, who, &mut list[i..i + 1], 1);

            /* Mark rest as fake discards */
            sim.p[wu].fake_discards += discard - 1;

            /* Check for explore phase */
            if sim.cur_action == ACT_EXPLORE_5_0 {
                /* Simulate most rest of turn */
                complete_turn(ai, &mut sim, COMPLETE_ROUND);
            }

            /* Evaluate game */
            score = eval_game(ai, &mut sim, who);

            /* Check for better score */
            if score_better(score, b_s) != 0 {
                /* Track best */
                b_s = score;
                b_i = i as i32;
            }
        }

        /* Discard worst card */
        discards[n] = list[b_i as usize];
        n += 1;

        /* Move last card into given spot */
        *num -= 1;
        list[b_i as usize] = list[*num as usize];

        /* One less card to discard */
        discard -= 1;
    }

    /* Clear best score */
    b_s = -1.0;

    /* Simulate game */
    let mut sim = simulate_game(g, who);

    /* Discard already chosen cards */
    discard_callback(&mut sim, ai, who, &mut discards, n as i32);

    /* Check for action selection to happen after discarding */
    if g.simulation == 0 && g.cur_action == ACT_ROUND_START && g.round == 0 {
        /* Clear explore and place samples */
        ai_sample_clear(ai);
        clear_opp_place_cache(ai);

        /* Do deeper search for discarded cards */
        ai_choose_discard_aux_action(ai, &mut sim, who, list, *num, discard, 0, &mut best, &mut b_s);
    } else {
        /* Find best set of cards */
        ai_choose_discard_aux(ai, &mut sim, who, list, *num, discard, 0, &mut best, &mut b_s);
    }

    /* Check for failure */
    if b_s == -1.0 {
        /* Error */
        panic!("Failed to find good discard set!\n");
    }

    /* Loop over set of chosen cards */
    let mut i = 0;
    while (1i32 << i) <= best {
        /* Check for bit set */
        if best & (1 << i) != 0 {
            /* Add card to discard list */
            discards[n] = list[i as usize];
            n += 1;
        }
        i += 1;
    }

    /* Copy discards to list */
    for i in 0..n {
        /* Copy card */
        list[i] = discards[i];
    }

    /* Set number of chosen cards */
    *num = n as i32;
}

/// ai.c:4637
pub fn ai_choose_save(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: &mut i32) {
    let mut best: i32 = -1;
    let mut b_s: f64 = -1.0;

    /* Do not examine choices in simulated game */
    if g.simulation != 0 {
        /* Clear choice */
        list[0] = -1;
        return;
    }

    /* Loop over choices */
    for i in 0..*num as usize {
        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Save card */
        move_card(&mut sim, list[i], who, WHERE_SAVED);

        /* Simulate rest of turn */
        complete_turn(ai, &mut sim, COMPLETE_ROUND);

        /* Get score */
        let score = eval_game(ai, &mut sim, who);

        /* Check for better */
        if score_better(score, b_s) != 0 {
            /* Track best */
            b_s = score;
            best = list[i];
        }
    }

    /* Set best choice */
    list[0] = best;
}

/// ai.c:4682
pub fn ai_choose_discard_prestige(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: &mut i32) {
    let mut b_s: f64;
    let mut score: f64;
    let mut b_i: i32 = -1;

    /* Copy game */
    let mut sim = simulate_game(g, who);

    /* Finish turn without discarding anything */
    complete_turn(ai, &mut sim, COMPLETE_ROUND);

    /* Get score */
    b_s = eval_game(ai, &mut sim, who);

    /* Check for simulated game */
    if g.simulation != 0 {
        /* Copy game */
        let mut sim = simulate_game(g, who);

        /* Discard a fake card */
        sim.p[who as usize].fake_discards += 1;

        /* Gain a prestige */
        gain_prestige(&mut sim, ai, who, 1, None);

        /* Finish turn */
        complete_turn(ai, &mut sim, COMPLETE_ROUND);

        /* Get score */
        score = eval_game(ai, &mut sim, who);

        /* Check for better than before */
        if score_better(score, b_s) != 0 {
            /* Discard */
            g.p[who as usize].fake_discards += 1;
            gain_prestige(g, ai, who, 1, None);
        }

        /* Return no card */
        *num = 0;

        /* Done */
        return;
    }

    /* Loop over card choices */
    for i in 0..*num as usize {
        /* Copy game */
        let mut sim = simulate_game(g, who);

        /* Discard chosen card */
        move_card(&mut sim, list[i], -1, WHERE_DISCARD);

        /* Gain prestige */
        gain_prestige(&mut sim, ai, who, 1, None);

        /* Finish turn */
        complete_turn(ai, &mut sim, COMPLETE_ROUND);

        /* Get score */
        score = eval_game(ai, &mut sim, who);

        /* Check for better than before */
        if score_better(score, b_s) != 0 {
            /* Remember best score */
            b_s = score;
            b_i = i as i32;
        }
    }

    /* Check for card chosen */
    if b_i >= 0 {
        /* Set choice */
        list[0] = list[b_i as usize];
        *num = 1;
    } else {
        /* No card chosen */
        *num = 0;
    }
}

/// ai.c:4774
pub fn ai_explore_sample_aux(ai: &mut Ai, g: &mut Game, who: i32, draw: i32, keep: i32, discard_any: i32, discards: &mut [i32]) {
    let mut list = [0i32; ND];
    let mut num: usize = 0;
    let mut n: usize = 0;
    let mut b_i: i32;
    let mut discard: i32;
    let old_act: i32;
    /* C leaves `best` uninitialized */
    let mut best: i32 = 0;
    let mut score: f64;
    let mut b_s: f64;

    /* Compute number of cards to discard */
    discard = draw - keep;

    /* Start at first card in hand */
    let mut x = g.p[who as usize].head[WHERE_HAND as usize];

    /* Loop over cards */
    while x != -1 {
        /* Get card pointer */
        let c = &g.deck[x as usize];

        /* Skip old cards if they can't be discarded */
        if !(c.start_where as i32 == WHERE_HAND && c.start_owner as i32 == who && discard_any == 0) {
            /* Add card to list */
            list[num] = x;
            num += 1;
        }

        x = g.deck[x as usize].next as i32;
    }

    /* Check for too many cards in hand */
    if num > 30 {
        /* Just discard first cards */
        for i in 0..discard.max(0) as usize {
            /* Copy first cards */
            discards[i] = list[i];
        }

        /* Done */
        return;
    }

    /* Simulate game */
    let mut sim = simulate_game(g, who);

    /* XXX - Check for lots of cards and discards */
    while num > 8 && discard > 2 && (num as i32 - discard) > 2 {
        /* Clear best score */
        b_i = -1;
        b_s = -1.0;

        /* Discard worst card */
        for i in 0..num {
            /* Simulate game */
            let mut sim2 = simulate_game(&sim, who);

            /* Discard one */
            discard_callback(&mut sim2, ai, who, &mut list[i..i + 1], 1);

            /* Evaluate game */
            score = eval_game(ai, &mut sim2, who);

            /* Check for better score */
            if score_better(score, b_s) != 0 {
                /* Track best */
                b_s = score;
                b_i = i as i32;
            }
        }

        let bi = b_i as usize;

        /* Discard worst card */
        discard_callback(&mut sim, ai, who, &mut list[bi..bi + 1], 1);

        /* Remember worst card */
        discards[(discard - 1) as usize] = list[bi];

        /* Move last card into given spot */
        num -= 1;
        list[bi] = list[num];

        /* One less card to discard */
        discard -= 1;
    }

    /* Clear best score */
    b_s = -1.0;

    /* XXX Change action so that we don't simulate rest of turn */
    old_act = sim.cur_action;
    sim.cur_action = ACT_ROUND_START;

    /* Find best set of cards */
    ai_choose_discard_aux(ai, &mut sim, who, &mut list, num as i32, discard, 0, &mut best, &mut b_s);

    /* XXX Restore action */
    sim.cur_action = old_act;

    /* Loop over set of chosen cards */
    let mut i = 0;
    while (1i32 << i) <= best {
        /* Check for bit set */
        if best & (1 << i) != 0 {
            /* Add card to list */
            discards[n] = list[i as usize];
            n += 1;
        }
        i += 1;
    }
}

/// ai.c:4889
pub fn ai_explore_sample_apply(ai: &mut Ai, g: &mut Game, who: i32, draw: i32, keep: i32, s: &mut SampleScore) {
    /* Claim cards */
    for i in 0..draw.max(0) as usize {
        /* Claim card */
        claim_card(ai, g, who, s.list[i]);

        /* Mark card as fake */
        g.deck[s.list[i] as usize].misc |= MISC_FAKE;
    }

    /* Discard worst */
    discard_callback(g, ai, who, &mut s.discards, draw - keep);

    /* Clear fake drawn card counters */
    g.p[who as usize].drawn_round = 0;
    g.p[who as usize].fake_hand = 0;
    g.p[who as usize].fake_discards = 0;
}

/// ai.c:4917
pub fn ai_explore_sample(ai: &mut Ai, g: &mut Game, who: i32, draw: i32, keep: i32, discard_any: i32) {
    let mut unknown = [0i32; ND];
    let mut num_unknown: usize = 0;
    let mut scores: Vec<SampleScore> = vec![SampleScore::default(); 10];
    let mut seed: u32;

    /* Loop over previous results */
    for i in 0..MAX_EXPLORE_SAMPLE {
        /* Skip invalid results */
        if ai.explore_seen[i].valid == 0 {
            break;
        }

        /* Skip results that don't match */
        if ai.explore_seen[i].drawn != draw {
            continue;
        }
        if ai.explore_seen[i].keep != keep {
            continue;
        }
        if ai.explore_seen[i].discard_any != discard_any {
            continue;
        }

        /* Apply result */
        let mut s = ai.explore_seen[i].clone();
        ai_explore_sample_apply(ai, g, who, draw, keep, &mut s);
        ai.explore_seen[i] = s;

        /* Done */
        return;
    }

    /* Loop over deck */
    for i in 0..g.deck_size as usize {
        /* Check for unknown location */
        if g.deck[i].misc & (1 << who) == 0 {
            /* Add to list */
            unknown[num_unknown] = i as i32;
            num_unknown += 1;
        }
    }

    /* Try multiple random samples */
    for i in 0..10usize {
        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Use iteration as seed */
        seed = i as u32;

        /* Pick cards from unknown list */
        for j in 0..draw.max(0) as usize {
            /* Choose card at random */
            let k = (simple_rand(&mut seed) % num_unknown as i32) as usize;

            /* Claim card for ourself */
            claim_card(ai, &mut sim, who, unknown[k]);

            /* Mark card as fake */
            sim.deck[unknown[k] as usize].misc |= MISC_FAKE;

            /* Add claimed card to list for this iteration */
            scores[i].list[j] = unknown[k];

            /* Remove card from list */
            num_unknown -= 1;
            unknown[k] = unknown[num_unknown];
        }

        /* Find worst cards */
        ai_explore_sample_aux(ai, &mut sim, who, draw, keep, discard_any, &mut scores[i].discards);

        /* Discard worst */
        discard_callback(&mut sim, ai, who, &mut scores[i].discards, draw - keep);

        /* Clear fake card counts */
        sim.p[who as usize].drawn_round = 0;
        sim.p[who as usize].fake_hand = 0;
        sim.p[who as usize].fake_discards = 0;

        /* Score game */
        scores[i].score = eval_game(ai, &mut sim, who);

        /* Save parameters */
        scores[i].drawn = draw;
        scores[i].keep = keep;
        scores[i].discard_any = discard_any;

        /* Put chosen cards back in unknown list */
        for j in 0..draw.max(0) as usize {
            /* Add back to list */
            unknown[num_unknown] = scores[i].list[j];
            num_unknown += 1;
        }
    }

    /* Sort list of scores (sort indices; SampleScore is not Copy) */
    let mut order: [usize; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
    qsort(&mut order[..], |a, b| cmp_sample_score(&scores[*a], &scores[*b]));

    /* Use second-worst sample */
    let j = order[1];

    /* Loop over previous explore sample results */
    for i in 0..MAX_EXPLORE_SAMPLE {
        /* Skip already valid results */
        if ai.explore_seen[i].valid != 0 {
            continue;
        }

        /* Copy results */
        ai.explore_seen[i] = scores[j].clone();

        /* Mark as valid */
        ai.explore_seen[i].valid = 1;

        /* Apply result */
        let mut s = ai.explore_seen[i].clone();
        ai_explore_sample_apply(ai, g, who, draw, keep, &mut s);
        ai.explore_seen[i] = s;

        /* Done */
        return;
    }

    /* XXX */
    panic!("Ran out of explore sample result entries!\n");
}

/// ai.c:5049
pub fn ai_choose_start_aux(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], n: i32, c: i32, chosen: i32, best: &mut i32, b_s: &mut f64, start: i32) {
    let mut discards = [0i32; ND];
    let mut special = [0i32; 1];

    /* Check for too few choices */
    if c > n {
        return;
    }

    /* Check for end */
    if n == 0 {
        /* Loop over chosen cards */
        let num_discards = collect_chosen(list, chosen, &mut discards);

        /* Copy game */
        let mut sim = simulate_game(g, who);

        /* Create special array */
        special[0] = start;

        /* Apply choice */
        start_callback(&mut sim, ai, who, &mut discards, num_discards, &mut special, 1);

        /* Handle special abilites of start world */
        start_chosen(&mut sim, ai);

        /* Loop over players */
        for i in 0..g.num_players {
            /* Skip ourself */
            if i == who {
                continue;
            }

            /* Assume opponent will discard 2 */
            sim.p[i as usize].fake_discards = 2;
        }

        eval_first_turn(ai, g, &sim, who, chosen, best, b_s);

        /* Done */
        return;
    }

    /* Try without current card */
    ai_choose_start_aux(ai, g, who, list, n - 1, c, chosen << 1, best, b_s, start);

    /* Try with current card (if more can be chosen) */
    if c != 0 {
        ai_choose_start_aux(ai, g, who, list, n - 1, c - 1, (chosen << 1) + 1, best, b_s, start);
    }
}

/// ai.c:5161
pub fn ai_choose_start(ai: &mut Ai, g: &mut Game, who: i32, list: &mut [i32], num: &mut i32, special: &mut [i32], ns: Option<&mut i32>) {
    let ns = ns.expect("ai_choose_start: ns must not be NULL");
    let mut best: i32 = -1;
    let mut best_discards: i32 = -1;
    let mut score: f64;
    let mut b_s: f64 = -1.0;
    let mut target: i32;

    /* Loop over choices of start world */
    for i in 0..*ns as usize {
        /* C leaves `discards` uninitialized */
        let mut discards: i32 = 0;

        /* Clear explore and place samples */
        ai_sample_clear(ai);
        clear_opp_place_cache(ai);

        /* Assume discard to 4 */
        target = 4;

        /* Clear score */
        score = -1.0;

        /* Score best starting discards */
        ai_choose_start_aux(ai, g, who, list, *num, *num - target, 0, &mut discards, &mut score, special[i]);

        /* Check for better than before */
        if score > b_s {
            /* Track best */
            b_s = score;
            best = special[i];
            best_discards = discards;
        }
    }

    /* Remember start world chosen */
    special[0] = best;
    *ns = 1;

    /* Start with no cards to discard */
    *num = 0;

    /* Loop over set of chosen cards to discard */
    let mut i = 0;
    while (1i32 << i) <= best_discards {
        /* Check for bit set */
        if best_discards & (1 << i) != 0 {
            /* Add card to discard list */
            list[*num as usize] = list[i as usize];
            *num += 1;
        }
        i += 1;
    }
}
