//! Port of `engine.c` lines 174-1924: basic helpers, card movement, drawing,
//! prestige, and the choice-log machinery.
#![allow(clippy::too_many_arguments)]

use super::*;

/// Location of a card power (C `power_where`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerWhere {
    /// Card index.
    pub c_idx: i32,
    /// Power index.
    pub o_idx: i32,
    /// The power itself (C stores a pointer into the design).
    pub o: Power,
}

/// Maximum number of powers that `get_powers` can return.
pub const MAX_POWER_WHERE: usize = 100;

/// A list of power locations (C `power_where w_list[100]`). Unlike the C
/// array it tracks its length; it dereferences to a slice of the filled
/// entries. Creating one is free (no zero-fill).
pub type PowerList = arrayvec::ArrayVec<PowerWhere, MAX_POWER_WHERE>;

/// An empty power list.
#[inline]
pub fn power_buf() -> PowerList {
    PowerList::new()
}

/// C `message_add`.
#[inline]
pub fn message_add(g: &Game, ctl: &mut dyn Control, msg: &str) {
    ctl.message(g, msg, "");
}

/// C `message_add_formatted`.
#[inline]
pub fn message_add_formatted(g: &Game, ctl: &mut dyn Control, msg: &str, tag: &str) {
    ctl.message(g, msg, tag);
}

/// C `game_rand`.
#[inline]
pub fn game_rand(g: &mut Game) -> i32 {
    g.rand()
}

/// engine.c:183
pub fn goals_enabled(g: &mut Game) -> i32 {
    (exp_info(g).has_goals && g.goal_disabled == 0) as i32
}

/// engine.c:191
pub fn takeovers_enabled(g: &mut Game) -> i32 {
    (exp_info(g).has_takeovers && g.takeover_disabled == 0) as i32
}

/// engine.c:199
pub fn count_draw(g: &mut Game) -> i32 {
    g.deck[..g.deck_size as usize].iter().filter(|c| c.where_ as i32 == WHERE_DECK).count() as i32
}

/// engine.c:221
pub fn draw_empty(g: &mut Game) -> i32 {
    (!g.deck[..g.deck_size as usize].iter().any(|c| c.where_ as i32 == WHERE_DECK)) as i32
}

/// engine.c:243
pub fn count_player_area(g: &mut Game, who: i32, where_: i32) -> i32 {
    let mut n = 0;
    let mut x = g.p[who as usize].head[where_ as usize];
    while x != -1 {
        n += 1;
        x = g.deck[x as usize].next as i32;
    }
    n
}

/// engine.c:264
pub fn player_has(g: &mut Game, who: i32, d: usize) -> i32 {
    let mut x = g.p[who as usize].head[WHERE_ACTIVE as usize];
    while x != -1 {
        if g.deck[x as usize].d as usize == d {
            return 1;
        }
        x = g.deck[x as usize].next as i32;
    }
    0
}

/// engine.c:287
pub fn count_active_flags(g: &mut Game, who: i32, flags: u32) -> i32 {
    let mut count = 0;
    let mut x = g.p[who as usize].start_head[WHERE_ACTIVE as usize];
    while x != -1 {
        if g.d(x).flags & flags == flags {
            count += 1;
        }
        x = g.deck[x as usize].start_next as i32;
    }
    count
}

/// engine.c:308
pub fn player_chose(g: &mut Game, who: i32, act: i32) -> i32 {
    let p = &g.p[who as usize];
    if act < 0 {
        return 0;
    }
    if act & ACT_PRESTIGE != 0 {
        (p.action[0] == act || p.action[1] == act) as i32
    } else {
        ((p.action[0] & ACT_MASK) == act || (p.action[1] & ACT_MASK) == act) as i32
    }
}

/// engine.c:335
pub fn prestige_on_tile(g: &mut Game, who: i32) -> i32 {
    let p = g.p[who as usize];
    if p.prestige == 0 || p.prestige_turn == 0 {
        return 0;
    }
    for i in 0..g.num_players {
        if i != who && g.p[i as usize].prestige >= p.prestige {
            return 0;
        }
    }
    1
}

