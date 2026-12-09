//! Port of `engine.c` lines 8429-10306: trading and the Consume phase.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

const NGOOD: usize = MAX_GOOD as usize;

/// engine.c:8429
pub fn first_good(g: &mut Game, who: i32, which: i32) -> i32 {
    let mut x = g.p[who as usize].head[WHERE_GOOD as usize];
    while x != -1 {
        if g.deck[x as usize].covering as i32 == which {
            return x;
        }
        x = g.deck[x as usize].next as i32;
    }
    panic!("Tried to get good where none exists");
}

/// engine.c:8453
pub fn trade_value(g: &mut Game, who: i32, c: i32, type_: i32, no_bonus: i32) -> i32 {
    let mut w_list = power_buf();
    let mut value = type_;

    let n = get_powers(g, who, PHASE_CONSUME, &mut w_list);

    for w in w_list.iter().take(n as usize) {
        let o = w.o;

        if no_bonus == 0 && (o.code & P4_TRADE_ANY) != 0 {
            value += o.value;
        }

        if no_bonus == 0
            && ((type_ == GOOD_NOVELTY && (o.code & P4_TRADE_NOVELTY) != 0)
                || (type_ == GOOD_RARE && (o.code & P4_TRADE_RARE) != 0)
                || (type_ == GOOD_GENE && (o.code & P4_TRADE_GENE) != 0)
                || (type_ == GOOD_ALIEN && (o.code & P4_TRADE_ALIEN) != 0))
        {
            value += o.value;
        }

        if no_bonus == 0 && type_ == GOOD_GENE && (o.code & P4_TRADE_BONUS_CHROMO) != 0 {
            value += count_active_flags(g, who, FLAG_CHROMO);
        }
    }

    for o in g.d(c).powers.iter() {
        if o.phase != PHASE_CONSUME {
            continue;
        }
        if no_bonus == 0 && (o.code & P4_TRADE_THIS) != 0 {
            value += o.value;
        }
    }

    if player_chose(g, who, ACT_PRESTIGE | ACT_CONSUME_TRADE) != 0 {
        value += 3;
    }

    value
}

/// engine.c:8526
pub fn trade_chosen(g: &mut Game, ctl: &mut dyn Control, who: i32, which: i32, no_bonus: i32) {
    let good = first_good(g, who, which);
    move_card(g, good, -1, WHERE_DISCARD);

    g.deck[which as usize].num_goods -= 1;

    let mut type_ = g.d(which).good_type;

    if type_ == GOOD_ANY {
        type_ = ask_player(g, ctl, who, CHOICE_OORT_KIND, &mut [], None, &mut [], None, 0, 0, 0);

        if g.game_over != 0 {
            return;
        }

        g.oort_kind = type_;

        if g.simulation == 0 {
            let msg = format!(
                "{} changes Alien Oort Cloud Refinery's kind to {}.\n",
                g.name(who),
                GOOD_PRINTABLE[type_ as usize]
            );
            message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
        }

        check_goal_loss(g, ctl, who, GOAL_MOST_BLUE_BROWN);

        g.oort_kind = GOOD_ANY;
    }

    let value = trade_value(g, who, which, type_, no_bonus);

    if g.simulation == 0 {
        let msg = format!("{} trades good from {} for {}.\n", g.name(who), g.d(which).name, value);
        message_add(g, ctl, &msg);
    }

    draw_cards(g, ctl, who, value, None);

    g.p[who as usize].phase_cards += value;
}

/// engine.c:8606
pub fn trade_action(g: &mut Game, ctl: &mut dyn Control, who: i32, no_bonus: i32, phase_bonus: i32) {
    let mut list = [0i32; ND];
    let mut n = 0i32;

    let mut x = g.p[who as usize].head[WHERE_ACTIVE as usize];
    while x != -1 {
        let c = g.deck[x as usize];
        let cur = x;
        x = c.next as i32;

        if c.num_goods == 0 {
            continue;
        }

        let mut trade = 1;

        for o in c.d().powers.iter() {
            if o.phase != PHASE_CONSUME {
                continue;
            }
            if (o.code & P4_NO_TRADE) != 0 {
                trade = 0;
            }
        }

        if trade == 0 && phase_bonus != 0 {
            continue;
        }

        list[n as usize] = cur;
        n += 1;
    }

    if n == 0 {
        return;
    }

    ask_player(g, ctl, who, CHOICE_TRADE, &mut list, Some(&mut n), &mut [], None, no_bonus, 0, 0);

    if g.game_over != 0 {
        return;
    }

    trade_chosen(g, ctl, who, list[0], no_bonus);
}

