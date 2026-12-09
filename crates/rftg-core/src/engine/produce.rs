//! Port of `engine.c` lines 10307-11959.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// C `SET_PRODUCED` macro.
#[inline]
fn set_produced(g: &mut Game, which: i32, produced: i32) {
    let c = &mut g.deck[which as usize];
    c.misc = (c.misc & !MISC_PRODUCED_MASK) | (produced << MISC_PRODUCED_SHIFT);
}

/// C `GET_PRODUCED` macro.
#[inline]
fn get_produced(c: &Card) -> i32 {
    c.misc >> MISC_PRODUCED_SHIFT
}

/// All windfall production codes.
const P5_WINDFALL_ALL: u64 =
    P5_WINDFALL_ANY | P5_WINDFALL_NOVELTY | P5_WINDFALL_RARE | P5_WINDFALL_GENE | P5_WINDFALL_ALIEN;

/// engine.c:10307
pub fn produce_world(g: &mut Game, ctl: &mut dyn Control, who: i32, which: i32, c_idx: i32, o_idx: i32) {
    let w = who as usize;

    // Message
    if g.simulation == 0 {
        let msg = format!("{} produces on {}.\n", g.name(who), g.d(which).name);
        message_add(g, ctl, &msg);
    }

    // Add good to card
    add_good(g, ctl, which);

    // Mark world as producing
    let good_type = g.d(which).good_type;
    set_produced(g, which, good_type);

    // Check for "any" kind world
    if good_type == GOOD_ANY {
        let o: Power = if c_idx < 0 {
            // Create fake produce power
            Power { phase: PHASE_PRODUCE, code: P5_WINDFALL_ANY, ..Default::default() }
        } else {
            g.d(c_idx).powers[o_idx as usize]
        };

        if o.code & P5_WINDFALL_NOVELTY != 0 {
            set_produced(g, which, GOOD_NOVELTY);
        }
        if o.code & P5_WINDFALL_RARE != 0 {
            set_produced(g, which, GOOD_RARE);
        }
        if o.code & P5_WINDFALL_GENE != 0 {
            set_produced(g, which, GOOD_GENE);
        }
        if o.code & P5_WINDFALL_ALIEN != 0 {
            set_produced(g, which, GOOD_ALIEN);
        }

        // Check for any kind available
        if o.code & P5_WINDFALL_ANY != 0 {
            let kind = ask_player(g, ctl, who, CHOICE_OORT_KIND, &mut [], None, &mut [], None, 0, 0, 0);

            if g.game_over != 0 {
                return;
            }

            set_produced(g, which, kind);
            g.oort_kind = kind;

            if g.simulation == 0 {
                let msg = format!(
                    "{} changes Alien Oort Cloud Refinery's kind to {}.\n",
                    g.name(who),
                    GOOD_PRINTABLE[kind as usize]
                );
                message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
            }

            check_goal_loss(g, ctl, who, GOAL_MOST_BLUE_BROWN);

            g.oort_kind = GOOD_ANY;
        }
    }

    // Loop over card's powers
    let d = g.d(which);
    for o in d.powers.iter() {
        let name = d.name.as_str();

        if o.phase != PHASE_PRODUCE {
            continue;
        }

        if o.code & P5_DRAW_IF != 0 {
            draw_cards(g, ctl, who, o.value, Some(name));
            g.p[w].phase_cards += o.value;
        }

        if o.code & P5_PRESTIGE_IF != 0 {
            gain_prestige(g, ctl, who, o.value, Some(name));
            g.p[w].phase_prestige += o.value;
        }
    }
}