/// engine.c:367
pub fn refresh_draw(g: &mut Game, ctl: &mut dyn Control) {
    if g.simulation == 0 {
        message_add_formatted(g, ctl, "Refreshing draw deck.\n", FORMAT_EM);
    }
    for i in 0..g.deck_size as usize {
        let c = &mut g.deck[i];
        if c.where_ as i32 != WHERE_DISCARD {
            continue;
        }
        c.where_ = WHERE_DECK as i8;
        c.misc &= !MISC_KNOWN_MASK;
    }
}

/// engine.c:400
pub fn random_draw(g: &mut Game, ctl: &mut dyn Control) -> i32 {
    let mut n = count_draw(g);
    if n == 0 {
        refresh_draw(g, ctl);
        n = count_draw(g);
        if n == 0 {
            return -1;
        }
    }
    n = game_rand(g) % n;
    let mut i = 0usize;
    let size = g.deck_size as usize;
    while i < size {
        if g.deck[i].where_ as i32 == WHERE_DECK {
            if n == 0 {
                break;
            }
            n -= 1;
        }
        i += 1;
    }
    // C: if the loop runs off the end, c_ptr is the last card.
    let idx = if i < size { i } else { size - 1 };
    g.deck[idx].where_ = -1;
    i as i32
}

/// engine.c:453
pub fn campaign_draw(g: &mut Game, ctl: &mut dyn Control, who: i32) -> i32 {
    if g.simulation != 0 || g.camp.is_none() {
        return random_draw(g, ctl);
    }
    let w = who as usize;
    let mut which;
    {
        let Some(cs) = g.camp_status.as_mut() else {
            return random_draw(g, ctl);
        };
        if cs.pos[w] >= cs.size[w] {
            return random_draw(g, ctl);
        }
        which = cs.index[w][cs.pos[w] as usize];
        cs.pos[w] += 1;
    }
    if which < 0 {
        which = random_draw(g, ctl);
    }
    which
}

/// engine.c:484
pub fn first_draw(g: &mut Game, ctl: &mut dyn Control) -> i32 {
    let size = g.deck_size as usize;
    let mut i = (0..size).find(|&i| g.deck[i].where_ as i32 == WHERE_DECK).unwrap_or(size);
    if i == size {
        refresh_draw(g, ctl);
        i = (0..size).find(|&i| g.deck[i].where_ as i32 == WHERE_DECK).unwrap_or(size);
        if i == size {
            return -1;
        }
    }
    g.deck[i].where_ = -1;
    if draw_empty(g) != 0 {
        refresh_draw(g, ctl);
    }
    i as i32
}

/// engine.c:540
pub fn move_card(g: &mut Game, which: i32, owner: i32, where_: i32) {
    let w = which as usize;
    let c = g.deck[w];
    if c.owner != -1 {
        let p = &mut g.p[c.owner as usize];
        let x = p.head[c.where_ as usize];
        if x == which {
            p.head[c.where_ as usize] = c.next as i32;
            g.deck[w].next = -1;
        } else {
            let mut x = x;
            while g.deck[x as usize].next as i32 != which {
                x = g.deck[x as usize].next as i32;
            }
            g.deck[x as usize].next = c.next;
            g.deck[w].next = -1;
        }
    }
    if owner != -1 {
        let p = &mut g.p[owner as usize];
        g.deck[w].next = p.head[where_ as usize] as i16;
        p.head[where_ as usize] = which;
    }
    g.deck[w].owner = owner as i8;
    g.deck[w].where_ = where_ as i8;
}

/// engine.c:602
pub fn move_start(g: &mut Game, which: i32, owner: i32, where_: i32) {
    let w = which as usize;
    let c = g.deck[w];
    if c.start_owner != -1 {
        let p = &mut g.p[c.start_owner as usize];
        let x = p.start_head[c.start_where as usize];
        if x == which {
            p.start_head[c.start_where as usize] = c.start_next as i32;
            g.deck[w].start_next = -1;
        } else {
            let mut x = x;
            while g.deck[x as usize].start_next as i32 != which {
                x = g.deck[x as usize].start_next as i32;
            }
            g.deck[x as usize].start_next = c.start_next;
            g.deck[w].start_next = -1;
        }
    }
    if owner != -1 {
        let p = &mut g.p[owner as usize];
        g.deck[w].start_next = p.start_head[where_ as usize] as i16;
        p.start_head[where_ as usize] = which;
    }
    g.deck[w].start_owner = owner as i8;
    g.deck[w].start_where = where_ as i8;
}

