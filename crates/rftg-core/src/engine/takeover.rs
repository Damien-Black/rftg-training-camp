//! Port of `engine.c` lines 5782-8428.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// engine.c:5782
pub fn settle_declared_takeover(g: &mut Game, who: i32, power: &mut i32) -> i32 {
    let mut i = g.num_takeover - 1;
    while i >= 0 {
        if g.takeover_who[i as usize] == who {
            *power = g.takeover_power[i as usize];
            return g.takeover_target[i as usize];
        }
        i -= 1;
    }
    -1
}

/// engine.c:5808 (`extra` is a card index, -1 for C `NULL`)
pub fn settle_check_takeover(g: &mut Game, ctl: &mut dyn Control, who: i32, extra: i32, no_ask: i32) -> i32 {
    let mut w_list = power_buf();
    let mut list = [0i32; ND];
    let mut special = [0i32; ND];
    let mut num_special = 0i32;
    let mut takeover_rebel = 0;
    let mut takeover_imperium = 0;
    let mut takeover_military = 0;
    let mut takeover_prestige = 0;
    let mut conquer_peaceful = 0;
    let mut bonus;

    if g.simulation != 0 && g.sim_who != who {
        return 0;
    }
    if g.takeover_disabled != 0 {
        return 0;
    }

    let n = get_powers(g, who, PHASE_SETTLE, &mut w_list);
    for i in 0..n as usize {
        let o = w_list[i].o;
        if o.code & P3_TAKEOVER_REBEL != 0 {
            takeover_rebel = 1;
            special[num_special as usize] = w_list[i].c_idx;
            num_special += 1;
        }
        if o.code & P3_TAKEOVER_IMPERIUM != 0 {
            takeover_imperium = 1;
            special[num_special as usize] = w_list[i].c_idx;
            num_special += 1;
        }
        if o.code & P3_TAKEOVER_MILITARY != 0 {
            takeover_military = 1;
            special[num_special as usize] = w_list[i].c_idx;
            num_special += 1;
        }
        if o.code & P3_TAKEOVER_PRESTIGE != 0 && g.p[who as usize].prestige > 0 {
            takeover_prestige = 1;
            special[num_special as usize] = w_list[i].c_idx;
            num_special += 1;
        }
        if o.code & P3_CONQUER_SETTLE != 0 && o.code & P3_NO_TAKEOVER == 0 {
            conquer_peaceful = 1;
        }
    }

    if num_special == 0 {
        return 0;
    }

    let mut n = 0i32;
    for i in 0..g.num_players {
        if i == who {
            continue;
        }
        let mut rebel_vuln = 0;
        let mut all_vuln = 0;
        bonus = 0;

        if takeover_rebel != 0 && count_active_flags(g, i, FLAG_REBEL | FLAG_MILITARY) != 0 {
            rebel_vuln = 1;
        }
        if takeover_imperium != 0 && count_active_flags(g, i, FLAG_IMPERIUM) != 0 {
            all_vuln = 1;
            bonus = 2 * count_active_flags(g, who, FLAG_REBEL | FLAG_MILITARY);
        }
        if takeover_military != 0 && total_military(g, i) > 0 {
            all_vuln = 1;
        }
        if takeover_prestige != 0 {
            all_vuln = 1;
        }
        if rebel_vuln == 0 && all_vuln == 0 {
            continue;
        }

        let mut x = g.p[i as usize].head[WHERE_ACTIVE as usize];
        while x != -1 {
            let c = g.deck[x as usize];
            let next = c.next;
            let d = c.d();
            if c.start_where as i32 != WHERE_ACTIVE
                || d.type_ != TYPE_WORLD
                || (d.flags & FLAG_MILITARY == 0 && conquer_peaceful == 0)
                || (all_vuln == 0 && d.flags & FLAG_REBEL == 0)
                || settle_legal(g, who, x, bonus, 0, 0, 1) == 0
            {
                x = g.deck[x as usize].next as i32;
                continue;
            }
            list[n as usize] = x;
            n += 1;
            x = g.deck[x as usize].next as i32;
        }
    }

    if n == 0 {
        return 0;
    }
    if no_ask != 0 {
        return 1;
    }

    let target = ask_player(
        g,
        ctl,
        who,
        CHOICE_TAKEOVER,
        &mut list,
        Some(&mut n),
        &mut special,
        Some(&mut num_special),
        0,
        0,
        0,
    );
    if g.game_over != 0 {
        return 0;
    }
    if target == -1 {
        return 0;
    }

    let k = g.num_takeover as usize;
    g.takeover_target[k] = target;
    g.takeover_who[k] = who;
    g.takeover_power[k] = special[0];
    g.takeover_defeated[k] = 0;
    g.num_takeover += 1;

    if g.simulation == 0 {
        if extra != -1 {
            let msg = format!(
                "{} uses {} to attempt to take over a world.\n",
                g.name(who),
                g.d(extra).name
            );
            message_add(g, ctl, &msg);
        }
        let msg = format!(
            "{} uses {} to attempt takeover of {}.\n",
            g.name(who),
            g.d(special[0]).name,
            g.d(target).name
        );
        message_add_formatted(g, ctl, &msg, FORMAT_TAKEOVER);
    }

    takeover_callback(g, ctl, special[0], target);
    1
}

/// engine.c:6040
pub fn upgrade_legal(g: &mut Game, replacement: i32, old: i32) -> i32 {
    let c = g.d(old);
    let b = g.d(replacement);
    if c.type_ != TYPE_WORLD {
        return 0;
    }
    if b.type_ != TYPE_WORLD {
        return 0;
    }
    if c.flags & FLAG_MILITARY != 0 {
        return 0;
    }
    if b.flags & FLAG_MILITARY != 0 {
        return 0;
    }
    if c.good_type != GOOD_ANY && b.good_type != GOOD_ANY && c.good_type != b.good_type {
        return 0;
    }
    if (c.good_type == 0 || b.good_type == 0) && c.good_type != b.good_type {
        return 0;
    }
    if b.cost < c.cost {
        return 0;
    }
    if b.cost > c.cost + 3 {
        return 0;
    }
    1
}

