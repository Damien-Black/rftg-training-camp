//! Port of `engine.c` lines 3592-5781.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// The C pattern
/// `((code & P3_NOVELTY) && good == GOOD_NOVELTY) || ... (ALIEN)`.
#[inline]
fn good_specific_match(code: u64, good: i32) -> bool {
    ((code & P3_NOVELTY) != 0 && good == GOOD_NOVELTY)
        || ((code & P3_RARE) != 0 && good == GOOD_RARE)
        || ((code & P3_GENE) != 0 && good == GOOD_GENE)
        || ((code & P3_ALIEN) != 0 && good == GOOD_ALIEN)
}

/// The C pattern
/// `((code & P3_NOVELTY) && good != GOOD_NOVELTY) || ... (ALIEN)`.
#[inline]
fn good_specific_mismatch(code: u64, good: i32) -> bool {
    ((code & P3_NOVELTY) != 0 && good != GOOD_NOVELTY)
        || ((code & P3_RARE) != 0 && good != GOOD_RARE)
        || ((code & P3_GENE) != 0 && good != GOOD_GENE)
        || ((code & P3_ALIEN) != 0 && good != GOOD_ALIEN)
}

/// engine.c:3592
pub fn strength_against(g: &mut Game, who: i32, world: i32, attack: i32, defend: i32) -> i32 {
    let w = who as usize;
    let mut w_list = power_buf();

    // Get card pointer
    let mut c_idx = world;

    // Get world's good type
    let good = g.d(c_idx).good_type;

    // Get Settle phase powers
    let n = get_powers(g, who, PHASE_SETTLE, &mut w_list);

    // Count non-specific military
    let mut military = total_military(g, who);

    for i in 0..n as usize {
        let o = w_list[i].o;

        // Check for specific extra military
        if o.code & P3_EXTRA_MILITARY != 0 {
            // Check for specific good required
            if good_specific_match(o.code, good) {
                military += o.value;
                continue;
            }

            // Check for against rebels
            if (o.code & P3_AGAINST_REBEL) != 0 && (g.d(c_idx).flags & FLAG_REBEL) != 0 {
                military += o.value;
                continue;
            }

            // Check for against xeno
            if (o.code & P3_XENO) != 0 && (g.d(c_idx).flags & FLAG_XENO) != 0 {
                // If power requires payment, skip power
                if o.code & P3_CONSUME_ALIEN != 0 {
                    continue;
                }

                if o.code & P3_PER_PEACEFUL != 0 {
                    military += count_active_flags(g, who, FLAG_PEACEFUL);
                } else {
                    military += o.value;
                }
                continue;
            }
        }

        // Check for takeover defense
        if defend != 0 && (o.code & P3_TAKEOVER_DEFENSE) != 0 {
            military += count_active_flags(g, who, FLAG_MILITARY);
            military += count_active_flags(g, who, FLAG_REBEL | FLAG_MILITARY);
        }
    }

    // Check for attack used
    if attack >= 0 {
        // Get attack card (C reassigns c_ptr here; it is used below too)
        c_idx = attack;

        let d = g.d(c_idx);
        for i in 0..d.powers.len() {
            let o = d.powers[i];

            if o.phase != PHASE_SETTLE {
                continue;
            }

            if o.code & P3_TAKEOVER_IMPERIUM != 0 {
                military += o.value * count_active_flags(g, who, FLAG_REBEL | FLAG_MILITARY);
            }
        }
    }

    // Check for defense
    if defend != 0 {
        military += g.d(c_idx).cost;
    }

    // Add in bonus temporary military strength
    military += g.p[w].bonus_military;

    // Add in bonus temporary military strength against Xeno
    if g.d(c_idx).flags & FLAG_XENO != 0 {
        military += g.p[w].bonus_military_xeno;
    }

    military
}

/// engine.c:3730
pub fn strength_first(g: &mut Game, who: i32, w1: i32, w2: i32) -> i32 {
    let mut w_list = power_buf();
    let mut military = 0;

    let d1 = g.d(w1);
    let d2 = g.d(w2);

    // Check for differing good types
    let good = if d1.good_type != d2.good_type { d1.good_type } else { 0 };

    let n = get_powers(g, who, PHASE_SETTLE, &mut w_list);

    for i in 0..n as usize {
        let o = w_list[i].o;

        if o.code & P3_EXTRA_MILITARY != 0 {
            if good_specific_match(o.code, good) {
                military += o.value;
                continue;
            }

            if (o.code & P3_AGAINST_REBEL) != 0
                && (d1.flags & FLAG_REBEL) != 0
                && (d2.flags & FLAG_REBEL) == 0
            {
                military += o.value;
                continue;
            }
        }
    }

    military
}