/// engine.c:10439
pub fn discard_windfall(g: &mut Game, ctl: &mut dyn Control, who: i32, c_idx: i32, o_idx: i32) {
    let mut list = [0i32; ND];
    let mut n: i32 = 0;
    let mut special = [0i32; ND];
    let mut num_special: i32 = 0;
    let mut good = 0;

    let o = g.d(c_idx).powers[o_idx as usize];

    if o.code & P5_WINDFALL_NOVELTY != 0 {
        good = GOOD_NOVELTY;
    }
    if o.code & P5_WINDFALL_RARE != 0 {
        good = GOOD_RARE;
    }
    if o.code & P5_WINDFALL_GENE != 0 {
        good = GOOD_GENE;
    }
    if o.code & P5_WINDFALL_ALIEN != 0 {
        good = GOOD_ALIEN;
    }

    // Loop over active cards
    for i in 0..g.deck_size {
        let c = &g.deck[i as usize];
        let d = c.d();

        if c.owner as i32 != who {
            continue;
        }
        if c.where_ as i32 != WHERE_ACTIVE {
            continue;
        }
        if d.flags & FLAG_WINDFALL == 0 {
            continue;
        }
        if d.good_type == 0 {
            continue;
        }
        if good != 0 && d.good_type != good && d.good_type != GOOD_ANY {
            continue;
        }
        if c.num_goods != 0 {
            continue;
        }

        special[num_special as usize] = i;
        num_special += 1;
    }

    // Get cards in hand
    n = get_player_area(g, who, &mut list, WHERE_HAND);

    if n == 0 {
        return;
    }

    ask_player(
        g,
        ctl,
        who,
        CHOICE_DISCARD_PRODUCE,
        &mut list,
        Some(&mut n),
        &mut special,
        Some(&mut num_special),
        c_idx,
        o_idx,
        0,
    );

    if g.game_over != 0 {
        return;
    }

    if n > 0 {
        discard_produce_chosen(g, ctl, who, special[0], list[0], c_idx, o_idx);
    }
}

/// engine.c:10510
pub fn produce_windfall(g: &mut Game, ctl: &mut dyn Control, who: i32, c_idx: i32, o_idx: i32) {
    let mut list = [0i32; ND];
    let mut n: i32 = 0;
    let mut good = 0;

    // Check for card power used to produce
    let o: Option<Power> = if c_idx >= 0 { Some(g.d(c_idx).powers[o_idx as usize]) } else { None };

    if let Some(o) = o {
        if o.code & P5_WINDFALL_NOVELTY != 0 {
            good = GOOD_NOVELTY;
        }
        if o.code & P5_WINDFALL_RARE != 0 {
            good = GOOD_RARE;
        }
        if o.code & P5_WINDFALL_GENE != 0 {
            good = GOOD_GENE;
        }
        if o.code & P5_WINDFALL_ALIEN != 0 {
            good = GOOD_ALIEN;
        }
    }

    // Loop over active cards
    let mut x = g.p[who as usize].head[WHERE_ACTIVE as usize];
    while x != -1 {
        let c = &g.deck[x as usize];
        let d = c.d();
        let cur = x;
        x = c.next as i32;

        if d.flags & FLAG_WINDFALL == 0 {
            continue;
        }
        if d.good_type == 0 {
            continue;
        }
        if good != 0 && d.good_type != good && d.good_type != GOOD_ANY {
            continue;
        }
        if c.num_goods != 0 {
            continue;
        }
        if let Some(o) = o {
            if o.code & P5_NOT_THIS != 0 && cur == c_idx {
                continue;
            }
        }

        list[n as usize] = cur;
        n += 1;
    }

    if n == 0 {
        return;
    }

    if n == 1 {
        produce_world(g, ctl, who, list[0], c_idx, o_idx);
        return;
    }

    ask_player(g, ctl, who, CHOICE_WINDFALL, &mut list, Some(&mut n), &mut [], None, c_idx, o_idx, 0);

    if g.game_over != 0 {
        return;
    }

    produce_world(g, ctl, who, list[0], c_idx, o_idx);
}

/// Count active cards of a player satisfying a predicate (walks the
/// `head[WHERE_ACTIVE]` list like the C loops in `produce_chosen`).
fn count_active_where(g: &Game, who: i32, f: impl Fn(&Design) -> bool) -> i32 {
    let mut count = 0;
    let mut x = g.p[who as usize].head[WHERE_ACTIVE as usize];
    while x != -1 {
        if f(g.d(x)) {
            count += 1;
        }
        x = g.deck[x as usize].next as i32;
    }
    count
}