/// engine.c:662
pub fn draw_card(g: &mut Game, ctl: &mut dyn Control, who: i32, reason: Option<&str>) -> i32 {
    let w = who as usize;
    g.p[w].skip_develop = 0;
    g.p[w].skip_settle = 0;
    g.p[w].drawn_round += 1;
    if g.simulation != 0 {
        g.p[w].fake_hand += 1;
        let which = first_draw(g, ctl);
        if which == -1 {
            return -1;
        }
        g.deck[which as usize].where_ = WHERE_DISCARD as i8;
        return which;
    }
    let which = campaign_draw(g, ctl, who);
    if which == -1 {
        return -1;
    }
    move_card(g, which, who, WHERE_HAND);
    {
        let c = &mut g.deck[which as usize];
        c.misc &= !MISC_KNOWN_MASK;
        c.misc |= 1 << who;
    }
    if g.simulation == 0 {
        if let Some(reason) = reason {
            let msg = format!("{} receives 1 card from {}.\n", g.name(who), reason);
            message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
        }
        if ctl.has_private_message(who) {
            let msg = format!("{} draws {}.\n", g.name(who), g.d(which).name);
            ctl.private_message(g, who, &msg, FORMAT_DRAW);
        }
    }
    if draw_empty(g) != 0 {
        refresh_draw(g, ctl);
    }
    which
}

/// engine.c:750
pub fn draw_cards(g: &mut Game, ctl: &mut dyn Control, who: i32, num: i32, reason: Option<&str>) {
    if g.simulation == 0 {
        if let Some(reason) = reason {
            let msg =
                format!("{} receives {} card{} from {}.\n", g.name(who), num, plural(num), reason);
            message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
        }
    }
    for _ in 0..num {
        draw_card(g, ctl, who, None);
    }
}

/// engine.c:773
pub fn gain_prestige(g: &mut Game, ctl: &mut dyn Control, who: i32, num: i32, reason: Option<&str>) {
    g.p[who as usize].prestige += num;
    if g.simulation == 0 {
        if let Some(reason) = reason {
            let msg = format!("{} receives {} prestige from {}.\n", g.name(who), num, reason);
            message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
        }
    }
    g.p[who as usize].prestige_turn = 1;
}

/// engine.c:802
pub fn gain_vps(g: &mut Game, ctl: &mut dyn Control, who: i32, num: i32, reason: Option<&str>) {
    g.p[who as usize].vp += num;
    g.vp_pool -= num;
    if g.simulation == 0 {
        if let Some(reason) = reason {
            let msg =
                format!("{} receives {} VP{} from {}.\n", g.name(who), num, plural(num), reason);
            message_add_formatted(g, ctl, &msg, FORMAT_VERBOSE);
        }
    }
}

/// engine.c:827
pub fn spend_prestige(g: &mut Game, ctl: &mut dyn Control, who: i32, num: i32) {
    g.p[who as usize].prestige -= num;
    check_goal_loss(g, ctl, who, GOAL_MOST_PRESTIGE);
}

/// engine.c:844
pub fn check_prestige(g: &mut Game) {
    if !exp_info(g).has_prestige {
        return;
    }
    let np = g.num_players as usize;
    let max = g.p[..np].iter().map(|p| p.prestige).fold(0, i32::max);
    if max == 0 {
        return;
    }
    let num = g.p[..np].iter().filter(|p| p.prestige == max).count();
    for p in g.p[..np].iter_mut() {
        if p.prestige < max {
            p.prestige_turn = 0;
        }
        if num > 1 {
            p.prestige_turn = 0;
        }
    }
}