/// engine.c:3796
pub fn settle_legal(g: &mut Game, who: i32, world: i32, mil_bonus: i32, mil_only: i32, peace_zero: i32, takeover: i32) -> i32 {
    let w = who as usize;
    let mut w_list = power_buf();
    let mut novelty_used = 0;
    let mut rare_used = 0;
    let mut gene_used = 0;
    let mut alien_used = 0;

    let d = g.d(world);

    let n = get_powers(g, who, PHASE_SETTLE, &mut w_list);

    // Get initial cost/defense
    let mut cost = d.cost;
    let mut defense = d.cost;

    // Check for military world
    let conquer = d.flags & FLAG_MILITARY != 0;

    // Get good type of world
    let good = d.good_type;

    // Check for Xeno world
    let xeno_world = d.flags & FLAG_XENO != 0;

    // Start with basic military strength
    let mut military = total_military(g, who);

    let mut pay_military = 0;
    let mut pay_cost = 0;
    let mut pay_discount = 0;
    let mut conquer_peaceful = 0;
    let mut conquer_bonus = 0;
    let mut hand_military = 0;

    // Compute effective hand size (minus one for card played)
    let mut hand_size = count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards - 1;

    // We don't play a card from hand for takeovers
    if takeover != 0 {
        hand_size += 1;
    }

    // No card is legal if we have none
    if takeover == 0 && hand_size < 0 {
        return 0;
    }

    // Check for prestige settle
    if player_chose(g, who, ACT_PRESTIGE | g.cur_action) != 0 {
        cost -= 3;
    }

    for i in 0..n as usize {
        let o = w_list[i].o;

        // Check for reduce cost power
        if o.code & P3_REDUCE != 0 {
            if good_specific_mismatch(o.code, good) {
                continue;
            }

            // Check for consumption required
            if o.code & P3_CONSUME_GENE != 0 {
                gene_used += 1;

                if count_goods(g, who, GOOD_GENE) < gene_used {
                    continue;
                }
            }

            cost -= o.value;
        }

        // Check for reduce cost to zero
        if o.code & P3_REDUCE_ZERO != 0 {
            if good == GOOD_ALIEN {
                continue;
            }
            cost = 0;
        }

        // Check for extra military
        if o.code & P3_EXTRA_MILITARY != 0 {
            // Skip powers taken into account in total_military
            if o.code & P3_CONDITIONAL_MILITARY == 0 {
                continue;
            }

            if good_specific_mismatch(o.code, good) {
                continue;
            }

            if (o.code & P3_AGAINST_REBEL) != 0 && (d.flags & FLAG_REBEL) == 0 {
                continue;
            }

            if (o.code & P3_XENO) != 0 && !xeno_world {
                continue;
            }

            if o.code & P3_CONSUME_NOVELTY != 0 {
                if count_goods(g, who, GOOD_NOVELTY) > novelty_used {
                    novelty_used += 1;
                } else {
                    continue;
                }
            }

            if o.code & P3_CONSUME_RARE != 0 {
                if count_goods(g, who, GOOD_RARE) > rare_used {
                    rare_used += 1;
                } else {
                    continue;
                }
            }

            if o.code & P3_CONSUME_ALIEN != 0 {
                if count_goods(g, who, GOOD_ALIEN) > alien_used {
                    alien_used += 1;
                } else {
                    continue;
                }
            }

            if (o.code & P3_CONSUME_PRESTIGE) != 0 && g.p[w].prestige == 0 {
                continue;
            }

            if o.code & P3_PER_PEACEFUL != 0 {
                military += count_active_flags(g, who, FLAG_PEACEFUL);
            } else {
                military += o.value;
            }
            continue;
        }

        // Check for able to pay for military worlds, only for non Xeno world
        if !xeno_world && (o.code & P3_PAY_MILITARY) != 0 {
            if o.code & P3_ALIEN != 0 {
                if good != GOOD_ALIEN {
                    continue;
                }
            } else if good == GOOD_ALIEN {
                continue;
            }

            if (o.code & P3_AGAINST_REBEL) != 0 && (d.flags & FLAG_REBEL) == 0 {
                continue;
            }

            if (o.code & P3_AGAINST_CHROMO) != 0 && (d.flags & FLAG_CHROMO) == 0 {
                continue;
            }

            pay_military = 1;

            if o.value > pay_cost {
                pay_cost = o.value;
            }
        }

        // Check for discount when using pay for military
        if o.code & P3_PAY_DISCOUNT != 0 {
            pay_discount += o.value;
        }

        // Check for ability to use cards from hand for military
        if o.code & P3_MILITARY_HAND != 0 {
            hand_military += o.value;

            if hand_military > hand_size {
                hand_military = hand_size;
            }
        }

        // Check for ability to conquer peaceful world
        if o.code & P3_CONQUER_SETTLE != 0 {
            conquer_peaceful = 1;

            if o.value > conquer_bonus {
                conquer_bonus = o.value;
            }
        }
    }

    // Check for peaceful only worlds at zero cost
    if peace_zero != 0 {
        if !conquer {
            return 1;
        }
        return pay_military;
    }

    // Apply bonus military accrued earlier in the phase
    military += g.p[w].bonus_military;

    // Apply bonus military against Xeno accrued earlier in the phase
    if xeno_world {
        military += g.p[w].bonus_military_xeno;
    }

    // Apply bonus military, if any
    military += mil_bonus;

    // Compute owner's military strength for defense on takeovers
    if takeover != 0 {
        let owner = g.deck[world as usize].owner as i32;
        defense = strength_against(g, owner, world, -1, 1);
    }

    // Check for military world and sufficient strength
    if conquer && military + hand_military >= defense {
        return 1;
    }

    // Check for peaceful world and ability to conquer
    if !conquer && conquer_peaceful != 0 && military + hand_military + conquer_bonus >= defense {
        return 1;
    }

    // Takeovers must be military
    if takeover != 0 {
        return 0;
    }

    // When checking for military worlds only, cannot pay instead
    if mil_only != 0 {
        pay_military = 0;
    }

    // Check for military and inability to pay
    if conquer && pay_military == 0 {
        return 0;
    }

    // Paying for military world may grant discount
    if conquer && pay_military != 0 {
        cost -= pay_cost + pay_discount;
    }

    // Cannot pay for worlds when only military worlds available
    if mil_only != 0 {
        return 0;
    }

    // Check for sufficient cards
    if hand_size >= cost {
        return 1;
    }

    0
}