/// engine.c:6081
pub fn upgrade_chosen(g: &mut Game, ctl: &mut dyn Control, who: i32, replacement: i32, old: i32) -> i32 {
    if upgrade_legal(g, replacement, old) == 0 {
        return 0;
    }
    if g.simulation == 0 {
        let msg = format!(
            "{} uses Terraforming Engineers to replace {} with {}.\n",
            g.name(who),
            g.d(old).name,
            g.d(replacement).name
        );
        message_add(g, ctl, &msg);
    }
    if g.deck[old as usize].num_goods != 0 {
        let mut x = g.p[who as usize].head[WHERE_GOOD as usize];
        while x != -1 {
            if g.deck[x as usize].covering as i32 == old {
                move_card(g, x, -1, WHERE_DISCARD);
            }
            x = g.deck[x as usize].next as i32;
        }
        g.deck[old as usize].num_goods = 0;
    }
    if g.d(old).flags & FLAG_START_SAVE != 0 {
        for i in 0..g.deck_size {
            if g.deck[i as usize].where_ as i32 == WHERE_SAVED {
                move_card(g, i, -1, WHERE_DISCARD);
            }
        }
    }
    move_card(g, old, -1, WHERE_DISCARD);
    place_card(g, ctl, who, replacement);
    gain_prestige(g, ctl, who, 1, Some("Terraforming Engineers"));
    1
}

/// engine.c:6161
pub fn upgrade_available(g: &mut Game, who: i32) -> i32 {
    let w = who as usize;
    if count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards <= 0 {
        return 0;
    }
    let mut x = g.p[w].head[WHERE_HAND as usize];
    while x != -1 {
        let cd = g.d(x);
        if cd.type_ == TYPE_WORLD && cd.flags & FLAG_MILITARY == 0 {
            let mut y = g.p[w].head[WHERE_ACTIVE as usize];
            while y != -1 {
                let b = g.deck[y as usize];
                let bd = b.d();
                if b.start_where as i32 == WHERE_ACTIVE
                    && bd.type_ == TYPE_WORLD
                    && bd.flags & FLAG_MILITARY == 0
                    && upgrade_legal(g, x, y) != 0
                {
                    return 1;
                }
                y = g.deck[y as usize].next as i32;
            }
        }
        x = g.deck[x as usize].next as i32;
    }
    0
}

/// engine.c:6219
pub fn upgrade_world(g: &mut Game, ctl: &mut dyn Control, who: i32) -> i32 {
    let w = who as usize;
    let mut special = [0i32; ND];
    let mut num_special = 0i32;
    let mut list = [0i32; ND];
    let mut n = 0i32;

    if count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards <= 0 {
        return 0;
    }
    let mut x = g.p[w].head[WHERE_HAND as usize];
    while x != -1 {
        let cd = g.d(x);
        if cd.type_ == TYPE_WORLD && cd.flags & FLAG_MILITARY == 0 {
            let mut y = g.p[w].head[WHERE_ACTIVE as usize];
            while y != -1 {
                let b = g.deck[y as usize];
                let bd = b.d();
                if b.start_where as i32 == WHERE_ACTIVE
                    && bd.type_ == TYPE_WORLD
                    && bd.flags & FLAG_MILITARY == 0
                    && upgrade_legal(g, x, y) != 0
                {
                    if !special[..num_special as usize].contains(&y) {
                        special[num_special as usize] = y;
                        num_special += 1;
                    }
                    if !list[..n as usize].contains(&x) {
                        list[n as usize] = x;
                        n += 1;
                    }
                }
                y = g.deck[y as usize].next as i32;
            }
        }
        x = g.deck[x as usize].next as i32;
    }

    if n == 0 {
        return 0;
    }
    ask_player(
        g,
        ctl,
        who,
        CHOICE_UPGRADE,
        &mut list,
        Some(&mut n),
        &mut special,
        Some(&mut num_special),
        0,
        0,
        0,
    );
    if g.game_over != 0 {
        return 0;
    }
    if n == 0 {
        return 0;
    }
    upgrade_chosen(g, ctl, who, list[0], special[0]);
    1
}

/// engine.c:6320
pub fn settle_bonus(g: &mut Game, ctl: &mut dyn Control, who: i32, world: i32, takeover: i32, simulated: i32) {
    let w = who as usize;
    let mut w_list = power_buf();
    let mut explore = 0;
    let cd = g.d(world);

    if cd.flags & FLAG_DISCARD_PRODUCE != 0 {
        discard_produce(g, ctl, who, world, -1, 0);
        if g.game_over != 0 {
            return;
        }
    }

    let n = get_powers(g, who, PHASE_SETTLE, &mut w_list);

    let cur = g.cur_action;
    if player_chose(g, who, cur) != 0 && g.p[w].phase_bonus_used == 0 {
        draw_card(g, ctl, who, Some("his Settle bonus"));
        g.p[w].phase_bonus_used = 1;
    }

    for i in 0..n as usize {
        let o = w_list[i].o;
        let name: &str = &g.d(w_list[i].c_idx).name;

        if o.code & P3_DRAW_AFTER != 0 {
            draw_cards(g, ctl, who, o.value, Some(name));
        }
        if o.code & P3_PRESTIGE_REBEL != 0 && cd.flags & FLAG_REBEL != 0 && cd.flags & FLAG_MILITARY != 0 {
            gain_prestige(g, ctl, who, o.value, Some(name));
        }
        if o.code & P3_PRODUCE_PRESTIGE != 0 && cd.good_type > 0 && cd.flags & FLAG_WINDFALL == 0 {
            gain_prestige(g, ctl, who, o.value, Some(name));
        }
        if o.code & P3_EXPLORE_AFTER != 0 {
            draw_cards(g, ctl, who, o.value, Some(name));
            explore += 1;
        }
        if takeover == 0
            && o.code & P3_AUTO_PRODUCE != 0
            && cd.good_type > 0
            && cd.flags & FLAG_WINDFALL == 0
        {
            add_good(g, ctl, world);
        }
    }

    if explore != 0 && simulated == 0 {
        player_discard(g, ctl, who, explore);
        if g.simulation == 0 {
            let msg = format!("{} discards {} card{}.\n", g.name(who), explore, plural(explore));
            message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
        }
        if g.game_over != 0 {
            return;
        }
    }
}

