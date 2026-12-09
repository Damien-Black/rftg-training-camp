//! Port of `engine.c` lines 11960-12906.
//!
//! The C `good_printable` and `goal_name` tables in this range live in
//! `game.rs` (`GOOD_PRINTABLE`) and `cards.rs` (`GOAL_NAME`).

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// engine.c:11960
pub fn goal_minimum(goal: i32) -> i32 {
    /* Switch on goal type */
    match goal {
        /* One-dimensional first goals */
        GOAL_FIRST_5_VP => 5,
        GOAL_FIRST_4_TYPES => 4,
        GOAL_FIRST_3_ALIEN => 3,
        GOAL_FIRST_PHASE_POWER => 6,
        GOAL_FIRST_3_UPLIFT => 3,
        GOAL_FIRST_4_GOODS => 4,
        GOAL_FIRST_8_ACTIVE => 8,

        /* Most goals */
        GOAL_MOST_MILITARY => 6,
        GOAL_MOST_BLUE_BROWN => 3,
        GOAL_MOST_DEVEL => 4,
        GOAL_MOST_PRODUCTION => 4,
        GOAL_MOST_EXPLORE => 3,
        GOAL_MOST_REBEL => 3,
        GOAL_MOST_PRESTIGE => 3,
        GOAL_MOST_CONSUME => 3,

        /* Other goals are binary */
        _ => 1,
    }
}

