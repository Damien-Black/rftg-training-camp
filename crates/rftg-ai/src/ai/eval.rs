//! Port of `ai.c` lines 1028-2628.

#![allow(unused_variables, unused_mut, unused_assignments, clippy::too_many_arguments, clippy::needless_return)]

use super::*;

/// Player name prefix used in network input names ("Us" / "Opponent %d").
fn player_prefix(i: i32) -> String {
    if i == 0 {
        "Us".to_string()
    } else {
        format!("Opponent {}", i)
    }
}

/// Name of the design mapped to the given input index in `map`.
fn mapped_name(map: &[i32; MAX_DESIGN as usize], j: i32) -> &'static str {
    let mut k = 0usize;
    while k < MAX_DESIGN as usize {
        if map[k] == j {
            break;
        }
        k += 1;
    }
    design(k).name.as_str()
}

/// ai.c:1028
pub fn setup_nets(ai: &mut Ai, g: &mut Game) {
    let mut input_name: Vec<String> = Vec::with_capacity(5000);

    /* Reset input numbers */
    ai.num_c_input = 0;
    ai.num_g_input = 0;

    /* Loop over card designs */
    for i in 0..MAX_DESIGN as usize {
        /* Clear input mapping */
        ai.card_input[i] = -1;
        ai.good_input[i] = -1;

        /* Designs past the end of the library are empty (no copies) */
        if i >= num_design() {
            continue;
        }

        /* Get design pointer */
        let d = design(i);

        /* Skip cards that have no copies in this game */
        if d.expand[g.expanded as usize] == 0 {
            continue;
        }

        /* Add mapping of this card design */
        ai.card_input[i] = ai.num_c_input;
        ai.num_c_input += 1;

        /* Skip cards that cannot hold goods */
        if d.good_type == 0 {
            continue;
        }

        /* Add mapping of this good-holding card */
        ai.good_input[i] = ai.num_g_input;
        ai.num_g_input += 1;
    }

    let has_goals = exp_info(g).has_goals;
    let has_prestige = exp_info(g).has_prestige;
    let num_players = g.num_players;

    /* Set input names */
    input_name.push("Game over".to_string());
    for i in 0..12 {
        input_name.push(format!("VP Pool {}", i));
    }
    for i in 0..12 {
        input_name.push(format!("Max active {}", i));
    }
    for i in 0..12 {
        input_name.push(format!("Clock {}", i));
    }
    if has_goals {
        for i in 0..MAX_GOAL {
            input_name.push(format!("Goal active {}", i));
        }
        for i in 0..MAX_GOAL {
            input_name.push(format!("Goal available {}", i));
        }
    }
    for i in 0..ai.num_c_input {
        input_name.push(format!("{} in hand", mapped_name(&ai.card_input, i)));
    }
    for i in 0..5 {
        input_name.push(format!("Dev buildable {}", i));
    }
    for i in 0..5 {
        input_name.push(format!("World buildable {}", i));
    }
    for i in 0..num_players {
        let name = player_prefix(i);

        for j in 0..ai.num_c_input {
            input_name.push(format!("{} active {}", name, mapped_name(&ai.card_input, j)));
        }

        for j in 0..ai.num_g_input {
            input_name.push(format!("{} good {}", name, mapped_name(&ai.good_input, j)));
        }

        for j in 0..6 {
            input_name.push(format!("{} {} goods", name, j));
        }

        input_name.push(format!("{} Novelty good", name));
        input_name.push(format!("{} Rare good", name));
        input_name.push(format!("{} Gene good", name));
        input_name.push(format!("{} Alien good", name));

        for j in 0..12 {
            input_name.push(format!("{} {} cards", name, j));
        }

        for j in 0..15 {
            input_name.push(format!("{} {} cards seen", name, j));
        }

        for j in 0..10 {
            input_name.push(format!("{} {} developments", name, j));
        }

        for j in 0..10 {
            input_name.push(format!("{} {} worlds", name, j));
        }

        for j in 0..5 {
            input_name.push(format!("{} {} six developments", name, j));
        }

        for j in 0..10 {
            input_name.push(format!("{} {} military", name, j));
        }

        input_name.push(format!("{} conflicting military", name));
        input_name.push(format!("{} skip develop", name));
        input_name.push(format!("{} skip settle", name));
        input_name.push(format!("{} explore mix", name));

        for j in 0..6 {
            input_name.push(format!("{} {} consume ability", name, j));
        }

        for j in 0..6 {
            input_name.push(format!("{} {} immediate consume", name, j));
        }

        if has_goals {
            for j in 0..MAX_GOAL {
                input_name.push(format!("{} goal {} claimed", name, j));
            }
        }

        if has_prestige {
            input_name.push(format!("{} prestige action used", name));

            for j in 0..15 {
                input_name.push(format!("{} {} prestige", name, j));
            }
        }

        input_name.push(format!("{} winner", name));
    }

    for i in 0..num_players {
        let name = player_prefix(i);
        for j in 0..20 {
            input_name.push(format!("{} {} points behind", name, j));
        }
    }

    if has_prestige {
        for i in 0..num_players {
            let name = player_prefix(i);
            for j in 0..5 {
                input_name.push(format!("{} {} prestige behind", name, j));
            }
        }
    }

    for i in 0..num_players {
        let name = player_prefix(i);
        for j in 0..5 {
            input_name.push(format!("{} {} built behind", name, j));
        }
    }

    for i in 0..num_players {
        let name = player_prefix(i);
        for j in 0..10 {
            input_name.push(format!("{} {} cards behind", name, j));
        }
    }

    for i in 0..num_players {
        let name = player_prefix(i);
        for j in 0..5 {
            input_name.push(format!("{} {} goods behind", name, j));
        }
    }

    let n = input_name.len();

    /* Create evaluator network */
    ai.eval.make_learner(n as i32, EVAL_HIDDEN, num_players);

    /* Copy input names */
    if ai.eval.input_name.len() < n {
        ai.eval.input_name.resize(n, String::new());
    }
    for (i, s) in input_name.drain(..).enumerate() {
        ai.eval.input_name[i] = s;
    }

    /* Check for third expansion */
    let outputs = if has_prestige {
        /* Use third expansion number of outputs */
        if g.advanced != 0 { ROLE_OUT_ADV_EXP3 } else { ROLE_OUT_EXP3 }
    } else {
        /* Use simpler number of outputs */
        if g.advanced != 0 { ROLE_OUT_ADV } else { ROLE_OUT }
    };

    /* Set input names */
    for i in 0..num_players {
        let name = player_prefix(i);

        for j in 0..ai.num_c_input {
            input_name.push(format!("{} active {}", name, mapped_name(&ai.card_input, j)));
        }

        for j in 0..10 {
            input_name.push(format!("{} {} developments", name, j));
        }

        for j in 0..10 {
            input_name.push(format!("{} {} worlds", name, j));
        }

        for j in 0..ai.num_g_input {
            input_name.push(format!("{} good {}", name, mapped_name(&ai.good_input, j)));
        }

        for j in 0..6 {
            input_name.push(format!("{} {} goods", name, j));
        }

        input_name.push(format!("{} Novelty good", name));
        input_name.push(format!("{} Rare good", name));
        input_name.push(format!("{} Gene good", name));
        input_name.push(format!("{} Alien good", name));

        for j in 0..12 {
            input_name.push(format!("{} {} cards", name, j));
        }

        for j in 0..15 {
            input_name.push(format!("{} {} cards seen", name, j));
        }

        for j in 0..10 {
            input_name.push(format!("{} {} military", name, j));
        }

        input_name.push(format!("{} skip develop", name));
        input_name.push(format!("{} skip settle", name));
        input_name.push(format!("{} explore mix", name));

        for j in 0..6 {
            input_name.push(format!("{} {} consume ability", name, j));
        }

        for j in 0..6 {
            input_name.push(format!("{} {} immediate consume", name, j));
        }

        if has_goals {
            for j in 0..MAX_GOAL {
                input_name.push(format!("{} goal {} claimed", name, j));
            }
        }

        if has_prestige {
            input_name.push(format!("{} prestige action used", name));

            for j in 0..15 {
                input_name.push(format!("{} {} prestige", name, j));
            }
        }

        for j in 0..MAX_ACTION {
            input_name.push(format!("{} prev {}", name, action_name(j)));
        }
    }

    for i in 0..num_players {
        let name = player_prefix(i);
        for j in 0..20 {
            input_name.push(format!("{} {} points behind", name, j));
        }
    }

    if has_prestige {
        for i in 0..num_players {
            let name = player_prefix(i);
            for j in 0..5 {
                input_name.push(format!("{} {} prestige behind", name, j));
            }
        }
    }

    for i in 0..num_players {
        let name = player_prefix(i);
        for j in 0..5 {
            /* Note: "build" (not "built") as in the C source */
            input_name.push(format!("{} {} build behind", name, j));
        }
    }

    for i in 0..num_players {
        let name = player_prefix(i);
        for j in 0..10 {
            input_name.push(format!("{} {} cards behind", name, j));
        }
    }

    for i in 0..num_players {
        let name = player_prefix(i);
        for j in 0..5 {
            input_name.push(format!("{} {} goods behind", name, j));
        }
    }

    for i in 0..12 {
        input_name.push(format!("VP Pool {}", i));
    }
    for i in 0..12 {
        input_name.push(format!("Max active {}", i));
    }
    for i in 0..12 {
        input_name.push(format!("Clock {}", i));
    }
    if has_goals {
        for i in 0..MAX_GOAL {
            input_name.push(format!("Goal active {}", i));
        }
        for i in 0..MAX_GOAL {
            input_name.push(format!("Goal available {}", i));
        }
    }
    for i in 0..outputs as usize {
        if g.advanced != 0 {
            input_name.push(format!(
                "Raw {}/{}",
                action_name(ai.adv_combo[i][0]),
                action_name(ai.adv_combo[i][1])
            ));
        } else {
            input_name.push(format!("Raw {}", action_name(ai.role_out[i])));
        }
    }

    let n = input_name.len();

    /* Create role predictor network */
    ai.role.make_learner(n as i32, ROLE_HIDDEN, outputs);

    /* Copy input names */
    if ai.role.input_name.len() < n {
        ai.role.input_name.resize(n, String::new());
    }
    for (i, s) in input_name.drain(..).enumerate() {
        ai.role.input_name[i] = s;
    }
}

