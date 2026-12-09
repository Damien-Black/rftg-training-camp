//! Port of `ai.c` lines 2629-3978.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// ai.c:2629
pub fn predict_action_player(ai: &mut Ai, g: &mut Game, who: i32, n: i32, leader: &mut [i32]) -> i32 {
    let mut n = n;
    let mut good = [0i32; MAX_GOOD as usize];
    let mut explore_mix = 0;

    /* Assume no active cards */
    let mut count;
    let mut count_dev = 0;
    let mut count_world = 0;

    /* Start at first active card */
    let mut x = g.p[who as usize].head[WHERE_ACTIVE as usize];

    /* Loop over player's active cards */
    while x != -1 {
        let d = g.deck[x as usize].d();

        /* Set input for active card */
        ai.role.input_value[(n + ai.card_input[d.index as usize]) as usize] = 1.0;

        if d.type_ == TYPE_DEVELOPMENT {
            count_dev += 1;
        } else {
            count_world += 1;
        }

        /* Loop over powers on card */
        for o in d.powers.iter() {
            /* Skip non-Explore powers */
            if o.phase != PHASE_EXPLORE {
                continue;
            }

            /* Check for "discard any" power */
            if o.code & P1_DISCARD_ANY != 0 {
                explore_mix = 1;
            }
        }

        x = g.deck[x as usize].next as i32;
    }

    /* Advance input index */
    n += ai.num_c_input;

    /* Set inputs for number of active developments */
    for i in 0..10 {
        ai.role.input_value[n as usize] = if count_dev > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Set inputs for number of active worlds */
    for i in 0..10 {
        ai.role.input_value[n as usize] = if count_world > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Remember number of built cards */
    leader[LEADER_BUILT as usize] = count_dev + count_world;

    /* Assume no goods */
    count = 0;

    /* Start at first active card */
    x = g.p[who as usize].head[WHERE_ACTIVE as usize];

    /* Loop over player's active cards */
    while x != -1 {
        let c = g.deck[x as usize];
        let next = c.next as i32;

        /* Skip cards without goods */
        if c.num_goods == 0 {
            x = next;
            continue;
        }

        /* Count goods */
        count += 1;

        /* Track good type */
        good[c.d().good_type as usize] = 1;

        /* Set input for card with good */
        ai.role.input_value[(n + ai.good_input[c.d().index as usize]) as usize] = 1.0;

        x = next;
    }

    /* Advance input index */
    n += ai.num_g_input;

    /* Set inputs for available goods */
    for i in 0..6 {
        ai.role.input_value[n as usize] = if count > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Remember number of goods */
    leader[LEADER_GOODS as usize] = count;

    /* Set inputs for good types */
    for i in GOOD_NOVELTY..=GOOD_ALIEN {
        ai.role.input_value[n as usize] = if good[i as usize] != 0 { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Get count of cards in hand */
    count = count_player_area(g, who, WHERE_HAND);

    /* Set inputs for cards in hand */
    for i in 0..12 {
        ai.role.input_value[n as usize] = if count > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Remember number of cards in hand */
    leader[LEADER_CARDS as usize] = count;

    /* Set inputs for cards seen last round */
    let drawn_round = g.p[who as usize].drawn_round;
    for i in 0..15 {
        ai.role.input_value[n as usize] = if drawn_round > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Get military strength */
    count = total_military(g, who);

    /* Set inputs for military strength */
    for i in 0..10 {
        ai.role.input_value[n as usize] = if count > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Set input if player skipped last Develop phase */
    ai.role.input_value[n as usize] = if g.p[who as usize].skip_develop != 0 { 1.0 } else { -1.0 };
    n += 1;

    /* Set input if player skipped last Settle phase */
    ai.role.input_value[n as usize] = if g.p[who as usize].skip_settle != 0 { 1.0 } else { -1.0 };
    n += 1;

    /* Set input for special Explore power */
    ai.role.input_value[n as usize] = if explore_mix != 0 { 1.0 } else { -1.0 };
    n += 1;

    /* Get consume ability */
    count = consume_ability(ai, g, who, 1);

    /* Set inputs for consume ability */
    for i in 0..6 {
        ai.role.input_value[n as usize] = if count > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Get immediate consume ability */
    count = consume_ability(ai, g, who, 0);

    /* Set inputs for immediate consumption */
    for i in 0..6 {
        ai.role.input_value[n as usize] = if count > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Check for goals in expansion */
    if exp_info(g).has_goals {
        /* Set inputs for claimed goals */
        for i in 0..MAX_GOAL as usize {
            ai.role.input_value[n as usize] =
                if g.p[who as usize].goal_claimed[i] != 0 { 1.0 } else { -1.0 };
            n += 1;
        }
    }

    /* Check for prestige in expansion */
    if exp_info(g).has_prestige {
        /* Set input if player has used prestige/search action */
        ai.role.input_value[n as usize] =
            if g.p[who as usize].prestige_action_used != 0 { 1.0 } else { -1.0 };
        n += 1;

        /* Set inputs for prestige */
        let prestige = g.p[who as usize].prestige;
        for i in 0..15 {
            ai.role.input_value[n as usize] = if prestige > i { 1.0 } else { -1.0 };
            n += 1;
        }

        /* Remember amount of prestige */
        leader[LEADER_PRESTIGE as usize] = prestige;
    }

    /* Set inputs for previous turn actions */
    let prev = g.p[who as usize].prev_action;
    for i in 0..MAX_ACTION {
        ai.role.input_value[n as usize] = if prev[0] == i || prev[1] == i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Remember amount of VP */
    leader[LEADER_VP as usize] = g.p[who as usize].end_vp;

    /* Return next input index */
    n
}

/// ai.c:2854
pub fn predict_action_leader(ai: &mut Ai, g: &mut Game, who: i32, n: i32, leader: &mut [[i32; MAX_LEADER]], cat: i32, num_inputs: i32) -> i32 {
    let mut n = n;
    let mut max = -1;
    let cat = cat as usize;

    /* Loop over players */
    for i in 0..g.num_players as usize {
        /* Track maximum */
        if leader[i][cat] > max {
            max = leader[i][cat];
        }
    }

    /* Start with predicting player */
    let mut i = who;

    /* Loop over players */
    loop {
        /* Add inputs */
        for j in 0..num_inputs {
            /* Add input for this much behind leader */
            ai.role.input_value[n as usize] =
                if (leader[i as usize][cat] + j) < max { 1.0 } else { -1.0 };
            n += 1;
        }

        /* Advance to next player */
        i = (i + 1) % g.num_players;

        /* Stop loop once gone around */
        if i == who {
            break;
        }
    }

    /* Return new number of inputs */
    n
}

/// ai.c:2894
pub fn predict_action(ai: &mut Ai, g: &mut Game, who: i32, prob: &mut [f64], sim_who: i32) {
    let mut act_scores = [0.0f64; ROLE_OUT_ADV_EXP3 as usize];
    let mut sum: f64 = 0.0;
    let mut n: i32 = 0;
    let mut leader = [[0i32; MAX_LEADER]; NP];

    /* Clear inputs of role network */
    for i in 0..ai.role.num_inputs as usize {
        ai.role.input_value[i] = -1.0;
    }

    /* Score game */
    score_game(g, ai);

    /* Start with given player */
    let mut i = who;

    /* Add inputs for player being examined */
    n = predict_action_player(ai, g, i, n, &mut leader[i as usize]);

    /* Loop over other players */
    loop {
        /* Go to next player */
        i = (i + 1) % g.num_players;

        /* Stop once we get back around to first player */
        if i == who {
            break;
        }

        /* Add inputs for this player */
        n = predict_action_player(ai, g, i, n, &mut leader[i as usize]);
    }

    /* Add inputs for amount behind VP leader */
    n = predict_action_leader(ai, g, who, n, &mut leader, LEADER_VP, 20);

    /* Check for third expansion */
    if exp_info(g).has_prestige {
        /* Add inputs for amount behind prestige leader */
        n = predict_action_leader(ai, g, who, n, &mut leader, LEADER_PRESTIGE, 5);
    }

    /* Add inputs for amount behind building leader */
    n = predict_action_leader(ai, g, who, n, &mut leader, LEADER_BUILT, 5);

    /* Add inputs for amount behind cards leader */
    n = predict_action_leader(ai, g, who, n, &mut leader, LEADER_CARDS, 10);

    /* Add inputs for amount behind goods leader */
    n = predict_action_leader(ai, g, who, n, &mut leader, LEADER_GOODS, 5);

    /* Set inputs for VP pool size */
    for i in 0..12 {
        ai.role.input_value[n as usize] = if g.vp_pool > i * g.num_players { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Clear max count of cards played */
    let mut max = 0;

    /* Loop over players */
    for i in 0..g.num_players {
        /* Count number of active cards */
        let count = count_player_area(g, i, WHERE_ACTIVE);

        /* Track most cards played */
        if count > max {
            max = count;
        }
    }

    /* Set inputs for cards played */
    for i in 0..12 {
        ai.role.input_value[n as usize] = if max > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Compute "clock" of time remaining from cards played */
    let mut clock = 12 - max;

    /* Check for VP pool depletion */
    if g.vp_pool / g.num_players < clock {
        /* Set clock to VPs left instead */
        clock = g.vp_pool / g.num_players;
    }

    /* Set inputs for time remaining */
    for i in 0..12 {
        ai.role.input_value[n as usize] = if clock > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Check for goals in expansion */
    if exp_info(g).has_goals {
        /* Set inputs for active goals */
        for i in 0..MAX_GOAL as usize {
            ai.role.input_value[n as usize] = if g.goal_active[i] != 0 { 1.0 } else { -1.0 };
            n += 1;
        }

        /* Set inputs for available goals */
        for i in 0..MAX_GOAL as usize {
            ai.role.input_value[n as usize] = if g.goal_avail[i] != 0 { 1.0 } else { -1.0 };
            n += 1;
        }
    }

    /* Loop over possible actions */
    for i in 0..ai.role.num_output as usize {
        let legal = if g.advanced != 0 {
            action_legal_adv(g, who, ai.adv_combo[i][0], ai.adv_combo[i][1])
        } else {
            action_legal(g, who, ai.role_out[i])
        };

        /* Check for illegal action */
        if legal == 0 {
            /* Disallow action */
            act_scores[i] = 0.0;
            sum += 1.0;
            continue;
        }

        /* Simulate game */
        let mut sim = simulate_game(g, sim_who);

        /* Clear all player actions */
        for j in 0..g.num_players as usize {
            sim.p[j].action[0] = -1;
            sim.p[j].action[1] = -1;
        }

        /* Clear selected phases */
        for j in 0..MAX_ACTION as usize {
            sim.action_selected[j] = 0;
        }

        /* Check for advanced game */
        if g.advanced != 0 {
            /* Set actions */
            sim.p[who as usize].action[0] = ai.adv_combo[i][0];
            sim.p[who as usize].action[1] = ai.adv_combo[i][1];
        } else {
            /* Set action */
            sim.p[who as usize].action[0] = ai.role_out[i];
        }

        /* Note actions */
        note_actions(&mut sim, ai);

        /* Complete turn with just this action */
        complete_turn(ai, &mut sim, COMPLETE_ROUND);

        /* Get score */
        act_scores[i] = eval_game(ai, &mut sim, who);

        /* Add to probability sum */
        sum += (20.0 * act_scores[i]).exp();
    }

    /* Loop over possible actions */
    for i in 0..ai.role.num_output as usize {
        /* Add input for raw action score */
        ai.role.input_value[n as usize] = (20.0 * act_scores[i]).exp() / sum;
        n += 1;
    }

    /* Sanity check role inputs */
    if n != ai.role.num_inputs {
        println!("Incorrect number of role inputs {} {}", n, ai.role.num_inputs);
        panic!("Incorrect number of role inputs {} {}", n, ai.role.num_inputs);
    }

    /* Compute role choice probabilities */
    ai.role.compute_net();

    /* Copy scores */
    for i in 0..ai.role.num_output as usize {
        prob[i] = ai.role.win_prob[i];
    }
}

/// ai.c:3118 (only compiled with DEBUG in C)
pub fn dump_game(ai: &mut Ai, g: &mut Game, sim: &mut Game) {
    score_game(sim, ai);

    for i in 0..g.num_players {
        println!("Player {}:", i);
        let active = count_player_area(sim, i, WHERE_ACTIVE);
        let hand = count_player_area(sim, i, WHERE_HAND);
        let goods = count_player_area(sim, i, WHERE_GOOD);
        let p = &sim.p[i as usize];
        println!(
            "{} cards active, {} cards seen, {} cards in hand, {} cards discarded, {} goods",
            active,
            p.drawn_round,
            hand + p.fake_hand - p.fake_discards,
            p.fake_discards,
            goods
        );
        println!(
            "{} VP, {} prestige, {} prestige action used",
            p.end_vp, p.prestige, p.prestige_action_used
        );
        println!("Skipped develop: {}, Skipped settle: {}", p.skip_develop, p.skip_settle);
        for j in 0..g.deck_size as usize {
            if sim.deck[j].owner as i32 == i
                && sim.deck[j].where_ as i32 == WHERE_ACTIVE
                && g.deck[j].where_ as i32 != WHERE_ACTIVE
            {
                println!("New active: {}", sim.deck[j].d().name);
            }
        }
    }
    println!("--");
}

/// C `cmp_sample_score` (ai.c:3172). Not used within this module (the
/// explore-sample code lives in choose_a.rs); kept for completeness.
#[allow(dead_code)]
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

/// C `cmp_place_score` (ai.c:3198). Not used within this module.
#[allow(dead_code)]
fn cmp_place_score(s1: &SampleScore, s2: &SampleScore) -> i32 {
    /* Compare scores */
    if s1.score > s2.score {
        return 1;
    }
    if s1.score < s2.score {
        return -1;
    }
    0
}

/// ai.c:3217
pub fn claim_card(ai: &mut Ai, g: &mut Game, who: i32, which: i32) -> i32 {
    let w = which as usize;

    /* Check for card already claimed by player */
    if g.deck[w].owner as i32 == who && g.deck[w].where_ as i32 == WHERE_HAND {
        /* Do nothing */
        return 0;
    }

    /* Check for card in use */
    if g.deck[w].owner != -1 {
        /* Get replacement card */
        let replace = first_draw(g, ai);

        /* Check for failure to draw */
        if replace == -1 {
            return 0;
        }

        /* Check for card used as good */
        if g.deck[w].where_ as i32 == WHERE_GOOD {
            /* Mark replacement with covered card */
            g.deck[replace as usize].covering = g.deck[w].covering;
        }

        /* Replace claimed card */
        let (owner, where_) = (g.deck[w].owner as i32, g.deck[w].where_ as i32);
        move_card(g, replace, owner, where_);
    }

    /* Put card in hand */
    move_card(g, which, who, WHERE_HAND);

    /* Assume old location was draw deck */
    move_start(g, which, -1, WHERE_DECK);

    /* Owner knows location of card */
    g.deck[w].misc &= !MISC_KNOWN_MASK;
    g.deck[w].misc |= 1 << who;

    /* Card moved */
    1
}

/// ai.c:3279
pub fn ai_sample_clear(ai: &mut Ai) {
    /* Clear Explore samples */
    for i in 0..MAX_EXPLORE_SAMPLE {
        /* Mark invalid */
        ai.explore_seen[i].valid = 0;
    }
}

/// C `cmp_quick_discard` (ai.c:256).
fn cmp_quick_discard(q: &QuickDiscard, r: &QuickDiscard) -> i32 {
    if r.score > q.score {
        1
    } else {
        -1
    }
}

/// ai.c:3299
pub fn ai_prepare_discard(ai: &mut Ai, g: &mut Game, who: i32) {
    let mut n: usize = 0;
    let wu = who as usize;

    /* Start at first card in hand */
    let mut x = g.p[wu].head[WHERE_HAND as usize];

    /* Loop over cards in hand */
    while x != -1 {
        /* Add card to list */
        ai.discard_list[wu][n].which = x;

        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Discard card */
        move_card(&mut sim, x, -1, WHERE_DISCARD);

        /* Evaluate game */
        ai.discard_list[wu][n].score = eval_game(ai, &mut sim, who);

        /* One more card in list */
        n += 1;

        x = g.deck[x as usize].next as i32;
    }

    /* Sort quick discard list */
    qsort(&mut ai.discard_list[wu][..n], |a, b| cmp_quick_discard(a, b));

    /* Add dummy entry to end */
    ai.discard_list[wu][n].which = -1;
}

/// ai.c:3340
pub fn fill_adv_combo(ai: &mut Ai) {
    let mut n: usize = 0;

    /* Loop over first actions */
    for a1 in ACT_EXPLORE_5_0..=ACT_PRODUCE {
        /* Skip second Develop/Settle */
        if a1 == ACT_DEVELOP2 || a1 == ACT_SETTLE2 {
            continue;
        }

        /* Loop over second actions */
        for a2 in (a1 + 1)..=ACT_PRODUCE {
            /* Skip illegal second actions */
            if a2 == ACT_DEVELOP2 && a1 != ACT_DEVELOP {
                continue;
            }
            if a2 == ACT_SETTLE2 && a1 != ACT_SETTLE {
                continue;
            }

            /* Add actions to table */
            ai.adv_combo[n][0] = a1;
            ai.adv_combo[n][1] = a2;
            n += 1;
        }
    }

    /* Add third expansion search actions to table */
    let a1 = ACT_SEARCH;

    /* Loop over second actions */
    for a2 in ACT_EXPLORE_5_0..=ACT_PRODUCE {
        /* Skip second Develop/Settle */
        if a2 == ACT_DEVELOP2 || a2 == ACT_SETTLE2 {
            continue;
        }

        /* Add actions to table */
        ai.adv_combo[n][0] = a1;
        ai.adv_combo[n][1] = a2;
        n += 1;
    }

    /* Loop over first actions */
    for a1 in ACT_EXPLORE_5_0..=ACT_PRODUCE {
        /* Skip second Develop/Settle */
        if a1 == ACT_DEVELOP2 || a1 == ACT_SETTLE2 {
            continue;
        }

        /* Loop over second actions */
        for a2 in (a1 + 1)..=ACT_PRODUCE {
            /* Skip illegal second actions */
            if a2 == ACT_DEVELOP2 && a1 != ACT_DEVELOP {
                continue;
            }
            if a2 == ACT_SETTLE2 && a1 != ACT_SETTLE {
                continue;
            }

            /* Add prestige actions to table */
            ai.adv_combo[n][0] = a1 | ACT_PRESTIGE;
            ai.adv_combo[n][1] = a2;
            n += 1;

            /* Add prestige actions to table */
            ai.adv_combo[n][0] = a1;
            ai.adv_combo[n][1] = a2 | ACT_PRESTIGE;
            n += 1;
        }
    }
}

/// C `cmp_action_prob` (ai.c:3422).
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

/// ai.c:3436
pub fn ai_choose_action_advanced_aux(ai: &mut Ai, g: &mut Game, who: i32, oa: i32, scores: &mut [f64], prob: f64, prob_used: f64, one: i32, force_act: i32) {
    let mut n: usize = 0;
    let mut action_order = [ActionProb::default(); ROLE_OUT_ADV_EXP3 as usize];

    /* Simulate game */
    let mut sim1 = simulate_game(g, who);

    /* Get opponent index */
    let opp = (who == 0) as i32;

    /* Clear selected actions */
    for act in 0..=ACT_PRODUCE as usize {
        sim1.action_selected[act] = 0;
    }

    /* Set opponent's actions */
    sim1.p[opp as usize].action[0] = ai.adv_combo[oa as usize][0];
    sim1.p[opp as usize].action[1] = ai.adv_combo[oa as usize][1];

    /* Loop over our choices for actions */
    for act in 0..ai.role.num_output as usize {
        /* Check for illegal action */
        if action_legal_adv(g, who, ai.adv_combo[act][0], ai.adv_combo[act][1]) == 0 {
            continue;
        }

        /* Check for selecting only second action */
        if one == 2 && ai.adv_combo[act][0] != force_act && ai.adv_combo[act][1] != force_act {
            continue;
        }

        /* Copy current score to action order table */
        action_order[n].prob = scores[act];
        action_order[n].choice = act as i32;
        n += 1;
    }

    /* Sort list of action choices */
    qsort(&mut action_order[..n], |a, b| cmp_action_prob(a, b));

    /* Loop over our choices for actions */
    for i in 0..n {
        /* Get action choice */
        let act = action_order[i].choice as usize;

        /* Check for enough choices checked */
        if (1.0 * i as f64 / n as f64) > (1.0 - prob_used) {
            continue;
        }

        /* Simulate game */
        let mut sim2 = simulate_game(&sim1, who);

        /* Set our actions */
        sim2.p[who as usize].action[0] = ai.adv_combo[act][0];
        sim2.p[who as usize].action[1] = ai.adv_combo[act][1];

        /* Note actions */
        note_actions(&mut sim2, ai);

        /* Start at beginning of turn */
        sim2.cur_action = ACT_ROUND_START;

        /* Complete turn */
        complete_turn(ai, &mut sim2, COMPLETE_ROUND);

        /* Evaluate state after turn */
        let score = eval_game(ai, &mut sim2, who);

        /* Add score to actions */
        scores[act] += score * prob;
    }
}

/// ai.c:3536
pub fn ai_choose_action_advanced(ai: &mut Ai, g: &mut Game, who: i32, action: &mut [i32], one: i32) {
    let mut scores = [0.0f64; ROLE_OUT_ADV_EXP3 as usize];
    let mut b_s: f64 = -1.0;
    let mut b_p: f64;
    let mut prob: f64;
    let mut act_scores = [0.0f64; ROLE_OUT_EXP3 as usize];
    let mut used: f64 = 0.0;
    let mut choice_prob = [0.0f64; ROLE_OUT_ADV_EXP3 as usize];
    let mut desired = [0.0f64; ROLE_OUT_ADV_EXP3 as usize];
    let mut sum: f64 = 0.0;
    let mut action_order = [ActionProb::default(); ROLE_OUT_ADV_EXP3 as usize];
    let mut b_a: i32 = -1;
    let mut b_i: i32;
    let mut n: usize = 0;

    /* Get opponent index */
    let opp = (who == 0) as i32;

    /* Predict opponent's actions */
    predict_action(ai, g, opp, &mut choice_prob, who);

    let num_output = ai.role.num_output as usize;

    /* Check for opponent's actions known */
    if one == 2 {
        for act in 0..num_output {
            if ai.adv_combo[act][0] == g.p[opp as usize].action[0]
                && ai.adv_combo[act][1] == g.p[opp as usize].action[1]
            {
                choice_prob[act] = 1.0;
            } else {
                choice_prob[act] = 0.0;
            }
        }
    }

    /* Loop over choices */
    for act in 0..num_output {
        /* Check for illegal action */
        if action_legal_adv(g, opp, ai.adv_combo[act][0], ai.adv_combo[act][1]) == 0 {
            continue;
        }

        /* Copy choice to action order table */
        action_order[n].prob = choice_prob[act];
        action_order[n].choice = act as i32;
        n += 1;

        /* Compute amount of probability space consumed */
        used += choice_prob[act];
    }

    /* Loop over actions */
    for act in 0..n {
        /* Normalize action probability */
        action_order[act].prob /= used;
    }

    /* Sort action order by probability */
    qsort(&mut action_order[..n], |a, b| cmp_action_prob(a, b));

    /* Clear scores array */
    for act in 0..num_output {
        scores[act] = 0.0;
    }

    /* Clear used */
    used = 0.0;

    /* Loop over opponent's actions */
    for act in 0..n {
        /* Compute probability of this combination */
        prob = action_order[act].prob;

        /* Get opponent action combination */
        let oa = action_order[act].choice;

        /* Check our action scores against this combo */
        let force_act = action[0];
        ai_choose_action_advanced_aux(ai, g, who, oa, &mut scores, prob, used, one, force_act);

        /* Track used amount of probability space */
        used += prob;

        /* Check for enough probability space searched */
        if used > 0.8 {
            break;
        }
    }

    /* Loop over our action choices */
    for act in 0..num_output {
        /* Check for better score */
        if scores[act] > b_s {
            b_s = scores[act];
            b_a = act as i32;
        }
    }

    /* Optional read-only copy of the scores (coach analysis) */
    if ai.capture_role_scores && used > 0.0 {
        ai.role_scores = if one == 1 {
            /* Single role: best combination that includes it */
            (0..ROLE_OUT_EXP3 as usize)
                .filter_map(|j| {
                    let r = ai.role_out[j];
                    (0..num_output)
                        .filter(|&i| scores[i] > 0.0 && (ai.adv_combo[i][0] == r || ai.adv_combo[i][1] == r))
                        .map(|i| scores[i] / used)
                        .fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))))
                        .map(|score| RoleScore { actions: [r, -1], score })
                })
                .collect()
        } else {
            (0..num_output)
                .filter(|&i| scores[i] > 0.0)
                .map(|i| RoleScore { actions: ai.adv_combo[i], score: scores[i] / used })
                .collect()
        };
    }

    /* Check for needing only one action so far */
    if one == 1 {
        /* Clear individual action scores */
        for i in 0..ROLE_OUT_EXP3 as usize {
            act_scores[i] = 0.0;
        }

        /* Loop over scores */
        for i in 0..num_output {
            /* Add score to individual actions */
            for j in 0..ROLE_OUT_EXP3 as usize {
                /* Check for match */
                if ai.role_out[j] == ai.adv_combo[i][0] || ai.role_out[j] == ai.adv_combo[i][1] {
                    act_scores[j] += scores[i];
                }
            }
        }

        /* Clear best score */
        b_s = -1.0;

        /* Loop over our action choices */
        for i in 0..ROLE_OUT_EXP3 as usize {
            if act_scores[i] > b_s {
                b_s = act_scores[i];
                b_a = ai.role_out[i];
            }
        }

        /* Set first action */
        action[0] = b_a;

        /* Done */
        return;
    }

    /* Set best actions */
    action[0] = ai.adv_combo[b_a as usize][0];
    action[1] = ai.adv_combo[b_a as usize][1];

    /* Predict our own actions */
    predict_action(ai, g, who, &mut desired, who);

    /* Track stats on predicted actions */
    ai.role_avg += desired[b_a as usize];

    /* Clear best score */
    b_p = -1.0;
    b_i = -1;

    /* Find most predicted action */
    for i in 0..num_output {
        if desired[i] > b_p {
            b_p = desired[i];
            b_i = i as i32;
        }
    }

    /* Check for chosen action matching prediction */
    if b_i == b_a {
        ai.role_hit += 1;
    } else {
        ai.role_miss += 1;
    }

    /* Check for failure to search */
    if b_s == 0.0 {
        panic!("Did not find any action choices!\n");
    }

    /* Compute probability sum */
    for i in 0..num_output {
        sum += (20.0 * (scores[i] / b_s)).exp();
    }

    /* Compute actual action probabilities */
    for i in 0..num_output {
        desired[i] = (20.0 * (scores[i] / b_s)).exp() / sum;
    }

    /* Train network */
    ai.role.train_net(1.0, &desired);

    /* Apply training */
    ai.role.apply_training();

    /* Clear placement cache */
    clear_opp_place_cache(ai);
}

/// C `cmp_opponent_act` (ai.c:3808). Used by `ai_choose_action` (choose_a.rs).
#[allow(dead_code)]
fn cmp_opponent_act(o1: &OpponentAct, o2: &OpponentAct) -> i32 {
    if o1.prob > o2.prob {
        -1
    } else {
        1
    }
}

/// ai.c:3823
pub fn ai_choose_action_combo(ai: &mut Ai, g: &mut Game, who: i32, current: i32, prob: f64, action_order: &mut [Vec<ActionProb>], acts: &mut [i32], threshold: f64) {
    /* No need to predict our own action choice */
    if current == who {
        /* Go to next */
        ai_choose_action_combo(ai, g, who, current + 1, prob, action_order, acts, threshold);

        /* Done */
        return;
    }

    /* Skip unlikely possibilities */
    if prob < threshold {
        return;
    }
    if prob == 0.0 {
        return;
    }

    /* Check for all other players chosen */
    if current == g.num_players {
        /* Check for full combo list */
        if ai.opponent_combo_len == ai.opponent_combo_size {
            /* Resize list */
            ai.opponent_combo_size += 100;
        }

        /* Make sure backing storage covers the C allocation */
        let idx = ai.opponent_combo_len as usize;
        let need = (ai.opponent_combo_size as usize).max(idx + 1);
        if ai.opponent_combos.len() < need {
            ai.opponent_combos.resize(need, OpponentAct::default());
        }

        /* Copy actions to combo list */
        for i in 0..g.num_players as usize {
            ai.opponent_combos[idx].act[i] = acts[i];
        }

        /* Copy probability */
        ai.opponent_combos[idx].prob = prob;
        ai.opponent_combo_len += 1;

        /* Done */
        return;
    }

    /* Loop over current player's choices */
    for i in 0..ai.role.num_output as usize {
        let ap = action_order[current as usize][i];

        /* Set player's action */
        acts[current as usize] = ai.role_out[ap.choice as usize];

        /* Try next player's actions */
        ai_choose_action_combo(ai, g, who, current + 1, prob * ap.prob, action_order, acts, threshold);
    }
}

/// ai.c:3892
pub fn ai_choose_action_aux(ai: &mut Ai, g: &mut Game, who: i32, acts: &mut [i32], prob: f64, prob_used: &mut f64, scores: &mut [f64]) -> i32 {
    let mut num = 0;
    let mut b_s: f64 = -1.0;

    /* Copy opponent actions */
    for i in 0..g.num_players {
        /* Skip ourself */
        if i == who {
            continue;
        }

        /* Copy actions */
        g.p[i as usize].action[0] = acts[i as usize];
        g.p[i as usize].action[1] = -1;
    }

    /* Loop over available actions */
    for i in 0..ai.role.num_output as usize {
        /* Track best score */
        if scores[i] > b_s {
            b_s = scores[i];
        }
    }

    /* Loop over available actions */
    for i in 0..ai.role.num_output as usize {
        /* Check for legal action */
        if action_legal(g, who, ai.role_out[i]) == 0 {
            continue;
        }

        /* Check for far-behind action score */
        if scores[i] < (0.3 + *prob_used) * b_s {
            continue;
        }

        /* Simulate game */
        let mut sim = simulate_game(g, who);

        /* Try this action */
        sim.p[who as usize].action[0] = ai.role_out[i];
        sim.p[who as usize].action[1] = -1;

        /* Note actions */
        note_actions(&mut sim, ai);

        /* Start at beginning of turn */
        sim.cur_action = ACT_ROUND_START;

        /* Complete turn */
        complete_turn(ai, &mut sim, COMPLETE_ROUND);

        /* Evaluate state after turn */
        let score = eval_game(ai, &mut sim, who);

        /* Add score to chosen action */
        scores[i] += score * prob;

        /* Count number of actions tried */
        num += 1;
    }

    /* Total amount of "probability space" covered */
    *prob_used += prob;

    /* Return whether multiple actions tried */
    (num > 1) as i32
}
