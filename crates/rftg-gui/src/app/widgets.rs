//! The design system's shared pieces, used by both the live game and the
//! replay viewer. Colors and sizes come from [`crate::theme`].

use eframe::egui::{
    self, Button, Color32, Label, Painter, Rect, Response, ScrollArea, Sense, Stroke, StrokeKind,
    TextFormat, Ui, Vec2, WidgetInfo, WidgetType, text::LayoutJob,
};
use rftg_core::game::Game;

use super::{CARD_RATIO, CardLook, RftgApp, card_width};
use crate::goals::{goal_index, goal_tooltip, instant_hover_ui, on_goal_hover};
use crate::images::ImageKey;
use crate::record::{PlayerView, View};
use crate::theme;

/// How far a selected card rises out of its row.
pub(super) const LIFT: f32 = 6.0;
/// Room around a row of cards for their outlines.
const EDGE: f32 = 4.0;
const CARD_GAP: f32 = 6.0;
const GOAL_W: f32 = 220.0;

/// Why a card is outlined.
#[derive(Clone, Copy)]
pub(super) enum Mark {
    /// You may pick it.
    Choosable,
    /// You picked it.
    Chosen,
    /// You picked it and will lose it.
    Losing,
    /// The AI would have picked it (replay).
    Coach,
}

pub(super) fn outline(painter: &Painter, r: Rect, mark: Mark) {
    let stroke = match mark {
        Mark::Choosable => Stroke::new(1.5, theme::CHOOSABLE),
        Mark::Chosen => Stroke::new(EDGE, theme::YOURS),
        Mark::Losing => Stroke::new(EDGE, theme::DANGER),
        Mark::Coach => Stroke::new(EDGE, theme::COACH),
    };
    painter.rect_stroke(r, theme::RADIUS, stroke, StrokeKind::Outside);
}

/// A small label on a card, at `at` and at most `max_w` wide; returns its
/// height (0 when there is no room).
pub(super) fn badge(
    painter: &Painter,
    at: egui::Pos2,
    max_w: f32,
    text: &str,
    fill: Color32,
) -> f32 {
    let font = egui::FontId::proportional(theme::SIZE_SMALL);
    let galley = painter.layout_no_wrap(text.to_string(), font, theme::BG);
    let pad = Vec2::new(5.0, 1.0);
    let size = galley.size() + 2.0 * pad;
    if size.x > max_w {
        return 0.0;
    }
    let rect = Rect::from_min_size(at, size);
    painter.rect(
        rect,
        theme::RADIUS,
        fill,
        Stroke::new(1.0, theme::BG),
        StrokeKind::Outside,
    );
    painter.galley(rect.min + pad, galley, theme::BG);
    size.y
}

/// A caption and its value, e.g. "Military 4". Wraps as one unit.
pub(super) fn stat(ui: &mut Ui, name: &str, value: impl ToString) -> Response {
    stat_colored(ui, name, value, theme::TEXT_STRONG)
}

pub(super) fn stat_colored(
    ui: &mut Ui,
    name: &str,
    value: impl ToString,
    color: Color32,
) -> Response {
    let format = |size, color| TextFormat {
        font_id: egui::FontId::proportional(size),
        color,
        valign: egui::Align::BOTTOM,
        ..Default::default()
    };
    let mut job = LayoutJob::default();
    let caption = format(theme::SIZE_SMALL, theme::TEXT_MUTED);
    job.append(&format!("{name} "), 0.0, caption);
    job.append(&value.to_string(), 0.0, format(theme::SIZE_SECTION, color));
    ui.add(Label::new(job).extend())
}

/// A short tag. Wraps as one unit.
pub(super) fn pill(ui: &mut Ui, text: &str, color: Color32, border: Option<Color32>) -> Response {
    let font = egui::FontId::proportional(theme::SIZE_SMALL);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let pad = Vec2::new(7.0, 2.0);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + 2.0 * pad, Sense::hover());
    ui.painter().rect(
        rect,
        theme::RADIUS,
        theme::RAISED,
        border.map_or(Stroke::NONE, |c| Stroke::new(1.0, c)),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.min + pad, galley, color);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    resp
}

/// The button that moves the game on. Use one per screen or dialog.
pub(super) fn primary_button(text: &str) -> Button<'static> {
    Button::new(theme::section(text))
        .fill(theme::PRIMARY)
        .min_size(Vec2::new(92.0, 28.0))
}