/// Generic hash mixer (C `mix` macro).
#[inline]
fn mix(a: &mut u64, b: &mut u64, c: &mut u64) {
    *a = a.wrapping_sub(*b); *a = a.wrapping_sub(*c); *a ^= *c >> 43;
    *b = b.wrapping_sub(*c); *b = b.wrapping_sub(*a); *b ^= *a << 9;
    *c = c.wrapping_sub(*a); *c = c.wrapping_sub(*b); *c ^= *b >> 8;
    *a = a.wrapping_sub(*b); *a = a.wrapping_sub(*c); *a ^= *c >> 38;
    *b = b.wrapping_sub(*c); *b = b.wrapping_sub(*a); *b ^= *a << 23;
    *c = c.wrapping_sub(*a); *c = c.wrapping_sub(*b); *c ^= *b >> 5;
    *a = a.wrapping_sub(*b); *a = a.wrapping_sub(*c); *a ^= *c >> 35;
    *b = b.wrapping_sub(*c); *b = b.wrapping_sub(*a); *b ^= *a << 49;
    *c = c.wrapping_sub(*a); *c = c.wrapping_sub(*b); *c ^= *b >> 11;
    *a = a.wrapping_sub(*b); *a = a.wrapping_sub(*c); *a ^= *c >> 12;
    *b = b.wrapping_sub(*c); *b = b.wrapping_sub(*a); *b ^= *a << 18;
    *c = c.wrapping_sub(*a); *c = c.wrapping_sub(*b); *c ^= *b >> 22;
}

