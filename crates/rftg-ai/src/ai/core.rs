//! Port of `ai.c` lines 1-1027.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// Try to load `net` from `name` in each configured directory, in order.
///
/// Returns `None` on success, or the last path tried on failure (C
/// `load_net` returning nonzero for both attempted paths).
fn load_net_dirs(net: &mut Net, dirs: &[std::path::PathBuf], name: &str) -> Option<String> {
    let mut last = name.to_string();
    for dir in dirs {
        let path = dir.join(name);
        if net.load_net(&path).is_ok() {
            return None;
        }
        last = path.display().to_string();
    }
    Some(last)
}

/// ai.c:100
pub fn ai_initialize(ai: &mut Ai, g: &mut Game, who: i32, factor: f64) {
    /* Remember learning rate factor */
    ai.factor = factor;

    /* Create table of advanced action combinations */
    fill_adv_combo(ai);

    /* Do nothing if correct networks already loaded */
    if ai.loaded_p == g.num_players && ai.loaded_e == g.expanded && ai.loaded_a == g.advanced {
        return;
    }

    /* Free old networks if some already loaded */
    if ai.loaded_p > 0 {
        ai.eval.free_net();
        ai.role.free_net();
    }

    /* Compute size and input names of networks */
    setup_nets(ai, g);

    /* Set learning rate */
    ai.eval.alpha = 0.0001 * factor;

    let suffix = if g.advanced != 0 { "a" } else { "" };

    /* Create evaluator filename */
    let fname = format!("rftg.eval.{}.{}{}.net", g.expanded, g.num_players, suffix);

    /* Attempt to load network weights from disk */
    let dirs = ai.config.dirs.clone();
    if let Some(path) = load_net_dirs(&mut ai.eval, &dirs, &fname) {
        /* Print warning */
        eprintln!("Warning: Couldn't open {}", path);

        /* Perform initial training on new network */
        initial_training(ai, g);
    }

    /* Set learning rate */
    ai.role.alpha = 0.0005 * factor;

    /* Create predictor filename */
    let fname = format!("rftg.role.{}.{}{}.net", g.expanded, g.num_players, suffix);

    /* Attempt to load network weights from disk */
    if let Some(path) = load_net_dirs(&mut ai.role, &dirs, &fname) {
        /* Print warning */
        eprintln!("Warning: Couldn't open {}", path);
    }

    /* Mark network as loaded */
    ai.loaded_p = g.num_players;
    ai.loaded_e = g.expanded;
    ai.loaded_a = g.advanced;
}

/// ai.c:189
pub fn ai_notify_rotation(ai: &mut Ai, g: &mut Game, who: i32) {}

/// ai.c:196
pub fn simulate_game(orig: &Game, who: i32) -> Game {
    /* Copy game */
    let mut sim = orig.sim_copy();

    /* Move choice log position to end */
    for i in 0..sim.num_players as usize {
        sim.p[i].choice_pos = sim.p[i].choice_size;
    }

    /* Check for first-level simulation */
    if sim.simulation == 0 {
        /* Set simulation flag */
        sim.simulation = 1;

        /* Lose real random seed */
        sim.random_seed = 1;

        /* Remember whose point-of-view to use */
        sim.sim_who = who;

        /* Action functions are implicitly the AI in simulations */
    }

    sim
}

/// ai.c:256
pub(crate) fn cmp_quick_discard(q: &QuickDiscard, r: &QuickDiscard) -> i32 {
    if r.score > q.score {
        1
    } else {
        -1
    }
}

/// ai.c:271
pub fn ai_quick_discard(ai: &mut Ai, g: &mut Game, who: i32, amt: i32) {
    let mut n = 0;
    let mut i = 0usize;

    /* Loop until discards are satisfied */
    while n < amt {
        /* Get card */
        let x = ai.discard_list[who as usize][i].which;
        i += 1;

        /* XXX Check for running off end of list */
        if x < 0 {
            break;
        }

        /* Check for no longer in hand */
        if g.deck[x as usize].owner != who || g.deck[x as usize].where_ != WHERE_HAND {
            continue;
        }

        /* Discard */
        move_card(g, x, -1, WHERE_DISCARD);

        /* Count cards discarded */
        n += 1;

        /* Reduce fake discards */
        g.p[who as usize].fake_discards -= 1;
    }
}