/// engine.c:4166
pub fn settle_needed(g: &mut Game, who: i32, which: i32, special: &mut [i32], num_special: i32, mil_only: i32, mil_bonus: i32) -> i32 {
    let w = who as usize;
    let mut w_list = power_buf();
    let mut pay_military = 0;
    let mut hand_military = 0;
    let mut conquer_peaceful = 0;
    let mut discard_zero = 0;
    let mut consume_reduce = 0;
    let mut consume_military = 0;
    let mut goods_needed = [0i32; MAX_GOOD as usize];

    let t = g.d(which);

    // Check for takeover attempt
    let takeover = g.deck[which as usize].owner as i32 != who;

    let mut cost = t.cost;
    let good = t.good_type;
    let mut conquer = t.flags & FLAG_MILITARY != 0;

    // Count basic military strength
    let mut military = total_military(g, who);

    // Add bonuses from earlier in the phase
    military += g.p[w].bonus_military + mil_bonus;

    // Add Xeno specific bonuses from earlier in the phase
    if t.flags & FLAG_XENO != 0 {
        military += g.p[w].bonus_military_xeno;
    }

    // Reduce cost by bonus reductions from earlier in the phase
    cost -= g.p[w].bonus_reduce;

    let n = get_powers(g, who, PHASE_SETTLE, &mut w_list);

    // Loop over special cards used
    for i in 0..num_special as usize {
        let cd = g.d(special[i]);

        for j in 0..cd.powers.len() {
            let o = cd.powers[j];

            if o.phase != PHASE_SETTLE {
                continue;
            }

            // Check for pay for military ability
            if o.code & P3_PAY_MILITARY != 0 {
                if pay_military != 0 {
                    return -1;
                }
                if t.flags & FLAG_XENO != 0 {
                    return -1;
                }
                if (o.code & P3_ALIEN) != 0 && good != GOOD_ALIEN {
                    return -1;
                }
                if (o.code & P3_ALIEN) == 0 && good == GOOD_ALIEN {
                    return -1;
                }
                if (o.code & P3_AGAINST_CHROMO) != 0 && (t.flags & FLAG_CHROMO) == 0 {
                    return -1;
                }
                if (o.code & P3_AGAINST_REBEL) != 0 && (t.flags & FLAG_REBEL) == 0 {
                    return -1;
                }

                pay_military = 1;
                cost -= o.value;
                if cost < 0 {
                    cost = 0;
                }
            }

            // Check for discard to use power
            if o.code & P3_DISCARD != 0 {
                if o.code & P3_REDUCE_ZERO != 0 {
                    discard_zero = 1;
                    if good != GOOD_ALIEN {
                        cost = 0;
                    }
                }

                if o.code & P3_EXTRA_MILITARY != 0 {
                    military += o.value;
                }

                if o.code & P3_CONQUER_SETTLE != 0 {
                    military += o.value;
                    conquer = true;
                    conquer_peaceful = 1;
                }

                // Use no more powers
                break;
            }

            // Check for hand cards for military
            if o.code & P3_MILITARY_HAND != 0 {
                hand_military += o.value;
            }

            // Check for consume to reduce cost
            if o.code & P3_CONSUME_GENE != 0 {
                consume_reduce += 1;
                cost -= o.value;
                if cost < 0 {
                    cost = 0;
                }
                goods_needed[GOOD_GENE as usize] += 1;
            }

            // Check for consume to increase military
            if o.code & P3_CONSUME_NOVELTY != 0 {
                consume_military += 1;
                military += o.value;
                goods_needed[GOOD_NOVELTY as usize] += 1;
            }

            if o.code & P3_CONSUME_RARE != 0 {
                consume_military += 1;
                military += o.value;
                goods_needed[GOOD_RARE as usize] += 1;
            }

            if o.code & P3_CONSUME_ALIEN != 0 {
                consume_military += 1;

                if o.code & P3_XENO != 0 {
                    if t.flags & FLAG_XENO != 0 {
                        military += o.value;
                    }
                } else {
                    military += o.value;
                }

                goods_needed[GOOD_ALIEN as usize] += 1;
            }

            if o.code & P3_CONSUME_PRESTIGE != 0 {
                military += o.value;
            }
        }
    }

    // Check for using military from hand
    if hand_military > 0 {
        if pay_military != 0 {
            return -1;
        }
        if !conquer && conquer_peaceful == 0 {
            return -1;
        }
    }

    if mil_only != 0 && conquer_peaceful == 0 && !conquer {
        return -1;
    }

    if takeover && conquer_peaceful == 0 && !conquer {
        return -1;
    }

    if conquer_peaceful != 0 && pay_military != 0 {
        return -1;
    }

    if discard_zero != 0 && conquer && pay_military == 0 {
        return -1;
    }

    // Check for sufficient goods
    for i in GOOD_NOVELTY..=GOOD_ALIEN {
        if goods_needed[i as usize] == 0 {
            continue;
        }
        if count_goods(g, who, i) < goods_needed[i as usize] {
            return -1;
        }
    }

    // Check for prestige settle
    if player_chose(g, who, ACT_PRESTIGE | g.cur_action) != 0 {
        cost -= 3;
    }

    for i in 0..n as usize {
        let o = w_list[i].o;

        // Check for reduce cost power
        if o.code & P3_REDUCE != 0 {
            if good_specific_mismatch(o.code, good) {
                continue;
            }
            if o.code & P3_CONSUME_GENE != 0 {
                continue;
            }
            cost -= o.value;
        }

        // Check for extra military
        if o.code & P3_EXTRA_MILITARY != 0 {
            if o.code & P3_CONDITIONAL_MILITARY == 0 {
                continue;
            }
            if o.code & P3_CONSUME_NOVELTY != 0 {
                continue;
            }
            if o.code & P3_CONSUME_RARE != 0 {
                continue;
            }
            if o.code & P3_CONSUME_ALIEN != 0 {
                continue;
            }
            if o.code & P3_CONSUME_PRESTIGE != 0 {
                continue;
            }
            if o.code & P3_DISCARD != 0 {
                continue;
            }
            if good_specific_mismatch(o.code, good) {
                continue;
            }
            if (o.code & P3_AGAINST_REBEL) != 0 && (t.flags & FLAG_REBEL) == 0 {
                continue;
            }
            if (o.code & P3_XENO) != 0 && (t.flags & FLAG_XENO) == 0 {
                continue;
            }

            if o.code & P3_PER_PEACEFUL != 0 {
                military += count_active_flags(g, who, FLAG_PEACEFUL);
            } else {
                military += o.value;
            }
            continue;
        }

        // Discount when using pay for military
        if pay_military != 0 && (o.code & P3_PAY_DISCOUNT) != 0 {
            cost -= o.value;
        }
    }

    if cost < 0 {
        cost = 0;
    }

    // Check for insufficient military strength (except for takeovers)
    if !takeover && conquer && pay_military == 0 && military + hand_military < t.cost {
        return -1;
    }

    // Disallow consume goods to reduce cost when conquering
    if conquer && pay_military == 0 && consume_reduce > 0 {
        return -1;
    }

    // Disallow consuming goods for both cost reduction and military
    if consume_reduce != 0 && consume_military != 0 {
        return -1;
    }

    // Check for normal payment
    if !conquer || pay_military != 0 {
        return cost;
    }

    // Check for extra military needed
    if !takeover && t.cost > military {
        return t.cost - military;
    }

    0
}

