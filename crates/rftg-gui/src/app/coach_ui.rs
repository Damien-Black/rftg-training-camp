//! Coach modal: opened by right-clicking a card. Shows the card, its rules in
//! plain English, and the researched coach notes. Right-clicking an action
//! card shows its bonuses instead.

use std::collections::HashSet;

use eframe::egui::{self, Color32, RichText, ScrollArea, Ui, Vec2};
use rftg_core::consts::*;
use rftg_core::game::EXP_INFO;
use rftg_core::library;

use super::{CARD_RATIO, RftgApp, replay_ui::design_of};
use crate::actions::{action_image, action_info};
use crate::coach::{self, power_text, stats};
use crate::images::ImageKey;
use crate::vp::VpBreakdown;

const IMAGE_W: f32 = 260.0;
const COMBO_W: f32 = 56.0;
/// Height limits of the modal for a card and for an action.
const CARD_H: f32 = 760.0;
const ACTION_H: f32 = 480.0;
/// Width of the points column in the VP breakdown.
const VP_POINTS_W: f32 = 26.0;
const HIGHLIGHT: Color32 = Color32::from_rgb(120, 220, 120);

/// What the modal needs to know about the game being shown.
struct CoachContext {
    /// Designs in the human player's hand or tableau.
    yours: HashSet<usize>,
    expansion: i32,
    takeovers_off: bool,
}

