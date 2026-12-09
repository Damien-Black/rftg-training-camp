//! Human decisions: what to show, which answers are legal, and how an answer
//! is encoded in the choice log.
//!
//! This is a port of the per-choice functions of `gui.c` (`gui_choose_*`,
//! `action_check_*`, `card_selected`) separated from any widget toolkit so it
//! can be driven headlessly. Legality is decided with the same engine
//! callbacks the C GUI uses, on a copy of the game where the C does so
//! (several callbacks mutate state).

use rftg_core::Control;
use rftg_core::consts::*;
use rftg_core::engine::*;
use rftg_core::game::{Game, ND, SEARCH_NAME, exp_info, plural};

use crate::labels::*;

/// Where an eligible card is displayed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// The human's hand; answers go to `list`.
    Hand,
    /// The human's own tableau; answers go to `special` (or to `list` for
    /// goods/windfall/trade choices).
    Table,
    /// An opponent's tableau (takeover targets).
    Opponent,
}

impl Zone {
    /// Selection group: greedy cards deselect others of the same group
    /// (C: hand vs. all table areas).
    fn group(self) -> u8 {
        match self {
            Zone::Hand => 0,
            Zone::Table | Zone::Opponent => 1,
        }
    }
}

/// A card the player may click for the current decision.
#[derive(Clone, Debug)]
pub struct Eligible {
    pub card: i32,
    pub zone: Zone,
    /// Selecting this card deselects the other cards of its group.
    pub greedy: bool,
    /// Highlight in red when selected (card will be discarded/spent).
    pub red: bool,
    /// The card is not currently in its zone (start worlds, cards to save or
    /// keep); the UI shows it in a separate "choices" strip.
    pub extra: bool,
}

/// What kind of input the decision needs besides card clicks.
#[derive(Clone, Debug)]
pub enum Widget {
    /// Only card selection.
    Cards,
    /// Action (role) cards.
    Actions {
        /// Number of actions to pick (1, or 2 in the advanced game).
        num: usize,
        /// Selectable actions (`ACT_*`, including DEVELOP2/SETTLE2 in advanced).
        buttons: Vec<i32>,
        /// Action already chosen (advanced "select last" second pick) or -1.
        previous: i32,
        /// Whether a prestige boost can be toggled.
        prestige_toggle: bool,
    },
    /// Pick one of several labelled options (C combo boxes).
    Options { labels: Vec<String> },
    /// Pick a number (Gambling World): 1..=7.
    Number,
}

/// Legality rule for the Done button (C `action_restrict`).
#[derive(Clone, Copy, Debug)]
pub enum Rule {
    Any,
    Num {
        min: usize,
        max: usize,
    },
    Both {
        min: usize,
        max: usize,
    },
    Pay {
        which: i32,
        mil_only: i32,
        mil_bonus: i32,
    },
    Good {
        c_idx: i32,
        o_idx: i32,
        min: i32,
        max: i32,
    },
    Takeover,
    Defend,
    Upgrade,
    Consume {
        c_idx: i32,
        o_idx: i32,
    },
    Start,
    Actions,
}

/// Value behind an option of [`Widget::Options`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptVal {
    /// A (card, power) or (target, power-card) pair.
    Pair(i32, i32),
    /// The "None" option.
    Nothing,
    /// A plain return value.
    Rv(i32),
}

/// The player's current (partial) answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    /// Selected card indices.
    pub cards: Vec<i32>,
    /// Selected option of [`Widget::Options`].
    pub option: usize,
    /// Actions chosen (C `actions_chosen`), -1 = none.
    pub actions: [i32; 2],
    /// Action receiving the prestige boost, or -1.
    pub prestige: i32,
    /// Number for [`Widget::Number`].
    pub number: i32,
}

impl Default for Selection {
    fn default() -> Self {
        Selection {
            cards: Vec::new(),
            option: 0,
            actions: [-1, -1],
            prestige: -1,
            number: 1,
        }
    }
}

/// The encoded answer appended to the choice log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub rv: i32,
    pub list: Option<Vec<i32>>,
    pub special: Option<Vec<i32>>,
}

/// A decision the human must make.
#[derive(Clone, Debug)]
pub struct DecisionRequest {
    /// Game state when the question was asked.
    pub game: Game,
    pub who: i32,
    pub type_: i32,
    /// The `*nl` valid entries of `list` (empty if `nl` is `None`).
    pub list: Vec<i32>,
    pub nl: Option<i32>,
    /// The `*ns` valid entries of `special`.
    pub special: Vec<i32>,
    pub ns: Option<i32>,
    pub arg1: i32,
    pub arg2: i32,
    pub arg3: i32,
    pub prompt: String,
    pub widget: Widget,
    pub eligible: Vec<Eligible>,
    /// Cards shown for information only (e.g. the card found by Search).
    pub shown: Vec<i32>,
    pub rule: Rule,
    /// Option values (for [`Widget::Options`]).
    pub options: Vec<OptVal>,
    /// Initial selection (forced choices preselected, as C `opt.auto_select`).
    pub initial: Selection,
    /// Answer given without asking (C returns early, e.g. one card to keep).
    pub auto: Option<Answer>,
}

/// Controller used for choices nested inside legality checks (the C GUI
/// lets the AI answer them in its simulated copy). Nested choices only occur
/// after legality has been decided (which good to consume, which card to
/// save), so any valid answer will do.
pub struct NestedCtl;