/// engine.c:10601
pub fn produce_chosen(g: &mut Game, ctl: &mut dyn Control, who: i32, c_idx: i32, o_idx: i32) {
    let w = who as usize;
    let mut list = [0i32; ND];
    let mut produced = [0i32; MAX_GOOD as usize];

    // Check for card power used
    if c_idx < 0 {
        // Phase bonus is used
        g.p[w].phase_bonus_used |= 1 << (0 - c_idx);

        if c_idx == -1 || c_idx == -2 {
            produce_windfall(g, ctl, who, -1, -1);
        } else {
            draw_cards(g, ctl, who, 3, Some("his Prestige Produce bonus"));
            g.p[w].phase_cards += 3;
        }
        return;
    }

    let d = g.d(c_idx);
    let o = d.powers[o_idx as usize];

    // Mark power used
    g.deck[c_idx as usize].misc |= 1 << (MISC_USED_SHIFT + o_idx);

    let name = d.name.as_str();

    // Regular produce
    if o.code == P5_PRODUCE {
        produce_world(g, ctl, who, c_idx, c_idx, o_idx);
        return;
    }

    // Discard to produce
    if o.code == (P5_DISCARD | P5_PRODUCE) {
        discard_produce(g, ctl, who, c_idx, c_idx, o_idx);
        return;
    }

    // Draw cards
    if o.code & P5_DRAW != 0 {
        draw_cards(g, ctl, who, o.value, Some(name));
        g.p[w].phase_cards += o.value;
        return;
    }

    // Draw per rare world
    if o.code & P5_DRAW_WORLD_RARE != 0 {
        let count = count_active_where(g, who, |d| d.good_type == GOOD_RARE || d.good_type == GOOD_ANY);
        draw_cards(g, ctl, who, count * o.value, Some(name));
        g.p[w].phase_cards += count * o.value;
        return;
    }

    // Draw per gene world
    if o.code & P5_DRAW_WORLD_GENE != 0 {
        let count = count_active_where(g, who, |d| d.good_type == GOOD_GENE || d.good_type == GOOD_ANY);
        draw_cards(g, ctl, who, count * o.value, Some(name));
        g.p[w].phase_cards += count * o.value;
        return;
    }

    // Draw per military world
    if o.code & P5_DRAW_MILITARY != 0 {
        let count = count_active_flags(g, who, FLAG_MILITARY);
        draw_cards(g, ctl, who, count * o.value, Some(name));
        g.p[w].phase_cards += count * o.value;
        return;
    }

    // Draw per two military worlds
    if o.code & P5_DRAW_TWO_MILITARY != 0 {
        let count = count_active_flags(g, who, FLAG_MILITARY) / 2;
        draw_cards(g, ctl, who, count * o.value, Some(name));
        g.p[w].phase_cards += count * o.value;
        return;
    }

    // Draw per rebel world
    if o.code & P5_DRAW_REBEL != 0 {
        let count =
            count_active_where(g, who, |d| d.type_ != TYPE_DEVELOPMENT && d.flags & FLAG_REBEL != 0);
        draw_cards(g, ctl, who, count * o.value, Some(name));
        g.p[w].phase_cards += count * o.value;
        return;
    }

    // Draw per rebel military world
    if o.code & P5_DRAW_REBEL_MILITARY != 0 {
        let count = count_active_where(g, who, |d| {
            d.type_ == TYPE_WORLD && d.flags & FLAG_MILITARY != 0 && d.flags & FLAG_REBEL != 0
        });
        draw_cards(g, ctl, who, count * o.value, Some(name));
        g.p[w].phase_cards += count * o.value;
        return;
    }

    // Draw per Xeno military world
    if o.code & P5_DRAW_XENO_MILITARY != 0 {
        let count = count_active_flags(g, who, FLAG_MILITARY | FLAG_XENO);
        draw_cards(g, ctl, who, count * o.value, Some(name));
        g.p[w].phase_cards += count * o.value;
        return;
    }

    // Draw per Imperium
    if o.code & P5_DRAW_IMPERIUM != 0 {
        let count = count_active_flags(g, who, FLAG_IMPERIUM);
        draw_cards(g, ctl, who, count * o.value, Some(name));
        g.p[w].phase_cards += count * o.value;
        return;
    }

    // Draw per chromosome card
    if o.code & P5_DRAW_CHROMO != 0 {
        let count = count_active_flags(g, who, FLAG_CHROMO);
        draw_cards(g, ctl, who, count * o.value, Some(name));
        g.p[w].phase_cards += count * o.value;
        return;
    }

    // Draw per 5+ cost development
    if o.code & P5_DRAW_5_DEV != 0 {
        let count = count_active_where(g, who, |d| d.type_ == TYPE_DEVELOPMENT && d.cost >= 5);
        draw_cards(g, ctl, who, count * o.value, Some(name));
        g.p[w].phase_cards += count * o.value;
        return;
    }

    // Prestige if most chromo worlds
    if o.code & P5_PRESTIGE_MOST_CHROMO != 0 {
        for i in 0..g.num_players {
            if i == who {
                continue;
            }
            if count_active_flags(g, i, FLAG_CHROMO) >= count_active_flags(g, who, FLAG_CHROMO) {
                return;
            }
        }
        gain_prestige(g, ctl, who, o.value, Some(name));
        g.p[w].phase_prestige += o.value;
        return;
    }

    // Take saved cards
    if o.code & P5_TAKE_SAVED != 0 {
        let count = get_player_area(g, who, &mut list, WHERE_SAVED);
        for i in 0..count as usize {
            move_card(g, list[i], who, WHERE_HAND);

            // Private message (C does not check for simulation here)
            if ctl.has_private_message(who) {
                let msg = format!("{} takes {}.\n", g.name(who), g.d(list[i]).name);
                ctl.private_message(g, who, &msg, FORMAT_DISCARD);
            }
        }

        if count > 0 && g.simulation == 0 {
            let msg = format!(
                "{} takes {} card{} from under {}.\n",
                g.name(who),
                count,
                plural(count),
                g.d(c_idx).name
            );
            message_add(g, ctl, &msg);
        }
        return;
    }

    // Discard to produce on windfall
    if o.code & P5_DISCARD != 0 && o.code & P5_WINDFALL_ALL != 0 {
        discard_windfall(g, ctl, who, c_idx, o_idx);
        return;
    }

    // Produce on windfall
    if o.code & P5_WINDFALL_ALL != 0 {
        produce_windfall(g, ctl, who, c_idx, o_idx);
        return;
    }

    // Count production
    let mut x = g.p[w].head[WHERE_ACTIVE as usize];
    while x != -1 {
        let c = &g.deck[x as usize];
        x = c.next as i32;
        if get_produced(c) == 0 {
            continue;
        }
        produced[get_produced(c) as usize] += 1;
    }

    if o.code & P5_DRAW_EACH_NOVELTY != 0 {
        draw_cards(g, ctl, who, produced[GOOD_NOVELTY as usize], Some(name));
        g.p[w].phase_cards += produced[GOOD_NOVELTY as usize];
        return;
    }

    if o.code & P5_DRAW_EACH_RARE != 0 {
        draw_cards(g, ctl, who, produced[GOOD_RARE as usize], Some(name));
        g.p[w].phase_cards += produced[GOOD_RARE as usize];
        return;
    }

    if o.code & P5_DRAW_EACH_GENE != 0 {
        draw_cards(g, ctl, who, produced[GOOD_GENE as usize], Some(name));
        g.p[w].phase_cards += produced[GOOD_GENE as usize];
        return;
    }

    if o.code & P5_DRAW_EACH_ALIEN != 0 {
        draw_cards(g, ctl, who, produced[GOOD_ALIEN as usize], Some(name));
        g.p[w].phase_cards += produced[GOOD_ALIEN as usize];
        return;
    }

    if o.code & P5_DRAW_DIFFERENT != 0 {
        let count = produced.iter().filter(|&&p| p != 0).count() as i32;
        draw_cards(g, ctl, who, count, Some(name));
        g.p[w].phase_cards += count;
        return;
    }

    if o.code & P5_DRAW_EVERY_TWO != 0 {
        let count: i32 = produced.iter().sum();
        draw_cards(g, ctl, who, count / 2, Some(name));
        g.p[w].phase_cards += count / 2;
        return;
    }
}