impl RftgApp {
    fn coach_context(&mut self) -> CoachContext {
        if let Some(r) = &self.replay {
            let setup = &r.rec.setup;
            let names: Vec<String> = r
                .rec
                .steps
                .get(r.nav.idx)
                .map(|s| {
                    let you = &s.view.you;
                    you.tableau
                        .iter()
                        .chain(you.hand.iter().flatten())
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            let (expansion, takeovers_off) = (setup.expansion, setup.disable_takeovers);
            let yours = names
                .iter()
                .filter_map(|n| design_of(&mut self.design_cache, n))
                .collect();
            return CoachContext {
                yours,
                expansion,
                takeovers_off,
            };
        }
        if let Some(g) = &self.game {
            let me = Self::human_seat(g);
            let yours = (0..g.deck_size as usize)
                .map(|i| &g.deck[i])
                .filter(|c| {
                    c.owner as i32 == me
                        && (c.where_ as i32 == WHERE_HAND || c.where_ as i32 == WHERE_ACTIVE)
                })
                .map(|c| c.d as usize)
                .collect();
            return CoachContext {
                yours,
                expansion: g.expanded,
                takeovers_off: g.takeover_disabled != 0,
            };
        }
        CoachContext {
            yours: HashSet::new(),
            expansion: self.last_setup.expansion,
            takeovers_off: self.last_setup.disable_takeovers,
        }
    }

    /// Draws the coach modal if a card or an action was right-clicked.
    pub(super) fn coach_ui(&mut self, ctx: &egui::Context) {
        if let Some(a) = self.coach_action {
            let open = coach_modal(ctx, ACTION_H, |ui, h| self.action_body(ui, a, h));
            if !open {
                self.coach_action = None;
            }
            return;
        }
        let Some(design) = self.coach_card else {
            return;
        };
        let cx = self.coach_context();
        let mut next = Some(design);
        let open = coach_modal(ctx, CARD_H, |ui, h| {
            if let Some(d) = self.coach_body(ui, design, &cx, h) {
                next = Some(d);
            }
        });
        self.coach_card = next.filter(|_| open);
    }

    /// The modal's content for an action card.
    fn action_body(&mut self, ui: &mut Ui, a: i32, h: f32) {
        let Some(info) = action_info(a) else { return };
        let has_prestige = self
            .game
            .as_ref()
            .is_some_and(|g| EXP_INFO[g.expanded as usize].has_prestige);
        ui.horizontal(|ui| {
            ui.heading(info.title);
            ui.label(RichText::new("Action card").weak());
        });
        ui.separator();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(IMAGE_W);
                let ctx = ui.ctx().clone();
                match self.texture(&ctx, ImageKey::Action(action_image(a)), true) {
                    Some(id) => {
                        ui.add(egui::Image::new((
                            id,
                            Vec2::new(IMAGE_W, IMAGE_W * CARD_RATIO),
                        )));
                    }
                    None => {
                        ui.weak("(no card image)");
                    }
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                ScrollArea::vertical()
                    .id_salt("coach_action")
                    .max_height(h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        section(ui, "Your bonus for choosing it");
                        bullet_list(ui, info.bonus);
                        ui.add_space(10.0);
                        section(ui, "What everyone does");
                        bullet_list(ui, info.everyone);
                        if has_prestige && !info.boost.is_empty() {
                            ui.add_space(10.0);
                            section(ui, "Prestige boost adds");
                            bullet_list(ui, info.boost);
                            ui.weak("Costs 1 prestige. Once per game, shared with Search.");
                        }
                        if !info.notes.is_empty() {
                            ui.add_space(10.0);
                            section(ui, "Good to know");
                            bullet_list(ui, info.notes);
                        }
                    });
            });
        });
    }

    /// The modal's content; returns a combo card the user clicked.
    fn coach_body(
        &mut self,
        ui: &mut Ui,
        design: usize,
        cx: &CoachContext,
        h: f32,
    ) -> Option<usize> {
        let d = &library().designs[design];
        let mut jump = None;
        ui.horizontal(|ui| {
            ui.heading(&d.name);
            ui.label(RichText::new(power_text::header(d)).weak());
        });
        ui.separator();
        ui.horizontal_top(|ui| {
            // Left: the card image and, for "?" VP cards, the value breakdown.
            ui.vertical(|ui| {
                ui.set_width(IMAGE_W);
                let ctx = ui.ctx().clone();
                match self.texture(&ctx, ImageKey::Card(design), true) {
                    Some(id) => {
                        ui.add(egui::Image::new((
                            id,
                            Vec2::new(IMAGE_W, IMAGE_W * CARD_RATIO),
                        )));
                    }
                    None => {
                        ui.weak("(no card image)");
                    }
                }
                if cx.yours.contains(&design) {
                    ui.label(RichText::new("★ You have this card").color(HIGHLIGHT));
                }
                if coach::copies_at(d, cx.expansion) == 0 {
                    ui.weak("Not in the deck at this game's expansion level.");
                }
                if let Some(b) = self.coach_vp.as_ref().filter(|b| b.card == d.name) {
                    ui.add_space(6.0);
                    let left = (h - ui.min_rect().height()).max(100.0);
                    ScrollArea::vertical()
                        .id_salt("coach_vp")
                        .max_height(left)
                        .auto_shrink([false, true])
                        .show(ui, |ui| vp_section(ui, b));
                }
            });
            ui.separator();
            // Right: rules and notes.
            ui.vertical(|ui| {
                ScrollArea::vertical()
                    .max_height(h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width(ui.available_width());
                            self.rules_section(ui, design, cx);
                            ui.add_space(10.0);
                            jump = self.notes_section(ui, design, cx);
                        });
                    });
            });
        });
        jump
    }

    fn rules_section(&mut self, ui: &mut Ui, design: usize, cx: &CoachContext) {
        let d = &library().designs[design];
        section(ui, "What it does");
        let lines = power_text::card_lines(d);
        if lines.is_empty() {
            ui.label("No special powers.");
        }
        egui::Grid::new("coach_powers")
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for l in &lines {
                    ui.label(RichText::new(power_text::phase_name(l.phase)).strong());
                    let mut t = RichText::new(&l.text);
                    if l.takeover && cx.takeovers_off {
                        t = RichText::new(format!("{} (takeovers are off)", l.text))
                            .weak()
                            .strikethrough();
                    }
                    ui.add(egui::Label::new(t).wrap());
                    ui.end_row();
                }
            });
        for n in power_text::flag_notes(d) {
            ui.label(n);
        }
    }

    fn notes_section(&mut self, ui: &mut Ui, design: usize, cx: &CoachContext) -> Option<usize> {
        let mut jump = None;
        let Some(n) = coach::note(design) else {
            section(ui, "Coach notes");
            ui.weak("No coach notes for this card yet.");
            return None;
        };
        ui.horizontal(|ui| {
            section(ui, "Coach notes");
            for s in &n.strategies {
                ui.label(
                    RichText::new(s)
                        .small()
                        .background_color(ui.visuals().faint_bg_color),
                );
            }
        });
        ui.add(egui::Label::new(RichText::new(&n.summary).italics()).wrap());
        bullets(ui, "How to play", &n.how_to_play);

        if !n.combos.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new("Combos").strong());
            for c in &n.combos {
                let Some(cd) = coach::find_design(&c.card, c.set.as_deref(), cx.expansion) else {
                    continue;
                };
                let have = cx.yours.contains(&cd);
                let in_deck = coach::copies_at(&library().designs[cd], cx.expansion) > 0;
                ui.horizontal(|ui| {
                    if self.card_thumb(ui, cd) {
                        jump = Some(cd);
                    }
                    ui.vertical(|ui| {
                        if card_link(ui, &c.card, have, in_deck) {
                            jump = Some(cd);
                        }
                        ui.add(egui::Label::new(&c.why).wrap());
                    });
                });
            }
        }
        bullets(ui, "Works well with", &n.synergies);
        bullets(ui, "Skip it when", &n.skip_when);
        bullets(
            ui,
            "Notes for your usual setup (Rebel vs Imperium, takeovers off)",
            &n.setup_notes,
        );
        bullets(ui, "What players say", &n.opinions);

        if let Some(d) = self.stats_section(ui, design, cx) {
            jump = Some(d);
        }

        if let Some(c) = &n.caveat {
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(format!("Note: {c}")).small().weak()).wrap());
        }
        if !n.sources.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new("Sources").strong());
            for s in &n.sources {
                ui.hyperlink_to(RichText::new(&s.title).small(), &s.url);
            }
        }
        jump
    }

    /// Small clickable card image with a full-size hover; true if clicked.
    fn card_thumb(&mut self, ui: &mut Ui, design: usize) -> bool {
        let ctx = ui.ctx().clone();
        let name = &library().designs[design].name;
        let thumb = self.texture(&ctx, ImageKey::Card(design), false);
        let full = self.texture(&ctx, ImageKey::Card(design), true);
        let resp = match thumb {
            Some(id) => ui.add(
                egui::Image::new((id, Vec2::new(COMBO_W, COMBO_W * CARD_RATIO)))
                    .sense(egui::Sense::click()),
            ),
            None => ui.add(egui::Button::new(name)),
        };
        resp.on_hover_ui(|ui| match full {
            Some(id) => {
                ui.add(egui::Image::new((id, Vec2::new(300.0, 300.0 * CARD_RATIO))));
            }
            None => {
                ui.label(name);
            }
        })
        .clicked()
    }

    /// Win rates from online games; returns a partner card the user clicked.
    fn stats_section(&mut self, ui: &mut Ui, design: usize, cx: &CoachContext) -> Option<usize> {
        let s = stats::stats()?;
        let e = s.entry(design)?;
        let mut jump = None;
        let pct = |x: f32| format!("{:.0}%", x * 100.0);
        ui.add_space(6.0);
        ui.label(RichText::new(format!("In {} online games", thousands(s.file.games))).strong());
        let kind = if e.start_world {
            "start worlds"
        } else {
            "cards"
        };
        ui.add(
            egui::Label::new(format!(
                "Its owner won {} of {} games (chance alone: {}). Allowing for how good those \
                 players were, it is {}: {:.2}× their usual wins, #{} of {} {kind}.",
                pct(e.stats.win_rate),
                thousands(e.stats.tableaux),
                pct(e.stats.expected),
                stats::verdict(e.stats.skill_adjusted),
                e.stats.skill_adjusted,
                e.rank,
                e.of,
            ))
            .wrap(),
        );
        if !e.partners.is_empty() {
            ui.add_space(4.0);
            ui.label("Won more together than either card alone explains:");
            let cell_w = 240.0;
            let cols = ((ui.available_width() / cell_w) as usize).max(1);
            for row in e.partners.chunks(cols) {
                ui.horizontal(|ui| {
                    for &(pd, p) in row {
                        let have = cx.yours.contains(&pd);
                        let in_deck = coach::copies_at(&library().designs[pd], cx.expansion) > 0;
                        ui.allocate_ui(Vec2::new(cell_w - 8.0, COMBO_W * CARD_RATIO), |ui| {
                            ui.set_min_width(cell_w - 8.0);
                            ui.horizontal_top(|ui| {
                                if self.card_thumb(ui, pd) {
                                    jump = Some(pd);
                                }
                                ui.vertical(|ui| {
                                    ui.set_max_width(cell_w - COMBO_W - 24.0);
                                    if card_link(ui, &p.card, have, in_deck) {
                                        jump = Some(pd);
                                    }
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!(
                                                "{} wins with both, {} with this card alone ({} games)",
                                                pct(p.win_rate),
                                                pct(p.without),
                                                thousands(p.together)
                                            ))
                                            .small(),
                                        )
                                        .wrap(),
                                    );
                                });
                            });
                        });
                    }
                });
            }
        }
        let players = s.file.players_by_count.get("2").copied().unwrap_or(0) as f32
            / s.file.games.max(1) as f32;
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "Note: Rebel vs Imperium games on Keldon's and the Flex servers, 2009–2012 ({} two-player), \
                     from RFTGStats. Winners play more cards, so cards that come out late look stronger \
                     than they are; the records don't say whether takeovers were on. A hint, not a verdict.",
                    pct(players)
                ))
                .small()
                .weak(),
            )
            .wrap(),
        );
        jump
    }
}