/// engine.c:8668
pub fn log_rewards(
    g: &mut Game,
    ctl: &mut dyn Control,
    who: i32,
    cards: i32,
    vps: i32,
    prestige: i32,
    adj: Option<&str>,
    reason: Option<&str>,
    tag: Option<&str>,
) {
    if cards == 0 && vps == 0 && prestige == 0 {
        return;
    }

    let mut msg = format!("{} receives ", g.name(who));

    if cards != 0 {
        msg.push_str(&format!("{} card{} ", cards, plural(cards)));
        if vps != 0 || prestige != 0 {
            msg.push_str("and ");
        }
    }

    if vps != 0 {
        msg.push_str(&format!("{} VP{} ", vps, plural(vps)));
        if prestige != 0 {
            msg.push_str("and ");
        }
    }

    if prestige != 0 {
        msg.push_str(&format!("{} prestige ", prestige));
    }

    msg.push_str(&format!("{} {}.\n", adj.unwrap_or(""), reason.unwrap_or("")));

    message_add_formatted(g, ctl, &msg, tag.unwrap_or(""));
}

/// engine.c:8737
pub fn goods_legal(g: &mut Game, who: i32, c_idx: i32, o_idx: i32, min: i32, max: i32, g_list: &mut [i32], num: &mut i32) -> i32 {
    let mut types = [0i32; NGOOD];
    let mut multi: i32 = -1;
    let mut goods_left: i32 = 0;

    for i in 0..*num as usize {
        if multi >= 0 && g_list[i] == g_list[multi as usize] {
            goods_left -= 1;
        } else if g.deck[g_list[i] as usize].num_goods > 1 {
            multi = i as i32;
            goods_left = g.deck[g_list[i] as usize].num_goods as i32 - 1;
        }
    }

    if multi >= 0 {
        while *num < min && goods_left != 0 {
            g_list[*num as usize] = g_list[multi as usize];
            *num += 1;
            goods_left -= 1;
        }
    }

    if *num < min {
        return 0;
    }

    if *num > max {
        return 0;
    }

    let o = g.d(c_idx).powers[o_idx as usize];

    if o.phase == PHASE_CONSUME {
        if (o.code & P4_CONSUME_TWO) != 0 {
            if *num != 2 {
                return 0;
            }

            if count_consume_constraints(&o) > 1 {
                let mut required_any = 0;

                types = [0; NGOOD];

                for i in 0..*num as usize {
                    types[g.d(g_list[i]).good_type as usize] += 1;
                }

                let mut cons = P4_CONSUME_NOVELTY;
                let mut good_type = GOOD_NOVELTY;
                while cons <= P4_CONSUME_ALIEN && required_any <= types[GOOD_ANY as usize] {
                    if (o.code & cons) != 0 && types[good_type as usize] == 0 {
                        required_any += 1;
                    }
                    cons <<= 1;
                    good_type += 1;
                }

                if required_any > types[GOOD_ANY as usize] {
                    return 0;
                }
            }
        } else if (o.code & P4_CONSUME_3_DIFF) != 0 {
            if *num != 0 && *num != 3 {
                return 0;
            }
        } else if (o.code & P4_CONSUME_ALL) != 0 {
            // XXX Check for all goods
        } else if (o.code & P4_CONSUME_N_DIFF) != 0 {
        } else if *num > o.times {
            return 0;
        }

        if (o.code & P4_CONSUME_3_DIFF) != 0 {
            types = [0; NGOOD];
            let mut num_types = 0;

            for i in 0..*num as usize {
                types[g.d(g_list[i]).good_type as usize] += 1;
            }

            for t in types.iter() {
                if *t != 0 {
                    num_types += 1;
                }
            }

            if num_types != 3 {
                // When "any" type is present, power is optional.
                if min != 0 || *num != 0 {
                    return 0;
                }
            }
        }

        if (o.code & P4_CONSUME_N_DIFF) != 0 {
            types = [0; NGOOD];
            let mut num_types = 0;

            for i in 0..*num as usize {
                types[g.d(g_list[i]).good_type as usize] += 1;
            }

            for t in types.iter() {
                if *t != 0 {
                    num_types += 1;
                }
            }

            if num_types < *num {
                return 0;
            }
        }
    }

    1
}

