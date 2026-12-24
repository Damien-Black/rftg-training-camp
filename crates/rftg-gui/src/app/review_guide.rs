//! The replay viewer's guide: what every mark, color and number means, with
//! small samples drawn by the same code as the real thing.

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2};

use super::widgets::{self, Mark};
use crate::theme;

/// Room for a sample in the guide's left column.
const SAMPLE: Vec2 = Vec2::new(64.0, 52.0);

/// The guide window, while `open`.
pub(super) fn guide_window(ctx: &egui::Context, open: &mut bool) {
    let screen = ctx.content_rect();
    let at = screen.right_top() + Vec2::new(-470.0, 110.0);
    egui::Window::new("How to read the review")
        .open(open)
        .collapsible(false)
        .resizable([false, true])
        .default_pos(at)
        .default_width(440.0)
        .default_height((screen.height() - 140.0).max(300.0))
        .vscroll(true)
        .show(ctx, contents);
}

fn contents(ui: &mut Ui) {
    ui.set_max_width(440.0);
    ui.label(theme::caption(
        "Each step is one moment of the game, as you saw it. At your decisions, \
         the AI says what it would have done from your seat, knowing only what you knew.",
    ));

    heading(ui, "Your decision");
    grid(ui, "decision", |ui| {
        row_text(
            ui,
            "You chose",
            theme::YOURS,
            "What you did. Hover over it to light up those cards.",
        );
        row_text(
            ui,
            "AI would choose",
            theme::COACH,
            "What the AI would have done instead. Hover over it to light up its cards.",
        );
        row_text(
            ui,
            "✔ the AI agrees",
            theme::YOURS,
            "You made the same choice as the AI.",
        );
        row_text(
            ui,
            "✖ differs",
            theme::DANGER,
            "You chose differently. Not always a mistake: the AI can be wrong.",
        );
        row_text(
            ui,
            "Win chance",
            theme::TEXT_STRONG,
            "The AI's estimate of your chance to win, just before this choice.",
        );
        row_text(
            ui,
            "AI rates yours\nN pts lower",
            theme::DANGER,
            "Role choices only: how far below its own pick the AI rates yours. \
             Roughly the win chance you gave up.",
        );
        sample(ui, |ui| {
            widgets::pill(ui, "Develop 10%", theme::YOURS, Some(theme::YOURS));
        });
        explain(
            ui,
            "AI rating: every role the AI considered, best first. Green is yours, blue is the AI's. \
             Compare them with each other only; roles it ruled out early are rated too low.",
        );
    });

    heading(ui, "Cards");
    grid(ui, "cards", |ui| {
        card_row(
            ui,
            true,
            false,
            Some(Mark::Chosen),
            None,
            "You picked it (raised a little, like in the game).",
        );
        card_row(
            ui,
            false,
            true,
            Some(Mark::Coach),
            None,
            "The AI would have picked it.",
        );
        card_row(
            ui,
            true,
            true,
            Some(Mark::Chosen),
            None,
            "You both picked it.",
        );
        card_row(
            ui,
            false,
            false,
            Some(Mark::Choosable),
            None,
            "You could have picked it.",
        );
        card_row(
            ui,
            false,
            false,
            None,
            Some(theme::COACH),
            "Lit up because you are hovering over a choice or a name that points at it: \
             green for yours, blue for the AI's, white from the log.",
        );
        sample(ui, |ui| {
            ui.label(RichText::new("Old Earth").underline());
        });
        explain(
            ui,
            "An underlined name: hover over it to light up that card.",
        );
        sample(ui, |ui| {
            ui.label(theme::caption("Offered"));
        });
        explain(
            ui,
            "Cards offered to you that were not in your hand, such as start worlds.",
        );
        sample(ui, |ui| {
            ui.label(RichText::new("Right-click").strong());
        });
        explain(
            ui,
            "Right-click any card for what it does and strategy notes.",
        );
    });

    heading(ui, "Timeline");
    ui.label(theme::caption(
        "The strip under the buttons is the whole game. Hover over it to see a step; click or drag to go there.",
    ));
    grid(ui, "timeline", |ui| {
        tick_row(
            ui,
            theme::YOURS,
            5.0,
            "One of your decisions where you matched the AI.",
        );
        tick_row(
            ui,
            theme::DANGER,
            9.0,
            "One where you differed (taller, to stand out).",
        );
        tick_row(ui, theme::TEXT_MUTED, 5.0, "Not analyzed yet.");
        sample(ui, |ui| {
            let (rect, painter) = sample_area(ui);
            let pts = [0.7, 0.55, 0.6, 0.35, 0.3]
                .iter()
                .enumerate()
                .map(|(i, &y)| {
                    pos2(
                        rect.left() + 12.0 * i as f32 + 8.0,
                        rect.top() + rect.height() * y,
                    )
                })
                .collect();
            painter.hline(
                rect.x_range(),
                rect.center().y,
                Stroke::new(1.0_f32, theme::LINE),
            );
            painter.add(egui::Shape::line(pts, Stroke::new(1.5_f32, theme::COACH)));
        });
        explain(
            ui,
            "Your win chance by the AI's estimate. The gray line across is 50%.",
        );
        sample(ui, |ui| {
            let (rect, painter) = sample_area(ui);
            painter.vline(
                rect.center().x,
                rect.y_range(),
                Stroke::new(2.0_f32, theme::TEXT_STRONG),
            );
            painter.circle_filled(rect.center(), 3.5, theme::TEXT_STRONG);
        });
        explain(ui, "Where you are now.");
        sample(ui, |ui| {
            ui.label(theme::caption("R3"));
        });
        explain(ui, "Where a round starts.");
    });

    heading(ui, "Keys");
    grid(ui, "keys", |ui| {
        for (k, what) in [
            ("Left  Right", "Previous / next step"),
            ("Shift + Left  Right", "Five steps back / forward"),
            ("Home  End", "Start / end of the game"),
            ("D", "Next step where you differed from the AI"),
            ("Shift + D", "Previous one"),
            ("?", "Open or close this guide"),
        ] {
            ui.label(RichText::new(k).strong());
            ui.label(what);
            ui.end_row();
        }
    });
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(theme::GAP_GROUP);
    ui.label(theme::section(text));
    ui.add_space(theme::GAP);
}

