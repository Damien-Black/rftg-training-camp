//! Labels and sort scores for power choices (ports of gui.c helpers).

use rftg_core::Power;
use rftg_core::consts::*;
use rftg_core::engine::*;
use rftg_core::game::{GOOD_PRINTABLE, Game, plural};

/// The fake power used for the prestige trade bonus (`c_idx < 0`).
pub(crate) fn prestige_bonus_power() -> Power {
    Power {
        phase: PHASE_CONSUME,
        code: P4_DISCARD_HAND | P4_GET_VP,
        value: 1,
        times: 2,
    }
}

pub(crate) fn power_of(g: &Game, c_idx: i32, o_idx: i32) -> Power {
    if c_idx < 0 {
        prestige_bonus_power()
    } else {
        g.d(c_idx).powers[o_idx as usize]
    }
}

pub(crate) fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// gui.c `score_consume`.
pub(crate) fn score_consume(g: &Game, who: i32, o: &Power) -> i32 {
    let (mut vp, mut card, mut prestige, mut goods) = (0, 0, 0, 1);
    let mut vp_mult = 1;
    let mut score = 0;
    if o.code & P4_DISCARD_HAND != 0 {
        score -= 1000;
        if o.code & P4_GET_VP != 0 {
            vp += o.value;
        }
        card += count_card_reward(o);
        if o.code & P4_GET_PRESTIGE != 0 {
            prestige += o.value;
        }
        if o.code & P4_CONSUME_TWO != 0 {
            goods = 2;
        }
        score += (card * 150 + prestige * 100 + vp * 75) / goods;
        if o.times > 1 {
            score -= 2 * o.times;
        }
        return score;
    }
    if o.code & P4_CONSUME_PRESTIGE != 0 {
        score -= 500;
        if o.code & P4_GET_VP != 0 {
            score += o.value * 2;
        }
        score += count_card_reward(o);
        return score;
    }
    if o.code & P4_VP != 0 {
        return o.value * 1000;
    }
    if o.code & P4_DRAW != 0 {
        return o.value * 750;
    }
    if o.code & P4_GET_VP != 0 {
        vp += o.value;
    }
    card += count_card_reward(o);
    if o.code & P4_GET_PRESTIGE != 0 {
        prestige += o.value;
    }
    if o.code & P4_TRADE_ACTION != 0 {
        card += 4;
    }
    if o.code & P4_TRADE_NO_BONUS != 0 {
        card -= 1;
    }
    if o.code & P4_CONSUME_TWO != 0 {
        goods = 2;
    }
    if o.code & P4_CONSUME_3_DIFF != 0 {
        goods = 3;
    }
    if o.code & P4_CONSUME_ALL != 0 {
        goods = 4;
    }
    let mut gg = g.clone();
    if player_chose(&mut gg, who, ACT_CONSUME_X2) != 0
        || player_chose(&mut gg, who, ACT_CONSUME_TRADE | ACT_PRESTIGE) != 0
    {
        vp_mult = 2;
    }
    if player_chose(&mut gg, who, ACT_PRESTIGE | ACT_CONSUME_X2) != 0 {
        vp_mult = 3;
    }
    score = (prestige * 150 + vp * vp_mult * 100 + card * 52) / goods;
    if o.code & P4_CONSUME_ANY == 0 {
        score += 10;
    }
    if o.times > 1 {
        score -= 2 * o.times;
    }
    score
}

/// Label of a consume power (gui_choose_consume).
pub(crate) fn consume_label(o: &Power) -> String {
    if o.code == P4_DRAW {
        return format!("Draw {}", o.value);
    }
    if o.code == P4_VP {
        return "Take VP".into();
    }
    if o.code == P4_DRAW_LUCKY {
        return "Draw if lucky".into();
    }
    if o.code == P4_ANTE_CARD {
        return "Ante card".into();
    }
    if o.code & P4_CONSUME_3_DIFF != 0 {
        return "Consume 3 kinds".into();
    }
    if o.code & P4_CONSUME_N_DIFF != 0 {
        return "Consume different kinds".into();
    }
    if o.code & P4_CONSUME_ALL != 0 {
        return "Consume all goods".into();
    }
    if o.code & P4_TRADE_ACTION != 0 {
        let mut s = String::from("Trade good");
        if o.code & P4_TRADE_NO_BONUS != 0 {
            s.push_str(" (no bonus)");
        }
        return s;
    }
    let name = if o.code & P4_CONSUME_NOVELTY != 0 {
        "Novelty "
    } else if o.code & P4_CONSUME_RARE != 0 {
        "Rare "
    } else if o.code & P4_CONSUME_GENE != 0 {
        "Genes "
    } else if o.code & P4_CONSUME_ALIEN != 0 {
        "Alien "
    } else {
        ""
    };
    let mut buf = if o.code & P4_DISCARD_HAND != 0 {
        "Consume from hand for ".to_string()
    } else if o.code & P4_CONSUME_TWO != 0 {
        if count_consume_constraints(o) > 1 {
            let mut s = String::from("Consume two goods (");
            let mut found = 0;
            let mut cons = P4_CONSUME_ANY;
            let mut gt = GOOD_ANY;
            while gt < MAX_GOOD && found < 2 {
                if o.code & cons != 0 {
                    if found == 1 {
                        s.push_str(" and ");
                    }
                    s.push_str(GOOD_PRINTABLE[gt as usize]);
                    found += 1;
                }
                cons <<= 1;
                gt += 1;
            }
            s.push_str(") for ");
            s
        } else {
            format!("Consume two {name}goods for ")
        }
    } else if o.code & P4_CONSUME_PRESTIGE != 0 {
        "Consume prestige for ".to_string()
    } else {
        format!("Consume {name}good for ")
    };
    let cards = count_card_reward(o);
    if cards > 0 {
        buf.push_str(&format!("{} card{}", cards, plural(cards)));
        if o.code & (P4_GET_VP | P4_GET_PRESTIGE) != 0 {
            buf.push_str(" and ");
        }
    }
    if o.code & P4_GET_VP != 0 {
        buf.push_str(&format!("{} VP", o.value));
        if o.code & P4_GET_PRESTIGE != 0 {
            buf.push_str(" and ");
        }
    }
    if o.code & P4_GET_PRESTIGE != 0 {
        buf.push_str(&format!("{} prestige", o.value));
    }
    if o.times > 1 {
        buf.push_str(&format!(" (x{})", o.times));
    }
    buf
}