/// engine.c:8932
pub fn count_consume_constraints(o: &Power) -> i32 {
    let mut num_constraints = 0;
    let mut cons = P4_CONSUME_ANY;
    while cons <= P4_CONSUME_ALIEN {
        if (o.code & cons) != 0 {
            num_constraints += 1;
        }
        cons <<= 1;
    }
    num_constraints
}

/// engine.c:8946
pub fn count_card_reward(o: &Power) -> i32 {
    let mut card = 0;
    if (o.code & P4_GET_CARD) != 0 {
        card += 1;
    }
    if (o.code & P4_GET_2_CARD) != 0 {
        card += 2;
    }
    if (o.code & P4_GET_3_CARD) != 0 {
        card += 3;
    }
    card
}

/// Multiplier for consume-phase VP rewards (inlined in several C functions).
fn consume_vp_mult(g: &mut Game, who: i32) -> i32 {
    let mut vp_mult = 1;
    if player_chose(g, who, ACT_CONSUME_X2) != 0
        || player_chose(g, who, ACT_CONSUME_TRADE | ACT_PRESTIGE) != 0
    {
        vp_mult = 2;
    }
    if player_chose(g, who, ACT_PRESTIGE | ACT_CONSUME_X2) != 0 {
        vp_mult = 3;
    }
    vp_mult
}

/// engine.c:8958
pub fn good_chosen(g: &mut Game, ctl: &mut dyn Control, who: i32, c_idx: i32, o_idx: i32, min: i32, max: i32, g_list: &mut [i32], num: i32) -> i32 {
    let mut num = num;
    let o = g.d(c_idx).powers[o_idx as usize];
    let name: &'static str = &g.d(c_idx).name;

    if goods_legal(g, who, c_idx, o_idx, min, max, g_list, &mut num) == 0 {
        return 0;
    }

    for i in 0..num as usize {
        let c = g_list[i];

        if g.deck[c as usize].num_goods == 0 {
            panic!("Passed card without good!\n");
        }

        let good = first_good(g, who, c);
        move_card(g, good, -1, WHERE_DISCARD);

        g.deck[c as usize].num_goods -= 1;

        if g.simulation == 0 {
            let msg = format!(
                "{} consumes good from {} using {}.\n",
                g.name(who),
                g.d(c).name,
                name
            );
            message_add(g, ctl, &msg);
        }
    }

    if o.phase != PHASE_CONSUME {
        return 1;
    }

    let mut times = o.times;

    if num < times {
        times = num;
    }

    if (o.code & P4_CONSUME_ALL) != 0 {
        times = num - 1;
    }

    if (o.code & P4_CONSUME_N_DIFF) != 0 {
        times = num;
    }

    let mut cards = 0;
    let mut vps = 0;
    let mut prestige = 0;

    if (o.code & P4_GET_VP) != 0 {
        let vp_mult = consume_vp_mult(g, who);
        vps = o.value * times * vp_mult;
    }

    // Note: the card award is not affected by the power value
    cards = count_card_reward(&o) * times;

    if (o.code & P4_GET_PRESTIGE) != 0 {
        prestige = o.value * times;
    }

    if g.simulation == 0 {
        log_rewards(g, ctl, who, cards, vps, prestige, Some("from"), Some(name), Some(FORMAT_VERBOSE));
    }

    if vps > 0 {
        gain_vps(g, ctl, who, vps, None);
        g.p[who as usize].phase_vp += vps;
    }

    if cards > 0 {
        draw_cards(g, ctl, who, cards, None);
        g.p[who as usize].phase_cards += cards;
    }

    if prestige > 0 {
        gain_prestige(g, ctl, who, prestige, None);
        g.p[who as usize].phase_prestige += prestige;
    }

    1
}