/// engine.c:6448
pub fn flip_world(g: &mut Game, ctl: &mut dyn Control, who: i32) {
    let which = if g.simulation != 0 { first_draw(g, ctl) } else { random_draw(g, ctl) };
    if which == -1 {
        return;
    }
    let cd = g.d(which);
    if g.simulation == 0 {
        let msg = format!("{} flips {}.\n", g.name(who), cd.name);
        message_add(g, ctl, &msg);
    }
    if draw_empty(g) != 0 {
        refresh_draw(g, ctl);
    }
    if cd.type_ == TYPE_WORLD && cd.flags & FLAG_MILITARY == 0 {
        place_card(g, ctl, who, which);
        settle_bonus(g, ctl, who, which, 0, 0);
        if g.game_over != 0 {
            return;
        }
        if g.simulation == 0 {
            let msg = format!("{} places {} at zero cost.\n", g.name(who), cd.name);
            message_add(g, ctl, &msg);
        }
        g.deck[which as usize].misc &= !MISC_UNPAID;
    } else {
        move_card(g, which, who, WHERE_HAND);
        g.deck[which as usize].misc &= !MISC_KNOWN_MASK;
        g.deck[which as usize].misc |= 1 << who;
        if g.simulation == 0 {
            let msg = format!("{} takes {} into hand.\n", g.name(who), cd.name);
            message_add(g, ctl, &msg);
        }
    }
}

/// engine.c:6542
pub fn settle_finish(g: &mut Game, ctl: &mut dyn Control, who: i32, world: i32, mil_only: i32, special: i32, mil_bonus_or_takeover_power: i32) {
    let mut world = world;
    let mut mil_bonus_or_takeover_power = mil_bonus_or_takeover_power;
    let mut takeover = 0;
    // C `o_ptr`: after the loop it points at the last power examined (even
    // if no special placement power matched), or stays NULL.
    let mut o: Option<Power> = None;

    if world == -1 {
        world = settle_declared_takeover(g, who, &mut mil_bonus_or_takeover_power);
        if world != -1 {
            takeover = 1;
        }
    }

    if special != -1 {
        for p in g.d(special).powers.iter() {
            o = Some(*p);
            if p.phase != PHASE_SETTLE {
                continue;
            }
            if p.code & (P3_PLACE_TWO | P3_PLACE_ZERO | P3_PLACE_MILITARY | P3_PLACE_LEFTOVER) != 0 {
                break;
            }
        }
    }

    if world != -1 {
        let zero = matches!(o, Some(p) if p.code & P3_PLACE_ZERO != 0);
        if !zero {
            pay_settle(g, ctl, who, world, mil_only, mil_bonus_or_takeover_power);
        } else {
            g.deck[world as usize].misc &= !MISC_UNPAID;
            if g.simulation == 0 {
                let msg = format!("{} places {} at zero cost.\n", g.name(who), g.d(world).name);
                message_add(g, ctl, &msg);
            }
        }
    }

    if g.game_over != 0 {
        return;
    }

    if world != -1 && takeover == 0 {
        settle_bonus(g, ctl, who, world, 0, 0);
        if g.game_over != 0 {
            return;
        }
    }

    if matches!(o, Some(p) if p.code & P3_DISCARD != 0) {
        move_card(g, special, -1, WHERE_DISCARD);
        if g.simulation == 0 {
            let msg = format!("{} discards {}.\n", g.name(who), g.d(special).name);
            message_add(g, ctl, &msg);
        }
        check_goal_loss(g, ctl, who, GOAL_MOST_DEVEL);
    }
}

/// Ask for a `CHOICE_PLACE` among `list[..n]` (shared by `settle_chosen`).
fn ask_place(g: &mut Game, ctl: &mut dyn Control, who: i32, c_idx: i32, list: &mut [i32], n: i32) -> Option<()> {
    let mut n = n;
    if n != 0 {
        let r = ask_player(g, ctl, who, CHOICE_PLACE, list, Some(&mut n), &mut [], None, PHASE_SETTLE, c_idx, 1);
        g.p[who as usize].placing = r;
        if g.game_over != 0 {
            return None;
        }
    }
    Some(())
}

