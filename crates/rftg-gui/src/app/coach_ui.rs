//! Coach modal: opened by right-clicking a card. Shows the card, its rules in
//! plain English, and the researched coach notes.

use std::collections::HashSet;

use eframe::egui::{self, Color32, RichText, ScrollArea, Ui, Vec2};
use rftg_core::consts::*;
use rftg_core::library;

use super::{CARD_RATIO, RftgApp, replay_ui::design_of};
use crate::coach::{self, power_text};
use crate::images::ImageKey;

const IMAGE_W: f32 = 260.0;
const COMBO_W: f32 = 56.0;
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
            return CoachContext { yours, expansion, takeovers_off };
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

    /// Draws the coach modal if a card was right-clicked.
    pub(super) fn coach_ui(&mut self, ctx: &egui::Context) {
        let Some(design) = self.coach_card else { return };
        let cx = self.coach_context();
        let mut next = Some(design);
        let resp = egui::Modal::new(egui::Id::new("coach")).show(ctx, |ui| {
            let screen = ctx.content_rect().size();
            let w = (screen.x * 0.85).min(980.0);
            let h = (screen.y * 0.85).min(760.0);
            ui.set_width(w);
            ui.set_max_height(h);
            if let Some(d) = self.coach_body(ui, design, &cx, h - 60.0) {
                next = Some(d);
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.weak("Right-click any card for coach notes · Esc to close");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        next = None;
                    }
                });
            });
        });
        if resp.should_close() {
            next = None;
        }
        self.coach_card = next;
    }

    /// The modal's content; returns a combo card the user clicked.
    fn coach_body(&mut self, ui: &mut Ui, design: usize, cx: &CoachContext, h: f32) -> Option<usize> {
        let d = &library().designs[design];
        let mut jump = None;
        ui.horizontal(|ui| {
            ui.heading(&d.name);
            ui.label(RichText::new(power_text::header(d)).weak());
        });
        ui.separator();
        ui.horizontal_top(|ui| {
            // Left: the card image.
            ui.vertical(|ui| {
                ui.set_width(IMAGE_W);
                let ctx = ui.ctx().clone();
                match self.texture(&ctx, ImageKey::Card(design), true) {
                    Some(id) => {
                        ui.add(egui::Image::new((id, Vec2::new(IMAGE_W, IMAGE_W * CARD_RATIO))));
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
            });
            ui.separator();
            // Right: rules and notes.
            ui.vertical(|ui| {
                ScrollArea::vertical().max_height(h).auto_shrink([false, true]).show(ui, |ui| {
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
        egui::Grid::new("coach_powers").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
            for l in &lines {
                ui.label(RichText::new(power_text::phase_name(l.phase)).strong());
                let mut t = RichText::new(&l.text);
                if l.takeover && cx.takeovers_off {
                    t = RichText::new(format!("{} (takeovers are off)", l.text)).weak().strikethrough();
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
                ui.label(RichText::new(s).small().background_color(ui.visuals().faint_bg_color));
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
                    let ctx = ui.ctx().clone();
                    let thumb = self.texture(&ctx, ImageKey::Card(cd), false);
                    let full = self.texture(&ctx, ImageKey::Card(cd), true);
                    let resp = match thumb {
                        Some(id) => ui.add(
                            egui::Image::new((id, Vec2::new(COMBO_W, COMBO_W * CARD_RATIO)))
                                .sense(egui::Sense::click()),
                        ),
                        None => ui.add(egui::Button::new(&c.card)),
                    };
                    let resp = resp.on_hover_ui(|ui| match full {
                        Some(id) => {
                            ui.add(egui::Image::new((id, Vec2::new(300.0, 300.0 * CARD_RATIO))));
                        }
                        None => {
                            ui.label(&c.card);
                        }
                    });
                    if resp.clicked() {
                        jump = Some(cd);
                    }
                    ui.vertical(|ui| {
                        let mut name = RichText::new(&c.card).strong();
                        if have {
                            name = RichText::new(format!("★ {}", c.card)).strong().color(HIGHLIGHT);
                        } else if !in_deck {
                            name = name.weak();
                        }
                        ui.horizontal(|ui| {
                            if ui.link(name).clicked() {
                                jump = Some(cd);
                            }
                            if have {
                                ui.label(RichText::new("you have it").small().color(HIGHLIGHT));
                            } else if !in_deck {
                                ui.weak("(not in this game's deck)");
                            }
                        });
                        ui.add(egui::Label::new(&c.why).wrap());
                    });
                });
            }
        }
        bullets(ui, "Works well with", &n.synergies);
        bullets(ui, "Skip it when", &n.skip_when);
        bullets(ui, "Notes for your usual setup (Rebel vs Imperium, takeovers off)", &n.setup_notes);

        if let Some(c) = &n.caveat {
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(format!("ⓘ {c}")).small().weak()).wrap());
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
    for i in items {
        ui.horizontal_top(|ui| {
            ui.label("•");
            ui.add(egui::Label::new(i).wrap());
        });
    }
}