fn grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .min_col_width(SAMPLE.x + 50.0)
        .spacing(Vec2::new(theme::GAP_GROUP, theme::GAP))
        .show(ui, add);
}

/// The left column of a row.
fn sample(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    add(ui);
}

/// The right column of a row, ending it.
fn explain(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(text).wrap());
    ui.end_row();
}

fn row_text(ui: &mut Ui, label: &str, color: Color32, text: &str) {
    sample(ui, |ui| {
        ui.label(RichText::new(label).color(color));
    });
    explain(ui, text);
}

fn sample_area(ui: &mut Ui) -> (Rect, egui::Painter) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(SAMPLE.x, 18.0), Sense::hover());
    (rect, ui.painter().clone())
}

/// A blank card marked as in the replay.
fn card_row(
    ui: &mut Ui,
    you: bool,
    ai: bool,
    mark: Option<Mark>,
    lit: Option<Color32>,
    text: &str,
) {
    sample(ui, |ui| {
        let (area, _) = ui.allocate_exact_size(SAMPLE, Sense::hover());
        let r = Rect::from_center_size(area.center(), Vec2::new(40.0, 44.0));
        let painter = ui.painter();
        painter.rect(
            r,
            theme::RADIUS,
            theme::RAISED,
            Stroke::new(1.0_f32, theme::LINE),
            StrokeKind::Inside,
        );
        if let Some(m) = mark {
            widgets::outline(painter, r, m);
        }
        if let Some(c) = lit {
            painter.rect(
                r,
                theme::RADIUS,
                c.gamma_multiply(0.25),
                Stroke::new(4.0_f32, c),
                StrokeKind::Inside,
            );
        }
        let mut at = r.min + Vec2::splat(3.0);
        for (on, label, color) in [(you, "You", theme::YOURS), (ai, "AI", theme::COACH)] {
            if on {
                at.y += widgets::badge(painter, at, r.width() - 2.0, label, color) + 2.0;
            }
        }
    });
    explain(ui, text);
}

fn tick_row(ui: &mut Ui, color: Color32, h: f32, text: &str) {
    sample(ui, |ui| {
        let (rect, painter) = sample_area(ui);
        for i in 0..3 {
            let x = rect.left() + 8.0 + 10.0 * i as f32;
            painter.vline(
                x,
                (rect.bottom() - h)..=rect.bottom(),
                Stroke::new(2.0_f32, color),
            );
        }
    });
    explain(ui, text);
}