/// ai.c:309
pub fn complete_turn(ai: &mut Ai, g: &mut Game, partial: i32) {
    /* Ensure game is simulated */
    if g.simulation == 0 {
        panic!("complete_turn() called with real game!\n");
    }

    /* Do nothing in aborted games */
    if g.game_over != 0 {
        return;
    }

    /* Finish current phase */
    let mut i = g.turn + 1;
    while i < g.num_players {
        /* Set turn */
        g.turn = i;

        /* Check for consume phase */
        if g.cur_action == ACT_CONSUME_TRADE {
            /* Check for consume-trade chosen */
            if player_chose(g, i, ACT_CONSUME_TRADE) != 0 {
                /* Trade a good */
                trade_action(g, ai, i, 0, 1);
            }

            /* Use consume powers until none are available */
            while consume_action(g, ai, i) != 0 {}
        }

        /* Check for produce phase */
        if g.cur_action == ACT_PRODUCE {
            /* Use produce phase powers */
            while produce_action(g, ai, i) != 0 {}
        }

        i += 1;
    }

    /* Resolve any pending takeovers */
    if g.cur_action == ACT_SETTLE || g.cur_action == ACT_SETTLE2 {
        resolve_takeovers(g, ai);
    }

    /* Use final produce powers */
    if g.cur_action == ACT_PRODUCE {
        phase_produce_end(g, ai);
    }

    /* Clear temp flags from just-finished phase */
    clear_temp(g);

    /* Check goals from just-finished phase */
    check_goals(g, ai);

    /* Check prestige from just-finished phase */
    check_prestige(g);

    /* Loop over remaining phases */
    let mut i = g.cur_action + 1;
    while i <= ACT_PRODUCE {
        /* Check for stop after develop/settle */
        if partial == COMPLETE_DEVSET && i >= ACT_CONSUME_TRADE {
            break;
        }

        /* Check for only completing one phase */
        if partial == COMPLETE_CHECK {
            break;
        }

        /* Set game phase */
        g.cur_action = i;

        /* Skip unselected actions. (C reads action_selected[-1] when called
         * at game start; no phase matches -1, so skipping is equivalent.) */
        if i < 0 || g.action_selected[i as usize] == 0 {
            i += 1;
            continue;
        }

        /* Handle phase */
        match i {
            ACT_SEARCH => phase_search(g, ai),
            ACT_EXPLORE_5_0 => phase_explore(g, ai),
            ACT_DEVELOP | ACT_DEVELOP2 => phase_develop(g, ai),
            ACT_SETTLE | ACT_SETTLE2 => phase_settle(g, ai),
            ACT_CONSUME_TRADE => phase_consume(g, ai),
            ACT_PRODUCE => phase_produce(g, ai),
            _ => {}
        }

        i += 1;
    }

    /* End of round */
    g.cur_action = ACT_ROUND_END;

    /* Handle discard phase */
    if partial == COMPLETE_ROUND {
        phase_discard(g, ai);
    }

    /* Check intermediate goals */
    if partial == COMPLETE_ROUND {
        check_goals(g, ai);
    }

    /* Check for game end */
    if g.vp_pool <= 0 {
        g.game_over = 1;
    }

    /* Check for full table */
    for i in 0..g.num_players {
        /* Assume player needs 12 cards to end game */
        let mut target = 12;

        /* Check for "game ends at 14" flag */
        if count_active_flags(g, i, FLAG_GAME_END_14) != 0 {
            target = 14;
        }

        /* Check for enough cards */
        if count_player_area(g, i, WHERE_ACTIVE) >= target {
            g.game_over = 1;
        }

        /* Check for enough prestige to end game */
        if g.p[i as usize].prestige >= 15 {
            g.game_over = 1;
        }
    }

    /* Handle beginning of next round if possible */
    if g.game_over == 0 && partial == COMPLETE_ROUND {
        /* Award prestige bonuses */
        start_prestige(g, ai);

        let sim_who = g.sim_who;

        /* Count cards still believed to be in hand */
        let target = count_player_area(g, sim_who, WHERE_HAND);

        /* Check for cards discarded */
        let low_hand = g.p[sim_who as usize].low_hand;
        if low_hand < target {
            /* Discard cards to make up difference */
            ai_quick_discard(ai, g, sim_who, target - low_hand);
        }
    }
}