/// engine.c:6653
pub fn settle_chosen(g: &mut Game, ctl: &mut dyn Control, who: i32, first: i32, c_idx: i32, o_idx: i32) {
    let w = who as usize;
    let mut list = [0i32; ND];
    let o = g.d(c_idx).powers[o_idx as usize];

    g.deck[c_idx as usize].misc |= 1 << (MISC_USED_SHIFT + o_idx);

    if o.code & P3_PLACE_TWO != 0 {
        g.p[w].placing = -1;
        let mut n = 0i32;
        let mut x = g.p[w].head[WHERE_HAND as usize];
        while x != -1 {
            if g.d(x).type_ == TYPE_WORLD && settle_legal(g, who, x, 0, 0, 0, 0) != 0 {
                list[n as usize] = x;
                n += 1;
            }
            x = g.deck[x as usize].next as i32;
        }
        if ask_place(g, ctl, who, c_idx, &mut list, n).is_none() {
            return;
        }
        if g.p[w].placing == -1 {
            if settle_check_takeover(g, ctl, who, c_idx, 0) != 0 {
                settle_finish(g, ctl, who, -1, 0, c_idx, 0);
            }
            if g.game_over != 0 {
                return;
            }
        } else {
            let placing = g.p[w].placing;
            place_card(g, ctl, who, placing);
            let placing = g.p[w].placing;
            settle_finish(g, ctl, who, placing, 0, c_idx, 0);
            if g.game_over != 0 {
                return;
            }
        }
    }

    if o.code & P3_PLACE_MILITARY != 0 {
        g.p[w].placing = -1;
        let mut n = 0i32;
        let mut x = g.p[w].head[WHERE_HAND as usize];
        while x != -1 {
            if g.d(x).type_ == TYPE_WORLD && settle_legal(g, who, x, 0, 1, 0, 0) != 0 {
                list[n as usize] = x;
                n += 1;
            }
            x = g.deck[x as usize].next as i32;
        }
        if ask_place(g, ctl, who, c_idx, &mut list, n).is_none() {
            return;
        }
        if g.p[w].placing != -1 {
            if g.simulation == 0 {
                let msg = format!("{} uses {} to place an additional world.\n", g.name(who), g.d(c_idx).name);
                message_add(g, ctl, &msg);
            }
            let placing = g.p[w].placing;
            place_card(g, ctl, who, placing);
            let placing = g.p[w].placing;
            settle_finish(g, ctl, who, placing, 1, c_idx, 0);
            if g.game_over != 0 {
                return;
            }
        }
    }

    if o.code & P3_PLACE_LEFTOVER != 0 {
        let mil_spent = g.d(first).cost;
        g.p[w].placing = -1;
        let mut n = 0i32;
        let mut x = g.p[w].head[WHERE_HAND as usize];
        while x != -1 {
            let xd = g.d(x);
            if xd.type_ == TYPE_WORLD && xd.flags & FLAG_MILITARY != 0 {
                let mil_spent_spec = strength_first(g, who, first, x);
                let mut mil_bonus = mil_spent - mil_spent_spec;
                if mil_bonus < 0 {
                    mil_bonus = 0;
                }
                if settle_legal(g, who, x, -mil_bonus, 1, 0, 0) != 0 {
                    list[n as usize] = x;
                    n += 1;
                }
            }
            x = g.deck[x as usize].next as i32;
        }
        if ask_place(g, ctl, who, c_idx, &mut list, n).is_none() {
            return;
        }
        if g.p[w].placing != -1 {
            if g.simulation == 0 {
                let msg = format!("{} uses {} to place an additional world.\n", g.name(who), g.d(c_idx).name);
                message_add(g, ctl, &msg);
            }
            let placing = g.p[w].placing;
            place_card(g, ctl, who, placing);
            let placing = g.p[w].placing;
            let mil_spent_spec = strength_first(g, who, first, placing);
            let mut mil_bonus = mil_spent - mil_spent_spec;
            if mil_bonus < 0 {
                mil_bonus = 0;
            }
            let placing = g.p[w].placing;
            settle_finish(g, ctl, who, placing, 1, c_idx, -mil_bonus);
            if g.game_over != 0 {
                return;
            }
        }
    }

    if o.code & P3_PLACE_ZERO != 0 {
        g.p[w].placing = -1;
        let mut n = 0i32;
        let mut x = g.p[w].head[WHERE_HAND as usize];
        while x != -1 {
            let xd = g.d(x);
            if xd.type_ == TYPE_WORLD && xd.good_type != GOOD_ALIEN && settle_legal(g, who, x, 0, 0, 1, 0) != 0 {
                list[n as usize] = x;
                n += 1;
            }
            x = g.deck[x as usize].next as i32;
        }
        if ask_place(g, ctl, who, c_idx, &mut list, n).is_none() {
            return;
        }
        if g.p[w].placing != -1 {
            let placing = g.p[w].placing;
            place_card(g, ctl, who, placing);
            if g.simulation == 0 {
                let msg = format!("{} uses {} to place an additional world.\n", g.name(who), g.d(c_idx).name);
                message_add(g, ctl, &msg);
            }
            let placing = g.p[w].placing;
            settle_finish(g, ctl, who, placing, 0, c_idx, 0);
            if g.game_over != 0 {
                return;
            }
        }
    }

    if o.code & P3_UPGRADE_WORLD != 0 {
        upgrade_world(g, ctl, who);
    }

    if o.code & P3_FLIP_ZERO != 0 {
        flip_world(g, ctl, who);
    }
}