/// A card name as a link, starred and green if you have it, dimmed if it isn't
/// in this game's deck; true if clicked.
fn card_link(ui: &mut Ui, name: &str, have: bool, in_deck: bool) -> bool {
    let mut text = RichText::new(name).strong();
    if have {
        text = RichText::new(format!("★ {name}")).strong().color(HIGHLIGHT);
    } else if !in_deck {
        text = text.weak();
    }
    ui.horizontal_wrapped(|ui| {
        let clicked = ui.link(text).clicked();
        if have {
            ui.label(RichText::new("you have it").small().color(HIGHLIGHT));
        } else if !in_deck {
            ui.weak("(not in this game's deck)");
        }
        clicked
    })
    .inner
}

fn thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The right-clicked card's current value and how it adds up, laid out for the
/// narrow column under the card image.
fn vp_section(ui: &mut Ui, b: &VpBreakdown) {
    let gold = Color32::from_rgb(230, 200, 90);
    let when = if b.if_played {
        "if played now"
    } else {
        "right now"
    };
    ui.label(
        RichText::new(format!("{} VP {when}", b.total))
            .size(18.0)
            .strong()
            .color(gold),
    );
    if b.base != 0 {
        vp_row(ui, b.base, "Printed on the card", "");
    }
    for l in &b.lines {
        let detail = if l.cards.is_empty() {
            l.detail.clone()
        } else {
            format!("{}: {}", l.detail, l.cards.join(", "))
        };
        vp_row(ui, l.points, &l.rule, &detail);
    }
    if b.lines.len() > 1 {
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(
                RichText::new("Each tableau card counts once, for the first line it matches.")
                    .small()
                    .weak(),
            )
            .wrap(),
        );
    }
}