/// engine.c:11142
pub fn produce_action(g: &mut Game, ctl: &mut dyn Control, who: i32) -> i32 {
    let w = who as usize;
    let mut w_list = power_buf();
    let mut cidx = [0i32; ND];
    let mut oidx = [0i32; ND];
    let mut windfall = [0i32; MAX_GOOD as usize];
    let mut windfall_any = 0;
    let mut num: i32 = 0;
    let mut all_codes: u64 = 0;

    // Loop over active cards
    let mut x = g.p[w].head[WHERE_ACTIVE as usize];
    while x != -1 {
        let c = &g.deck[x as usize];
        x = c.next as i32;

        if c.d().flags & FLAG_WINDFALL == 0 {
            continue;
        }
        if c.num_goods != 0 {
            continue;
        }

        windfall[c.d().good_type as usize] = 1;
        windfall_any = 1;
    }

    // Check for "any" windfall
    if windfall[GOOD_ANY as usize] != 0 {
        windfall[GOOD_NOVELTY as usize] = 1;
        windfall[GOOD_RARE as usize] = 1;
        windfall[GOOD_GENE as usize] = 1;
        windfall[GOOD_ALIEN as usize] = 1;
    }

    // Get produce powers
    let n = get_powers(g, who, PHASE_PRODUCE, &mut w_list);

    for i in 0..n as usize {
        let wp = w_list[i];
        let o = wp.o;

        // Draw cards
        if o.code & P5_DRAW != 0 {
            produce_chosen(g, ctl, who, wp.c_idx, wp.o_idx);
            if g.game_over != 0 {
                return 0;
            }
            continue;
        }

        // Produce
        if o.code == P5_PRODUCE {
            if g.deck[wp.c_idx as usize].num_goods != 0 {
                continue;
            }
            produce_chosen(g, ctl, who, wp.c_idx, wp.o_idx);
            if g.game_over != 0 {
                return 0;
            }
            continue;
        }

        // Other draw powers
        if o.code
            & (P5_DRAW_WORLD_GENE
                | P5_DRAW_MILITARY
                | P5_DRAW_REBEL
                | P5_DRAW_REBEL_MILITARY
                | P5_DRAW_IMPERIUM
                | P5_DRAW_CHROMO
                | P5_DRAW_5_DEV
                | P5_PRESTIGE_MOST_CHROMO
                | P5_TAKE_SAVED
                | P5_DRAW_WORLD_RARE
                | P5_DRAW_XENO_MILITARY
                | P5_DRAW_TWO_MILITARY)
            != 0
        {
            produce_chosen(g, ctl, who, wp.c_idx, wp.o_idx);
            if g.game_over != 0 {
                return 0;
            }
            continue;
        }

        // Useless windfall production
        if o.code & P5_WINDFALL_NOVELTY != 0 && windfall[GOOD_NOVELTY as usize] == 0 {
            continue;
        }
        if o.code & P5_WINDFALL_RARE != 0 && windfall[GOOD_RARE as usize] == 0 {
            continue;
        }
        if o.code & P5_WINDFALL_GENE != 0 && windfall[GOOD_GENE as usize] == 0 {
            continue;
        }
        if o.code & P5_WINDFALL_ALIEN != 0 && windfall[GOOD_ALIEN as usize] == 0 {
            continue;
        }
        if o.code & P5_WINDFALL_ANY != 0 && windfall_any == 0 {
            continue;
        }

        // Free windfall production
        if o.code & P5_DISCARD == 0
            && o.code & (P5_WINDFALL_NOVELTY | P5_WINDFALL_RARE | P5_WINDFALL_GENE | P5_WINDFALL_ALIEN) != 0
        {
            produce_chosen(g, ctl, who, wp.c_idx, wp.o_idx);
            if g.game_over != 0 {
                return 0;
            }
            continue;
        }

        // Produce and already covered
        if o.code & P5_PRODUCE != 0 && g.deck[wp.c_idx as usize].num_goods != 0 {
            continue;
        }

        // Discard needed and no cards in hand
        if o.code & P5_DISCARD != 0
            && count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards < 1
        {
            continue;
        }

        // Useable power
        if o.code
            & (P5_PRODUCE
                | P5_WINDFALL_ANY
                | P5_WINDFALL_NOVELTY
                | P5_WINDFALL_RARE
                | P5_WINDFALL_GENE
                | P5_WINDFALL_ALIEN
                | P5_DRAW_EACH_NOVELTY
                | P5_DRAW_EACH_RARE
                | P5_DRAW_EACH_GENE
                | P5_DRAW_EACH_ALIEN
                | P5_DRAW_DIFFERENT
                | P5_DRAW_EVERY_TWO)
            != 0
        {
            cidx[num as usize] = w_list[i].c_idx;
            oidx[num as usize] = w_list[i].o_idx;
            num += 1;
            all_codes |= o.code;
        }
    }

    // Unused produce phase bonus
    if windfall_any != 0
        && player_chose(g, who, ACT_PRODUCE) != 0
        && g.p[w].phase_bonus_used & (1 << 1) == 0
    {
        produce_chosen(g, ctl, who, -1, -1);
        if g.game_over != 0 {
            return 0;
        }
        return 1;
    }

    // Prestige produce (windfall)
    if windfall_any != 0
        && player_chose(g, who, ACT_PRESTIGE | ACT_PRODUCE) != 0
        && g.p[w].phase_bonus_used & (1 << 2) == 0
    {
        produce_chosen(g, ctl, who, -2, -1);
        if g.game_over != 0 {
            return 0;
        }
        return 1;
    }

    // Prestige produce (cards)
    if player_chose(g, who, ACT_PRESTIGE | ACT_PRODUCE) != 0 && g.p[w].phase_bonus_used & (1 << 3) == 0 {
        produce_chosen(g, ctl, who, -3, -1);
        if g.game_over != 0 {
            return 0;
        }
        return 1;
    }

    // Loop over powers in list
    for i in 0..num as usize {
        let o = g.d(cidx[i]).powers[oidx[i] as usize];

        if o.code == P5_WINDFALL_ANY {
            produce_chosen(g, ctl, who, cidx[i], oidx[i]);
            if g.game_over != 0 {
                return 0;
            }
            return 1;
        }
    }

    if num == 0 {
        return 0;
    }

    // No production powers remaining
    if all_codes & (P5_PRODUCE | P5_WINDFALL_ALL) == 0 {
        for i in 0..num as usize {
            produce_chosen(g, ctl, who, cidx[i], oidx[i]);
            if g.game_over != 0 {
                return 0;
            }
        }
        return 1;
    }

    // Multiple powers to use
    if num > 1 {
        // C passes &num for both counts (aliased); emulate with two copies.
        let mut nl = num;
        let mut ns = num;
        ask_player(g, ctl, who, CHOICE_PRODUCE, &mut cidx, Some(&mut nl), &mut oidx, Some(&mut ns), 0, 0, 0);
        num = ns;

        if g.game_over != 0 {
            return 0;
        }
    }

    produce_chosen(g, ctl, who, cidx[0], oidx[0]);

    if g.game_over != 0 {
        return 0;
    }

    1
}