/// engine.c:6993
pub fn settle_action(g: &mut Game, ctl: &mut dyn Control, who: i32, world: i32) -> i32 {
    let w = who as usize;
    let mut world = world;
    let mut w_list = power_buf();
    let mut num = 0i32;
    let mut takeover_power = 0i32;
    let mut cidx = [0i32; ND];
    let mut oidx = [0i32; ND];

    let handsize = count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards;

    if world == -1 {
        world = settle_declared_takeover(g, who, &mut takeover_power);
    }

    let n = get_powers(g, who, PHASE_SETTLE, &mut w_list);

    for i in 0..n as usize {
        let wp = w_list[i];
        let o = wp.o;

        if world != -1 && o.code & P3_PLACE_TWO != 0 {
            if settle_check_takeover(g, ctl, who, world, 1) != 0 {
                cidx[num as usize] = wp.c_idx;
                oidx[num as usize] = wp.o_idx;
                num += 1;
                continue;
            }
            if g.game_over != 0 {
                return 0;
            }
            if handsize == 0 {
                continue;
            }
            let mut x = g.p[w].head[WHERE_HAND as usize];
            while x != -1 {
                if g.d(x).type_ == TYPE_WORLD && settle_legal(g, who, x, 0, 0, 0, 0) != 0 {
                    cidx[num as usize] = wp.c_idx;
                    oidx[num as usize] = wp.o_idx;
                    num += 1;
                    break;
                }
                x = g.deck[x as usize].next as i32;
            }
        }

        if world != -1 && o.code & P3_PLACE_MILITARY != 0 {
            if handsize == 0 {
                continue;
            }
            let mut x = g.p[w].head[WHERE_HAND as usize];
            while x != -1 {
                if g.d(x).type_ == TYPE_WORLD && settle_legal(g, who, x, 0, 1, 0, 0) != 0 {
                    cidx[num as usize] = wp.c_idx;
                    oidx[num as usize] = wp.o_idx;
                    num += 1;
                    break;
                }
                x = g.deck[x as usize].next as i32;
            }
        }

        if world != -1
            && g.p[w].military_spent > 0
            && g.d(world).flags & FLAG_MILITARY != 0
            && o.code & P3_PLACE_LEFTOVER != 0
        {
            if handsize == 0 {
                continue;
            }
            let mil_spent = g.d(world).cost;
            let mut x = g.p[w].head[WHERE_HAND as usize];
            while x != -1 {
                let xd = g.d(x);
                if xd.type_ == TYPE_WORLD && xd.flags & FLAG_MILITARY != 0 {
                    let mil_spent_spec = strength_first(g, who, world, x);
                    let mut mil_bonus = mil_spent - mil_spent_spec;
                    if mil_bonus < 0 {
                        mil_bonus = 0;
                    }
                    if settle_legal(g, who, x, -mil_bonus, 1, 0, 0) != 0 {
                        cidx[num as usize] = wp.c_idx;
                        oidx[num as usize] = wp.o_idx;
                        num += 1;
                        break;
                    }
                }
                x = g.deck[x as usize].next as i32;
            }
        }

        if o.code & P3_UPGRADE_WORLD != 0 && upgrade_available(g, who) != 0 {
            cidx[num as usize] = wp.c_idx;
            oidx[num as usize] = wp.o_idx;
            num += 1;
        }

        if o.code & P3_PLACE_ZERO != 0 {
            if handsize == 0 {
                continue;
            }
            let mut x = g.p[w].head[WHERE_HAND as usize];
            while x != -1 {
                if g.d(x).type_ == TYPE_WORLD
                    && settle_legal(g, who, x, 0, 0, 1, 0) != 0
                    && g.d(x).good_type != GOOD_ALIEN
                {
                    cidx[num as usize] = wp.c_idx;
                    oidx[num as usize] = wp.o_idx;
                    num += 1;
                    break;
                }
                x = g.deck[x as usize].next as i32;
            }
        }

        if world == -1 && o.code & P3_FLIP_ZERO != 0 {
            cidx[num as usize] = wp.c_idx;
            oidx[num as usize] = wp.o_idx;
            num += 1;
        }
    }

    if num == 0 {
        return 0;
    }

    // C passes the same pointer for both counts; the special count is
    // written last by extract_choice.
    let mut num_s = num;
    ask_player(g, ctl, who, CHOICE_SETTLE, &mut cidx, Some(&mut num), &mut oidx, Some(&mut num_s), 0, 0, 0);
    num = num_s;

    if g.game_over != 0 {
        return 0;
    }
    if num == 0 {
        return 0;
    }

    settle_chosen(g, ctl, who, world, cidx[0], oidx[0]);
    if g.game_over != 0 {
        return 0;
    }
    1
}

/// engine.c:7242
pub fn settle_extra(g: &mut Game, ctl: &mut dyn Control, who: i32, world: i32) {
    while settle_action(g, ctl, who, world) != 0 {}
}