/// engine.c:11994
pub fn check_goal_player(g: &mut Game, goal: i32, who: i32) -> i32 {
    let w = who as usize;
    let mut good = [0i32; MAX_GOOD as usize];
    let mut phase = [0i32; 6];
    let mut count = 0;

    /* Switch on goal type */
    match goal {
        /* First to 5 VP chips */
        GOAL_FIRST_5_VP => g.p[w].vp,

        /* First to 4 good types */
        GOAL_FIRST_4_TYPES => {
            let mut x = g.p[w].head[WHERE_ACTIVE as usize];
            while x != -1 {
                let c = &g.deck[x as usize];
                let d = c.d();
                x = c.next as i32;

                /* Skip non-worlds */
                if d.type_ != TYPE_WORLD {
                    continue;
                }

                /* Mark good type */
                good[d.good_type as usize] = 1;
            }

            /* Count types */
            for i in GOOD_ANY..=GOOD_ALIEN {
                if good[i as usize] != 0 {
                    count += 1;
                }
            }
            count
        }

        /* First to three Alien cards */
        GOAL_FIRST_3_ALIEN => count_active_flags(g, who, FLAG_ALIEN),

        /* First to discard at end of turn */
        GOAL_FIRST_DISCARD => g.p[w].end_discard,

        /* First to have powers for each phase */
        GOAL_FIRST_PHASE_POWER => {
            let mut x = g.p[w].head[WHERE_ACTIVE as usize];
            while x != -1 {
                let c = &g.deck[x as usize];
                let d = c.d();
                x = c.next as i32;

                for o in d.powers.iter() {
                    /* Check for trade power */
                    if o.phase == PHASE_CONSUME && (o.code & P4_TRADE_MASK) != 0 {
                        /* XXX Mark trade power */
                        phase[0] = 1;
                    } else {
                        /* Mark phase */
                        phase[o.phase as usize] = 1;
                    }
                }
            }

            /* Count phases with powers */
            for &ph in phase.iter() {
                if ph != 0 {
                    count += 1;
                }
            }
            count
        }

        /* First to have a six-cost development */
        GOAL_FIRST_SIX_DEVEL => {
            let mut x = g.p[w].head[WHERE_ACTIVE as usize];
            while x != -1 {
                let c = &g.deck[x as usize];
                let d = c.d();
                x = c.next as i32;

                /* Skip worlds */
                if d.type_ == TYPE_WORLD {
                    continue;
                }

                /* Skip non-cost-6 cards */
                if d.cost != 6 {
                    continue;
                }

                /* Check for variable points */
                if !d.bonuses.is_empty() {
                    return 1;
                }
            }
            0
        }

        /* First to three Uplift cards */
        GOAL_FIRST_3_UPLIFT => count_active_flags(g, who, FLAG_UPLIFT),

        /* First to 4 goods */
        GOAL_FIRST_4_GOODS => {
            let mut x = g.p[w].head[WHERE_ACTIVE as usize];
            while x != -1 {
                let c = &g.deck[x as usize];
                let d = c.d();
                let ng = c.num_goods as i32;
                x = c.next as i32;

                /* Skip non-worlds */
                if d.type_ != TYPE_WORLD {
                    continue;
                }

                /* Check for good */
                if ng != 0 {
                    count += 1;
                }
            }
            count
        }

        /* First to 8 active cards */
        GOAL_FIRST_8_ACTIVE => count_player_area(g, who, WHERE_ACTIVE),

        /* First to have negative military or takeover power */
        GOAL_FIRST_NEG_MILITARY => {
            let mut x = g.p[w].head[WHERE_ACTIVE as usize];
            while x != -1 {
                let c = &g.deck[x as usize];
                let d = c.d();
                x = c.next as i32;

                /* Skip non-worlds */
                if d.type_ != TYPE_WORLD {
                    continue;
                }

                /* Count active worlds */
                count += 1;
            }

            /* Check for not at least 2 worlds */
            if count < 2 {
                return 0;
            }

            /* Check for negative military */
            if total_military(g, who) < 0 {
                return 1;
            }

            /* Check for takeovers disabled */
            if g.takeover_disabled != 0 {
                return 0;
            }

            /* Get count of military worlds */
            count = count_active_flags(g, who, FLAG_MILITARY);

            /* Check for less than 2 military worlds */
            if count < 2 {
                return 0;
            }

            /* Get Settle phase powers */
            let mut w_list = power_buf();
            let n = get_powers(g, who, PHASE_SETTLE, &mut w_list);

            /* Loop over powers */
            for i in 0..n as usize {
                let o = w_list[i].o;

                /* Check for takeover power */
                if o.code
                    & (P3_TAKEOVER_REBEL
                        | P3_TAKEOVER_IMPERIUM
                        | P3_TAKEOVER_MILITARY
                        | P3_TAKEOVER_PRESTIGE)
                    != 0
                {
                    return 1;
                }
            }

            /* Goal not met */
            0
        }

        /* First to 2 prestige and 3 VP chips */
        GOAL_FIRST_2_PRESTIGE => (g.p[w].prestige >= 2 && g.p[w].vp >= 3) as i32,

        /* First to 3 Imperium cards or 4 military worlds */
        GOAL_FIRST_4_MILITARY => (count_active_flags(g, who, FLAG_IMPERIUM) >= 3
            || count_active_flags(g, who, FLAG_MILITARY) >= 4) as i32,

        /* Most military (minimum 6) */
        GOAL_MOST_MILITARY => total_military(g, who),

        /* Most blue/brown worlds (minimum 3) */
        GOAL_MOST_BLUE_BROWN => {
            let mut x = g.p[w].head[WHERE_ACTIVE as usize];
            while x != -1 {
                let c = &g.deck[x as usize];
                let d = c.d();
                x = c.next as i32;

                /* Skip non-worlds */
                if d.type_ != TYPE_WORLD {
                    continue;
                }

                /* Check for blue or brown */
                if d.good_type == GOOD_NOVELTY || d.good_type == GOOD_RARE {
                    count += 1;
                }

                /* Check for "any" kind */
                if d.good_type == GOOD_ANY
                    && (g.oort_kind == GOOD_ANY
                        || g.oort_kind == GOOD_NOVELTY
                        || g.oort_kind == GOOD_RARE)
                {
                    count += 1;
                }
            }
            count
        }

        /* Most developments (minimum 4) */
        GOAL_MOST_DEVEL => {
            let mut x = g.p[w].head[WHERE_ACTIVE as usize];
            while x != -1 {
                let c = &g.deck[x as usize];
                let d = c.d();
                x = c.next as i32;

                /* Skip worlds */
                if d.type_ == TYPE_WORLD {
                    continue;
                }

                /* Count developments */
                count += 1;
            }
            count
        }

        /* Most production worlds (minimum 4) */
        GOAL_MOST_PRODUCTION => {
            let mut x = g.p[w].head[WHERE_ACTIVE as usize];
            while x != -1 {
                let c = &g.deck[x as usize];
                let d = c.d();
                x = c.next as i32;

                /* Skip non-worlds */
                if d.type_ != TYPE_WORLD {
                    continue;
                }

                /* Skip windfall worlds */
                if d.flags & FLAG_WINDFALL != 0 {
                    continue;
                }

                /* Skip worlds with no good type */
                if d.good_type == 0 {
                    continue;
                }

                /* Count world */
                count += 1;
            }
            count
        }

        /* Most explore powers (minimum 3) */
        GOAL_MOST_EXPLORE => {
            let mut x = g.p[w].head[WHERE_ACTIVE as usize];
            while x != -1 {
                let c = &g.deck[x as usize];
                let d = c.d();
                x = c.next as i32;

                for o in d.powers.iter() {
                    /* Check for explore phase */
                    if o.phase == PHASE_EXPLORE {
                        count += 1;
                        break;
                    }
                }
            }
            count
        }

        /* Most Rebel military worlds (minimum 3) */
        GOAL_MOST_REBEL => count_active_flags(g, who, FLAG_REBEL | FLAG_MILITARY),

        /* Most prestige (minimum 3) */
        GOAL_MOST_PRESTIGE => g.p[w].prestige,

        /* Most cards with consume powers (minimum 3) */
        GOAL_MOST_CONSUME => {
            let mut x = g.p[w].head[WHERE_ACTIVE as usize];
            while x != -1 {
                let c = &g.deck[x as usize];
                let d = c.d();
                x = c.next as i32;

                for o in d.powers.iter() {
                    /* Check for consume phase */
                    if o.phase == PHASE_CONSUME {
                        /* Skip trade powers */
                        if o.code & P4_TRADE_MASK != 0 {
                            continue;
                        }

                        /* Count card */
                        count += 1;
                        break;
                    }
                }
            }
            count
        }

        /* XXX */
        _ => 0,
    }
}