/// engine.c:11427
pub fn phase_produce_start(g: &mut Game, ctl: &mut dyn Control) {
    let mut w_list = power_buf();

    for i in 0..g.num_players {
        let n = get_powers(g, i, PHASE_PRODUCE, &mut w_list);

        for j in 0..n as usize {
            let o = w_list[j].o;

            if o.code & P5_SHIFT_RARE == 0 {
                continue;
            }

            let target = w_list[j].c_idx;

            let mut x = g.p[i as usize].head[WHERE_GOOD as usize];
            while x != -1 {
                let y = g.deck[x as usize].covering as i32;

                if g.d(y).good_type != GOOD_RARE {
                    x = g.deck[x as usize].next as i32;
                    continue;
                }

                if y == target {
                    x = g.deck[x as usize].next as i32;
                    continue;
                }

                // Move good to world
                g.deck[y as usize].num_goods = 0;
                g.deck[target as usize].num_goods += 1;

                // Mark covered world
                g.deck[x as usize].covering = target as i16;

                if g.simulation == 0 {
                    let msg = format!(
                        "{} shifts good from {} to {}.\n",
                        g.name(i),
                        g.d(y).name,
                        g.d(target).name
                    );
                    message_add(g, ctl, &msg);
                }

                x = g.deck[x as usize].next as i32;
            }
        }
    }
}