/// engine.c:9113
pub fn draw_lucky(g: &mut Game, ctl: &mut dyn Control, who: i32) {
    if g.simulation != 0 {
        let _which = game_rand(g);
        return;
    }

    let cost = ask_player(g, ctl, who, CHOICE_LUCKY, &mut [], None, &mut [], None, 0, 0, 0);

    if g.game_over != 0 {
        return;
    }

    let which = campaign_draw(g, ctl, who);

    if which == -1 {
        return;
    }

    if g.simulation == 0 {
        let msg = format!("{} guesses {}.\n", g.name(who), cost);
        message_add(g, ctl, &msg);

        let msg = format!(
            "{} flips {} (cost {}).\n",
            g.name(who),
            g.d(which).name,
            g.d(which).cost
        );
        message_add(g, ctl, &msg);
    }

    if draw_empty(g) != 0 {
        refresh_draw(g, ctl);
    }

    if cost == g.d(which).cost {
        move_card(g, which, who, WHERE_HAND);

        let c = &mut g.deck[which as usize];
        c.misc &= !MISC_KNOWN_MASK;
        c.misc |= 1 << who;

        if g.simulation == 0 {
            let msg = format!("{} keeps {}.\n", g.name(who), g.d(which).name);
            message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
        }
    } else {
        move_card(g, which, -1, WHERE_DISCARD);

        g.deck[which as usize].misc |= MISC_KNOWN_MASK;

        if g.simulation == 0 {
            let msg = format!("{} discards {}.\n", g.name(who), g.d(which).name);
            message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
        }
    }
}

/// engine.c:9215
pub fn ante_card(g: &mut Game, ctl: &mut dyn Control, who: i32) {
    let mut drawn = [0i32; ND];
    let mut list = [0i32; ND];
    let mut n = 0i32;
    let mut success = 0;

    let mut x = g.p[who as usize].head[WHERE_HAND as usize];
    while x != -1 {
        let cost = g.d(x).cost;
        let cur = x;
        x = g.deck[x as usize].next as i32;

        if cost < 1 {
            continue;
        }
        if cost > 6 {
            continue;
        }

        list[n as usize] = cur;
        n += 1;
    }

    if n == 0 {
        return;
    }

    let chosen = ask_player(g, ctl, who, CHOICE_ANTE, &mut list, Some(&mut n), &mut [], None, 0, 0, 0);

    if g.game_over != 0 {
        return;
    }

    if chosen < 0 {
        return;
    }

    let cost = g.d(chosen).cost;

    if g.simulation == 0 {
        let msg = format!("{} antes {}.\n", g.name(who), g.d(chosen).name);
        message_add(g, ctl, &msg);
    }

    for i in 0..cost as usize {
        if g.simulation != 0 {
            drawn[i] = first_draw(g, ctl);
            let _x = game_rand(g);
        } else {
            drawn[i] = campaign_draw(g, ctl, who);
        }

        if drawn[i] == -1 {
            return;
        }

        if g.d(drawn[i]).cost > cost {
            success = 1;
        }

        if g.simulation == 0 {
            let msg = format!("{} draws {}.\n", g.name(who), g.d(drawn[i]).name);
            message_add(g, ctl, &msg);
        }

        if draw_empty(g) != 0 {
            refresh_draw(g, ctl);
        }
    }

    if success == 0 {
        move_card(g, chosen, -1, WHERE_DISCARD);
        g.deck[chosen as usize].misc |= MISC_KNOWN_MASK;

        for i in 0..cost as usize {
            move_card(g, drawn[i], -1, WHERE_DISCARD);
            g.deck[drawn[i] as usize].misc |= MISC_KNOWN_MASK;
        }

        return;
    }

    n = 0;

    for i in 0..cost as usize {
        list[n as usize] = drawn[i];
        n += 1;
    }

    let chosen = ask_player(g, ctl, who, CHOICE_KEEP, &mut list, Some(&mut n), &mut [], None, 0, 0, 0);

    if g.game_over != 0 {
        return;
    }

    if g.simulation == 0 {
        let msg = format!("{} keeps {}.\n", g.name(who), g.d(chosen).name);
        message_add(g, ctl, &msg);
    }

    for i in 0..cost as usize {
        if drawn[i] == chosen {
            move_card(g, chosen, who, WHERE_HAND);

            let c = &mut g.deck[drawn[i] as usize];
            c.misc &= !MISC_KNOWN_MASK;
            c.misc |= 1 << who;
        } else {
            move_card(g, drawn[i], -1, WHERE_DISCARD);

            g.deck[drawn[i] as usize].misc |= MISC_KNOWN_MASK;
        }
    }
}