/// ai.c:467
pub fn consume_vp(o: &Power) -> i32 {
    /* Get VP worth of power */
    let mut vp = o.value;

    /* Assume 1 good consumed */
    let mut cost = 1;

    /* Check for consume two */
    if o.code & P4_CONSUME_TWO != 0 {
        cost = 2;
    }

    /* Check for consume three */
    if o.code & P4_CONSUME_3_DIFF != 0 {
        cost = 3;
    }

    /* Check for consume all remaining */
    if o.code & P4_CONSUME_ALL != 0 {
        vp = 2;
        cost = 3;
    }

    /* Compute basic score */
    let mut score = vp * 100 / cost;

    /* Slightly penalize generic consume powers */
    if o.code & P4_CONSUME_ANY != 0 {
        score -= 1;
    }

    score
}

/// ai.c:507
fn cmp_consume(w: &PowerWhere, x: &PowerWhere) -> i32 {
    consume_vp(&x.o) - consume_vp(&w.o)
}

/// ai.c:531
pub fn consume_ability(ai: &mut Ai, g: &mut Game, who: i32, produce: i32) -> i32 {
    let mut w_list = [PowerWhere::default(); 100];
    let mut n = 0usize;
    let mut consume_goods = [0i32; MAX_GOOD as usize];
    let mut produce_goods = [0i32; MAX_GOOD as usize];
    let mut windfall_world = [0i32; MAX_GOOD as usize];
    let mut windfall_power = [0i32; MAX_GOOD as usize];
    let mut count = 0i32;
    let w = who as usize;

    /* Count hand size */
    let mut hand_size =
        count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards;

    /* Remember available prestige */
    let mut prestige_avail = g.p[w].prestige;

    /* Start at player's first active card */
    let mut x = g.p[w].head[WHERE_ACTIVE as usize];

    /* Loop over active cards */
    while x != -1 {
        let c = g.deck[x as usize];
        let d = g.d(x);

        /* Check for windfall world */
        if d.flags & FLAG_WINDFALL != 0 {
            windfall_world[d.good_type as usize] += 1;
        }

        /* Check for goods on world */
        if produce == 0 && c.num_goods != 0 {
            produce_goods[d.good_type as usize] += c.num_goods;
        }

        /* Loop over powers on card */
        for i in 0..d.powers.len() {
            let o = d.powers[i];

            /* Check for Consume power */
            if o.phase == PHASE_CONSUME {
                /* Check for free VP */
                if o.code & P4_VP != 0 {
                    count += o.value;
                    continue;
                }

                /* Skip powers that don't give VP */
                if o.code & P4_GET_VP == 0 {
                    continue;
                }

                /* Check for powers that don't consume goods */
                if o.code & (P4_DISCARD_HAND | P4_CONSUME_PRESTIGE) != 0 {
                    /* Skip if not checking immediate */
                    if produce == 0 {
                        continue;
                    }

                    /* Check for discarding from hand */
                    if o.code & P4_DISCARD_HAND != 0 {
                        if hand_size >= o.times {
                            count += o.times;
                            hand_size -= o.times;
                        }
                    }

                    /* Check for consuming prestige */
                    if o.code & P4_CONSUME_PRESTIGE != 0 {
                        if prestige_avail != 0 {
                            count += o.value;
                            prestige_avail -= 1;
                        }
                    }

                    continue;
                }

                /* Assume one good consumed */
                let mut cost = 1;

                /* Check for two */
                if o.code & P4_CONSUME_TWO != 0 {
                    cost = 2;
                }

                /* Add power to list */
                w_list[n].c_idx = x;
                w_list[n].o_idx = i as i32;
                w_list[n].o = o;
                n += 1;

                /* Check for specific type required */
                if o.code & P4_CONSUME_NOVELTY != 0 {
                    consume_goods[GOOD_NOVELTY as usize] += cost;
                }
                if o.code & P4_CONSUME_RARE != 0 {
                    consume_goods[GOOD_RARE as usize] += cost;
                }
                if o.code & P4_CONSUME_GENE != 0 {
                    consume_goods[GOOD_GENE as usize] += cost;
                }
                if o.code & P4_CONSUME_ALIEN != 0 {
                    consume_goods[GOOD_ALIEN as usize] += cost;
                }

                /* Check for multiple types consumed */
                if o.code & (P4_CONSUME_3_DIFF | P4_CONSUME_N_DIFF) != 0 {
                    consume_goods[GOOD_NOVELTY as usize] += 1;
                    consume_goods[GOOD_RARE as usize] += 1;
                    consume_goods[GOOD_GENE as usize] += 1;
                    consume_goods[GOOD_ALIEN as usize] += 1;
                }
            }

            /* Skip produce powers if just checking goods */
            if produce == 0 {
                continue;
            }

            /* Check for Produce power */
            if o.phase == PHASE_PRODUCE {
                /* Check for basic produce power */
                if o.code & P5_PRODUCE != 0 {
                    produce_goods[d.good_type as usize] += 1;
                    continue;
                }

                /* Skip powers that require discarding */
                if o.code & P5_DISCARD != 0 {
                    continue;
                }

                /* Check for windfall production powers */
                if o.code & P5_WINDFALL_ANY != 0 {
                    windfall_power[GOOD_ANY as usize] += 1;
                }
                if o.code & P5_WINDFALL_NOVELTY != 0 {
                    windfall_power[GOOD_NOVELTY as usize] += 1;
                }
                if o.code & P5_WINDFALL_RARE != 0 {
                    windfall_power[GOOD_RARE as usize] += 1;
                }
                if o.code & P5_WINDFALL_GENE != 0 {
                    windfall_power[GOOD_GENE as usize] += 1;
                }
                if o.code & P5_WINDFALL_ALIEN != 0 {
                    windfall_power[GOOD_ALIEN as usize] += 1;
                }
            }
        }

        x = g.deck[x as usize].next;
    }

    /* Assume produce phase bonus is used */
    if produce != 0 {
        windfall_power[GOOD_ANY as usize] += 1;
    }

    /* Convert windfall powers to good production */
    for i in GOOD_ANY as usize..=GOOD_ALIEN as usize {
        if windfall_world[i] == 0 {
            continue;
        }
        if windfall_power[i] == 0 {
            continue;
        }

        if windfall_power[i] > windfall_world[i] {
            /* Convert all windfall worlds to production */
            produce_goods[i] += windfall_world[i];
            windfall_power[i] -= windfall_world[i];
            windfall_world[i] = 0;
        } else {
            /* Convert all windfall powers to production */
            produce_goods[i] += windfall_power[i];
            windfall_world[i] -= windfall_power[i];
            windfall_power[i] = 0;
        }
    }

    let any = GOOD_ANY as usize;

    /* Run loop at least once */
    let mut progress = 1;

    /* Convert "any" windfall production to normal */
    while windfall_power[any] > 0 && progress != 0 {
        progress = 0;

        for i in GOOD_NOVELTY as usize..=GOOD_ALIEN as usize {
            if windfall_world[i] == 0 {
                continue;
            }

            /* Check for no more worlds of this type needed */
            if consume_goods[i] <= produce_goods[i] {
                continue;
            }

            windfall_power[any] -= 1;
            produce_goods[i] += 1;
            windfall_world[i] -= 1;

            progress = 1;
            break;
        }
    }

    /* Run loop at least once */
    progress = 1;

    /* Convert "any" windfall production to normal */
    while windfall_power[any] > 0 && progress != 0 {
        progress = 0;

        for i in GOOD_NOVELTY as usize..=GOOD_ALIEN as usize {
            if windfall_world[i] == 0 {
                continue;
            }

            windfall_power[any] -= 1;
            produce_goods[i] += 1;
            windfall_world[i] -= 1;

            progress = 1;
            break;
        }
    }

    /* Sort consume powers by score */
    qsort(&mut w_list[..n], |a, b| cmp_consume(a, b));

    let nov = GOOD_NOVELTY;
    let ali = GOOD_ALIEN;

    /* Loop over consume powers, best first */
    for i in 0..n {
        let o = w_list[i].o;

        /* Loop over power a number of times */
        for j in 0..o.times {
            /* Assume one good consumed */
            let mut cost = 1;

            if o.code & P4_CONSUME_TWO != 0 {
                cost = 2;
            }

            /* No good type */
            let mut good = 0i32;

            if o.code & P4_CONSUME_NOVELTY != 0 {
                good = GOOD_NOVELTY;
            }
            if o.code & P4_CONSUME_RARE != 0 {
                good = GOOD_RARE;
            }
            if o.code & P4_CONSUME_GENE != 0 {
                good = GOOD_GENE;
            }
            if o.code & P4_CONSUME_ALIEN != 0 {
                good = GOOD_ALIEN;
            }

            /* Check for goods available */
            if good != 0 && produce_goods[good as usize] >= cost {
                count += o.value;
                produce_goods[good as usize] -= cost;
                consume_goods[good as usize] -= cost;
                continue;
            }

            /* Check for insufficient goods */
            if good != 0 {
                break;
            }

            /* Assume no goods or good types */
            let mut total_goods = 0;
            let mut good_types = 0;

            for k in nov..=ali {
                total_goods += produce_goods[k as usize];
                if produce_goods[k as usize] != 0 {
                    good_types += 1;
                }
            }

            /* Check for consume any goods */
            if o.code & P4_CONSUME_ANY != 0 {
                /* Check for insufficient goods */
                if total_goods < cost {
                    break;
                }

                /* Loop over types (k-- rechecks the same type) */
                let mut k = nov;
                while k <= ali {
                    if produce_goods[k as usize] == 0 {
                        k += 1;
                        continue;
                    }
                    if consume_goods[k as usize] != 0 {
                        k += 1;
                        continue;
                    }

                    produce_goods[k as usize] -= 1;
                    cost -= 1;

                    if cost == 0 {
                        break;
                    }

                    /* Recheck this type (k--; k++) */
                }

                let mut k = nov;
                while k <= ali {
                    if cost == 0 {
                        break;
                    }

                    if produce_goods[k as usize] == 0 {
                        k += 1;
                        continue;
                    }

                    produce_goods[k as usize] -= 1;
                    cost -= 1;

                    if cost == 0 {
                        break;
                    }

                    /* Recheck this type (k--; k++) */
                }

                /* Award VPs */
                count += o.value;
            }

            /* Check for consume 3 different types */
            if o.code & P4_CONSUME_3_DIFF != 0 {
                if good_types < 3 {
                    break;
                }

                cost = 3;

                for k in nov..=ali {
                    if produce_goods[k as usize] == 0 {
                        continue;
                    }

                    produce_goods[k as usize] -= 1;
                    cost -= 1;

                    if cost == 0 {
                        break;
                    }
                }

                count += o.value;
            }

            /* Check for consume all different types */
            if o.code & P4_CONSUME_N_DIFF != 0 {
                for k in nov..=ali {
                    if produce_goods[k as usize] == 0 {
                        continue;
                    }

                    count += o.value;
                    produce_goods[k as usize] -= 1;
                }
            }

            /* Check for consume all remaining goods */
            if o.code & P4_CONSUME_ALL != 0 {
                if total_goods < 2 {
                    break;
                }

                count += total_goods - 1;
            }
        }
    }

    /* Return count of VP earned */
    count
}