impl Control for NestedCtl {
    fn make_choice(
        &mut self,
        g: &mut Game,
        who: i32,
        type_: i32,
        list: &mut [i32],
        nl: Option<&mut i32>,
        special: &mut [i32],
        ns: Option<&mut i32>,
        arg1: i32,
        _arg2: i32,
        _arg3: i32,
    ) {
        let mut n = nl.map(|n| *n);
        let mut s = ns.map(|n| *n);
        let mut rv = 0;
        match type_ {
            CHOICE_GOOD => n = n.map(|n| n.min(arg1.max(1))),
            CHOICE_SAVE | CHOICE_TRADE | CHOICE_WINDFALL => n = n.map(|n| n.min(1)),
            CHOICE_PLACE | CHOICE_TAKEOVER | CHOICE_ANTE => rv = -1,
            CHOICE_KEEP => rv = list.first().copied().unwrap_or(-1),
            CHOICE_LUCKY => rv = 1,
            CHOICE_SEARCH_TYPE | CHOICE_SEARCH_KEEP => rv = 0,
            CHOICE_OORT_KIND => rv = GOOD_NOVELTY,
            CHOICE_SETTLE
            | CHOICE_TAKEOVER_PREVENT
            | CHOICE_DISCARD_PRESTIGE
            | CHOICE_DISCARD_PRODUCE => {
                n = n.map(|_| 0);
                s = s.map(|_| 0);
            }
            CHOICE_DEFEND | CHOICE_UPGRADE | CHOICE_CONSUME_HAND => {
                n = n.map(|_| 0);
                if type_ != CHOICE_CONSUME_HAND {
                    s = s.map(|_| 0);
                }
            }
            _ => {}
        }
        if let (true, Some(a), Some(b)) = (choice_counts_aliased(type_), n, s.as_mut()) {
            *b = a;
        }
        let l = n.map(|n| list[..n.clamp(0, list.len() as i32) as usize].to_vec());
        let sp = s.map(|n| special[..n.clamp(0, special.len() as i32) as usize].to_vec());
        g.log_choice(who, type_, rv, l.as_deref(), sp.as_deref());
    }
}

fn in_hand(g: &Game, who: i32, c: i32) -> bool {
    let card = &g.deck[c as usize];
    card.owner as i32 == who && card.where_ as i32 == WHERE_HAND
}

fn on_table(g: &Game, who: i32, c: i32) -> bool {
    let card = &g.deck[c as usize];
    card.owner as i32 == who && card.where_ as i32 == WHERE_ACTIVE
}

/// Copy of the game for legality callbacks (C: `sim = real_game;
/// sim.simulation = 1`).
fn sim(g: &Game) -> Game {
    let mut s = g.clone();
    s.simulation = 1;
    s
}

fn buf(v: &[i32]) -> [i32; ND] {
    let mut b = [0i32; ND];
    b[..v.len()].copy_from_slice(v);
    b
}

/// Whether the C GUI's "auto select" of forced choices is enabled.
const AUTO_SELECT: bool = true;