/// engine.c:4568
pub fn settle_callback(g: &mut Game, ctl: &mut dyn Control, who: i32, which: i32, list: &mut [i32], num: i32, special: &mut [i32], num_special: i32, mil_only: i32, mil_bonus: i32) -> i32 {
    let w = who as usize;
    let mut num = num;
    let mut w_list = power_buf();
    let mut pay_military = 0;
    let mut hand_military = 0;
    let mut conquer_peaceful = 0;
    let mut hand_military_given = num;
    let mut discard_zero = 0;
    let mut consume_reduce = 0;
    let mut consume_military = 0;
    let mut consume_special = [0i32; 2];
    let mut num_consume_special;
    let mut g_list = [0i32; ND];
    let mut num_goods;
    let mut goods_needed = [0i32; MAX_GOOD as usize];

    let t = g.d(which);

    // Check for takeover attempt
    let takeover = g.deck[which as usize].owner as i32 != who;

    let mut cost = t.cost;
    let good = t.good_type;
    let mut conquer = t.flags & FLAG_MILITARY != 0;

    // Count basic military strength
    let mut military = total_military(g, who);

    // Add bonuses from earlier in the phase
    military += g.p[w].bonus_military + mil_bonus;

    // Add Xeno specific bonuses from earlier in the phase
    if t.flags & FLAG_XENO != 0 {
        military += g.p[w].bonus_military_xeno;
    }

    // Reduce cost by bonus reductions from earlier in the phase
    cost -= g.p[w].bonus_reduce;

    let n = get_powers(g, who, PHASE_SETTLE, &mut w_list);

    // Loop over special cards used
    for i in 0..num_special as usize {
        let s = special[i];
        let cd = g.d(s);

        for j in 0..cd.powers.len() {
            let o = cd.powers[j];

            if o.phase != PHASE_SETTLE {
                continue;
            }

            // Check for pay for military ability
            if o.code & P3_PAY_MILITARY != 0 {
                if pay_military != 0 {
                    return 0;
                }
                if t.flags & FLAG_XENO != 0 {
                    return 0;
                }
                if (o.code & P3_ALIEN) != 0 && good != GOOD_ALIEN {
                    return 0;
                }
                if (o.code & P3_ALIEN) == 0 && good == GOOD_ALIEN {
                    return 0;
                }
                if (o.code & P3_AGAINST_CHROMO) != 0 && (t.flags & FLAG_CHROMO) == 0 {
                    return 0;
                }
                if (o.code & P3_AGAINST_REBEL) != 0 && (t.flags & FLAG_REBEL) == 0 {
                    return 0;
                }

                pay_military = 1;
                cost -= o.value;
                if cost < 0 {
                    cost = 0;
                }

                if g.simulation == 0 {
                    let msg = format!("{} uses {}.\n", g.name(who), cd.name);
                    message_add(g, ctl, &msg);
                }
            }

            // Check for discard to use power
            if o.code & P3_DISCARD != 0 {
                // Discard card
                move_card(g, s, -1, WHERE_DISCARD);

                if g.simulation == 0 {
                    let msg = format!("{} discards {}.\n", g.name(who), cd.name);
                    message_add(g, ctl, &msg);
                }

                if o.code & P3_REDUCE_ZERO != 0 {
                    discard_zero = 1;
                    if good != GOOD_ALIEN {
                        cost = 0;
                    }
                }

                if o.code & P3_EXTRA_MILITARY != 0 {
                    military += o.value;
                    g.p[w].bonus_military += o.value;
                }

                if o.code & P3_CONQUER_SETTLE != 0 {
                    military += o.value;
                    conquer = true;
                    conquer_peaceful = 1;

                    // Check for prestige award
                    if (o.code & P3_PRESTIGE) != 0 && !takeover {
                        gain_prestige(g, ctl, who, 2, Some(cd.name.as_str()));
                    }
                }

                // Check goal losses
                check_goal_loss(g, ctl, who, GOAL_MOST_DEVEL);

                // Use no more powers
                break;
            }

            // Check for hand cards for military
            if o.code & P3_MILITARY_HAND != 0 {
                if o.value <= hand_military_given {
                    hand_military_given -= o.value;
                }

                g.deck[s as usize].misc |= 1 << (MISC_USED_SHIFT + j as i32);

                hand_military += o.value;
            }

            // Check for consume to reduce cost
            if (o.code & P3_CONSUME_GENE) != 0 && (o.code & P3_REDUCE) != 0 {
                g.deck[s as usize].misc |= 1 << (MISC_USED_SHIFT + j as i32);

                consume_reduce += 1;
                cost -= o.value;
                if cost < 0 {
                    cost = 0;
                }
                goods_needed[GOOD_GENE as usize] += 1;

                g.p[w].bonus_reduce += o.value;

                if g.simulation == 0 {
                    let msg = format!("{} discards a Genes good to reduce cost.\n", g.name(who));
                    message_add(g, ctl, &msg);
                }
            }

            // Check for consume to increase military
            if o.code & P3_CONSUME_NOVELTY != 0 {
                g.deck[s as usize].misc |= 1 << (MISC_USED_SHIFT + j as i32);

                consume_military += 1;
                military += o.value;
                g.p[w].bonus_military += o.value;

                if g.simulation == 0 {
                    let msg = format!("{} discards a Novelty good for extra military.\n", g.name(who));
                    message_add(g, ctl, &msg);
                }

                goods_needed[GOOD_NOVELTY as usize] += 1;
            }

            if o.code & P3_CONSUME_RARE != 0 {
                g.deck[s as usize].misc |= 1 << (MISC_USED_SHIFT + j as i32);

                consume_military += 1;
                military += o.value;
                g.p[w].bonus_military += o.value;

                if g.simulation == 0 {
                    let msg = format!("{} discards a Rare good for extra military.\n", g.name(who));
                    message_add(g, ctl, &msg);
                }

                goods_needed[GOOD_RARE as usize] += 1;
            }

            if o.code & P3_CONSUME_ALIEN != 0 {
                g.deck[s as usize].misc |= 1 << (MISC_USED_SHIFT + j as i32);

                consume_military += 1;

                let mut against_xeno = false;

                if o.code & P3_XENO != 0 {
                    if t.flags & FLAG_XENO != 0 {
                        military += o.value;
                    }
                    g.p[w].bonus_military_xeno += o.value;
                    against_xeno = true;
                } else {
                    military += o.value;
                    g.p[w].bonus_military += o.value;
                }

                if g.simulation == 0 {
                    let msg = format!(
                        "{} discards an Alien good for extra military{}.\n",
                        g.name(who),
                        if against_xeno { " against Xenos" } else { "" }
                    );
                    message_add(g, ctl, &msg);
                }

                goods_needed[GOOD_ALIEN as usize] += 1;
            }

            if o.code & P3_CONSUME_PRESTIGE != 0 {
                g.deck[s as usize].misc |= 1 << (MISC_USED_SHIFT + j as i32);

                spend_prestige(g, ctl, who, 1);

                military += o.value;
                g.p[w].bonus_military += o.value;

                if g.simulation == 0 {
                    let msg = format!("{} spends prestige for extra military.\n", g.name(who));
                    message_add(g, ctl, &msg);
                }
            }
        }
    }

    // Check for using military from hand
    if hand_military > 0 {
        if num > hand_military {
            return 0;
        }

        hand_military = num;

        g.p[w].bonus_military += num;

        g.p[w].hand_military_spent = hand_military_given;

        if pay_military != 0 {
            return 0;
        }

        if !conquer && conquer_peaceful == 0 {
            return 0;
        }
    }

    if mil_only != 0 && conquer_peaceful == 0 && !conquer {
        return 0;
    }

    if takeover && conquer_peaceful == 0 && !conquer {
        return 0;
    }

    if conquer_peaceful != 0 && pay_military != 0 {
        return 0;
    }

    if discard_zero != 0 && conquer && pay_military == 0 {
        return 0;
    }

    // Check for sufficient goods
    for i in GOOD_NOVELTY..=GOOD_ALIEN {
        if goods_needed[i as usize] == 0 {
            continue;
        }
        if count_goods(g, who, i) < goods_needed[i as usize] {
            return 0;
        }
    }

    // Check for prestige settle
    if player_chose(g, who, ACT_PRESTIGE | g.cur_action) != 0 {
        cost -= 3;
    }

    for i in 0..n as usize {
        let o = w_list[i].o;

        // Get name of card with power
        let name: &'static str = g.d(w_list[i].c_idx).name.as_str();

        if o.code & P3_REDUCE != 0 {
            if good_specific_mismatch(o.code, good) {
                continue;
            }
            if o.code & P3_CONSUME_GENE != 0 {
                continue;
            }
            cost -= o.value;
        }

        if o.code & P3_EXTRA_MILITARY != 0 {
            if o.code & P3_CONDITIONAL_MILITARY == 0 {
                continue;
            }
            if o.code & P3_CONSUME_NOVELTY != 0 {
                continue;
            }
            if o.code & P3_CONSUME_RARE != 0 {
                continue;
            }
            if o.code & P3_CONSUME_ALIEN != 0 {
                continue;
            }
            if o.code & P3_CONSUME_PRESTIGE != 0 {
                continue;
            }
            if o.code & P3_DISCARD != 0 {
                continue;
            }
            if good_specific_mismatch(o.code, good) {
                continue;
            }
            if (o.code & P3_AGAINST_REBEL) != 0 && (t.flags & FLAG_REBEL) == 0 {
                continue;
            }
            if (o.code & P3_XENO) != 0 && (t.flags & FLAG_XENO) == 0 {
                continue;
            }

            if o.code & P3_PER_PEACEFUL != 0 {
                military += count_active_flags(g, who, FLAG_PEACEFUL);
            } else {
                military += o.value;
            }
            continue;
        }

        // Discount when using pay for military
        if pay_military != 0 && (o.code & P3_PAY_DISCOUNT) != 0 {
            cost -= o.value;
        }

        // Gain prestige when using pay for military
        if pay_military != 0 && (o.code & P3_PAY_PRESTIGE) != 0 {
            gain_prestige(g, ctl, who, o.value, Some(name));
        }
    }

    if cost < 0 {
        cost = 0;
    }

    // Check for insufficient military strength (except for takeovers)
    if !takeover && conquer && pay_military == 0 && military + hand_military < t.cost {
        return 0;
    }

    // Check for insufficient payment
    if (!conquer || pay_military != 0) && cost > num {
        return 0;
    }

    // Disallow overpayment
    if (!conquer || pay_military != 0) && cost < num {
        return 0;
    }

    // Disallow normal paying for military
    if conquer && pay_military == 0 && num > 0 && hand_military == 0 {
        return 0;
    }

    // Disallow consume goods to reduce cost when conquering
    if conquer && pay_military == 0 && consume_reduce > 0 {
        return 0;
    }

    // Disallow consuming goods for both cost reduction and military
    if consume_reduce != 0 && consume_military != 0 {
        return 0;
    }

    // Loop over consume powers used
    for i in 0..num_special as usize {
        let s = special[i];
        let cd = g.d(s);

        for j in 0..cd.powers.len() {
            let o = cd.powers[j];

            if o.phase != PHASE_SETTLE {
                continue;
            }

            if o.code & P3_CONSUME_GENE != 0 {
                num_goods = get_goods(g, who, &mut g_list, GOOD_GENE);
            } else if o.code & P3_CONSUME_NOVELTY != 0 {
                num_goods = get_goods(g, who, &mut g_list, GOOD_NOVELTY);
            } else if o.code & P3_CONSUME_RARE != 0 {
                num_goods = get_goods(g, who, &mut g_list, GOOD_RARE);
            } else if o.code & P3_CONSUME_ALIEN != 0 {
                num_goods = get_goods(g, who, &mut g_list, GOOD_ALIEN);
            } else {
                continue;
            }

            // Set power location
            consume_special[0] = s;
            consume_special[1] = j as i32;
            num_consume_special = 2;

            // Check for multiple goods
            if num_goods > 1 {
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

                if g.game_over != 0 {
                    return 0;
                }
            }

            // Discard chosen good
            good_chosen(g, ctl, who, s, j as i32, 1, 1, &mut g_list, num_goods);
        }
    }

    // Track military spent
    if conquer && pay_military == 0 {
        g.p[w].military_spent += t.cost;
    }

    // Loop over cards chosen as payment
    for i in 0..num as usize {
        // Check for fake card passed in as payment
        if list[i] < 0 {
            g.p[w].fake_discards += 1;
            continue;
        }

        // Private message
        if g.simulation == 0 && ctl.has_private_message(who) {
            let msg = format!("{} discards {}.\n", g.name(who), g.d(list[i]).name);
            ctl.private_message(g, who, &msg, FORMAT_DISCARD);
        }

        move_card(g, list[i], -1, WHERE_DISCARD);
    }

    // Count player hand size
    let hs = count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards;

    // Track lowest hand size
    if hs < g.p[w].low_hand {
        g.p[w].low_hand = hs;
    }

    if g.simulation == 0 {
        let msg;

        if takeover && hand_military > 0 {
            msg = format!("{} pays {} for extra military.\n", g.name(who), num);
        } else if takeover {
            msg = String::new();
        } else if conquer && pay_military == 0 && hand_military > 0 {
            msg = format!("{} pays {} to conquer {}.\n", g.name(who), num, t.name);
        } else if conquer && pay_military == 0 {
            msg = format!("{} conquers {}.\n", g.name(who), t.name);
        } else {
            if hand_military != 0 {
                let m = format!("{} pays {} for extra military.\n", g.name(who), hand_military);
                message_add(g, ctl, &m);
            }

            msg = format!("{} pays {} for {}.\n", g.name(who), num, t.name);
        }

        if !msg.is_empty() {
            message_add(g, ctl, &msg);
        }
    }

    // Loop over settle powers
    for i in 0..n as usize {
        let o = w_list[i].o;

        // Check for "save cost" power
        if o.code & P3_SAVE_COST != 0 {
            if hand_military > 0 {
                continue;
            }

            if num == 0 {
                continue;
            }

            if num > 1 {
                ask_player(g, ctl, who, CHOICE_SAVE, list, Some(&mut num), &mut [], None, 0, 0, 0);

                if g.game_over != 0 {
                    return 0;
                }
            }

            // Check for fake card returned
            if list[0] == -1 {
                continue;
            }

            move_card(g, list[0], who, WHERE_SAVED);

            if g.simulation == 0 {
                let msg = format!("{} saves 1 card under Galactic Scavengers.\n", g.name(who));
                message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);

                if ctl.has_private_message(who) {
                    let msg = format!("{} saves {}.\n", g.name(who), g.d(list[0]).name);
                    ctl.private_message(g, who, &msg, FORMAT_DISCARD);
                }
            }
        }
    }

    // Card is now paid for
    g.deck[which as usize].misc &= !MISC_UNPAID;

    1
}