/// engine.c:892
pub fn start_prestige(g: &mut Game, ctl: &mut dyn Control) {
    if !exp_info(g).has_prestige {
        return;
    }
    let np = g.num_players;
    let max = g.p[..np as usize].iter().map(|p| p.prestige).fold(0, i32::max);
    if max == 0 {
        return;
    }
    let num = g.p[..np as usize].iter().filter(|p| p.prestige == max).count();
    let mut card_bonus = -1;
    for i in 0..np {
        let iu = i as usize;
        if g.p[iu].prestige == max {
            g.p[iu].vp += 1;
            g.vp_pool -= 1;
            let mut msg = String::new();
            if g.simulation == 0 {
                msg = format!("{} earns VP", g.name(i));
            }
            if num == 1 && g.p[iu].prestige_turn != 0 {
                card_bonus = i;
                if g.simulation == 0 {
                    msg.push_str(" and card");
                }
            }
            if g.simulation == 0 {
                msg.push_str(" for Prestige Leader.\n");
                message_add_formatted(g, ctl, &msg, FORMAT_PRESTIGE);
            }
        }
        if card_bonus == i {
            draw_card(g, ctl, i, None);
        }
        g.p[iu].prestige_turn = 0;
    }
    clear_temp(g);
    check_goals(g, ctl);
}

/// engine.c:992
pub fn clear_temp(g: &mut Game) {
    for c in g.deck[..g.deck_size as usize].iter_mut() {
        c.start_owner = c.owner;
        c.start_where = c.where_;
        c.start_next = c.next;
        c.misc &= MISC_TEMP_MASK;
    }
    for p in g.p[..g.num_players as usize].iter_mut() {
        p.phase_bonus_used = 0;
        p.bonus_military = 0;
        p.bonus_military_xeno = 0;
        p.bonus_reduce = 0;
        p.hand_military_spent = 0;
        p.military_spent = 0;
        p.start_head = p.head;
    }
}

/// engine.c:1049
pub fn next_choice(log: &ChoiceLog, pos: i32) -> i32 {
    let mut pos = pos + 2;
    pos += log.get(pos) + 1;
    pos += log.get(pos) + 1;
    pos
}

/// engine.c:1067
pub fn perform_debug_moves(g: &mut Game, ctl: &mut dyn Control, who: i32) {
    let w = who as usize;
    while g.p[w].choice_pos < g.p[w].choice_size {
        let mut l = g.p[w].choice_pos;
        match g.logs[w].get(l) {
            CHOICE_D_MOVE => {
                l += 1;
                let c = g.logs[w].get(l);
                l += 1;
                l += 1;
                let owner = g.logs[w].get(l);
                l += 1;
                let where_ = g.logs[w].get(l);
                l += 1;
                l += 1;
                let msg = format!(
                    "{} moved {} to ({}, {}).\n",
                    g.name(who),
                    g.d(c).name,
                    if owner == -1 { "None" } else { g.name(owner) },
                    LOCATION_NAMES[where_ as usize]
                );
                message_add_formatted(g, ctl, &msg, FORMAT_DEBUG);
                move_card(g, c, owner, where_);
                let cu = c as usize;
                g.deck[cu].order = -1;
                match where_ {
                    WHERE_DISCARD | WHERE_ACTIVE => g.deck[cu].misc |= MISC_KNOWN_MASK,
                    WHERE_HAND | WHERE_SAVED => {
                        g.deck[cu].misc &= !MISC_KNOWN_MASK;
                        g.deck[cu].misc |= 1 << who;
                    }
                    _ => g.deck[cu].misc &= !MISC_KNOWN_MASK,
                }
            }
            CHOICE_D_SHUFFLE => {
                l += 4;
                let msg = format!("{} shuffles the draw deck.\n", g.name(who));
                message_add_formatted(g, ctl, &msg, FORMAT_DEBUG);
                game_rand(g);
            }
            CHOICE_D_TAKE_CARD => {
                l += 4;
                let msg = format!("{} takes a card.\n", g.name(who));
                message_add_formatted(g, ctl, &msg, FORMAT_DEBUG);
                game_rand(g);
                draw_card(g, ctl, who, None);
            }
            CHOICE_D_TAKE_VP => {
                l += 4;
                let msg = format!("{} takes a VP.\n", g.name(who));
                message_add_formatted(g, ctl, &msg, FORMAT_DEBUG);
                gain_vps(g, ctl, who, 1, None);
            }
            CHOICE_D_TAKE_PRESTIGE => {
                l += 4;
                if exp_info(g).has_prestige {
                    let msg = format!("{} takes a prestige.\n", g.name(who));
                    message_add_formatted(g, ctl, &msg, FORMAT_DEBUG);
                    gain_prestige(g, ctl, who, 1, None);
                }
            }
            CHOICE_D_ROTATE => {
                l += 4;
                if g.cur_action > ACT_GAME_START {
                    let msg = format!("{} changes the first player.\n", g.name(who));
                    message_add_formatted(g, ctl, &msg, FORMAT_DEBUG);
                    g.debug_rotate += 1;
                }
            }
            _ => return,
        }
        g.p[w].choice_pos = l;
        g.p[w].choice_unread_pos = l;
        g.debug_game = 1;
    }
}

