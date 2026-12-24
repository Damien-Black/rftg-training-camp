//! The design system's tokens: colors named by what they mean, text sizes and
//! spacing. Drawing code takes colors from here instead of writing its own;
//! the shared pieces built from them are in [`crate::app`]'s `widgets`.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, RichText, Stroke, TextStyle,
};
use rftg_core::consts::*;

// Surfaces, from back to front.
/// The table behind everything.
pub const BG: Color32 = Color32::from_rgb(17, 20, 28);
/// Areas that belong to you or report on the game: hand, tableau, log.
pub const PANEL: Color32 = Color32::from_rgb(25, 29, 40);
/// Pop-ups, chips and buttons.
pub const RAISED: Color32 = Color32::from_rgb(40, 46, 62);
pub const RAISED_HOVER: Color32 = Color32::from_rgb(54, 62, 84);
pub const LINE: Color32 = Color32::from_rgb(48, 55, 74);

// Text.
pub const TEXT: Color32 = Color32::from_rgb(208, 214, 226);
/// Names, values and headings.
pub const TEXT_STRONG: Color32 = Color32::from_rgb(246, 248, 252);
/// Captions and anything unavailable.
pub const TEXT_MUTED: Color32 = Color32::from_rgb(142, 151, 172);

// Meanings. Each color has one.
/// The one button that moves the game on.
pub const PRIMARY: Color32 = Color32::from_rgb(44, 98, 214);
/// Victory points and goals.
pub const POINTS: Color32 = Color32::from_rgb(230, 200, 90);
/// Yours: what you picked, or a card you hold.
pub const YOURS: Color32 = Color32::from_rgb(92, 214, 122);
/// The coach (AI): its advice and the cards it points at.
pub const COACH: Color32 = Color32::from_rgb(96, 200, 255);
/// You may pick this.
pub const CHOOSABLE: Color32 = Color32::from_rgb(226, 232, 244);
/// Losing something: discards, takeovers, disagreements, errors.
pub const DANGER: Color32 = Color32::from_rgb(255, 112, 112);
pub const PRESTIGE: Color32 = Color32::from_rgb(200, 145, 255);
/// A card pointed at from its name in plain text, such as the log.
pub const FOCUS: Color32 = TEXT_STRONG;

// Text sizes.
pub const SIZE_TITLE: f32 = 18.0;
pub const SIZE_SECTION: f32 = 15.5;
pub const SIZE_BODY: f32 = 13.5;
pub const SIZE_SMALL: f32 = 11.5;

// Spacing.
pub const GAP: f32 = 6.0;
/// Between groups of related things.
pub const GAP_GROUP: f32 = 14.0;
pub const RADIUS: CornerRadius = CornerRadius::same(5);

/// The screen's or a pop-up's main line.
pub fn title(s: impl Into<String>) -> RichText {
    RichText::new(s).size(SIZE_TITLE).color(TEXT_STRONG)
}

/// A heading inside a panel.
pub fn section(s: impl Into<String>) -> RichText {
    RichText::new(s).size(SIZE_SECTION).color(TEXT_STRONG)
}

/// Supporting text that may be skipped.
pub fn caption(s: impl Into<String>) -> RichText {
    RichText::new(s).size(SIZE_SMALL).color(TEXT_MUTED)
}

/// Color of a kind of good, as printed on the cards.
pub fn good_color(good_type: i32) -> Color32 {
    match good_type {
        GOOD_NOVELTY => Color32::from_rgb(90, 180, 235),
        GOOD_RARE => Color32::from_rgb(205, 145, 85),
        GOOD_GENE => Color32::from_rgb(120, 205, 100),
        GOOD_ALIEN => Color32::from_rgb(240, 220, 70),
        _ => Color32::from_rgb(200, 205, 215),
    }
}

/// Background of a panel, with its inner margin.
pub fn panel(fill: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .inner_margin(Margin::symmetric(12, 6))
}

/// Make egui's own widgets follow the tokens. The app is always dark: its
/// colors are chosen for a dark table, whatever the system theme.
pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        let font = |size| FontId::new(size, FontFamily::Proportional);
        s.text_styles.insert(TextStyle::Body, font(SIZE_BODY));
        s.text_styles.insert(TextStyle::Button, font(SIZE_BODY));
        s.text_styles.insert(TextStyle::Small, font(SIZE_SMALL));
        s.text_styles.insert(TextStyle::Heading, font(SIZE_TITLE));
        s.spacing.item_spacing = egui::vec2(8.0, 4.0);
        s.spacing.button_padding = egui::vec2(9.0, 4.0);

        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0_f32, LINE);
        v.faint_bg_color = RAISED;
        v.extreme_bg_color = BG;
        v.hyperlink_color = COACH;
        v.error_fg_color = DANGER;
        v.weak_text_color = Some(TEXT_MUTED);
        v.selection.bg_fill = Color32::from_rgb(38, 92, 58);
        v.selection.stroke = Stroke::new(1.0_f32, TEXT_STRONG);
        let w = &mut v.widgets;
        w.noninteractive.fg_stroke.color = TEXT;
        w.noninteractive.bg_stroke.color = LINE;
        w.inactive.fg_stroke.color = TEXT;
        w.inactive.weak_bg_fill = RAISED;
        w.inactive.bg_fill = RAISED;
        w.hovered.fg_stroke.color = TEXT_STRONG;
        w.hovered.weak_bg_fill = RAISED_HOVER;
        w.hovered.bg_fill = RAISED_HOVER;
        w.active.fg_stroke.color = TEXT_STRONG;
        w.active.weak_bg_fill = RAISED_HOVER;
        w.active.bg_fill = RAISED_HOVER;
        w.open.fg_stroke.color = TEXT_STRONG;
        w.open.weak_bg_fill = RAISED;
        w.open.bg_fill = RAISED;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast ratio.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let lum = |c: Color32| {
            let ch = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
        };
        let (a, b) = (lum(a) + 0.05, lum(b) + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn text_is_readable_on_every_surface() {
        for bg in [BG, PANEL, RAISED] {
            for fg in [
                TEXT,
                TEXT_STRONG,
                TEXT_MUTED,
                POINTS,
                YOURS,
                COACH,
                DANGER,
                PRESTIGE,
            ] {
                let c = contrast(fg, bg);
                assert!(c >= 4.5, "{fg:?} on {bg:?}: {c:.1}");
            }
        }
        assert!(contrast(TEXT_STRONG, PRIMARY) >= 4.5);
    }
}