/// engine.c:9391
pub fn consume_hand_chosen(g: &mut Game, ctl: &mut dyn Control, who: i32, c_idx: i32, o_idx: i32, list: &mut [i32], n: i32) -> i32 {
    let o: Power;
    let power_name: &str;

    // XXX Check for prestige trade power
    if c_idx < 0 {
        o = Power { phase: PHASE_CONSUME, code: P4_DISCARD_HAND | P4_GET_VP, value: 1, times: 2 };
        power_name = "his Prestige Trade bonus";
    } else {
        let d = g.d(c_idx);
        power_name = &d.name;
        o = d.powers[o_idx as usize];
    }

    if (o.code & P4_CONSUME_TWO) != 0 {
        if n != 0 && n != 2 {
            return 0;
        }
    } else if n > o.times {
        return 0;
    }

    if g.simulation == 0 {
        if ctl.has_private_message(who) {
            for i in 0..n as usize {
                let msg = format!("{} discards {}.\n", g.name(who), g.d(list[i]).name);
                ctl.private_message(g, who, &msg, FORMAT_DISCARD);
            }
        }

        let msg = format!(
            "{} consumes {} card{} from hand using {}.\n",
            g.name(who),
            n,
            plural(n),
            power_name
        );
        message_add(g, ctl, &msg);
    }

    let mut vps = 0;
    let mut cards = 0;
    let mut prestige = 0;

    for i in 0..n as usize {
        move_card(g, list[i], -1, WHERE_DISCARD);

        if (o.code & P4_CONSUME_TWO) != 0 && (i % 2 != 0) {
            continue;
        }

        if (o.code & P4_GET_VP) != 0 {
            vps += o.value;
        }

        cards += count_card_reward(&o);

        if (o.code & P4_GET_PRESTIGE) != 0 {
            prestige += o.value;
        }
    }

    if g.simulation == 0 {
        log_rewards(g, ctl, who, cards, vps, prestige, Some("from"), Some(power_name), Some(FORMAT_VERBOSE));
    }

    let w = who as usize;

    if vps > 0 {
        gain_vps(g, ctl, who, vps, None);
        g.p[w].phase_vp += vps;
    }

    if cards > 0 {
        draw_cards(g, ctl, who, cards, None);
        g.p[w].phase_cards += cards;
    }

    if prestige > 0 {
        gain_prestige(g, ctl, who, prestige, None);
        g.p[w].phase_prestige += prestige;
    }

    let i = count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards;

    if i < g.p[w].low_hand {
        g.p[w].low_hand = i;
    }

    1
}

/// engine.c:9550
pub fn consume_discard(g: &mut Game, ctl: &mut dyn Control, who: i32, c_idx: i32, o_idx: i32) {
    let mut list = [0i32; ND];

    let mut n = get_player_area(g, who, &mut list, WHERE_HAND);

    ask_player(g, ctl, who, CHOICE_CONSUME_HAND, &mut list, Some(&mut n), &mut [], None, c_idx, o_idx, 0);

    if g.game_over != 0 {
        return;
    }

    consume_hand_chosen(g, ctl, who, c_idx, o_idx, &mut list, n);
}