/// engine.c:1258
pub fn extract_choice(
    g: &mut Game,
    ctl: &mut dyn Control,
    who: i32,
    type_: i32,
    list: &mut [i32],
    nl: Option<&mut i32>,
    special: &mut [i32],
    ns: Option<&mut i32>,
) -> i32 {
    let w = who as usize;
    if g.p[w].choice_pos >= g.p[w].choice_size {
        panic!("No data available in choice log!");
    }
    perform_debug_moves(g, ctl, who);
    let mut l = g.p[w].choice_pos;
    let log = &g.logs[w];
    let found = log.get(l);
    if found != type_ {
        panic!("Expected {type_} in choice log for player {who}, found {found}!");
    }
    l += 1;
    let rv = log.get(l);
    l += 1;
    let num = log.get(l);
    l += 1;
    match nl {
        Some(nl) => {
            *nl = num;
            assert!(list.len() >= num as usize, "choice list buffer too small ({} < {num}) for choice type {type_}", list.len());
            for item in list.iter_mut().take(num as usize) {
                *item = log.get(l);
                l += 1;
            }
        }
        None => {
            if num != 0 {
                panic!("Log has items but nowhere to copy them!");
            }
        }
    }
    let num = log.get(l);
    l += 1;
    match ns {
        Some(ns) => {
            *ns = num;
            assert!(special.len() >= num as usize, "special buffer too small ({} < {num}) for choice type {type_}", special.len());
            for item in special.iter_mut().take(num as usize) {
                *item = log.get(l);
                l += 1;
            }
        }
        None => {
            if num != 0 {
                panic!("Log has specials but nowhere to copy them!");
            }
        }
    }
    g.p[w].choice_pos = l;
    g.p[w].choice_unread_pos = l;
    rv
}

/// engine.c:1373
pub fn ask_player(
    g: &mut Game,
    ctl: &mut dyn Control,
    who: i32,
    type_: i32,
    list: &mut [i32],
    mut nl: Option<&mut i32>,
    special: &mut [i32],
    mut ns: Option<&mut i32>,
    arg1: i32,
    arg2: i32,
    arg3: i32,
) -> i32 {
    let w = who as usize;
    perform_debug_moves(g, ctl, who);
    if g.p[w].choice_pos < g.p[w].choice_size {
        return extract_choice(g, ctl, who, type_, list, nl, special, ns);
    }
    ctl.make_choice(
        g,
        who,
        type_,
        list,
        nl.as_deref_mut(),
        special,
        ns.as_deref_mut(),
        arg1,
        arg2,
        arg3,
    );
    if g.game_over != 0 {
        return -1;
    }
    extract_choice(g, ctl, who, type_, list, nl, special, ns)
}

/// engine.c:1415
pub fn send_choice(
    g: &mut Game,
    ctl: &mut dyn Control,
    who: i32,
    type_: i32,
    list: &mut [i32],
    nl: Option<&mut i32>,
    special: &mut [i32],
    ns: Option<&mut i32>,
    arg1: i32,
    arg2: i32,
    arg3: i32,
) {
    let w = who as usize;
    perform_debug_moves(g, ctl, who);
    if g.p[w].choice_pos < g.p[w].choice_size {
        g.p[w].choice_unread_pos = next_choice(&g.logs[w], g.p[w].choice_pos);
        return;
    }
    ctl.make_choice(g, who, type_, list, nl, special, ns, arg1, arg2, arg3);
    g.p[w].choice_unread_pos = g.p[w].choice_size;
}

/// engine.c:1446 — controllers answer synchronously, so there is nothing to
/// wait for.
pub fn wait_for_all(_g: &mut Game, _ctl: &mut dyn Control) {}

/// engine.c:1469
pub fn get_player_area(g: &mut Game, who: i32, list: &mut [i32], where_: i32) -> i32 {
    let mut n = 0usize;
    let mut x = g.p[who as usize].head[where_ as usize];
    while x != -1 {
        list[n] = x;
        n += 1;
        x = g.deck[x as usize].next as i32;
    }
    n as i32
}