/// engine.c:12464
pub fn check_goal_loss(g: &mut Game, ctl: &mut dyn Control, who: i32, goal: i32) {
    let w = who as usize;
    let gl = goal as usize;
    let mut most = 0;

    /* Check for inactive goal */
    if g.goal_active[gl] == 0 {
        return;
    }

    /* Only check for player who has claimed goal */
    if g.p[w].goal_claimed[gl] == 0 {
        return;
    }

    /* Recheck progress */
    let mut count = check_goal_player(g, goal, who);

    /* Save progress */
    g.p[w].goal_progress[gl] = count as i8;

    /* Check for under the minimum */
    if count < goal_minimum(goal) {
        count = 0;
    }

    /* Loop over players */
    for i in 0..g.num_players as usize {
        if g.p[i].goal_progress[gl] as i32 > most {
            most = g.p[i].goal_progress[gl] as i32;
        }
    }

    /* Save new most */
    g.goal_most[gl] = most;

    /* Check for less than most or less than minimum */
    if count < most || count == 0 {
        /* Goal is now unclaimed */
        g.p[w].goal_claimed[gl] = 0;
        g.goal_avail[gl] = 1;

        /* Message */
        if g.simulation == 0 {
            let msg = format!("{} loses {} goal.\n", g.name(who), GOAL_NAME[gl]);
            message_add_formatted(g, ctl, &msg, FORMAT_GOAL);
        }
    }
}