/// engine.c:9571
pub fn consume_prestige_chosen(g: &mut Game, ctl: &mut dyn Control, who: i32, c_idx: i32, o_idx: i32) {
    let d = g.d(c_idx);
    let o = d.powers[o_idx as usize];

    if g.simulation == 0 {
        let msg = format!("{} consumes prestige using {}.\n", g.name(who), d.name);
        message_add(g, ctl, &msg);
    }

    spend_prestige(g, ctl, who, 1);

    let mut cards = 0;
    let mut vps = 0;

    cards += count_card_reward(&o);

    if (o.code & P4_GET_VP) != 0 {
        vps = o.value;
        let vp_mult = consume_vp_mult(g, who);
        vps *= vp_mult;
    }

    if g.simulation == 0 {
        log_rewards(g, ctl, who, cards, vps, 0, Some("from"), Some(&d.name), Some(FORMAT_VERBOSE));
    }

    if cards > 0 {
        draw_cards(g, ctl, who, cards, None);
        g.p[who as usize].phase_cards += cards;
    }

    if vps > 0 {
        gain_vps(g, ctl, who, vps, None);
        g.p[who as usize].phase_vp += vps;
    }
}

/// engine.c:9668
pub fn consume_chosen(g: &mut Game, ctl: &mut dyn Control, who: i32, c_idx: i32, o_idx: i32) {
    let w = who as usize;
    let mut types = [0i32; NGOOD];
    let mut num_types = 0;
    let mut g_list = [0i32; ND];
    let mut n = 0i32;
    let mut num_goods = 0;
    let mut special = [0i32; ND];
    let mut num_special = 2i32;

    // XXX Check for prestige-trade chosen
    if c_idx < 0 {
        consume_discard(g, ctl, who, -1, -1);
        g.p[w].phase_bonus_used = 1;
        return;
    }

    let d = g.d(c_idx);
    let name: &str = &d.name;

    g.deck[c_idx as usize].misc |= 1 << (MISC_USED_SHIFT + o_idx);

    let o = d.powers[o_idx as usize];

    if (o.code & P4_TRADE_ACTION) != 0 {
        trade_action(g, ctl, who, (o.code & P4_TRADE_NO_BONUS) as i32, 0);
        return;
    }

    if (o.code & P4_DRAW) != 0 {
        draw_cards(g, ctl, who, o.value, Some(name));
        g.p[w].phase_cards += o.value;
        return;
    }

    if (o.code & P4_DRAW_LUCKY) != 0 {
        draw_lucky(g, ctl, who);
        return;
    }

    if (o.code & P4_ANTE_CARD) != 0 {
        ante_card(g, ctl, who);
        return;
    }

    if (o.code & P4_VP) != 0 {
        let vp = o.value;
        let vp_mult = consume_vp_mult(g, who);
        gain_vps(g, ctl, who, vp * vp_mult, Some(name));
        g.p[w].phase_vp += vp * vp_mult;
        return;
    }

    if (o.code & P4_DISCARD_HAND) != 0 {
        consume_discard(g, ctl, who, c_idx, o_idx);
        return;
    }

    if (o.code & P4_CONSUME_PRESTIGE) != 0 {
        consume_prestige_chosen(g, ctl, who, c_idx, o_idx);
        return;
    }

    let mut x = g.p[w].head[WHERE_ACTIVE as usize];
    while x != -1 {
        let c = g.deck[x as usize];
        let cur = x;
        x = c.next as i32;

        if c.num_goods == 0 {
            continue;
        }

        let good = c.d().good_type;

        types[good as usize] += c.num_goods as i32;

        if !((good == GOOD_ANY)
            || (o.code & P4_CONSUME_ANY) != 0
            || (o.code & P4_CONSUME_3_DIFF) != 0
            || (o.code & P4_CONSUME_N_DIFF) != 0
            || (o.code & P4_CONSUME_ALL) != 0
            || ((o.code & P4_CONSUME_NOVELTY) != 0 && good == GOOD_NOVELTY)
            || ((o.code & P4_CONSUME_RARE) != 0 && good == GOOD_RARE)
            || ((o.code & P4_CONSUME_GENE) != 0 && good == GOOD_GENE)
            || ((o.code & P4_CONSUME_ALIEN) != 0 && good == GOOD_ALIEN))
        {
            continue;
        }

        if (o.code & P4_CONSUME_THIS) != 0 && c_idx != cur {
            continue;
        }

        for _ in 0..c.num_goods {
            g_list[n as usize] = cur;
            n += 1;
        }

        num_goods += c.num_goods as i32;
    }

    for t in types.iter() {
        if *t != 0 {
            num_types += 1;
        }
    }

    let mut min;
    let mut max;

    if (o.code & P4_CONSUME_TWO) != 0 {
        min = 2;
        max = 2;
    } else if (o.code & P4_CONSUME_3_DIFF) != 0 {
        min = 3;
        max = 3;
        if types[GOOD_ANY as usize] != 0 && num_types == 3 {
            min = 0;
        }
    } else if (o.code & P4_CONSUME_N_DIFF) != 0 {
        min = num_types;
        max = num_types;
        if num_types > 4 {
            min = 4;
            max = 4;
        }
        if types[GOOD_ANY as usize] != 0 && min > 1 {
            min -= 1;
        }
    } else if (o.code & P4_CONSUME_ALL) != 0 {
        min = num_goods;
        max = num_goods;
    } else {
        min = o.times;
        max = o.times;
    }

    if min > num_goods {
        min = num_goods;
    }

    if max > num_goods {
        max = num_goods;
    }

    if types[GOOD_ANY as usize] != 0
        && (o.code & P4_CONSUME_TWO) == 0
        && (o.code & (P4_CONSUME_NOVELTY | P4_CONSUME_RARE | P4_CONSUME_GENE | P4_CONSUME_ALIEN)) != 0
        && num_goods <= o.times
    {
        min -= 1;
    }

    // XXX Put power card/index in special array
    special[0] = c_idx;
    special[1] = o_idx;

    ask_player(
        g,
        ctl,
        who,
        CHOICE_GOOD,
        &mut g_list,
        Some(&mut n),
        &mut special,
        Some(&mut num_special),
        min,
        max,
        0,
    );

    if g.game_over != 0 {
        return;
    }

    good_chosen(g, ctl, who, c_idx, o_idx, min, max, &mut g_list, n);
}