#[inline]
fn read_u64_le(k: &[u8], off: usize) -> u64 {
    let mut buf = [0u8; 8];
    buf.copy_from_slice(&k[off..off + 8]);
    u64::from_le_bytes(buf)
}

/// ai.c:1635
pub fn gen_hash(k: &[u8]) -> u64 {
    let length = k.len();
    let mut len = length;
    let mut a: u64 = 0x9e3779b97f4a7c13;
    let mut b: u64 = 0x9e3779b97f4a7c13;
    let mut c: u64 = 0;
    let mut off = 0usize;

    /* Most of key */
    while len > 23 {
        a = a.wrapping_add(read_u64_le(k, off));
        b = b.wrapping_add(read_u64_le(k, off + 8));
        c = c.wrapping_add(read_u64_le(k, off + 16));
        mix(&mut a, &mut b, &mut c);
        off += 24;
        len -= 24;
    }

    let k = &k[off..];

    /* Rest of key */
    c = c.wrapping_add(length as u64);

    /* Switch with fall-through */
    if len >= 23 { c = c.wrapping_add((k[22] as u64) << 56); }
    if len >= 22 { c = c.wrapping_add((k[21] as u64) << 48); }
    if len >= 21 { c = c.wrapping_add((k[20] as u64) << 40); }
    if len >= 20 { c = c.wrapping_add((k[19] as u64) << 32); }
    if len >= 19 { c = c.wrapping_add((k[18] as u64) << 24); }
    if len >= 18 { c = c.wrapping_add((k[17] as u64) << 16); }
    if len >= 17 { c = c.wrapping_add((k[16] as u64) << 8); }
    if len >= 16 { b = b.wrapping_add((k[15] as u64) << 56); }
    if len >= 15 { b = b.wrapping_add((k[14] as u64) << 48); }
    if len >= 14 { b = b.wrapping_add((k[13] as u64) << 40); }
    if len >= 13 { b = b.wrapping_add((k[12] as u64) << 32); }
    if len >= 12 { b = b.wrapping_add((k[11] as u64) << 24); }
    if len >= 11 { b = b.wrapping_add((k[10] as u64) << 16); }
    if len >= 10 { b = b.wrapping_add((k[9] as u64) << 8); }
    if len >= 9 { b = b.wrapping_add(k[8] as u64); }
    if len >= 8 { a = a.wrapping_add((k[7] as u64) << 56); }
    if len >= 7 { a = a.wrapping_add((k[6] as u64) << 48); }
    if len >= 6 { a = a.wrapping_add((k[5] as u64) << 40); }
    if len >= 5 { a = a.wrapping_add((k[4] as u64) << 32); }
    if len >= 4 { a = a.wrapping_add((k[3] as u64) << 24); }
    if len >= 3 { a = a.wrapping_add((k[2] as u64) << 16); }
    if len >= 2 { a = a.wrapping_add((k[1] as u64) << 8); }
    if len >= 1 { a = a.wrapping_add(k[0] as u64); }
    mix(&mut a, &mut b, &mut c);

    /* Return result */
    c
}