/// A bottom panel exactly as tall as its content.
pub(super) fn bottom_panel(ctx: &egui::Context, id: &'static str, add: impl FnOnce(&mut Ui)) {
    let height = |ctx| egui::panel::PanelState::load(ctx, id.into()).map(|s| s.size().y);
    let before = height(ctx);
    egui::TopBottomPanel::bottom(id)
        .frame(theme::panel(theme::PANEL))
        .show(ctx, add);
    // egui places the panel using the last frame's height.
    if height(ctx) != before {
        ctx.request_repaint();
    }
}

/// Card width at which `n` opponents fit in a height of `avail`, within limits
/// relative to `full`, the size of your own cards.
fn opponent_card_width(n: usize, avail: f32, full: f32) -> f32 {
    /// Header line and spacing around a row of cards.
    const OVERHEAD: f32 = 36.0;
    let max = if n > 1 { 0.76 * full } else { full };
    let fit = (avail / n.max(1) as f32 - OVERHEAD - row_height(0.0)) / CARD_RATIO;
    fit.clamp(0.55 * full, max)
}

/// The middle of the screen: the opponents, scrolling if there are too many.
/// `add` gets the width to draw their cards at.
pub(super) fn opponents_area(ctx: &egui::Context, n: usize, add: impl FnOnce(&mut Ui, f32)) {
    egui::CentralPanel::default()
        .frame(theme::panel(theme::BG))
        .show(ctx, |ui| {
            let w = opponent_card_width(n, ui.available_height(), card_width(ctx));
            ScrollArea::vertical()
                .id_salt("opponents")
                .auto_shrink([false; 2])
                .show(ui, |ui| add(ui, w));
        });
}

/// The log on the right.
pub(super) fn side_log(ctx: &egui::Context, title: &str, follow: bool, add: impl FnOnce(&mut Ui)) {
    egui::SidePanel::right("log")
        .resizable(true)
        .default_width(290.0)
        .frame(theme::panel(theme::PANEL))
        .show(ctx, |ui| {
            ui.label(theme::section(title));
            ui.add_space(theme::GAP);
            ScrollArea::vertical()
                .stick_to_bottom(follow)
                .auto_shrink([false; 2])
                .show(ui, add);
        });
}

/// What a live game knows about a player beyond the recorded view.
#[derive(Clone, Copy, Default)]
pub(super) struct PlayerExtra {
    pub winner: bool,
    pub prestige_used: bool,
}

/// A player's name, score and other numbers, chosen actions and goals.
pub(super) fn player_header(ui: &mut Ui, p: &PlayerView, extra: PlayerExtra, g: Option<&Game>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = theme::GAP_GROUP;
        let mut name = theme::section(&p.name).strong();
        if extra.winner {
            name = name.color(theme::POINTS);
        }
        ui.label(name);
        if p.you {
            pill(ui, "You", theme::YOURS, None);
        }
        if extra.winner {
            pill(ui, "Winner", theme::POINTS, Some(theme::POINTS));
        }
        stat_colored(ui, "Score", p.score, theme::POINTS)
            .on_hover_text("Current score: VP chips + tableau + bonuses + goals");
        stat(ui, "VP chips", p.vp_chips);
        stat(ui, "Hand", p.hand_count);
        stat(ui, "Military", p.military);
        if let Some(n) = p.prestige {
            stat_colored(ui, "Prestige", n, theme::PRESTIGE);
            if extra.prestige_used {
                ui.label(theme::caption("action used"));
            }
        }
        ui.spacing_mut().item_spacing.x = theme::GAP;
        for a in &p.actions {
            pill(ui, a, theme::TEXT_STRONG, None).on_hover_text("Action chosen this round");
        }
        for name in &p.goals {
            let resp = pill(ui, name, theme::POINTS, Some(theme::POINTS));
            if let Some(i) = goal_index(name) {
                on_goal_hover(resp, i, g);
            }
        }
    });
}

/// Distance between the left edges of `n` cards of width `w` in one row:
/// side by side if they fit in `avail`, else overlapping just enough.
fn fan_step(n: usize, w: f32, avail: f32) -> f32 {
    let side_by_side = w + CARD_GAP;
    if n < 2 {
        return side_by_side;
    }
    ((avail - w) / (n - 1) as f32).clamp(8.0, side_by_side)
}

/// Height of a row of cards of width `w`.
pub(super) fn row_height(w: f32) -> f32 {
    LIFT + w * CARD_RATIO + 2.0 * EDGE
}