/// engine.c:5386
pub fn pay_settle(g: &mut Game, ctl: &mut dyn Control, who: i32, world: i32, mil_only: i32, mil_bonus: i32) {
    let w = who as usize;
    let mut w_list = power_buf();
    let mut list = [0i32; ND];
    let mut special = [0i32; ND];
    let mut num_special: i32 = 0;

    let d = g.d(world);

    // Set flag if this is an intended takeover
    let takeover = g.deck[world as usize].owner as i32 != who;

    // Set flag if world is conquerable
    let conquer = (d.flags & FLAG_MILITARY) > 0;

    let good = d.good_type;
    let cost = d.cost;
    let flags = d.flags;

    // Count basic military strength
    let mut military = total_military(g, who) + mil_bonus;

    let mut n = get_powers(g, who, PHASE_SETTLE, &mut w_list);

    for i in 0..n as usize {
        let o = w_list[i].o;
        let wc = w_list[i].c_idx;

        // Check for extra military
        if o.code & P3_EXTRA_MILITARY != 0 {
            if good_specific_mismatch(o.code, good) {
                continue;
            }

            if (o.code & P3_AGAINST_REBEL) != 0 && (d.flags & FLAG_REBEL) == 0 {
                continue;
            }

            if (o.code & P3_XENO) != 0 && (o.code & P3_CONSUME_ALIEN) == 0 && (d.flags & FLAG_XENO) == 0 {
                continue;
            }

            if o.code & P3_DISCARD != 0 {
                special[num_special as usize] = wc;
                num_special += 1;
                continue;
            }

            if (o.code & P3_CONSUME_PRESTIGE) != 0 && g.p[w].prestige > 0 {
                special[num_special as usize] = wc;
                num_special += 1;
                continue;
            }

            if (o.code & P3_CONSUME_NOVELTY) != 0 && has_good(g, who, GOOD_NOVELTY) != 0 {
                special[num_special as usize] = wc;
                num_special += 1;
                continue;
            }

            if (o.code & P3_CONSUME_RARE) != 0 && has_good(g, who, GOOD_RARE) != 0 {
                special[num_special as usize] = wc;
                num_special += 1;
                continue;
            }

            if (o.code & P3_CONSUME_ALIEN) != 0 && has_good(g, who, GOOD_ALIEN) != 0 {
                special[num_special as usize] = wc;
                num_special += 1;
                continue;
            }

            // Check for per peaceful military
            if o.code & P3_PER_PEACEFUL != 0 {
                military += count_active_flags(g, who, FLAG_PEACEFUL);
                continue;
            }

            // Default case
            military += o.value;
        }

        // Check for discard to reduce cost
        if !takeover && good != GOOD_ALIEN && (o.code & P3_REDUCE_ZERO) != 0 {
            special[num_special as usize] = wc;
            num_special += 1;
        }

        // Check for pay for military ability
        if !takeover && mil_only == 0 && conquer && (o.code & P3_PAY_MILITARY) != 0 {
            if d.flags & FLAG_XENO != 0 {
                continue;
            }

            if o.code & P3_ALIEN != 0 {
                if good != GOOD_ALIEN {
                    continue;
                }
            } else if good == GOOD_ALIEN {
                continue;
            }

            if o.code & P3_AGAINST_REBEL != 0 && flags & FLAG_REBEL == 0 {
                continue;
            }

            if o.code & P3_AGAINST_CHROMO != 0 && flags & FLAG_CHROMO == 0 {
                continue;
            }

            special[num_special as usize] = wc;
            num_special += 1;
        }

        // Check for military from hand ability
        if o.code & P3_MILITARY_HAND != 0 {
            special[num_special as usize] = wc;
            num_special += 1;
            continue;
        }

        // Check for conquer peaceful world
        if !conquer && (o.code & P3_CONQUER_SETTLE) != 0 {
            if takeover && (o.code & P3_NO_TAKEOVER) != 0 {
                continue;
            }

            special[num_special as usize] = wc;
            num_special += 1;
        }

        // Check for consume gene
        if (o.code & P3_CONSUME_GENE) != 0 && (o.code & P3_REDUCE) != 0 && has_good(g, who, GOOD_GENE) != 0 {
            special[num_special as usize] = wc;
            num_special += 1;
        }
    }

    // Check for no need to pay
    if !takeover && conquer && military >= cost && num_special == 0 {
        // Get pointer to world we are playing
        let placing = g.p[w].placing;

        g.p[w].military_spent += cost;

        if g.simulation == 0 {
            let msg = format!("{} conquers {}.\n", g.name(who), g.d(placing).name);
            message_add(g, ctl, &msg);
        }

        return;
    }

    // Check for no ability to pay
    if takeover && num_special == 0 {
        return;
    }

    // Get cards in hand
    n = get_player_area(g, who, &mut list, WHERE_HAND);

    // Add fake cards to list
    let mut i = 0;
    while i < g.p[w].fake_hand - g.p[w].fake_discards {
        list[n as usize] = -1;
        n += 1;
        i += 1;
    }

    // Check for more fake discards than drawn
    if g.p[w].fake_discards > g.p[w].fake_hand {
        n -= g.p[w].fake_discards - g.p[w].fake_hand;
    }

    // Have player decide how to pay
    ask_player(
        g,
        ctl,
        who,
        CHOICE_PAYMENT,
        &mut list,
        Some(&mut n),
        &mut special,
        Some(&mut num_special),
        world,
        mil_only,
        mil_bonus,
    );

    if g.game_over != 0 {
        return;
    }

    // Apply payment
    settle_callback(g, ctl, who, world, &mut list, n, &mut special, num_special, mil_only, mil_bonus);
}