/// Fixed-capacity byte buffer for building cache keys without allocating.
/// (Worst case: 328 cards x 3 bytes + 6 players x 17 bytes + 4 < 1100.)
struct KeyBuf {
    len: usize,
    buf: [u8; 1536],
}

impl KeyBuf {
    #[inline]
    fn new() -> Self {
        KeyBuf { len: 0, buf: [0; 1536] }
    }

    #[inline]
    fn push(&mut self, b: u8) {
        self.buf[self.len] = b;
        self.len += 1;
    }

    #[inline]
    fn as_slice(&self) -> &[u8] {
        &self.buf[..self.len]
    }
}

/// ai.c:1694
/// Returns the cache key; the entry exists in `ai.eval_hash` afterwards (score -1.0 if new).
pub fn lookup_eval(ai: &mut Ai, g: &mut Game, who: i32) -> u64 {
    let mut value = KeyBuf::new();

    /* Loop over cards */
    for i in 0..g.deck_size as usize {
        /* Get card pointer */
        let c = &g.deck[i];

        /* Add location to value */
        value.push(c.where_ as u8);

        /* Check for location not in draw or discard pile */
        if c.where_ as i32 != WHERE_DECK && c.where_ as i32 != WHERE_DISCARD {
            /* Add owner to value */
            value.push(c.owner as u8);
        }

        /* Check for used as good */
        if c.where_ as i32 == WHERE_GOOD {
            /* Add card being covered to value */
            value.push(c.covering as u8);
        }
    }

    /* Loop over players */
    for i in 0..g.num_players as usize {
        /* Get player pointer */
        let p = &g.p[i];

        /* Add victory points and fake card counts to value */
        value.push(p.vp as u8);
        value.push(p.prestige as u8);
        value.push(p.prestige_action_used as u8);
        value.push(p.drawn_round as u8);
        value.push(p.fake_hand as u8);
        value.push(p.fake_discards as u8);
        value.push(p.skip_develop as u8);
        value.push(p.skip_settle as u8);

        /* Loop over goals */
        for j in 0..NG {
            /* Skip inactive goals */
            if g.goal_active[j] == 0 {
                continue;
            }

            /* Add goal claimed to value */
            value.push(p.goal_claimed[j] as u8);
        }
    }

    /* Add evaluating player to value */
    value.push(who as u8);

    /* Add simulating player to value */
    value.push(g.sim_who as u8);

    /* Add current phase to value */
    value.push(g.cur_action as u8);

    /* Add game over flag to value */
    value.push(g.game_over as u8);

    /* Get key for value */
    let key = gen_hash(value.as_slice());

    /* Look for key in hash table, create new entry if not found */
    ai.eval_hash.entry(key).or_insert(-1.0);

    key
}

/// ai.c:1801
/// Returns the cache key; the entry exists in `ai.opp_place_hash` afterwards (score -1.0 if new).
pub fn lookup_opp_place(ai: &mut Ai, g: &mut Game, who: i32, opp: i32, which: i32, special: i32) -> u64 {
    let mut value = KeyBuf::new();

    /* Start at opponent's first card */
    let mut x = g.p[opp as usize].head[WHERE_ACTIVE as usize];

    /* Loop over active cards */
    while x != -1 {
        /* Add card index to value */
        value.push(x as u8);
        x = g.deck[x as usize].next as i32;
    }

    /* Add evaluating player to value */
    value.push(who as u8);

    /* Add opponent player to value */
    value.push(opp as u8);

    /* Add opponent's actions to value */
    value.push(g.p[opp as usize].action[0] as u8);
    value.push(g.p[opp as usize].action[1] as u8);

    /* Add proposed card to value */
    value.push(which as u8);

    /* Add current phase to value */
    value.push(g.cur_action as u8);

    /* Add special card used (if any) to value */
    value.push(special as u8);

    /* Get key for value */
    let key = gen_hash(value.as_slice());

    /* Look for key in hash table, create new entry if not found */
    ai.opp_place_hash.entry(key).or_insert(-1.0);

    key
}