/// engine.c:12523
pub fn check_goals(g: &mut Game, ctl: &mut dyn Control) {
    let mut count = [0i32; NP];
    let np = g.num_players as usize;

    /* Loop over "first" goals */
    for i in GOAL_FIRST_5_VP..=GOAL_FIRST_4_MILITARY {
        let iu = i as usize;

        /* Skip inactive goals */
        if g.goal_active[iu] == 0 {
            continue;
        }

        /* Skip already claimed goals */
        if g.goal_avail[iu] == 0 {
            continue;
        }

        let a = g.cur_action;

        /* Do not check goals that cannot happen yet */
        match i {
            /* End of turn only */
            GOAL_FIRST_DISCARD => {
                if a != ACT_ROUND_END {
                    continue;
                }
            }

            /* Develop phase only */
            GOAL_FIRST_SIX_DEVEL => {
                if a != ACT_DEVELOP && a != ACT_DEVELOP2 {
                    continue;
                }
            }

            /* Settle phase only */
            GOAL_FIRST_4_TYPES => {
                if a != ACT_SETTLE && a != ACT_SETTLE2 {
                    continue;
                }
            }

            /* Develop/Settle phases only */
            GOAL_FIRST_3_ALIEN
            | GOAL_FIRST_PHASE_POWER
            | GOAL_FIRST_3_UPLIFT
            | GOAL_FIRST_8_ACTIVE
            | GOAL_FIRST_NEG_MILITARY
            | GOAL_FIRST_4_MILITARY => {
                if a != ACT_DEVELOP && a != ACT_DEVELOP2 && a != ACT_SETTLE && a != ACT_SETTLE2 {
                    continue;
                }
            }

            /* Consume phase or beginning of turn only */
            GOAL_FIRST_5_VP => {
                if a != ACT_CONSUME_TRADE && a != ACT_ROUND_START {
                    continue;
                }
            }

            /* Settle or Produce phases */
            GOAL_FIRST_4_GOODS => {
                if a != ACT_SETTLE && a != ACT_SETTLE2 && a != ACT_PRODUCE {
                    continue;
                }
            }

            /* Any phase (GOAL_FIRST_2_PRESTIGE) */
            _ => {}
        }

        /* Loop over players */
        for j in 0..np {
            /* Get player's progress */
            count[j] = check_goal_player(g, i, j as i32);

            /* Save progress */
            g.p[j].goal_progress[iu] = count[j] as i8;

            /* Check for player meeting requirement */
            if count[j] >= goal_minimum(i) {
                /* Claim goal */
                g.p[j].goal_claimed[iu] = 1;

                /* Remove goal availability */
                g.goal_avail[iu] = 0;

                /* Message */
                if g.simulation == 0 {
                    let msg = format!("{} claims {} goal.\n", g.name(j as i32), GOAL_NAME[iu]);
                    message_add_formatted(g, ctl, &msg, FORMAT_GOAL);
                }
            }
        }
    }

    /* Loop over "most" goals */
    for i in GOAL_MOST_MILITARY..=GOAL_MOST_CONSUME {
        let iu = i as usize;

        /* Skip inactive goals */
        if g.goal_active[iu] == 0 {
            continue;
        }

        let a = g.cur_action;

        /* Do not check goals that cannot happen yet */
        match i {
            /* Settle phase only */
            GOAL_MOST_BLUE_BROWN | GOAL_MOST_PRODUCTION | GOAL_MOST_REBEL => {
                if a != ACT_SETTLE && a != ACT_SETTLE2 {
                    continue;
                }
            }

            /* Develop phase only */
            GOAL_MOST_DEVEL => {
                if a != ACT_DEVELOP && a != ACT_DEVELOP2 {
                    continue;
                }
            }

            /* Develop/Settle phases only */
            GOAL_MOST_MILITARY | GOAL_MOST_EXPLORE | GOAL_MOST_CONSUME => {
                if a != ACT_DEVELOP && a != ACT_DEVELOP2 && a != ACT_SETTLE && a != ACT_SETTLE2 {
                    continue;
                }
            }

            /* Any phase (GOAL_MOST_PRESTIGE) */
            _ => {}
        }

        /* Clear most progress */
        g.goal_most[iu] = 0;

        /* Loop over each player */
        for j in 0..np {
            /* Get player's progress */
            count[j] = check_goal_player(g, i, j as i32);

            /* Save progress */
            g.p[j].goal_progress[iu] = count[j] as i8;

            /* Check for more than most */
            if count[j] > g.goal_most[iu] {
                g.goal_most[iu] = count[j];
            }

            /* Check for insufficient progress */
            if count[j] < goal_minimum(i) {
                count[j] = 0;
            }
        }

        /* Check for losing goal */
        for j in 0..np {
            /* Check for goal claimed and lost */
            if g.p[j].goal_claimed[iu] != 0 && (count[j] == 0 || count[j] < g.goal_most[iu]) {
                /* Lose goal */
                g.goal_avail[iu] = 1;
                g.p[j].goal_claimed[iu] = 0;

                /* Message */
                if g.simulation == 0 {
                    let msg = format!("{} loses {} goal.\n", g.name(j as i32), GOAL_NAME[iu]);
                    message_add_formatted(g, ctl, &msg, FORMAT_GOAL);
                }
            }
        }

        /* Loop over players */
        for j in 0..np {
            /* Assume this player has most */
            let mut most = true;

            /* Loop over opponents */
            for k in 0..np {
                /* Do not compete with ourself */
                if j == k {
                    continue;
                }

                /* Check for no more than opponent */
                if count[j] <= count[k] {
                    most = false;
                }
            }

            /* Check for more than anyone else */
            if most && g.p[j].goal_claimed[iu] == 0 {
                /* Goal is no longer available */
                g.goal_avail[iu] = 0;

                /* Award card to player with most */
                for k in 0..np {
                    g.p[k].goal_claimed[iu] = (j == k) as i8;
                }

                /* Message */
                if g.simulation == 0 {
                    let msg = format!("{} claims {} goal.\n", g.name(j as i32), GOAL_NAME[iu]);
                    message_add_formatted(g, ctl, &msg, FORMAT_GOAL);
                }
            }
        }
    }
}