/// engine.c:5680
pub fn takeover_callback(g: &mut Game, ctl: &mut dyn Control, special: i32, world: i32) -> i32 {
    // Get owner of disputed card
    let owner = g.deck[world as usize].owner as i32;

    // Check for target world having rebel flag
    let rebel = (g.d(world).flags & FLAG_REBEL) as i32;

    // Get special card
    let sd = g.d(special);

    for i in 0..sd.powers.len() {
        let o = sd.powers[i];

        if o.phase != PHASE_SETTLE {
            continue;
        }

        // Skip non-takeover powers
        if o.code & (P3_TAKEOVER_REBEL | P3_TAKEOVER_IMPERIUM | P3_TAKEOVER_MILITARY | P3_TAKEOVER_PRESTIGE) == 0 {
            continue;
        }

        // Check for discard flag
        if o.code & P3_DISCARD != 0 {
            move_card(g, special, -1, WHERE_DISCARD);
        } else {
            g.deck[special as usize].misc |= 1 << (MISC_USED_SHIFT + i as i32);
        }

        if o.code & P3_TAKEOVER_REBEL != 0 {
            return rebel;
        }

        if o.code & P3_TAKEOVER_IMPERIUM != 0 {
            return count_active_flags(g, owner, FLAG_IMPERIUM);
        }

        if o.code & P3_TAKEOVER_MILITARY != 0 {
            return (total_military(g, owner) > 0) as i32;
        }

        if o.code & P3_TAKEOVER_PRESTIGE != 0 {
            // Note: C reads c_ptr->owner after a possible discard above
            let sowner = g.deck[special as usize].owner as i32;

            spend_prestige(g, ctl, sowner, 1);

            if g.simulation == 0 {
                let msg = format!("{} spends 1 prestige on {}.\n", g.name(sowner), sd.name);
                message_add(g, ctl, &msg);
            }

            return 1;
        }
    }

    // XXX
    0
}