/// engine.c:7256
pub fn defend_callback(g: &mut Game, ctl: &mut dyn Control, who: i32, deficit: i32, list: &mut [i32], num: i32, special: &mut [i32], num_special: i32) -> i32 {
    let w = who as usize;
    let mut military = 0;
    let mut hand_military = 0;
    let mut g_list = [0i32; ND];
    let mut consume_special = [0i32; 2];

    for i in 0..num_special as usize {
        let s = special[i];
        let d = g.d(s);
        for (j, o) in d.powers.iter().enumerate() {
            let o = *o;
            let j = j as i32;
            if o.phase != PHASE_SETTLE {
                continue;
            }
            if o.code == (P3_DISCARD | P3_EXTRA_MILITARY) {
                move_card(g, s, -1, WHERE_DISCARD);
                if g.simulation == 0 {
                    let msg = format!("{} discards {} for extra military.\n", g.name(who), d.name);
                    message_add(g, ctl, &msg);
                }
                check_goal_loss(g, ctl, who, GOAL_MOST_DEVEL);
                military += o.value;
                g.p[w].bonus_military += o.value;
            }
            if o.code & P3_MILITARY_HAND != 0 {
                g.deck[s as usize].misc |= 1 << (MISC_USED_SHIFT + j);
                hand_military += o.value;
            }
            if o.code & P3_CONSUME_RARE != 0 {
                g.deck[s as usize].misc |= 1 << (MISC_USED_SHIFT + j);
                military += o.value;
                g.p[w].bonus_military += o.value;
            }
            if o.code & P3_CONSUME_ALIEN != 0 {
                g.deck[s as usize].misc |= 1 << (MISC_USED_SHIFT + j);
                military += o.value;
                g.p[w].bonus_military += o.value;
                if g.simulation == 0 {
                    let msg = format!("{} discards a Rare good for extra military.\n", g.name(who));
                    message_add(g, ctl, &msg);
                }
            }
            if o.code & P3_CONSUME_PRESTIGE != 0 {
                g.deck[s as usize].misc |= 1 << (MISC_USED_SHIFT + j);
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

    hand_military -= g.p[w].hand_military_spent;

    if num > hand_military {
        return 0;
    }

    g.p[w].bonus_military += num;
    military += num;

    if g.simulation == 0 && num > 0 {
        if ctl.has_private_message(who) {
            for i in 0..num as usize {
                let msg = format!("{} discards {}.\n", g.name(who), g.d(list[i]).name);
                ctl.private_message(g, who, &msg, FORMAT_DISCARD);
            }
        }
        let msg = format!("{} pays {} for extra military.\n", g.name(who), num);
        message_add(g, ctl, &msg);
    }

    if g.simulation != 0 {
        g.p[w].fake_discards += num;
    } else {
        for i in 0..num as usize {
            move_card(g, list[i], -1, WHERE_DISCARD);
        }
    }

    for i in 0..num_special as usize {
        let s = special[i];
        let d = g.d(s);
        for (j, o) in d.powers.iter().enumerate() {
            let j = j as i32;
            if o.phase != PHASE_SETTLE {
                continue;
            }
            let mut num_goods = 0;
            if o.code & P3_CONSUME_RARE != 0 {
                num_goods = get_goods(g, who, &mut g_list, GOOD_RARE);
            }
            // Note: C's if/else structure means a power with only
            // CONSUME_RARE falls into the `else continue` below.
            if o.code & P3_CONSUME_ALIEN != 0 {
                num_goods = get_goods(g, who, &mut g_list, GOOD_ALIEN);
            } else {
                continue;
            }

            consume_special[0] = s;
            consume_special[1] = j;
            let mut num_consume_special = 2;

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

            good_chosen(g, ctl, who, s, j, 1, 1, &mut g_list, num_goods);
        }
    }

    if military > deficit {
        return 2;
    }
    1
}

/// engine.c:7511
pub fn defend_takeover(g: &mut Game, ctl: &mut dyn Control, who: i32, world: i32, attacker: i32, deficit: i32) {
    let w = who as usize;
    let mut w_list = power_buf();
    let mut list = [0i32; ND];
    let mut special = [0i32; ND];
    let mut num_special = 0i32;
    let mut max = 0;
    let mut hand_military = 0;

    let amt = g.p[w].hand_military_spent;

    let mut x = g.p[w].start_head[WHERE_ACTIVE as usize];
    while x != -1 {
        let d = g.d(x);
        for (i, o) in d.powers.iter().enumerate() {
            let i = i as i32;
            if o.phase != PHASE_SETTLE {
                continue;
            }
            if g.deck[x as usize].misc & (1 << (MISC_USED_SHIFT + i)) == 0 {
                continue;
            }
            if o.code & P3_MILITARY_HAND != 0 && o.value > amt {
                g.deck[x as usize].misc &= !(1 << (MISC_USED_SHIFT + i));
                break;
            }
        }
        x = g.deck[x as usize].start_next as i32;
    }

    let n = get_powers(g, who, PHASE_SETTLE, &mut w_list);
    for i in 0..n as usize {
        let o = w_list[i].o;
        if o.code == (P3_DISCARD | P3_EXTRA_MILITARY) {
            special[num_special as usize] = w_list[i].c_idx;
            num_special += 1;
            max += o.value;
        }
        if o.code & P3_MILITARY_HAND != 0 {
            special[num_special as usize] = w_list[i].c_idx;
            num_special += 1;
            hand_military += o.value;
        }
        if o.code & P3_CONSUME_PRESTIGE != 0 {
            if g.p[w].prestige == 0 {
                continue;
            }
            special[num_special as usize] = w_list[i].c_idx;
            num_special += 1;
            max += o.value;
        }
        if o.code & P3_CONSUME_RARE != 0 {
            if has_good(g, who, GOOD_RARE) == 0 {
                continue;
            }
            special[num_special as usize] = w_list[i].c_idx;
            num_special += 1;
            max += o.value;
        }
        if o.code & P3_CONSUME_ALIEN != 0 {
            if has_good(g, who, GOOD_ALIEN) == 0 {
                continue;
            }
            special[num_special as usize] = w_list[i].c_idx;
            num_special += 1;
            max += o.value;
        }
    }

    let hand_size = count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards;
    if hand_military > hand_size {
        hand_military = hand_size;
    }
    max += hand_military;

    if max <= deficit {
        return;
    }

    let mut n = get_player_area(g, who, &mut list, WHERE_HAND);
    for _ in 0..(g.p[w].fake_hand - g.p[w].fake_discards) {
        list[n as usize] = -1;
        n += 1;
    }
    if g.p[w].fake_discards > g.p[w].fake_hand {
        n -= g.p[w].fake_discards - g.p[w].fake_hand;
    }
    if hand_military == 0 {
        n = 0;
    }

    ask_player(
        g,
        ctl,
        who,
        CHOICE_DEFEND,
        &mut list,
        Some(&mut n),
        &mut special,
        Some(&mut num_special),
        world,
        attacker,
        deficit,
    );
    if g.game_over != 0 {
        return;
    }

    defend_callback(g, ctl, who, deficit, &mut list, n, &mut special, num_special);
}

/// engine.c:7692
pub fn resolve_takeover(g: &mut Game, ctl: &mut dyn Control, who: i32, world: i32, special: i32, defeated: i32, simulated: i32) -> i32 {
    let w = who as usize;
    let mut defeated = defeated;
    let mut defense = 0;
    let mut prestige = 0;
    let mut prestige_reason = String::new();
    let mut attack = 0;
    // C `o_ptr`: last power examined (NULL if the card has no powers).
    let mut o: Option<Power> = None;

    let sd = g.d(special);
    for p in sd.powers.iter() {
        o = Some(*p);
        let name: &str = &sd.name;
        if p.phase != PHASE_SETTLE {
            continue;
        }
        if p.code & P3_TAKEOVER_IMPERIUM != 0 {
            break;
        }
        if p.code & P3_TAKEOVER_PRESTIGE != 0 {
            prestige += p.value;
            prestige_reason = name.to_string();
            break;
        }
        if p.code & (P3_TAKEOVER_REBEL | P3_TAKEOVER_MILITARY) != 0 {
            if p.code & P3_DESTROY != 0 {
                prestige += 2;
                prestige_reason = name.to_string();
            }
            break;
        }
    }

    let wd = g.d(world);
    {
        let c = g.deck[world as usize];
        if c.where_ != c.start_where || c.owner != c.start_owner {
            defeated = 1;
            if g.simulation == 0 {
                let msg = format!(
                    "Takeover of {} is defeated because the world has been moved.\n",
                    wd.name
                );
                message_add_formatted(g, ctl, &msg, FORMAT_TAKEOVER);
            }
        }
    }

    if defeated == 0 {
        let owner = g.deck[world as usize].owner as i32;
        defense = strength_against(g, owner, world, -1, 1);
    }
    if defeated == 0 {
        attack = strength_against(g, who, world, special, 0);
    }

    if g.simulation == 0 && defeated == 0 {
        let msg = format!("{} attacks {} with {} military.\n", g.name(who), wd.name, attack);
        message_add(g, ctl, &msg);
    }

    if defeated == 0 && attack >= defense && simulated == 0 {
        let owner = g.deck[world as usize].owner as i32;
        defend_takeover(g, ctl, owner, world, who, attack - defense);
        if g.game_over != 0 {
            return 0;
        }
    }

    if defeated == 0 {
        let owner = g.deck[world as usize].owner as i32;
        defense = strength_against(g, owner, world, -1, 1);
    }

    if wd.flags & FLAG_MILITARY == 0 {
        if prestige != 0 {
            prestige_reason.push_str(" and Imperium Invasion Fleet");
        } else {
            prestige_reason = "Imperium Invasion Fleet".to_string();
        }
        prestige += 2;
    }

    if g.simulation == 0 && defeated == 0 {
        let owner = g.deck[world as usize].owner as i32;
        let msg = format!("{} defends {} with {} military.\n", g.name(owner), wd.name, defense);
        message_add(g, ctl, &msg);
    }

    if defeated != 0 || attack < defense {
        if g.simulation == 0 {
            let msg = format!("{} fails to takeover {}.\n", g.name(who), wd.name);
            message_add_formatted(g, ctl, &msg, FORMAT_TAKEOVER);
        }
        return 0;
    }

    let o = match o {
        Some(o) => o,
        None => panic!("resolve_takeover: takeover card has no powers"),
    };

    if o.code & P3_DESTROY != 0 {
        if g.simulation == 0 {
            let msg = format!("{} destroys {}.\n", g.name(who), wd.name);
            message_add_formatted(g, ctl, &msg, FORMAT_TAKEOVER);
        }
        move_card(g, world, -1, WHERE_DISCARD);
        if prestige != 0 {
            gain_prestige(g, ctl, who, prestige, Some(&prestige_reason));
        }
        settle_bonus(g, ctl, who, world, 1, simulated);
        if g.game_over != 0 {
            return 0;
        }
        if wd.flags & FLAG_START_SAVE != 0 {
            for i in 0..g.deck_size {
                if g.deck[i as usize].where_ as i32 == WHERE_SAVED {
                    move_card(g, i, -1, WHERE_DISCARD);
                }
            }
        }
        if g.deck[world as usize].num_goods != 0 {
            let so = g.deck[world as usize].start_owner as i32;
            let mut x = g.p[so as usize].head[WHERE_GOOD as usize];
            while x != -1 {
                if g.deck[x as usize].covering as i32 == world {
                    move_card(g, x, -1, WHERE_DISCARD);
                }
                x = g.deck[x as usize].next as i32;
            }
            g.deck[world as usize].num_goods = 0;
        }
        return 1;
    }

    move_card(g, world, who, WHERE_ACTIVE);
    g.deck[world as usize].order = g.p[w].table_order as i8;
    g.p[w].table_order += 1;

    if g.simulation == 0 {
        let msg = format!("{} takes over {}.\n", g.name(who), wd.name);
        message_add_formatted(g, ctl, &msg, FORMAT_TAKEOVER);
    }

    if g.deck[world as usize].num_goods != 0 {
        let so = g.deck[world as usize].start_owner as i32;
        let mut x = g.p[so as usize].head[WHERE_GOOD as usize];
        while x != -1 {
            if g.deck[x as usize].covering as i32 == world {
                move_card(g, x, who, WHERE_GOOD);
            }
            x = g.deck[x as usize].next as i32;
        }
    }

    if wd.flags & FLAG_START_SAVE != 0 {
        for i in 0..g.deck_size {
            if g.deck[i as usize].where_ as i32 == WHERE_SAVED {
                move_card(g, i, who, WHERE_SAVED);
                g.deck[i as usize].misc &= !MISC_KNOWN_MASK;
                g.deck[i as usize].misc |= 1 << who;
            }
        }
    }

    if prestige != 0 {
        gain_prestige(g, ctl, who, prestige, Some(&prestige_reason));
    }

    settle_bonus(g, ctl, who, world, 1, simulated);
    if g.game_over != 0 {
        return 0;
    }
    1
}

/// engine.c:7999
pub fn resolve_takeovers(g: &mut Game, ctl: &mut dyn Control) {
    let mut w_list = power_buf();
    let mut list = [0i32; MAX_TAKEOVER as usize];
    let mut special = [0i32; MAX_TAKEOVER as usize];

    if g.num_takeover == 0 {
        return;
    }

    for i in 0..g.num_takeover as usize {
        list[i] = g.takeover_target[i];
        special[i] = g.takeover_power[i];
    }

    let mut num = g.num_takeover;

    for i in 0..g.num_players {
        let iu = i as usize;
        if g.p[iu].prestige == 0 {
            continue;
        }
        let n = get_powers(g, i, PHASE_SETTLE, &mut w_list);
        for j in 0..n as usize {
            let o = w_list[j].o;
            let c_idx = w_list[j].c_idx;
            if o.code & P3_PREVENT_TAKEOVER == 0 {
                continue;
            }
            g.deck[c_idx as usize].misc |= 1 << (MISC_USED_SHIFT + w_list[j].o_idx);

            // C passes the same pointer for both counts; the special count
            // is written last by extract_choice.
            let mut num_s = num;
            ask_player(g, ctl, i, CHOICE_TAKEOVER_PREVENT, &mut list, Some(&mut num), &mut special, Some(&mut num_s), 0, 0, 0);
            num = num_s;

            if g.game_over != 0 {
                return;
            }
            if num == 0 {
                continue;
            }

            spend_prestige(g, ctl, i, 1);

            for k in 0..g.num_takeover as usize {
                if special[0] == g.takeover_power[k] {
                    g.takeover_defeated[k] = 1;
                }
            }

            if g.simulation == 0 {
                let msg = format!(
                    "{} spends prestige to defeat takeover of {}.\n",
                    g.name(i),
                    g.d(list[0]).name
                );
                message_add_formatted(g, ctl, &msg, FORMAT_TAKEOVER);
            }
        }
    }

    let mut i = 0usize;
    while i < g.num_takeover as usize {
        if resolve_takeover(
            g,
            ctl,
            g.takeover_who[i],
            g.takeover_target[i],
            g.takeover_power[i],
            g.takeover_defeated[i],
            0,
        ) == 0
        {
            for j in i + 1..g.num_takeover as usize {
                if g.takeover_who[i] == g.takeover_who[j] {
                    g.takeover_defeated[j] = 1;
                    if g.simulation == 0 {
                        let msg = format!(
                            "Takeover of {} is defeated because takeover of {} failed.\n",
                            g.d(list[j]).name,
                            g.d(list[i]).name
                        );
                        message_add_formatted(g, ctl, &msg, FORMAT_TAKEOVER);
                    }
                }
            }
        }
        i += 1;
    }

    g.num_takeover = 0;
}

/// engine.c:8131
pub fn phase_settle(g: &mut Game, ctl: &mut dyn Control) {
    let mut list = [0i32; ND];
    let mut asked = [0i32; NP];
    let mut n = 0i32;

    for i in 0..g.num_players {
        let iu = i as usize;
        g.turn = i;
        g.p[iu].placing = -1;
        asked[iu] = 0;
        let act = ACT_PRESTIGE | g.cur_action;
        if player_chose(g, i, act) != 0 {
            g.p[iu].bonus_military += 2;
        }
    }

    if g.simulation != 0 {
        for i in 0..g.num_players {
            if i == g.sim_who {
                continue;
            }
            g.turn = i;
            n = 0;
            let r = ask_player(g, ctl, i, CHOICE_PLACE, &mut list, Some(&mut n), &mut [], None, PHASE_SETTLE, -1, 0);
            g.p[i as usize].placing = r;
        }
    }

    for i in 0..g.num_players {
        if g.simulation != 0 && i != g.sim_who {
            continue;
        }
        n = 0;
        let mut x = g.p[i as usize].head[WHERE_HAND as usize];
        while x != -1 {
            if g.d(x).type_ == TYPE_WORLD && settle_legal(g, i, x, 0, 0, 0, 0) != 0 {
                list[n as usize] = x;
                n += 1;
            }
            x = g.deck[x as usize].next as i32;
        }
        if g.simulation != 0 && n == 0 {
            continue;
        }
        send_choice(g, ctl, i, CHOICE_PLACE, &mut list, Some(&mut n), &mut [], None, PHASE_SETTLE, -1, 0);
        asked[i as usize] = 1;
        if g.game_over != 0 {
            return;
        }
    }

    wait_for_all(g, ctl);

    for i in 0..g.num_players {
        if asked[i as usize] == 0 {
            if g.simulation == 0 {
                let msg = format!("{} does not place a world.\n", g.name(i));
                message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
            }
            continue;
        }
        let r = extract_choice(g, ctl, i, CHOICE_PLACE, &mut list, Some(&mut n), &mut [], None);
        g.p[i as usize].placing = r;
    }

    for i in 0..g.num_players {
        let iu = i as usize;
        if g.p[iu].placing == -1 {
            if g.simulation == 0 {
                let msg = format!("{} does not place a world.\n", g.name(i));
                message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
            }
            g.p[iu].skip_settle = 1;
            continue;
        }
        if g.simulation == 0 {
            let msg = format!("{} places {}.\n", g.name(i), g.d(g.p[iu].placing).name);
            message_add(g, ctl, &msg);
        }
        g.p[iu].skip_settle = 0;
        let placing = g.p[iu].placing;
        place_card(g, ctl, i, placing);
    }

    for i in 0..g.num_players {
        let placing = g.p[i as usize].placing;
        ctl.prepare_phase(g, i, PHASE_SETTLE, placing);
    }

    for i in 0..g.num_players {
        let iu = i as usize;
        g.turn = i;
        if g.p[iu].placing == -1 {
            settle_check_takeover(g, ctl, i, -1, 0);
            if g.game_over != 0 {
                return;
            }
        }
        let placing = g.p[iu].placing;
        settle_finish(g, ctl, i, placing, 0, -1, 0);
        if g.game_over != 0 {
            return;
        }
        let placing = g.p[iu].placing;
        settle_extra(g, ctl, i, placing);
        if g.game_over != 0 {
            return;
        }
        g.p[iu].placing = -1;
    }

    resolve_takeovers(g, ctl);
    if g.game_over != 0 {
        return;
    }

    clear_temp(g);
    check_goals(g, ctl);
    check_prestige(g);
}

/// engine.c:8377
pub fn payment_callback(g: &mut Game, ctl: &mut dyn Control, who: i32, which: i32, list: &mut [i32], num: i32, special: &mut [i32], num_special: i32, mil_only: i32, mil_bonus: i32) -> i32 {
    if g.d(which).type_ == TYPE_DEVELOPMENT {
        devel_callback(g, ctl, who, which, list, num, special, num_special)
    } else {
        settle_callback(g, ctl, who, which, list, num, special, num_special, mil_only, mil_bonus)
    }
}

/// engine.c:8404
pub fn needed_callback(g: &mut Game, who: i32, which: i32, special: &mut [i32], num_special: i32, mil_only: i32, mil_bonus: i32) -> i32 {
    if g.d(which).type_ == TYPE_DEVELOPMENT {
        develop_needed(g, who, which, special, num_special)
    } else {
        settle_needed(g, who, which, special, num_special, mil_only, mil_bonus)
    }
}