/// engine.c:11503
pub fn phase_produce_end(g: &mut Game, ctl: &mut dyn Control) {
    let mut w_list = power_buf();
    let mut produced = [[0i32; MAX_GOOD as usize]; NP];
    let mut all = [0i32; NP];
    let np = g.num_players;

    for i in 0..np as usize {
        all[i] = 0;
        for j in GOOD_NOVELTY..=GOOD_ALIEN {
            produced[i][j as usize] = 0;
        }

        let mut x = g.p[i].head[WHERE_ACTIVE as usize];
        while x != -1 {
            let c = &g.deck[x as usize];
            x = c.next as i32;

            if get_produced(c) == 0 {
                continue;
            }
            all[i] += 1;
            produced[i][get_produced(c) as usize] += 1;
        }
    }

    // Most of each type
    for i in 0..np {
        let iu = i as usize;
        for j in GOOD_NOVELTY..=GOOD_ALIEN {
            let ju = j as usize;
            let mut most = 1;
            for k in 0..np as usize {
                if iu == k {
                    continue;
                }
                if produced[k][ju] >= produced[iu][ju] {
                    most = 0;
                }
            }

            if most == 0 {
                continue;
            }

            let n = get_powers(g, i, PHASE_PRODUCE, &mut w_list);

            for k in 0..n as usize {
                let o = w_list[k].o;
                let name = g.d(w_list[k].c_idx).name.as_str();

                if j == GOOD_NOVELTY && o.code & P5_DRAW_MOST_NOVELTY != 0 {
                    draw_cards(g, ctl, i, o.value, Some(name));
                    g.p[iu].phase_cards += o.value;
                }

                if j == GOOD_RARE && o.code & P5_DRAW_MOST_RARE != 0 {
                    draw_cards(g, ctl, i, o.value, Some(name));
                    g.p[iu].phase_cards += o.value;
                }

                if j == GOOD_GENE && o.code & P5_DRAW_MOST_GENE != 0 {
                    draw_cards(g, ctl, i, o.value, Some(name));
                    g.p[iu].phase_cards += o.value;
                }
            }
        }
    }

    // Most goods produced
    for i in 0..np {
        let iu = i as usize;
        let mut most = 1;
        for j in 0..np as usize {
            if iu == j {
                continue;
            }
            if all[j] >= all[iu] {
                most = 0;
            }
        }

        if most == 0 {
            continue;
        }

        let n = get_powers(g, i, PHASE_PRODUCE, &mut w_list);

        for j in 0..n as usize {
            let o = w_list[j].o;

            if o.code & P5_DRAW_MOST_PRODUCED != 0 {
                let name = g.d(w_list[j].c_idx).name.as_str();
                draw_cards(g, ctl, i, o.value, Some(name));
                g.p[iu].phase_cards += o.value;
            }
        }
    }
}