/// engine.c:1490
pub fn has_good(g: &mut Game, who: i32, type_: i32) -> i32 {
    let mut x = g.p[who as usize].head[WHERE_ACTIVE as usize];
    while x != -1 {
        let c = &g.deck[x as usize];
        x = c.next as i32;
        if c.num_goods == 0 {
            continue;
        }
        let gt = c.d().good_type;
        if gt != GOOD_ANY && gt != type_ {
            continue;
        }
        if c.misc & MISC_UNPAID != 0 {
            continue;
        }
        return 1;
    }
    0
}

/// engine.c:1525
pub fn count_goods(g: &mut Game, who: i32, type_: i32) -> i32 {
    let mut n = 0;
    let mut x = g.p[who as usize].head[WHERE_ACTIVE as usize];
    while x != -1 {
        let c = &g.deck[x as usize];
        x = c.next as i32;
        let gt = c.d().good_type;
        if gt != GOOD_ANY && gt != type_ {
            continue;
        }
        if c.misc & MISC_UNPAID != 0 {
            continue;
        }
        n += c.num_goods as i32;
    }
    n
}

/// engine.c:1557
pub fn get_goods(g: &mut Game, who: i32, goods: &mut [i32], type_: i32) -> i32 {
    let mut n = 0usize;
    let mut x = g.p[who as usize].head[WHERE_ACTIVE as usize];
    while x != -1 {
        let c = &g.deck[x as usize];
        let cur = x;
        x = c.next as i32;
        if c.num_goods == 0 {
            continue;
        }
        let gt = c.d().good_type;
        if gt != GOOD_ANY && gt != type_ {
            continue;
        }
        if c.misc & MISC_UNPAID != 0 {
            continue;
        }
        for _ in 0..c.num_goods {
            goods[n] = cur;
            n += 1;
        }
    }
    n as i32
}

/// engine.c:1596
pub fn discard_callback(g: &mut Game, ctl: &mut dyn Control, who: i32, list: &mut [i32], num: i32) {
    let w = who as usize;
    for i in 0..num as usize {
        move_card(g, list[i], -1, WHERE_DISCARD);
        if g.simulation == 0 && ctl.has_private_message(who) {
            let msg = format!("{} discards {}.\n", g.name(who), g.d(list[i]).name);
            ctl.private_message(g, who, &msg, FORMAT_DISCARD);
        }
    }
    let i = count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards;
    if i < g.p[w].low_hand {
        g.p[w].low_hand = i;
    }
}

/// engine.c:1635
pub fn player_discard(g: &mut Game, ctl: &mut dyn Control, who: i32, discard: i32) {
    let w = who as usize;
    let mut list = [0i32; ND];
    let mut n = get_player_area(g, who, &mut list, WHERE_HAND);
    for _ in 0..(g.p[w].fake_hand - g.p[w].fake_discards) {
        list[n as usize] = -1;
        n += 1;
    }
    ask_player(g, ctl, who, CHOICE_DISCARD, &mut list, Some(&mut n), &mut [], None, discard, 0, 0);
    if g.game_over != 0 {
        return;
    }
    discard_callback(g, ctl, who, &mut list, n);
}

/// engine.c:1667
pub fn get_powers(g: &mut Game, who: i32, phase: i32, w_list: &mut PowerList) -> i32 {
    w_list.clear();
    let mut n = 0usize;
    let mut x = g.p[who as usize].start_head[WHERE_ACTIVE as usize];
    while x != -1 {
        let c = &g.deck[x as usize];
        let d = c.d();
        for (i, o) in d.powers.iter().enumerate() {
            if c.misc & (1 << (MISC_USED_SHIFT + i as i32)) != 0 {
                continue;
            }
            if o.phase != phase {
                continue;
            }
            if o.phase == PHASE_SETTLE && (o.code & P3_DISCARD) != 0 && c.where_ as i32 != WHERE_ACTIVE {
                continue;
            }
            w_list.push(PowerWhere { c_idx: x, o_idx: i as i32, o: *o });
            n += 1;
        }
        x = c.start_next as i32;
    }
    n as i32
}