impl RftgApp {
    /// The strip under the menu: round, phase, supplies and goals.
    pub(super) fn status_bar(
        &mut self,
        ctx: &egui::Context,
        (round, phase): (i32, &str),
        v: &View,
        note: &str,
        g: Option<&Game>,
    ) {
        egui::TopBottomPanel::top("status")
            .frame(theme::panel(theme::PANEL))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::GAP_GROUP;
                    ui.label(theme::title(format!("Round {}", round.max(1))));
                    ui.label(theme::section(phase));
                    stat(ui, "Deck", v.deck);
                    stat(ui, "Discard", v.discard);
                    stat(ui, "VP pool", v.vp_pool);
                    ui.label(theme::caption(note));
                });
                if v.goals.is_empty() {
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::GAP;
                    ui.label(theme::caption("Goals"));
                    for goal in &v.goals {
                        let text = if !goal.claimed_by.is_empty() {
                            format!("{} · {}", goal.name, goal.claimed_by.join(", "))
                        } else if goal.available {
                            goal.name.clone()
                        } else {
                            format!("{} · gone", goal.name)
                        };
                        let resp = if goal.available {
                            pill(ui, &text, theme::POINTS, Some(theme::POINTS))
                        } else {
                            pill(ui, &text, theme::TEXT_MUTED, None)
                        };
                        if let Some(i) = goal_index(&goal.name) {
                            self.goal_hover(resp, i, g);
                        }
                    }
                });
            });
    }

    /// The goal's tile and explanation while `resp` is hovered.
    fn goal_hover(&mut self, resp: Response, i: usize, g: Option<&Game>) {
        if !resp.hovered() {
            return;
        }
        let key = ImageKey::Goal(i);
        let img = self.texture(&resp.ctx.clone(), key, true).map(|id| {
            let size = self.tex_size(key, true).unwrap_or(Vec2::splat(GOAL_W));
            (id, size * (GOAL_W / size.x.max(1.0)))
        });
        instant_hover_ui(resp, |ui| {
            ui.horizontal_top(|ui| {
                if let Some(img) = img {
                    ui.add(egui::Image::new(img));
                }
                ui.vertical(|ui| goal_tooltip(ui, i, g));
            });
        });
    }

    /// Draw cards in one row, overlapping them if they would not fit; returns
    /// each card's response.
    pub(super) fn card_fan(
        &mut self,
        ui: &mut Ui,
        cards: &[(usize, CardLook)],
        w: f32,
    ) -> Vec<Response> {
        let n = cards.len();
        let step = fan_step(n, w, ui.available_width() - 2.0 * EDGE);
        let width = w + step * n.saturating_sub(1) as f32 + 2.0 * EDGE;
        let (area, row) = ui.allocate_exact_size(Vec2::new(width, row_height(w)), Sense::hover());
        let origin = area.min + Vec2::new(EDGE, EDGE + LIFT);
        let size = Vec2::new(w, w * CARD_RATIO);
        cards
            .iter()
            .enumerate()
            .map(|(i, &(design, look))| {
                let rect = Rect::from_min_size(origin + Vec2::new(step * i as f32, 0.0), size);
                let visible = if i + 1 < n { step.min(w) } else { w };
                self.card(
                    ui,
                    rect,
                    row.id.with(i),
                    design,
                    CardLook { visible, ..look },
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opponents_shrink_to_fit_but_stay_legible() {
        // Plenty of room: a lone opponent's cards are as big as yours.
        assert_eq!(opponent_card_width(1, 900.0, 84.0), 84.0);
        assert!(opponent_card_width(3, 900.0, 84.0) < 84.0);
        assert!(opponent_card_width(3, 330.0, 84.0) < opponent_card_width(3, 400.0, 84.0));
        assert_eq!(opponent_card_width(5, 10.0, 84.0), 0.55 * 84.0);
    }

    #[test]
    fn cards_overlap_only_when_they_must() {
        assert_eq!(fan_step(1, 90.0, 50.0), 96.0);
        assert_eq!(fan_step(5, 90.0, 1000.0), 96.0);
        for n in [11, 15, 25] {
            let step = fan_step(n, 90.0, 1000.0);
            assert!(step < 96.0);
            assert!(step * (n - 1) as f32 + 90.0 <= 1000.1, "{n} cards fit");
        }
        // Too narrow for even one card: never negative.
        assert!(fan_step(10, 90.0, 40.0) > 0.0);
    }
}