/// engine.c:11666
pub fn produce_player(g: &mut Game, ctl: &mut dyn Control, who: i32) {
    let w = who as usize;

    g.p[w].phase_cards = 0;
    g.p[w].phase_vp = 0;
    g.p[w].phase_prestige = 0;

    g.turn = who;

    while produce_action(g, ctl, who) != 0 {}
}

/// engine.c:11684
pub fn phase_produce(g: &mut Game, ctl: &mut dyn Control) {
    phase_produce_start(g, ctl);

    for i in 0..g.num_players {
        ctl.prepare_phase(g, i, PHASE_PRODUCE, 0);
    }

    for i in 0..g.num_players {
        produce_player(g, ctl, i);
        if g.game_over != 0 {
            return;
        }
    }

    phase_produce_end(g, ctl);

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
                Some("Produce phase"),
                None,
            );
        }
    }

    clear_temp(g);
    check_goals(g, ctl);
    check_prestige(g);
}

/// engine.c:11748
pub fn phase_discard(g: &mut Game, ctl: &mut dyn Control) {
    let mut taken = 0;
    let mut message = 0;
    let mut discarding = [0i32; NP];
    let mut list = [0i32; ND];
    let mut n: i32 = 0;

    for i in 0..g.num_players {
        let iu = i as usize;

        g.turn = i;

        n = 0;
        let mut target = 10;
        discarding[iu] = 0;

        if count_active_flags(g, i, FLAG_DISCARD_TO_12) != 0 {
            target = 12;
        }

        n = get_player_area(g, i, &mut list, WHERE_HAND);

        if g.simulation != 0 {
            let p = g.p[iu];
            for _ in 0..(p.fake_hand - p.fake_discards) {
                list[n as usize] = -1;
                n += 1;
            }

            if p.fake_discards > p.fake_hand {
                n -= p.fake_discards - p.fake_hand;
                if n < 0 {
                    panic!("Negative hand size");
                }
            }
        }

        g.p[iu].end_discard = 0;

        if n <= target {
            continue;
        }

        g.p[iu].end_discard = n - target;

        if g.simulation == 0 && message == 0 {
            message_add_formatted(g, ctl, "--- End of round ---\n", FORMAT_PHASE);
            message = 1;
        }

        if g.simulation != 0 && g.sim_who != i {
            g.p[iu].fake_discards += n - target;
            continue;
        }

        let discard = n - target;
        send_choice(g, ctl, i, CHOICE_DISCARD, &mut list, Some(&mut n), &mut [], None, discard, 0, 0);

        discarding[iu] = 1;

        if g.game_over != 0 {
            return;
        }
    }

    wait_for_all(g, ctl);

    for i in 0..g.num_players {
        if discarding[i as usize] == 0 {
            continue;
        }

        extract_choice(g, ctl, i, CHOICE_DISCARD, &mut list, Some(&mut n), &mut [], None);

        discard_callback(g, ctl, i, &mut list, n);

        if g.simulation == 0 {
            let msg = format!("{} discards {} card{} at end of round.\n", g.name(i), n, plural(n));
            message_add(g, ctl, &msg);
        }
    }

    for i in 0..g.num_players {
        if count_active_flags(g, i, FLAG_TAKE_DISCARDS) != 0 {
            if g.simulation != 0 {
                for j in 0..g.num_players {
                    if i == j {
                        continue;
                    }
                    g.p[i as usize].fake_hand += g.p[j as usize].end_discard;
                }
                continue;
            }

            for j in 0..g.deck_size {
                let c = g.deck[j as usize];

                if c.start_owner < 0 {
                    continue;
                }
                if c.start_owner as i32 == i {
                    continue;
                }
                if c.start_owner == c.owner {
                    continue;
                }

                // C checks g->simulation here (never true at this point)
                if g.simulation != 0 && ctl.has_private_message(i) {
                    let msg = format!("{} takes {}.\n", g.name(i), c.d().name);
                    ctl.private_message(g, i, &msg, FORMAT_DRAW);
                }

                move_card(g, j, i, WHERE_HAND);

                g.deck[j as usize].misc &= !MISC_KNOWN_MASK;
                g.deck[j as usize].misc |= 1 << i;

                taken += 1;
            }

            if taken > 0 && g.simulation == 0 {
                let msg = format!("{} takes {} discard{}.\n", g.name(i), taken, plural(taken));
                message_add(g, ctl, &msg);
            }
        }
    }
}