/// engine.c:12791
pub fn rotate_players(g: &mut Game, ctl: &mut dyn Control) {
    let np = g.num_players as usize;

    /* Rotate whole players (C copies player structs, which include the name
     * and choice log; those live in separate arrays here). */
    g.p[..np].rotate_left(1);
    g.names[..np].rotate_left(1);
    g.logs[..np].rotate_left(1);

    /* Check for campaign */
    if g.camp.is_some() {
        let cs = g
            .camp_status
            .as_mut()
            .expect("rotate_players: campaign without campaign status");

        /* Rotate campaign settings one space */
        cs.index[..np].rotate_left(1);
        cs.size[..np].rotate_left(1);
        cs.pos[..np].rotate_left(1);
    }

    /* Loop over cards in deck */
    for i in 0..g.deck_size as usize {
        let c = &mut g.deck[i];

        /* Remember non-known flags */
        let mask = c.misc & !MISC_KNOWN_MASK;
        c.misc &= MISC_KNOWN_MASK;

        /* Track lowest bit of known */
        let bit = c.misc & 1;

        /* Adjust known bits */
        c.misc >>= 1;

        /* Rotate old lowest bit to highest position */
        c.misc |= bit << (g.num_players - 1);
        c.misc |= mask;

        /* Skip cards owned by no one */
        if c.owner == -1 {
            continue;
        }

        /* Adjust owner */
        c.owner -= 1;

        /* Check for wraparound */
        if c.owner < 0 {
            c.owner = (g.num_players - 1) as i8;
        }
    }

    /* Notify players of rotation */
    for i in 0..g.num_players {
        ctl.notify_rotation(g, i);
    }
}

/// engine.c:12882
pub fn check_debug_rotate(g: &mut Game, ctl: &mut dyn Control) {
    /* Check for debug rotation */
    if g.debug_rotate != 0 {
        /* Rotate players */
        for _ in 0..g.debug_rotate {
            rotate_players(g, ctl);
        }

        /* Format message */
        let msg = format!("{} is now the first player.\n", g.name(0));

        /* Add message */
        message_add_formatted(g, ctl, &msg, FORMAT_DEBUG);

        /* Clear rotation */
        g.debug_rotate = 0;
    }
}