/// engine.c:1716
pub fn add_good(g: &mut Game, ctl: &mut dyn Control, which: i32) {
    let good = if g.simulation != 0 { first_draw(g, ctl) } else { random_draw(g, ctl) };
    if good == -1 {
        return;
    }
    if draw_empty(g) != 0 {
        refresh_draw(g, ctl);
    }
    let owner = g.deck[which as usize].owner as i32;
    move_card(g, good, owner, WHERE_GOOD);
    g.deck[good as usize].covering = which as i16;
    g.deck[which as usize].num_goods += 1;
}

/// engine.c:1756
pub fn discard_produce_chosen(
    g: &mut Game,
    ctl: &mut dyn Control,
    who: i32,
    world: i32,
    discard: i32,
    c_idx: i32,
    o_idx: i32,
) {
    move_card(g, discard, -1, WHERE_DISCARD);
    if g.simulation == 0 {
        if ctl.has_private_message(who) {
            let msg = format!("{} discards {}.\n", g.name(who), g.d(discard).name);
            ctl.private_message(g, who, &msg, FORMAT_DISCARD);
        }
        let msg = format!("{} discards to produce on {}.\n", g.name(who), g.d(world).name);
        message_add(g, ctl, &msg);
    }
    produce_world(g, ctl, who, world, c_idx, o_idx);
}

/// engine.c:1803
pub fn discard_produce(g: &mut Game, ctl: &mut dyn Control, who: i32, world: i32, c_idx: i32, o_idx: i32) {
    let mut list = [0i32; ND];
    let mut special = [0i32; ND];
    let mut n = get_player_area(g, who, &mut list, WHERE_HAND);
    if n == 0 {
        return;
    }
    special[0] = world;
    let mut num_special = 1;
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
        discard_produce_chosen(g, ctl, who, world, list[0], c_idx, o_idx);
    }
}

/// engine.c:1847
pub fn action_legal_helper(g: &mut Game, who: i32, action: i32) -> i32 {
    let raw = action & ACT_MASK;
    if !(ACT_SEARCH..MAX_ACTION).contains(&raw) {
        return 0;
    }
    if raw == ACT_SEARCH {
        if g.expanded != EXP_BOW {
            return 0;
        }
        if action & ACT_PRESTIGE != 0 {
            return 0;
        }
        return (g.p[who as usize].prestige_action_used == 0) as i32;
    }
    if action & ACT_PRESTIGE != 0 {
        if g.expanded != EXP_BOW {
            return 0;
        }
        let p = &g.p[who as usize];
        return (p.prestige > 0 && p.prestige_action_used == 0) as i32;
    }
    1
}

/// engine.c:1884
pub fn action_legal(g: &mut Game, who: i32, action: i32) -> i32 {
    let raw = action & ACT_MASK;
    if action_legal_helper(g, who, action) == 0 {
        return 0;
    }
    (raw != ACT_DEVELOP2 && raw != ACT_SETTLE2) as i32
}

/// engine.c:1898
pub fn action_legal_adv(g: &mut Game, who: i32, act0: i32, act1: i32) -> i32 {
    let raw0 = act0 & ACT_MASK;
    let raw1 = act1 & ACT_MASK;
    if action_legal_helper(g, who, act0) == 0 || action_legal_helper(g, who, act1) == 0 {
        return 0;
    }
    if raw0 >= raw1 {
        return 0;
    }
    // Note: these mirror the C exactly (raw values masked, so never true).
    if raw0 == ACT_SEARCH && raw1 & ACT_PRESTIGE != 0 {
        return 0;
    }
    if raw0 & ACT_PRESTIGE != 0 && raw1 & ACT_PRESTIGE != 0 {
        return 0;
    }
    if raw1 == ACT_DEVELOP2 && raw0 != ACT_DEVELOP {
        return 0;
    }
    if raw1 == ACT_SETTLE2 && raw0 != ACT_SETTLE {
        return 0;
    }
    1
}

/// Whether the C engine passes one shared count variable as both the list
/// and the special count for this choice type (`&num, ..., &num`).
///
/// Controllers must then report equal counts: any change a decision maker
/// makes to one count is visible in the other in C.
pub fn choice_counts_aliased(type_: i32) -> bool {
    matches!(type_, CHOICE_SETTLE | CHOICE_TAKEOVER_PREVENT | CHOICE_CONSUME | CHOICE_PRODUCE)
}