/// One line of the breakdown: points on the left, what earned them beside it.
fn vp_row(ui: &mut Ui, points: i32, rule: &str, detail: &str) {
    ui.horizontal_top(|ui| {
        let pts = RichText::new(format!("{points:+}"));
        let rule = RichText::new(rule);
        let (pts, rule) = if points == 0 {
            (RichText::new("0").weak(), rule.weak())
        } else {
            (pts.strong(), rule)
        };
        ui.vertical(|ui| {
            ui.set_width(VP_POINTS_W);
            ui.label(pts);
        });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add(egui::Label::new(rule).wrap());
            if !detail.is_empty() {
                ui.add(egui::Label::new(RichText::new(detail).small().weak()).wrap());
            }
        });
    });
}

/// The modal's frame and footer, at most `max_h` high, around `body`, which
/// gets the height it may use. Returns whether the modal stays open.
fn coach_modal(ctx: &egui::Context, max_h: f32, body: impl FnOnce(&mut Ui, f32)) -> bool {
    let mut open = true;
    let resp = egui::Modal::new(egui::Id::new("coach")).show(ctx, |ui| {
        let screen = ctx.content_rect().size();
        let w = (screen.x * 0.85).min(980.0);
        let h = (screen.y * 0.85).min(max_h);
        ui.set_width(w);
        ui.set_max_height(h);
        body(ui, h - 60.0);
        ui.separator();
        ui.horizontal(|ui| {
            ui.weak("Right-click any card for coach notes · Esc to close");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    open = false;
                }
            });
        });
    });
    open && !resp.should_close()
}

fn section(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).heading().size(16.0));
}

fn bullets(ui: &mut Ui, title: &str, items: &[String]) {
    if items.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.label(RichText::new(title).strong());
    bullet_list(ui, items);
}

fn bullet_list<S: AsRef<str>>(ui: &mut Ui, items: &[S]) {
    for i in items {
        ui.horizontal_top(|ui| {
            ui.label("•");
            ui.add(egui::Label::new(i.as_ref()).wrap());
        });
    }
}