/// gui.c `score_produce`.
pub(crate) fn score_produce(o: &Power) -> i32 {
    let mut score = 0;
    if o.code & P5_DISCARD == 0 {
        score += 10;
    }
    if o.code & P5_NOT_THIS != 0 {
        score += 1;
    }
    if o.code & P5_WINDFALL_NOVELTY != 0 {
        score += 8;
    }
    if o.code & P5_WINDFALL_RARE != 0 {
        score += 6;
    }
    if o.code & P5_WINDFALL_GENE != 0 {
        score += 4;
    }
    if o.code & P5_WINDFALL_ALIEN != 0 {
        score += 2;
    }
    if o.code & P5_DRAW_EACH_NOVELTY != 0 {
        score = -2;
    }
    if o.code & P5_DRAW_EACH_RARE != 0 {
        score = -4;
    }
    if o.code & P5_DRAW_EACH_GENE != 0 {
        score = -6;
    }
    if o.code & P5_DRAW_EACH_ALIEN != 0 {
        score = -8;
    }
    if o.code & P5_DRAW_DIFFERENT != 0 {
        score = -10;
    }
    if o.code & P5_DRAW_EVERY_TWO != 0 {
        score = -12;
    }
    score
}

pub(crate) fn produce_power(g: &Game, c_idx: i32, o_idx: i32) -> Power {
    if c_idx < 0 {
        Power {
            phase: PHASE_PRODUCE,
            code: P5_WINDFALL_ANY,
            value: 0,
            times: 0,
        }
    } else {
        g.d(c_idx).powers[o_idx as usize]
    }
}

/// Label of a produce power (gui_choose_produce).
pub(crate) fn produce_label(g: &Game, c_idx: i32, o: &Power) -> String {
    let mut buf = String::new();
    if o.code & P5_DRAW_EACH_NOVELTY != 0 {
        buf = "Draw per Novelty produced".into();
    } else if o.code & P5_DRAW_EACH_RARE != 0 {
        buf = "Draw per Rare produced".into();
    } else if o.code & P5_DRAW_EACH_GENE != 0 {
        buf = "Draw per Genes produced".into();
    } else if o.code & P5_DRAW_EACH_ALIEN != 0 {
        buf = "Draw per Alien produced".into();
    } else if o.code & P5_DRAW_DIFFERENT != 0 {
        buf = "Draw per kind produced".into();
    } else if o.code & P5_DRAW_EVERY_TWO != 0 {
        buf = "Draw per 2 goods produced".into();
    }
    if o.code & P5_DISCARD != 0 {
        buf = "Discard to ".into();
    }
    if o.code & P5_PRODUCE != 0 {
        buf.push_str("produce on ");
        if c_idx >= 0 {
            buf.push_str(&g.d(c_idx).name);
        }
    } else if o.code & P5_WINDFALL_ANY != 0 {
        buf.push_str("produce on any windfall");
    } else if o.code & P5_WINDFALL_NOVELTY != 0 {
        buf.push_str("produce on Novelty windfall");
    } else if o.code & P5_WINDFALL_RARE != 0 {
        buf.push_str("produce on Rare windfall");
    } else if o.code & P5_WINDFALL_GENE != 0 && o.code & P5_NOT_THIS != 0 {
        buf.push_str("produce on other Genes windfall");
    } else if o.code & P5_WINDFALL_GENE != 0 {
        buf.push_str("produce on Genes windfall");
    } else if o.code & P5_WINDFALL_ALIEN != 0 {
        buf.push_str("produce on Alien windfall");
    }
    capitalize(&buf)
}

pub(crate) fn settle_label(o: &Power) -> String {
    if o.code & P3_PLACE_TWO != 0 {
        "Place second world"
    } else if o.code & P3_PLACE_MILITARY != 0 {
        "Place second military world"
    } else if o.code & P3_PLACE_LEFTOVER != 0 {
        "Place with leftover military"
    } else if o.code & P3_UPGRADE_WORLD != 0 {
        "Upgrade world"
    } else if o.code & P3_PLACE_ZERO != 0 {
        "Place non-military world at zero cost"
    } else if o.code & P3_FLIP_ZERO != 0 {
        "Flip to place non-military world"
    } else {
        "Use settle power"
    }
    .to_string()
}

pub(crate) const ACTION_LABEL: [&str; 10] = [
    "Search",
    "Explore +5",
    "Explore +1,+1",
    "Develop",
    "Develop (2nd)",
    "Settle",
    "Settle (2nd)",
    "Consume-Trade",
    "Consume-x2",
    "Produce",
];

/// Display name of a chosen action value (with prestige flag).
pub(crate) fn action_name(a: i32) -> String {
    if a < 0 {
        return String::new();
    }
    let raw = (a & ACT_MASK) as usize;
    let base = match raw {
        4 => "Develop",
        6 => "Settle",
        r if r < 10 => ACTION_LABEL[r],
        _ => "?",
    };
    if a & ACT_PRESTIGE != 0 {
        format!("Prestige {base}")
    } else {
        base.to_string()
    }
}
