//! Game initialization (port of `init_campaign`, `apply_campaign` and
//! `init_game` from `init.c`; the file parsers live in [`crate::cards`]).

use crate::engine::*;

/// init.c:958 — set aside campaign cards for each player.
fn init_campaign(g: &mut Game) {
    let Some(camp) = g.campaign() else { return };
    let mut cs = Box::<CampaignStatus>::default();
    for i in 0..g.num_players as usize {
        for (j, want) in camp.order[i].iter().enumerate() {
            let mut found = false;
            if let Some(d) = *want {
                for k in 0..g.deck_size {
                    if g.deck[k as usize].where_ as i32 != WHERE_DECK {
                        continue;
                    }
                    if g.deck[k as usize].d != d {
                        continue;
                    }
                    move_card(g, k, i as i32, WHERE_CAMPAIGN);
                    cs.index[i][j] = k;
                    found = true;
                    break;
                }
                if !found {
                    panic!("Could not find enough {}.", design(d as usize).name);
                }
            } else {
                cs.index[i][j] = -1;
            }
        }
        cs.size[i] = camp.order[i].len() as i32;
    }
    g.camp_status = Some(cs);
}

/// init.c:1053 — apply campaign options to game.
pub fn apply_campaign(g: &mut Game) {
    if let Some(c) = g.campaign() {
        g.expanded = c.expanded;
        if g.num_players < c.min_num_players {
            g.num_players = c.min_num_players;
        }
        if g.num_players > c.max_num_players {
            g.num_players = c.max_num_players;
        }
        if c.advanced >= 0 {
            g.advanced = c.advanced;
        }
        if c.goal_disabled >= 0 {
            g.goal_disabled = c.goal_disabled;
        }
        if c.takeover_disabled >= 0 {
            g.takeover_disabled = c.takeover_disabled;
        }
    }
}

/// init.c:1071 — initialize a game.
pub fn init_game(g: &mut Game) {
    g.start_seed = g.random_seed;
    apply_campaign(g);
    g.simulation = 0;
    g.debug_game = 0;
    g.debug_rotate = 0;
    g.vp_pool = g.num_players * 12;
    if exp_info(g).has_prestige {
        g.vp_pool += 5;
    }
    g.round = 0;
    g.cur_action = ACT_GAME_START;
    g.turn = 0;
    g.action_selected = [0; MAX_ACTION as usize];
    g.game_over = 0;
    g.deck_size = 0;
    g.goal_active = [0; NG];
    g.goal_avail = [0; NG];
    g.num_takeover = 0;
    g.oort_kind = GOOD_ANY;

    for (i, d) in library().designs.iter().enumerate() {
        let mut n = d.expand[g.expanded as usize];
        if g.promo == 0 && d.flags & FLAG_PROMO != 0 {
            n = 0;
        }
        for _ in 0..n {
            if g.deck_size >= MAX_DECK {
                panic!("Deck is too large!");
            }
            let c = &mut g.deck[g.deck_size as usize];
            g.deck_size += 1;
            c.start_owner = -1;
            c.owner = -1;
            c.start_where = WHERE_DECK as i8;
            c.where_ = WHERE_DECK as i8;
            c.misc = 0;
            c.d = i as u16;
            c.covering = -1;
            c.num_goods = 0;
            c.next = -1;
            c.start_next = -1;
        }
    }

    for i in 0..g.num_players as usize {
        let p = &mut g.p[i];
        p.goal_claimed = [0; NG];
        p.goal_progress = [0; NG];
        p.action = [-1, -1];
        p.prev_action = [-1, -1];
        p.prestige_action_used = 0;
        p.phase_bonus_used = 0;
        p.placing = -1;
        p.head = [-1; NW];
        p.start_head = [-1; NW];
        p.bonus_military = 0;
        p.bonus_military_xeno = 0;
        p.bonus_reduce = 0;
        p.hand_military_spent = 0;
        p.military_spent = 0;
        p.end_discard = 0;
        p.table_order = 0;
        p.prestige = 0;
        p.prestige_turn = 0;
        p.vp = 0;
        p.goal_vp = 0;
        p.end_vp = 0;
        p.winner = 0;
        p.phase_cards = 0;
        p.phase_vp = 0;
        p.phase_prestige = 0;
        p.fake_hand = 0;
        p.fake_discards = 0;
        p.drawn_round = 0;
        p.skip_develop = 0;
        p.skip_settle = 0;
        p.low_hand = 0;
    }

    if g.camp.is_some() {
        init_campaign(g);
    }

    if exp_info(g).has_goals && g.goal_disabled == 0 {
        let camp_goals: &[i32] = g.campaign().map(|c| c.goal.as_slice()).unwrap_or(&[]);

        // "First" goals.
        let (j, k) = match g.expanded {
            EXP_TGS => (GOAL_FIRST_5_VP, GOAL_FIRST_SIX_DEVEL),
            EXP_RVI => (GOAL_FIRST_5_VP, GOAL_FIRST_8_ACTIVE),
            _ => (GOAL_FIRST_5_VP, GOAL_FIRST_4_MILITARY),
        };
        pick_goals(g, j, k, camp_goals, |x| x > GOAL_FIRST_4_MILITARY, 4);

        // "Most" goals.
        let (j, k) = match g.expanded {
            EXP_TGS => (GOAL_MOST_MILITARY, GOAL_MOST_PRODUCTION),
            EXP_RVI => (GOAL_MOST_MILITARY, GOAL_MOST_REBEL),
            _ => (GOAL_MOST_MILITARY, GOAL_MOST_CONSUME),
        };
        pick_goals(g, j, k, camp_goals, |x| x < GOAL_MOST_MILITARY, 2);
    }
}

/// Choose `want` goals from the range `lo..=hi`, honoring campaign goals.
fn pick_goals(
    g: &mut Game,
    lo: i32,
    hi: i32,
    camp_goals: &[i32],
    skip: impl Fn(i32) -> bool,
    want: i32,
) {
    let mut goal = [0i32; NG];
    let mut n = 0usize;
    for i in lo..=hi {
        goal[n] = i;
        n += 1;
    }
    let mut k = 0;
    for &cg in camp_goals {
        if skip(cg) {
            continue;
        }
        g.goal_active[cg as usize] = 1;
        g.goal_avail[cg as usize] = 1;
        // C loop: `for (j = 0; j < n; j++) if (goal[j] == cg) goal[j] = goal[--n];`
        let mut j = 0;
        while j < n {
            if goal[j] == cg {
                n -= 1;
                goal[j] = goal[n];
            }
            j += 1;
        }
        k += 1;
    }
    for _ in k..want {
        let j = (game_rand(g) % n as i32) as usize;
        g.goal_active[goal[j] as usize] = 1;
        g.goal_avail[goal[j] as usize] = 1;
        n -= 1;
        goal[j] = goal[n];
    }
}