/// engine.c:9954
pub fn consume_action(g: &mut Game, ctl: &mut dyn Control, who: i32) -> i32 {
    let w = who as usize;
    let mut w_list = power_buf();
    let mut cidx = [0i32; ND];
    let mut oidx = [0i32; ND];
    let mut goods = 0;
    let mut types = [0i32; NGOOD];
    let mut num_types = 0;
    let mut num_constraints;
    let mut num = 0i32;
    let mut optional = 1;

    let mut x = g.p[w].head[WHERE_ACTIVE as usize];
    while x != -1 {
        let c = &g.deck[x as usize];
        x = c.next as i32;

        if c.num_goods == 0 {
            continue;
        }

        goods += c.num_goods as i32;

        types[c.d().good_type as usize] += c.num_goods as i32;
    }

    for t in types.iter() {
        if *t != 0 {
            num_types += 1;
        }
    }

    let n = get_powers(g, who, PHASE_CONSUME, &mut w_list);

    macro_rules! add_power {
        ($wp:expr) => {{
            cidx[num as usize] = $wp.c_idx;
            oidx[num as usize] = $wp.o_idx;
            num += 1;
        }};
    }

    for i in 0..n as usize {
        let wp = w_list[i];
        let o = wp.o;
        let c_num_goods = g.deck[wp.c_idx as usize].num_goods as i32;

        let mut need = 1;

        if (o.code & P4_CONSUME_THIS) != 0 && c_num_goods == 0 {
            continue;
        }

        if (o.code & P4_CONSUME_TWO) != 0 {
            need = 2;

            num_constraints = count_consume_constraints(&o);

            if num_constraints > 2 {
                panic!("Consume two power has more than two constraints!\n");
            }

            if num_constraints == 2 {
                let mut required_any = 0;
                let mut cons = P4_CONSUME_NOVELTY;
                let mut good_type = GOOD_NOVELTY;
                while cons <= P4_CONSUME_ALIEN && required_any <= types[GOOD_ANY as usize] {
                    if (o.code & cons) != 0 && types[good_type as usize] == 0 {
                        required_any += 1;
                    }
                    cons <<= 1;
                    good_type += 1;
                }

                if required_any > types[GOOD_ANY as usize] {
                    continue;
                }

                if (o.code & P4_CONSUME_ANY) == 0 || goods >= 2 {
                    add_power!(wp);
                    optional = 0;
                }

                continue;
            }
        }

        let any = types[GOOD_ANY as usize];
        if ((o.code & P4_CONSUME_ANY) != 0 && goods >= need)
            || ((o.code & P4_CONSUME_NOVELTY) != 0 && types[GOOD_NOVELTY as usize] + any >= need)
            || ((o.code & P4_CONSUME_RARE) != 0 && types[GOOD_RARE as usize] + any >= need)
            || ((o.code & P4_CONSUME_GENE) != 0 && types[GOOD_GENE as usize] + any >= need)
            || ((o.code & P4_CONSUME_ALIEN) != 0 && types[GOOD_ALIEN as usize] + any >= need)
        {
            add_power!(wp);
            optional = 0;
        }

        if (o.code & P4_CONSUME_3_DIFF) != 0 && num_types >= 3 {
            add_power!(wp);
            optional = 0;
        }

        if (o.code & P4_CONSUME_N_DIFF) != 0 && goods > 0 {
            add_power!(wp);
            optional = 0;
        }

        if (o.code & P4_CONSUME_ALL) != 0 && goods > 0 {
            add_power!(wp);
            optional = 0;
        }

        if (o.code & P4_CONSUME_PRESTIGE) != 0 && g.p[w].prestige > 0 {
            add_power!(wp);
        }

        if (o.code & P4_DISCARD_HAND) != 0
            && count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards >= need
        {
            add_power!(wp);
        }

        if (o.code & P4_TRADE_ACTION) != 0 && goods > 0 {
            add_power!(wp);
            optional = 0;
        }

        if (o.code & (P4_DRAW | P4_DRAW_LUCKY | P4_VP | P4_ANTE_CARD)) != 0 {
            add_power!(wp);
            optional = 0;
        }
    }

    if player_chose(g, who, ACT_PRESTIGE | ACT_CONSUME_TRADE) != 0
        && g.p[w].phase_bonus_used == 0
        && (count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards >= 1)
    {
        cidx[num as usize] = -1;
        oidx[num as usize] = -1;
        num += 1;
    }

    if num == 0 {
        return 0;
    }

    if num > 1 || (num == 1 && optional != 0) {
        // C passes the same `&num` for both list and special counts; the
        // special count is written last by extract_choice, so it wins.
        let mut nl = num;
        let mut ns = num;
        ask_player(
            g,
            ctl,
            who,
            CHOICE_CONSUME,
            &mut cidx,
            Some(&mut nl),
            &mut oidx,
            Some(&mut ns),
            optional,
            0,
            0,
        );
        num = ns;
    }

    if g.game_over != 0 {
        return 0;
    }

    if optional != 0 && num == 0 {
        return 0;
    }

    consume_chosen(g, ctl, who, cidx[0], oidx[0]);

    if g.game_over != 0 {
        return 0;
    }

    1
}