impl DecisionRequest {
    /// Build the request for a `make_choice` call.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        game: Game,
        who: i32,
        type_: i32,
        list: &[i32],
        nl: Option<i32>,
        special: &[i32],
        ns: Option<i32>,
        arg1: i32,
        arg2: i32,
        arg3: i32,
    ) -> Self {
        let ln = nl.unwrap_or(0).clamp(0, list.len() as i32) as usize;
        let sn = ns.unwrap_or(0).clamp(0, special.len() as i32) as usize;
        let mut r = DecisionRequest {
            game,
            who,
            type_,
            list: list[..ln].to_vec(),
            nl,
            special: special[..sn].to_vec(),
            ns,
            arg1,
            arg2,
            arg3,
            prompt: String::new(),
            widget: Widget::Cards,
            eligible: Vec::new(),
            shown: Vec::new(),
            rule: Rule::Any,
            options: Vec::new(),
            initial: Selection::default(),
            auto: None,
        };
        r.setup();
        r
    }

    fn add(&mut self, card: i32, zone: Zone, greedy: bool, red: bool) {
        if self.eligible.iter().any(|e| e.card == card) {
            return;
        }
        let extra = match zone {
            Zone::Hand => !in_hand(&self.game, self.who, card),
            Zone::Table => !on_table(&self.game, self.who, card),
            Zone::Opponent => false,
        };
        self.eligible.push(Eligible {
            card,
            zone,
            greedy,
            red,
            extra,
        });
    }

    fn name(&self, c: i32) -> &'static str {
        &self.game.d(c).name
    }

    fn options(&mut self, labels: Vec<String>, vals: Vec<OptVal>, default: usize) {
        self.widget = Widget::Options { labels };
        self.options = vals;
        self.initial.option = default;
    }

    fn setup(&mut self) {
        let who = self.who;
        let list = self.list.clone();
        let special = self.special.clone();
        let (arg1, arg2, arg3) = (self.arg1, self.arg2, self.arg3);
        match self.type_ {
            CHOICE_ACTION => self.setup_action(arg1),
            CHOICE_START => {
                self.prompt = "Choose start world and hand discards".into();
                self.rule = Rule::Start;
                for &s in &special {
                    self.add(s, Zone::Table, true, false);
                }
                for &c in &list {
                    self.add(c, Zone::Hand, false, true);
                }
            }
            CHOICE_DISCARD => {
                self.prompt = format!("Choose {} card{} to discard", arg1, plural(arg1));
                self.rule = Rule::Num {
                    min: arg1.max(0) as usize,
                    max: arg1.max(0) as usize,
                };
                for &c in &list {
                    self.add(c, Zone::Hand, arg1 == 1, true);
                }
                if AUTO_SELECT && arg1 as usize == list.len() {
                    self.initial.cards = list.clone();
                }
            }
            CHOICE_SAVE => {
                self.prompt = "Choose card to save for later".into();
                self.rule = Rule::Num { min: 1, max: 1 };
                for &c in &list {
                    self.add(c, Zone::Hand, true, false);
                }
            }
            CHOICE_DISCARD_PRESTIGE => {
                self.prompt = "Choose card to discard for prestige".into();
                self.rule = Rule::Num { min: 0, max: 1 };
                for &c in &list {
                    self.add(c, Zone::Hand, true, true);
                }
            }
            CHOICE_PLACE => self.setup_place(arg1, arg2),
            CHOICE_PAYMENT => self.setup_pay(arg1, arg2, arg3),
            CHOICE_SETTLE => {
                self.prompt = "Choose Settle power".into();
                let mut labels = Vec::new();
                let mut vals = Vec::new();
                for (i, &c) in list.iter().enumerate() {
                    let o = special.get(i).copied().unwrap_or(0);
                    labels.push(settle_label(&power_of(&self.game, c, o)));
                    vals.push(OptVal::Pair(c, o));
                }
                labels.push("None (done with Settle)".into());
                vals.push(OptVal::Nothing);
                self.options(labels, vals, 0);
            }
            CHOICE_TAKEOVER => {
                self.prompt = "Choose world to takeover and power to use".into();
                self.rule = Rule::Takeover;
                for &s in &special {
                    let red = self.game.d(s).powers.iter().any(|o| {
                        o.phase == PHASE_SETTLE
                            && o.code
                                & (P3_TAKEOVER_REBEL
                                    | P3_TAKEOVER_IMPERIUM
                                    | P3_TAKEOVER_MILITARY
                                    | P3_TAKEOVER_PRESTIGE)
                                != 0
                            && o.code & P3_DISCARD != 0
                    });
                    self.add(s, Zone::Table, false, red);
                }
                for &c in &list {
                    if self.game.deck[c as usize].owner as i32 != who {
                        self.add(c, Zone::Opponent, false, false);
                    }
                }
            }
            CHOICE_DEFEND => {
                self.prompt = format!(
                    "Choose defense for {} (need {} extra military)",
                    self.name(arg1),
                    arg3 + 1
                );
                self.rule = Rule::Defend;
                for &c in &list {
                    self.add(c, Zone::Hand, false, true);
                }
                for &s in &special {
                    let red = self
                        .game
                        .d(s)
                        .powers
                        .iter()
                        .any(|o| o.phase == PHASE_SETTLE && o.code & P3_DISCARD != 0);
                    self.add(s, Zone::Table, false, red);
                }
            }
            CHOICE_TAKEOVER_PREVENT => {
                self.prompt = "Choose takeover to prevent".into();
                let mut labels = Vec::new();
                let mut vals = Vec::new();
                for (i, &c) in list.iter().enumerate() {
                    let b = special.get(i).copied().unwrap_or(c);
                    labels.push(format!("{} using {}", self.name(c), self.name(b)));
                    vals.push(OptVal::Pair(c, b));
                }
                labels.push("None (allow all takeovers)".into());
                vals.push(OptVal::Nothing);
                let n = list.len();
                self.options(labels, vals, n);
            }
            CHOICE_UPGRADE => {
                self.prompt = "Choose world to replace".into();
                self.rule = Rule::Upgrade;
                for &c in &list {
                    self.add(c, Zone::Hand, true, false);
                }
                for &s in &special {
                    self.add(s, Zone::Table, true, true);
                }
            }
            CHOICE_TRADE => {
                self.prompt = format!(
                    "Choose good to trade{}",
                    if arg1 != 0 { " (no bonuses)" } else { "" }
                );
                self.rule = Rule::Num { min: 1, max: 1 };
                for &c in &list {
                    self.add(c, Zone::Table, true, false);
                }
                if AUTO_SELECT && list.len() == 1 {
                    self.initial.cards = list.clone();
                }
            }
            CHOICE_CONSUME => {
                self.prompt = "Choose Consume power".into();
                let mut l: Vec<(i32, i32)> = list
                    .iter()
                    .enumerate()
                    .map(|(i, &c)| (c, special.get(i).copied().unwrap_or(0)))
                    .collect();
                let g = &self.game;
                l.sort_by_key(|&(c, o)| -score_consume(g, who, &power_of(g, c, o)));
                let mut labels: Vec<String> = l
                    .iter()
                    .map(|&(c, o)| consume_label(&power_of(g, c, o)))
                    .collect();
                let mut vals: Vec<OptVal> = l.iter().map(|&(c, o)| OptVal::Pair(c, o)).collect();
                if arg1 != 0 {
                    labels.push("None (done with Consume)".into());
                    vals.push(OptVal::Nothing);
                }
                self.options(labels, vals, 0);
            }
            CHOICE_CONSUME_HAND => {
                let o = power_of(&self.game, arg1, arg2);
                let card_name = if arg1 < 0 {
                    "Prestige Trade bonus"
                } else {
                    self.name(arg1)
                };
                self.prompt = if o.code & P4_CONSUME_TWO != 0 {
                    format!("Choose cards to consume on {card_name}")
                } else {
                    format!(
                        "Choose up to {} card{} to consume on {}",
                        o.times,
                        plural(o.times),
                        card_name
                    )
                };
                self.rule = Rule::Consume {
                    c_idx: arg1,
                    o_idx: arg2,
                };
                let greedy = o.times == 1 && o.code & P4_CONSUME_TWO == 0;
                for &c in &list {
                    self.add(c, Zone::Hand, greedy, true);
                }
            }
            CHOICE_GOOD => self.setup_good(arg1, arg2),
            CHOICE_LUCKY => {
                self.prompt = "Choose Number".into();
                self.widget = Widget::Number;
            }
            CHOICE_ANTE => {
                self.prompt = "Choose card to ante".into();
                self.rule = Rule::Num { min: 0, max: 1 };
                for &c in &list {
                    self.add(c, Zone::Hand, true, false);
                }
            }
            CHOICE_KEEP => {
                if list.len() == 1 {
                    self.auto = Some(Answer {
                        rv: list[0],
                        list: Some(list.clone()),
                        special: None,
                    });
                }
                self.prompt = "Choose card to keep".into();
                self.rule = Rule::Num { min: 1, max: 1 };
                for &c in &list {
                    self.add(c, Zone::Hand, true, false);
                }
            }
            CHOICE_WINDFALL => {
                self.prompt = "Choose windfall world to produce".into();
                self.rule = Rule::Num { min: 1, max: 1 };
                for &c in &list {
                    self.add(c, Zone::Table, true, false);
                }
                if AUTO_SELECT && list.len() == 1 {
                    self.initial.cards = list.clone();
                }
            }
            CHOICE_PRODUCE => {
                self.prompt = "Choose Produce power".into();
                let mut l: Vec<(i32, i32)> = list
                    .iter()
                    .enumerate()
                    .map(|(i, &c)| (c, special.get(i).copied().unwrap_or(0)))
                    .collect();
                let g = &self.game;
                l.sort_by_key(|&(c, o)| -score_produce(&produce_power(g, c, o)));
                let labels = l
                    .iter()
                    .map(|&(c, o)| produce_label(g, c, &produce_power(g, c, o)))
                    .collect();
                let vals = l.iter().map(|&(c, o)| OptVal::Pair(c, o)).collect();
                self.options(labels, vals, 0);
            }
            CHOICE_DISCARD_PRODUCE => {
                self.prompt = "Choose discard to produce".into();
                self.rule = Rule::Both { min: 0, max: 1 };
                for &c in &list {
                    self.add(c, Zone::Hand, true, true);
                }
                for &s in &special {
                    self.add(s, Zone::Table, true, false);
                }
                if special.len() == 1 {
                    self.initial.cards = special.clone();
                }
            }
            CHOICE_SEARCH_TYPE => {
                self.prompt = "Choose Search category".into();
                let mut labels = Vec::new();
                let mut vals = Vec::new();
                for i in 0..MAX_SEARCH {
                    if self.game.takeover_disabled != 0 && i == SEARCH_TAKEOVER {
                        continue;
                    }
                    labels.push(capitalize(SEARCH_NAME[i as usize]));
                    vals.push(OptVal::Rv(i));
                }
                self.options(labels, vals, 0);
            }
            CHOICE_SEARCH_KEEP => {
                self.prompt = format!("Choose to keep/discard {}", self.name(arg1));
                self.shown.push(arg1);
                self.options(
                    vec!["Discard (keep searching)".into(), "Keep card".into()],
                    vec![OptVal::Rv(0), OptVal::Rv(1)],
                    0,
                );
            }
            CHOICE_OORT_KIND => {
                self.prompt = "Choose Alien Oort Cloud Refinery kind".into();
                self.options(
                    vec![
                        "Novelty".into(),
                        "Rare".into(),
                        "Genes".into(),
                        "Alien".into(),
                    ],
                    vec![
                        OptVal::Rv(GOOD_NOVELTY),
                        OptVal::Rv(GOOD_RARE),
                        OptVal::Rv(GOOD_GENE),
                        OptVal::Rv(GOOD_ALIEN),
                    ],
                    0,
                );
            }
            _ => {
                // Unknown choice: answer with the input unchanged.
                self.prompt = format!("Unknown choice type {}", self.type_);
                self.auto = Some(self.passthrough(0));
            }
        }
    }

    fn setup_action(&mut self, one: i32) {
        let g = &self.game;
        let p = g.p[self.who as usize];
        let has_prestige = exp_info(g).has_prestige;
        let adv = g.advanced != 0;
        let (prompt, num, previous) = if one == 1 {
            ("Choose first Action", 1, -1)
        } else if adv && one == 2 {
            ("Choose second Action", 1, p.action[0])
        } else if adv {
            ("Choose Actions", 2, -1)
        } else {
            ("Choose Action", 1, -1)
        };
        self.prompt = prompt.into();
        self.rule = Rule::Actions;
        let mut buttons = Vec::new();
        for i in 0..MAX_ACTION {
            if i == ACT_SEARCH
                && (!has_prestige
                    || p.prestige_action_used != 0
                    || (adv && one == 2 && previous >= 0 && previous & ACT_PRESTIGE != 0))
            {
                continue;
            }
            if !adv && (i == ACT_DEVELOP2 || i == ACT_SETTLE2) {
                continue;
            }
            buttons.push(i);
        }
        let mut prestige = -1;
        if previous >= 0 && previous & ACT_PRESTIGE != 0 {
            prestige = previous & ACT_MASK;
        }
        let prestige_toggle = has_prestige
            && p.prestige_action_used == 0
            && p.prestige > 0
            && prestige == -1
            && previous != ACT_SEARCH;
        self.initial.prestige = prestige;
        self.widget = Widget::Actions {
            num,
            buttons,
            previous,
            prestige_toggle,
        };
    }

    fn setup_place(&mut self, phase: i32, special: i32) {
        let who = self.who;
        let mut buf = format!(
            "Choose card to {}",
            if phase == PHASE_DEVELOP {
                "develop"
            } else {
                "settle"
            }
        );
        let mut mil_only = false;
        if special != -1 {
            buf.push_str(" using ");
            buf.push_str(self.name(special));
            mil_only = self
                .game
                .d(special)
                .powers
                .iter()
                .any(|o| o.code & P3_PLACE_MILITARY != 0);
        }
        if phase == PHASE_SETTLE && !mil_only {
            let mut s = sim(&self.game);
            if settle_check_takeover(&mut s, &mut NestedCtl, who, -1, 1) != 0 {
                buf.push_str(" (or pass if you want to perform a takeover)");
            }
        }
        if phase == PHASE_SETTLE && special == -1 {
            let mut s = sim(&self.game);
            let mut w = power_buf();
            let n = get_powers(&mut s, who, PHASE_SETTLE, &mut w);
            if w[..n.max(0) as usize]
                .iter()
                .any(|pw| pw.o.code & P3_FLIP_ZERO != 0)
            {
                buf.push_str(" (or pass if you want to flip a card)");
            }
        }
        self.prompt = buf;
        self.rule = Rule::Num { min: 0, max: 1 };
        for c in self.list.clone() {
            self.add(c, Zone::Hand, true, false);
        }
    }

    fn setup_pay(&mut self, which: i32, mil_only: i32, mil_bonus: i32) {
        let who = self.who;
        let mut prompt = format!("Choose payment for {}", self.name(which));
        let d = self.game.d(which);
        let mut s = sim(&self.game);
        if d.type_ == TYPE_DEVELOPMENT {
            let cost = devel_cost(&mut s, who, which);
            prompt.push_str(&format!(" ({} card{})", cost, plural(cost)));
        } else if self.game.deck[which as usize].owner as i32 != who {
            let owner = self.game.deck[which as usize].owner as i32;
            let mil = strength_against(&mut s, who, which, mil_bonus, 0)
                - strength_against(&mut s, owner, which, -1, 1);
            if mil > 0 {
                prompt.push_str(&format!(" (currently {mil} military ahead)"));
            } else if mil == 0 {
                prompt.push_str(" (currently equal strength)");
            } else {
                prompt.push_str(&format!(" (currently {} military behind)", -mil));
            }
        } else if d.flags & FLAG_MILITARY != 0 {
            prompt.push_str(&format!(" (defense {})", d.cost));
        } else {
            prompt.push_str(&format!(" (cost {})", d.cost));
        }
        self.prompt = prompt;
        self.rule = Rule::Pay {
            which,
            mil_only,
            mil_bonus,
        };

        // compute_forced_choice
        let num = self.list.len() as i32;
        let nsp = self.special.len().min(16);
        let mut special_forced: u32 = !0;
        let mut special_legal: u32 = 0;
        let mut forced_hand = true;
        let mut max = 0;
        for set in 0u32..(1u32 << nsp) {
            let choice: Vec<i32> = (0..nsp)
                .filter(|i| set & (1 << i) != 0)
                .map(|i| self.special[i])
                .collect();
            let mut b = buf(&choice);
            let mut s = sim(&self.game);
            let need = needed_callback(
                &mut s,
                who,
                which,
                &mut b,
                choice.len() as i32,
                mil_only,
                mil_bonus,
            );
            if need < 0 || need > num {
                continue;
            }
            max = max.max(need);
            if need < num {
                forced_hand = false;
            }
            special_forced &= set;
            special_legal |= set;
        }
        if special_legal == 0 {
            // No legal combination found: let everything be selectable.
            special_forced = 0;
            forced_hand = false;
            max = num;
            special_legal = !0;
        }
        if !AUTO_SELECT {
            forced_hand = false;
            special_forced = 0;
        }
        for c in self.list.clone() {
            if max > 0 {
                self.add(c, Zone::Hand, max == 1, true);
                if forced_hand {
                    self.initial.cards.push(c);
                }
            }
        }
        for (i, sc) in self.special.clone().into_iter().enumerate() {
            if i < 16 && special_legal & (1 << i) == 0 {
                continue;
            }
            let red = self.game.d(sc).powers.iter().any(|o| {
                (o.phase == PHASE_DEVELOP && o.code & P2_DISCARD_REDUCE != 0)
                    || (o.phase == PHASE_SETTLE && o.code & P3_DISCARD != 0)
            });
            self.add(sc, Zone::Table, false, red);
            if i < 16 && special_forced & (1 << i) != 0 {
                self.initial.cards.push(sc);
            }
        }
    }

    fn setup_good(&mut self, min: i32, max: i32) {
        let (c_idx, o_idx) = (
            self.special.first().copied().unwrap_or(0),
            self.special.get(1).copied().unwrap_or(0),
        );
        self.prompt = format!(
            "Choose good{} to consume on {}",
            if min == 1 && max == 1 { "" } else { "s" },
            self.name(c_idx)
        );
        self.rule = Rule::Good {
            c_idx,
            o_idx,
            min,
            max,
        };
        let mut goods: Vec<i32> = Vec::new();
        for &c in &self.list {
            if !goods.contains(&c) {
                goods.push(c);
            }
        }
        for &c in &goods {
            self.add(c, Zone::Table, max == 1, false);
        }
        // compute_forced_goods
        if AUTO_SELECT && goods.len() <= 12 {
            let n = goods.len();
            let mut forced: u32 = !0;
            let mut any = false;
            for set in 0u32..(1u32 << n) {
                let choice: Vec<i32> = (0..n)
                    .filter(|i| set & (1 << i) != 0)
                    .map(|i| goods[i])
                    .collect();
                if self.goods_ok(c_idx, o_idx, min, max, &choice) {
                    forced &= set;
                    any = true;
                }
            }
            if any {
                self.initial.cards = (0..n)
                    .filter(|i| forced & (1 << i) != 0)
                    .map(|i| goods[i])
                    .collect();
            }
        }
    }

    fn goods_ok(&self, c_idx: i32, o_idx: i32, min: i32, max: i32, goods: &[i32]) -> bool {
        let mut s = sim(&self.game);
        let mut b = buf(goods);
        let mut n = goods.len() as i32;
        goods_legal(&mut s, self.who, c_idx, o_idx, min, max, &mut b, &mut n) != 0
    }

    /// The eligible entry for a card, if any.
    pub fn eligible_for(&self, card: i32) -> Option<&Eligible> {
        self.eligible.iter().find(|e| e.card == card)
    }

    /// Toggle a card (C `card_selected`, left click).
    pub fn click(&self, sel: &mut Selection, card: i32) {
        let Some(e) = self.eligible_for(card) else {
            return;
        };
        if let Some(pos) = sel.cards.iter().position(|&c| c == card) {
            sel.cards.remove(pos);
            return;
        }
        sel.cards.push(card);
        if e.greedy {
            let group = e.zone.group();
            sel.cards.retain(|&c| {
                c == card
                    || self
                        .eligible_for(c)
                        .map(|o| o.zone.group() != group)
                        .unwrap_or(false)
            });
        }
    }

    /// Click an action button (C `action_choice_changed`).
    pub fn click_action(&self, sel: &mut Selection, i: i32) {
        let Widget::Actions { num, .. } = &self.widget else {
            return;
        };
        let chosen = &mut sel.actions;
        let to_reset;
        if i == chosen[0] || i == chosen[1] {
            to_reset = i;
            if i == chosen[0] {
                chosen[0] = chosen[1];
            }
            chosen[1] = -1;
        } else {
            if *num == 2 {
                to_reset = chosen[1];
                chosen[1] = chosen[0];
            } else {
                to_reset = chosen[0];
            }
            chosen[0] = i;
        }
        if to_reset != -1 && to_reset == sel.prestige {
            sel.prestige = -1;
        }
        if sel.prestige == ACT_SEARCH
            || (sel.prestige != -1
                && sel.prestige != chosen[0]
                && sel.prestige != chosen[1]
                && !self.prestige_fixed())
        {
            sel.prestige = -1;
        }
    }

    fn prestige_fixed(&self) -> bool {
        matches!(&self.widget, Widget::Actions { previous, .. } if *previous >= 0 && previous & ACT_PRESTIGE != 0)
    }

    /// Toggle the prestige boost (C `prestige_pressed`): cycles through the
    /// chosen actions and off.
    pub fn click_prestige(&self, sel: &mut Selection) {
        let (mut first, mut second) = (sel.actions[0], sel.actions[1]);
        if first > second {
            std::mem::swap(&mut first, &mut second);
        }
        if second == -1 {
            return;
        }
        if sel.prestige == second {
            sel.prestige = -1;
        } else if first != -1 && sel.prestige == first {
            sel.prestige = second;
        } else if first != -1 {
            sel.prestige = first;
        } else {
            sel.prestige = second;
        }
    }

    /// The actions the selection encodes (C end of `gui_choose_action`).
    fn encode_actions(&self, sel: &Selection) -> [i32; 2] {
        let previous = match &self.widget {
            Widget::Actions { previous, .. } => *previous,
            _ => -1,
        };
        let mut action = [-1, -1];
        let mut n = 0;
        for i in 0..MAX_ACTION {
            if ((previous >= 0 && previous & ACT_MASK == i)
                || sel.actions[0] == i
                || sel.actions[1] == i)
                && n < 2
            {
                action[n] = if i == sel.prestige {
                    i | ACT_PRESTIGE
                } else {
                    i
                };
                n += 1;
            }
        }
        if action[0] >= 0 && action[0] & ACT_MASK == ACT_DEVELOP2 {
            action[0] = ACT_DEVELOP | (action[0] & ACT_PRESTIGE);
        }
        if action[1] >= 0
            && action[1] & ACT_MASK == ACT_DEVELOP2
            && action[0] & ACT_MASK != ACT_DEVELOP
        {
            action[1] = ACT_DEVELOP | (action[1] & ACT_PRESTIGE);
        }
        if action[0] >= 0 && action[0] & ACT_MASK == ACT_SETTLE2 {
            action[0] = ACT_SETTLE | (action[0] & ACT_PRESTIGE);
        }
        if action[1] >= 0
            && action[1] & ACT_MASK == ACT_SETTLE2
            && action[0] & ACT_MASK != ACT_SETTLE
        {
            action[1] = ACT_SETTLE | (action[1] & ACT_PRESTIGE);
        }
        action
    }

    /// Selected cards in a zone group, in eligible (display) order.
    fn selected(&self, sel: &Selection, hand: bool) -> Vec<i32> {
        self.eligible
            .iter()
            .filter(|e| (e.zone == Zone::Hand) == hand && sel.cards.contains(&e.card))
            .map(|e| e.card)
            .collect()
    }

    fn selected_zone(&self, sel: &Selection, zone: Zone) -> Vec<i32> {
        self.eligible
            .iter()
            .filter(|e| e.zone == zone && sel.cards.contains(&e.card))
            .map(|e| e.card)
            .collect()
    }

    /// Whether the selection is a legal answer (Done button sensitivity).
    pub fn is_legal(&self, sel: &Selection) -> bool {
        if self.auto.is_some() {
            return true;
        }
        if sel.cards.iter().any(|&c| self.eligible_for(c).is_none()) {
            return false;
        }
        match &self.widget {
            Widget::Options { labels } => {
                return sel.option < labels.len() && sel.option < self.options.len();
            }
            Widget::Number => return (1..=7).contains(&sel.number),
            _ => {}
        }
        let who = self.who;
        let hand = self.selected(sel, true);
        let table = self.selected_zone(sel, Zone::Table);
        let opp = self.selected_zone(sel, Zone::Opponent);
        match self.rule {
            Rule::Any => true,
            Rule::Num { min, max } => {
                let n = hand.len() + table.len() + opp.len();
                n >= min && n <= max
            }
            Rule::Both { min, max } => {
                let (n, ns) = (hand.len(), table.len());
                n >= min && ns >= min && n <= max && ns <= max && (n == 0) == (ns == 0)
            }
            Rule::Pay {
                which,
                mil_only,
                mil_bonus,
            } => {
                let mut s = sim(&self.game);
                let (mut l, mut sp) = (buf(&hand), buf(&table));
                payment_callback(
                    &mut s,
                    &mut NestedCtl,
                    who,
                    which,
                    &mut l,
                    hand.len() as i32,
                    &mut sp,
                    table.len() as i32,
                    mil_only,
                    mil_bonus,
                ) != 0
            }
            Rule::Good {
                c_idx,
                o_idx,
                min,
                max,
            } => self.goods_ok(c_idx, o_idx, min, max, &table),
            Rule::Takeover => {
                if opp.len() > 1 || table.len() > 1 {
                    return false;
                }
                match (opp.first(), table.first()) {
                    (None, None) => true,
                    (Some(&target), Some(&special)) => {
                        let mut s = sim(&self.game);
                        takeover_callback(&mut s, &mut NestedCtl, special, target) != 0
                    }
                    _ => false,
                }
            }
            Rule::Defend => {
                let mut s = sim(&self.game);
                let (mut l, mut sp) = (buf(&hand), buf(&table));
                defend_callback(
                    &mut s,
                    &mut NestedCtl,
                    who,
                    0,
                    &mut l,
                    hand.len() as i32,
                    &mut sp,
                    table.len() as i32,
                ) != 0
            }
            Rule::Upgrade => {
                if hand.is_empty() && table.is_empty() {
                    return true;
                }
                if hand.len() != 1 || table.len() != 1 {
                    return false;
                }
                let mut s = sim(&self.game);
                upgrade_chosen(&mut s, &mut NestedCtl, who, hand[0], table[0]) != 0
            }
            Rule::Consume { c_idx, o_idx } => {
                let mut s = sim(&self.game);
                let mut l = buf(&hand);
                consume_hand_chosen(
                    &mut s,
                    &mut NestedCtl,
                    who,
                    c_idx,
                    o_idx,
                    &mut l,
                    hand.len() as i32,
                ) != 0
            }
            Rule::Start => {
                if table.len() != 1 {
                    return false;
                }
                let mut s = sim(&self.game);
                let (mut l, mut sp) = (buf(&hand), buf(&table));
                start_callback(
                    &mut s,
                    &mut NestedCtl,
                    who,
                    &mut l,
                    hand.len() as i32,
                    &mut sp,
                    1,
                ) != 0
            }
            Rule::Actions => self.actions_legal(sel),
        }
    }

    fn actions_legal(&self, sel: &Selection) -> bool {
        let Widget::Actions { num, buttons, .. } = &self.widget else {
            return false;
        };
        let chosen = sel.actions.iter().filter(|&&a| a >= 0).count();
        if chosen != *num || sel.actions.iter().any(|&a| a >= 0 && !buttons.contains(&a)) {
            return false;
        }
        if sel.actions[0] >= 0 && sel.actions[0] == sel.actions[1] {
            return false;
        }
        let action = self.encode_actions(sel);
        let mut s = sim(&self.game);
        let n = action.iter().filter(|&&a| a >= 0).count();
        for &a in action.iter().filter(|&&a| a >= 0) {
            if action_legal_helper(&mut s, self.who, a) == 0 {
                return false;
            }
        }
        if n == 2 && action[0] & ACT_MASK == action[1] & ACT_MASK {
            return false;
        }
        if n == 2 && action[0] & ACT_PRESTIGE != 0 && action[1] & ACT_PRESTIGE != 0 {
            return false;
        }
        n >= 1
    }

    /// The input lists unchanged (for choices that only return a value).
    fn passthrough(&self, rv: i32) -> Answer {
        Answer {
            rv,
            list: self.nl.map(|_| self.list.clone()),
            special: self.ns.map(|_| self.special.clone()),
        }
    }

    /// Encode a (legal) selection as the choice-log answer, exactly as
    /// `gui_make_choice` would log it.
    pub fn answer(&self, sel: &Selection) -> Answer {
        if let Some(a) = &self.auto {
            return a.clone();
        }
        let hand = self.selected(sel, true);
        let table = self.selected_zone(sel, Zone::Table);
        let opp = self.selected_zone(sel, Zone::Opponent);
        let opt = self
            .options
            .get(sel.option)
            .copied()
            .unwrap_or(OptVal::Nothing);
        let mut a = self.passthrough(0);
        match self.type_ {
            CHOICE_ACTION => {
                let act = self.encode_actions(sel);
                let n = self.nl.unwrap_or(2).clamp(0, 2) as usize;
                a.rv = self.arg1;
                a.list = Some(act[..n].to_vec());
            }
            CHOICE_START => {
                let mut s = self.special.clone();
                if let Some(&w) = table.first() {
                    if s.is_empty() {
                        s.push(w);
                    } else {
                        s[0] = w;
                    }
                    s.truncate(1);
                }
                a.list = Some(hand);
                a.special = Some(s);
            }
            CHOICE_DISCARD | CHOICE_SAVE | CHOICE_DISCARD_PRESTIGE | CHOICE_CONSUME_HAND => {
                a.list = Some(hand);
            }
            CHOICE_PLACE | CHOICE_ANTE | CHOICE_KEEP => {
                a.rv = hand.first().copied().unwrap_or(-1);
            }
            CHOICE_PAYMENT | CHOICE_DEFEND | CHOICE_UPGRADE => {
                a.list = Some(hand);
                a.special = Some(table);
            }
            CHOICE_SETTLE | CHOICE_TAKEOVER_PREVENT | CHOICE_CONSUME => match opt {
                OptVal::Pair(c, o) => {
                    a.list = Some(vec![c]);
                    a.special = Some(vec![o]);
                }
                _ => {
                    a.list = Some(Vec::new());
                    a.special = Some(Vec::new());
                }
            },
            CHOICE_PRODUCE => {
                if let OptVal::Pair(c, o) = opt {
                    let mut l = self.list.clone();
                    let mut s = self.special.clone();
                    if !l.is_empty() {
                        l[0] = c;
                    }
                    if !s.is_empty() {
                        s[0] = o;
                    }
                    a.list = Some(l);
                    a.special = Some(s);
                }
            }
            CHOICE_TAKEOVER => {
                a.rv = opp.first().copied().unwrap_or(-1);
                let mut s = self.special.clone();
                if let Some(&p) = table.first() {
                    if s.is_empty() {
                        s.push(p);
                    } else {
                        s[0] = p;
                    }
                }
                s.truncate(1);
                a.special = Some(s);
            }
            CHOICE_TRADE | CHOICE_WINDFALL => {
                if let Some(&c) = table.first() {
                    a.list = Some(vec![c]);
                }
            }
            CHOICE_GOOD => {
                a.list = Some(table);
            }
            CHOICE_LUCKY => a.rv = sel.number,
            CHOICE_DISCARD_PRODUCE => {
                if !hand.is_empty() && !table.is_empty() {
                    a.list = Some(vec![hand[0]]);
                    a.special = Some(vec![table[0]]);
                } else {
                    a.list = Some(Vec::new());
                    a.special = Some(Vec::new());
                }
            }
            CHOICE_SEARCH_TYPE | CHOICE_SEARCH_KEEP | CHOICE_OORT_KIND => {
                if let OptVal::Rv(v) = opt {
                    a.rv = v;
                }
            }
            _ => {}
        }
        // Keep `None` counts as `None` (C NULL pointers).
        if self.nl.is_none() {
            a.list = None;
        }
        if self.ns.is_none() {
            a.special = None;
        }
        // The engine shares one count between list and special here.
        if let (true, Some(l), Some(s)) =
            (choice_counts_aliased(self.type_), &a.list, &mut a.special)
        {
            let n = l.len();
            if s.len() > n {
                s.truncate(n);
            }
            while s.len() < n {
                let i = s.len();
                s.push(self.special.get(i).copied().unwrap_or(0));
            }
        }
        a
    }
}