/// ai.c:1873
pub fn clear_eval_cache(ai: &mut Ai) {
    ai.eval_hash.clear();
}

/// ai.c:1899
pub fn clear_opp_place_cache(ai: &mut Ai) {
    ai.opp_place_hash.clear();
}

/// ai.c:1923 (under `#if 0` in C; debugging helper)
pub fn dump_eval(ai: &mut Ai) {
    for i in 0..ai.eval.num_inputs as usize {
        if ai.eval.input_value[i] != -1.0 {
            println!("{}: {:.6}", ai.eval.input_name[i], ai.eval.input_value[i]);
        }
    }
}

/// ai.c:1942
pub fn eval_game_player(ai: &mut Ai, g: &mut Game, who: i32, n: i32, leader: &mut [i32]) -> i32 {
    let mut n = n;
    let mut good = [0i32; MAX_GOOD as usize];
    let mut explore_mix = 0;
    let mut num_build;
    let mut pos_military = 0;
    let mut neg_military = 0;
    let mut count_six = 0;
    let w = who as usize;

    /* Start at first active card */
    let mut x = g.p[w].head[WHERE_ACTIVE as usize];

    /* Loop over our active cards */
    while x != -1 {
        let d = g.deck[x as usize].d();

        /* Set input for active card */
        ai.eval.input_value[(n + ai.card_input[d.index as usize]) as usize] = 1.0;

        /* Loop over card powers */
        for o in d.powers.iter() {
            /* Check for Explore power */
            if o.phase == PHASE_EXPLORE {
                /* Check for "discard any" power */
                if o.code & P1_DISCARD_ANY != 0 {
                    explore_mix = 1;
                }
            }

            /* Check for Settle power */
            if o.phase == PHASE_SETTLE {
                /* Check for basic military power */
                if o.code == P3_EXTRA_MILITARY {
                    if o.value > 0 {
                        pos_military = 1;
                    } else {
                        neg_military = 1;
                    }
                }
            }
        }

        x = g.deck[x as usize].next as i32;
    }

    /* Advance input index */
    n += ai.num_c_input;

    /* Clear good count */
    let mut count = 0;

    /* Start at first active card */
    x = g.p[w].head[WHERE_ACTIVE as usize];

    /* Do not check for goods when game is over */
    if g.game_over != 0 {
        x = -1;
    }

    /* Loop over our active cards */
    while x != -1 {
        let c = &g.deck[x as usize];
        let next = c.next as i32;

        /* Skip cards without goods */
        if c.num_goods != 0 {
            /* Count available goods */
            count += c.num_goods as i32;

            /* Track type of good */
            good[c.d().good_type as usize] = 1;

            /* Set input for card with good */
            ai.eval.input_value[(n + ai.good_input[c.d().index as usize]) as usize] = c.num_goods as f64;
        }

        x = next;
    }

    /* Advance input index */
    n += ai.num_g_input;

    /* Set inputs for goods */
    for i in 0..6 {
        ai.eval.input_value[n as usize] = if count > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Remember total number of goods */
    leader[LEADER_GOODS as usize] = count;

    /* Loop over good types */
    for i in GOOD_NOVELTY..=GOOD_ALIEN {
        ai.eval.input_value[n as usize] = if good[i as usize] != 0 { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Get count of cards in hand */
    count = count_player_area(g, who, WHERE_HAND) + g.p[w].fake_hand - g.p[w].fake_discards;

    /* Do not count cards in hand if game over */
    if g.game_over != 0 {
        count = 0;
    }

    /* Set inputs for cards in hand */
    for i in 0..12 {
        ai.eval.input_value[n as usize] = if count > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Remember cards in hand */
    leader[LEADER_CARDS as usize] = count;

    /* Set inputs for cards seen this round */
    for i in 0..15 {
        ai.eval.input_value[n as usize] = if g.p[w].drawn_round > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Clear count of developments */
    count = 0;

    /* Start at first active card */
    x = g.p[w].head[WHERE_ACTIVE as usize];

    /* Loop over our active cards */
    while x != -1 {
        let d = g.deck[x as usize].d();
        x = g.deck[x as usize].next as i32;

        /* Skip non-developments */
        if d.type_ != TYPE_DEVELOPMENT {
            continue;
        }

        /* Count card */
        count += 1;

        /* Check for six-cost development */
        if d.cost == 6 {
            count_six += 1;
        }
    }

    /* Set inputs for number of active developments */
    for i in 0..10 {
        ai.eval.input_value[n as usize] = if count > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Count number of built cards */
    num_build = count;

    /* Clear count of worlds */
    count = 0;

    /* Start at first active card */
    x = g.p[w].head[WHERE_ACTIVE as usize];

    /* Loop over our active cards */
    while x != -1 {
        let d = g.deck[x as usize].d();
        x = g.deck[x as usize].next as i32;

        /* Skip non-worlds */
        if d.type_ != TYPE_WORLD {
            continue;
        }

        /* Count card */
        count += 1;
    }

    /* Set inputs for number of active worlds */
    for i in 0..10 {
        ai.eval.input_value[n as usize] = if count > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Count number of built cards */
    num_build += count;

    /* Set inputs for number of 6-cost developments */
    for i in 0..5 {
        ai.eval.input_value[n as usize] = if count_six > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Remember amount of cards build */
    leader[LEADER_BUILT as usize] = num_build;

    /* Get total military strength */
    count = total_military(g, who);

    /* Set inputs for military strength */
    for i in 0..10 {
        ai.eval.input_value[n as usize] = if count > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Set input if player has conflicting military strength powers */
    ai.eval.input_value[n as usize] = if pos_military != 0 && neg_military != 0 { 1.0 } else { -1.0 };
    n += 1;

    /* Set input if player skipped last Develop phase */
    ai.eval.input_value[n as usize] = if g.p[w].skip_develop != 0 { 1.0 } else { -1.0 };
    n += 1;

    /* Set input if player skipped last Settle phase */
    ai.eval.input_value[n as usize] = if g.p[w].skip_settle != 0 { 1.0 } else { -1.0 };
    n += 1;

    /* Set input if player has special Explore power */
    ai.eval.input_value[n as usize] = if explore_mix != 0 { 1.0 } else { -1.0 };
    n += 1;

    /* Get amount of consumption ability */
    count = consume_ability(ai, g, who, 1);

    /* Set inputs for consumption ability */
    for i in 0..6 {
        ai.eval.input_value[n as usize] = if count > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Get amount of immediate consumption ability */
    count = consume_ability(ai, g, who, 0);

    /* Do not count any consumption if game over */
    if g.game_over != 0 {
        count = 0;
    }

    /* Set inputs for immediate consumption */
    for i in 0..6 {
        ai.eval.input_value[n as usize] = if count > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Check for goals in expansion */
    if exp_info(g).has_goals {
        /* Set inputs for claimed goals */
        for i in 0..NG {
            ai.eval.input_value[n as usize] = if g.p[w].goal_claimed[i] != 0 { 1.0 } else { -1.0 };
            n += 1;
        }
    }

    /* Check for prestige in expansion */
    if exp_info(g).has_prestige {
        /* Set input if player has used prestige/search action */
        ai.eval.input_value[n as usize] =
            if g.p[w].prestige_action_used != 0 || g.game_over != 0 { 1.0 } else { -1.0 };
        n += 1;

        /* Set inputs for prestige */
        for i in 0..15 {
            ai.eval.input_value[n as usize] = if g.p[w].prestige > i { 1.0 } else { -1.0 };
            n += 1;
        }

        /* Remember amount of prestige */
        leader[LEADER_PRESTIGE as usize] = g.p[w].prestige;
    }

    /* Remember amount of VP */
    leader[LEADER_VP as usize] = g.p[w].end_vp;

    /* Set input if winner */
    ai.eval.input_value[n as usize] = if g.p[w].winner != 0 { 1.0 } else { -1.0 };
    n += 1;

    /* Return next index to be used */
    n
}

/// ai.c:2244
pub fn eval_game_leader(ai: &mut Ai, g: &mut Game, who: i32, n: i32, leader: &mut [[i32; MAX_LEADER]], cat: i32, num_inputs: i32) -> i32 {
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

    /* Start with evaluating player */
    let mut i = who;

    /* Loop over players */
    loop {
        /* Add inputs */
        for j in 0..num_inputs {
            /* Add input for this much behind leader */
            ai.eval.input_value[n as usize] = if (leader[i as usize][cat] + j) < max { 1.0 } else { -1.0 };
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

/// ai.c:2284
pub fn eval_game(ai: &mut Ai, g: &mut Game, who: i32) -> f64 {
    let mut n: i32 = 0;
    let mut hand: i32 = 0;
    let mut build_dev = 0;
    let mut build_world = 0;
    let mut max_build = 0;
    let mut leader = [[0i32; MAX_LEADER]; NP];
    let w = who as usize;

    /* Lookup game state in cached results */
    let key = lookup_eval(ai, g, who);

    /* Check for valid result */
    let cached = ai.eval_hash[&key];
    if cached > -1.0 {
        ai.eval_cache_hit += 1;
        return cached;
    } else {
        ai.eval_cache_miss += 1;
    }

    /* Get end-of-game score */
    score_game(g, ai);

    /* Declare winner if game over */
    if g.game_over != 0 {
        declare_winner(g, ai);
    }

    /* Clear inputs */
    let ni = ai.eval.num_inputs as usize;
    ai.eval.input_value[..ni].fill(-1.0);

    /* Set input for game over */
    ai.eval.input_value[n as usize] = if g.game_over != 0 { 1.0 } else { -1.0 };
    n += 1;

    /* Set inputs for VP pool size */
    for i in 0..12 {
        ai.eval.input_value[n as usize] = if g.vp_pool > i * g.num_players { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Loop over players */
    for i in 0..g.num_players {
        /* Count number of active cards */
        let count = count_player_area(g, i, WHERE_ACTIVE);

        /* Track most cards played */
        if count > max_build {
            max_build = count;
        }
    }

    /* Set inputs for cards played */
    for i in 0..12 {
        ai.eval.input_value[n as usize] = if max_build > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Compute "clock" of time remaining from cards played */
    let mut clock = 12 - max_build;

    /* Check for VP pool depletion */
    if g.vp_pool / g.num_players < clock {
        /* Set clock to VPs left instead */
        clock = g.vp_pool / g.num_players;
    }

    /* XXX Check for long-running game */
    if g.round > 20 {
        clock = 0;
    }

    /* Set inputs for time remaining */
    for i in 0..12 {
        ai.eval.input_value[n as usize] = if clock > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Check for goals in expansion */
    if exp_info(g).has_goals {
        /* Set inputs for active goals */
        for i in 0..NG {
            ai.eval.input_value[n as usize] = if g.goal_active[i] != 0 { 1.0 } else { -1.0 };
            n += 1;
        }

        /* Set inputs for available goals */
        for i in 0..NG {
            ai.eval.input_value[n as usize] = if g.goal_avail[i] != 0 { 1.0 } else { -1.0 };
            n += 1;
        }
    }

    /* Start at first card in hand */
    let mut x = g.p[w].head[WHERE_HAND as usize];

    /* Skip cards in hand if game over */
    if g.game_over != 0 {
        x = -1;
    }

    /* Loop over cards in hand */
    while x != -1 {
        let c = &g.deck[x as usize];
        x = c.next as i32;

        /* Count cards in hand */
        hand += 1;

        /* Skip cards in hand if evaluating for opponent */
        if g.simulation != 0 && g.sim_who != who {
            continue;
        }

        /* Set input for card in hand */
        ai.eval.input_value[(n + ai.card_input[c.d().index as usize]) as usize] = 1.0;
    }

    /* Start at first saved card */
    x = g.p[w].head[WHERE_SAVED as usize];

    /* Skip saved cards if game over */
    if g.game_over != 0 {
        x = -1;
    }

    /* Skip saved cards if not evaluating from our point of view */
    if g.simulation != 0 && g.sim_who != who {
        x = -1;
    }

    /* Loop over saved cards */
    while x != -1 {
        let c = &g.deck[x as usize];
        x = c.next as i32;

        /* Set input for saved card */
        ai.eval.input_value[(n + ai.card_input[c.d().index as usize]) as usize] = 0.5;
    }

    /* Add simulated drawn cards to handsize */
    hand += if g.game_over != 0 { 0 } else { g.p[w].fake_hand - g.p[w].fake_discards };

    /* Advance input index */
    n += ai.num_c_input;

    /* Start at first card in hand */
    x = g.p[w].head[WHERE_HAND as usize];

    /* Skip cards in hand if game over */
    if g.game_over != 0 {
        x = -1;
    }

    /* Skip cards in hand if not evaluating from our point of view */
    if g.simulation != 0 && g.sim_who != who {
        x = -1;
    }

    /* Compute maximum cost of developments */
    let max = hand + develop_discount(g, who) - 1;

    /* Loop over cards in hand */
    while x != -1 {
        let cur = x;
        let d = g.deck[x as usize].d();
        x = g.deck[x as usize].next as i32;

        /* Check for development */
        if d.type_ == TYPE_DEVELOPMENT {
            /* Check cost against hand size */
            if d.cost > max {
                continue;
            }

            /* One more buildable development */
            build_dev += 1;
        } else {
            /* Check for illegal world */
            if settle_legal(g, who, cur, 0, 0, 0, 0) == 0 {
                continue;
            }

            /* One more buildable world */
            build_world += 1;
        }
    }

    /* Set inputs for buildable developments in hand */
    for i in 0..5 {
        ai.eval.input_value[n as usize] = if build_dev > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Set inputs for buildable worlds in hand */
    for i in 0..5 {
        ai.eval.input_value[n as usize] = if build_world > i { 1.0 } else { -1.0 };
        n += 1;
    }

    /* Set public inputs for given player */
    n = eval_game_player(ai, g, who, n, &mut leader[w]);

    /* Go to next player */
    let mut i = (who + 1) % g.num_players;

    /* Loop over other players */
    while i != who {
        /* Set public inputs for other player */
        n = eval_game_player(ai, g, i, n, &mut leader[i as usize]);

        /* Go to next player */
        i = (i + 1) % g.num_players;
    }

    /* Add inputs for amount behind VP leader */
    n = eval_game_leader(ai, g, who, n, &mut leader, LEADER_VP, 20);

    /* Check for third expansion */
    if exp_info(g).has_prestige {
        /* Add inputs for amount behind prestige leader */
        n = eval_game_leader(ai, g, who, n, &mut leader, LEADER_PRESTIGE, 5);
    }

    /* Add inputs for amount behind building leader */
    n = eval_game_leader(ai, g, who, n, &mut leader, LEADER_BUILT, 5);

    /* Add inputs for amount behind cards in hand leader */
    n = eval_game_leader(ai, g, who, n, &mut leader, LEADER_CARDS, 10);

    /* Add inputs for amount behind available goods leader */
    n = eval_game_leader(ai, g, who, n, &mut leader, LEADER_GOODS, 5);

    /* Sanity check input size */
    if n != ai.eval.num_inputs {
        /* Error */
        println!("Incorrect number of eval inputs {} {}", n, ai.eval.num_inputs);
        panic!("Incorrect number of eval inputs {} {}", n, ai.eval.num_inputs);
    }

    /* Compute network */
    ai.eval.compute_net();

    ai.num_computes += 1;

    /* Compute game score */
    let p = &g.p[w];
    let score = ai.eval.win_prob[0]
        + p.end_vp as f64 * 0.001
        + hand as f64 * 0.0002
        + (if p.winner != 0 { 0.2 } else { 0.0 })
        + 0.1
        - (if g.game_over != 0 { 0.1 } else { 0.0 });

    /* Save result in cache */
    ai.eval_hash.insert(key, score);

    /* Return score */
    score
}

/// ai.c:2565
///
/// C passes `desired == NULL` when no explicit results are known; here an
/// empty slice stands for `NULL`.
pub fn perform_training(ai: &mut Ai, g: &mut Game, who: i32, desired: &mut [f64]) {
    let mut target = [0.0f64; NP];
    let mut lambda: f64 = 1.0;

    /* Clear cached results of eval network */
    clear_eval_cache(ai);

    /* Get current state */
    eval_game(ai, g, who);

    /* Store current inputs */
    ai.eval.store_net(who);

    /* Check for passed in results */
    if !desired.is_empty() {
        /* Copy results to target array */
        for i in 0..g.num_players as usize {
            target[i] = desired[i];
        }

        /* Train current inputs with desired outputs */
        ai.eval.train_net(1.0, &target);

        /* Reduce lambda for further training */
        lambda *= 0.7;
    } else {
        /* Use current results to train past input sets */
        for i in 0..g.num_players as usize {
            /* Copy player's predicted win probability */
            target[i] = ai.eval.win_prob[i];
        }
    }

    /* Loop over past input sets (starting with most recent) */
    let mut i = ai.eval.num_past - 2;
    while i >= 0 {
        let iu = i as usize;
        i -= 1;

        /* Skip input sets that do not belong to us */
        if ai.eval.past_input_player[iu] != who {
            continue;
        }

        /* Copy past inputs to network */
        let len = (ai.eval.num_inputs + 1) as usize;
        let e = &mut ai.eval;
        e.input_value[..len].copy_from_slice(&e.past_input[iu][..len]);

        /* Compute network */
        ai.eval.compute_net();

        /* Train */
        ai.eval.train_net(lambda, &target);

        /* Reduce training amount as we go back in time */
        lambda *= 0.7;
    }

    /* Apply accumulated training */
    ai.eval.apply_training();
}