/// engine.c:10213
pub fn consume_player(g: &mut Game, ctl: &mut dyn Control, who: i32) {
    let w = who as usize;

    g.turn = who;

    g.p[w].phase_cards = 0;
    g.p[w].phase_vp = 0;
    g.p[w].phase_prestige = 0;

    if player_chose(g, who, ACT_CONSUME_TRADE) != 0 {
        trade_action(g, ctl, who, 0, 1);

        if g.game_over != 0 {
            return;
        }
    }

    while consume_action(g, ctl, who) != 0 {}
}

/// engine.c:10241
pub fn phase_consume(g: &mut Game, ctl: &mut dyn Control) {
    for i in 0..g.num_players {
        ctl.prepare_phase(g, i, PHASE_CONSUME, 0);
    }

    for i in 0..g.num_players {
        consume_player(g, ctl, i);

        if g.game_over != 0 {
            return;
        }
    }

    if g.simulation == 0 {
        for i in 0..g.num_players {
            let p = g.p[i as usize];
            log_rewards(
                g,
                ctl,
                i,
                p.phase_cards,
                p.phase_vp,
                p.phase_prestige,
                Some("for"),
                Some("Consume phase"),
                None,
            );
        }
    }

    clear_temp(g);

    check_goals(g, ctl);

    check_prestige(g);
}
