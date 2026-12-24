//! Replay mode: step through a saved game record and run the AI coach.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2};
use rftg_core::library;

use super::widgets::{self, PlayerExtra};
use super::{CardLook, HAND_SCALE, RftgApp, card_width};
use crate::record::{Decision, GameRecord, PlayerView, Step, StepKind};
use crate::recorder::autosave_dir;
use crate::replay::{AnalysisJob, ReplayNav, spawn_analysis};
use crate::review::{self, Picks, Seg};
use crate::theme;
use crate::vp::{Tableau, breakdown};
use rftg_core::consts::GOOD_ANY;

/// A record open in the viewer.
pub(super) struct ReplayState {
    pub path: Option<PathBuf>,
    pub rec: GameRecord,
    pub nav: ReplayNav,
    pub job: Option<AnalysisJob>,
    pub msg: Option<String>,
    /// Cards pointed at last frame.
    hover: Option<Hover>,
    /// The guide to the screen is open.
    guide: bool,
}

/// Cards pointed at by hovering a choice or a card's name.
#[derive(Clone, Debug, PartialEq)]
struct Hover {
    cards: Vec<String>,
    color: Color32,
}

/// What the cards on screen show about the current step.
struct Marks {
    picks: Picks,
    hover: Option<Hover>,
    /// `hover` last frame.
    before: Option<Hover>,
}

impl Marks {
    /// The pointed-at cards changed this frame: scroll them into view.
    fn hover_new(&self) -> bool {
        self.hover.is_some() && self.hover != self.before
    }

    fn point(&mut self, h: Option<Hover>) {
        if h.is_some() {
            self.hover = h;
        }
    }
}

impl ReplayState {
    pub fn new(rec: GameRecord, path: Option<PathBuf>) -> ReplayState {
        let nav = ReplayNav::new(rec.steps.len());
        ReplayState {
            path,
            rec,
            nav,
            job: None,
            msg: None,
            hover: None,
            guide: false,
        }
    }

    fn analyzed(&self) -> bool {
        self.rec.analysis.is_some()
    }
}

/// Design index by card name.
pub(super) fn design_of(cache: &mut HashMap<String, Option<usize>>, name: &str) -> Option<usize> {
    *cache
        .entry(name.to_string())
        .or_insert_with(|| library().designs.iter().position(|d| d.name == name))
}

fn pct(x: f64) -> String {
    format!("{:.0}%", x * 100.0)
}

impl RftgApp {
    pub(super) fn open_replay(&mut self) {
        let _ = std::fs::create_dir_all(autosave_dir());
        let Some(path) = rfd::FileDialog::new()
            .set_title("Open game log")
            .set_directory(autosave_dir())
            .add_filter("Game log (JSON)", &["json"])
            .pick_file()
        else {
            return;
        };
        match GameRecord::load(&path) {
            Ok(rec) => {
                self.replay = Some(ReplayState::new(rec, Some(path)));
                self.notice = None;
            }
            Err(e) => self.notice = Some(format!("Could not open: {e:#}")),
        }
    }

    /// Open the finished live game in the viewer and analyze it. Uses the
    /// autosaved file when there is one, so the analysis is saved with it and
    /// a game already analyzed is not analyzed again.
    pub(super) fn review_live_game(&mut self, ctx: &egui::Context) {
        self.autosave_live();
        let path = self.autosave_path.clone();
        let saved = path.as_ref().and_then(|p| GameRecord::load(p).ok());
        let Some(rec) = saved.or_else(|| self.live_record()) else {
            return;
        };
        let state = ReplayState::new(rec, path);
        let analyzed = state.analyzed();
        self.replay = Some(state);
        if !analyzed {
            self.start_analysis(ctx);
        }
    }

    /// Pick up a finished analysis.
    pub(super) fn poll_analysis(&mut self) {
        let Some(r) = self.replay.as_mut() else {
            return;
        };
        let Some(job) = r.job.as_mut() else { return };
        if !job.finished() {
            return;
        }
        let res = job.take();
        r.job = None;
        match res {
            Some(Ok(out)) => {
                r.rec = out;
                let info = r.rec.analysis.as_ref();
                let mut msg = info
                    .map(|i| {
                        format!(
                            "Analyzed {} decisions: you matched the AI on {}{}.",
                            i.decisions,
                            i.agreed,
                            if i.partial { " (unfinished game)" } else { "" }
                        )
                    })
                    .unwrap_or_default();
                if let Some(p) = &r.path {
                    match r.rec.save(p) {
                        Ok(()) => msg.push_str(&format!(" Saved to {}.", p.display())),
                        Err(e) => msg.push_str(&format!(" Could not save: {e:#}")),
                    }
                }
                r.msg = Some(msg);
            }
            Some(Err(e)) => r.msg = Some(format!("Analysis failed: {e:#}")),
            None => {}
        }
    }

    fn start_analysis(&mut self, ctx: &egui::Context) {
        let dirs = self.opts.net_dirs.clone();
        let Some(r) = self.replay.as_mut() else {
            return;
        };
        let ctx2 = ctx.clone();
        match spawn_analysis(
            r.rec.clone(),
            dirs,
            std::sync::Arc::new(move || ctx2.request_repaint()),
        ) {
            Ok(j) => {
                r.job = Some(j);
                r.msg = None;
            }
            Err(e) => r.msg = Some(format!("Could not start analysis: {e}")),
        }
    }

    pub(super) fn replay_ui(&mut self, ctx: &egui::Context) {
        self.replay_keys(ctx);
        self.replay_nav(ctx);
        if let Some(s) = self.current_step() {
            let names = review::visible_names(&s);
            let before = self.replay.as_mut().and_then(|r| r.hover.take());
            let mut marks = Marks {
                picks: review::picks(&s),
                hover: None,
                before,
            };
            self.status_bar(ctx, (s.round, &s.phase), &s.view, "", None);
            // Drawn before the cards, so that what they point at shows in
            // the same frame.
            marks.point(replay_log(ctx, &s, &names));
            self.replay_turn(ctx, &s, &names, &mut marks);
            self.replay_table(ctx, &s, &marks);
            if let Some(r) = self.replay.as_mut() {
                r.hover = marks.hover;
            }
        }
        if let Some(r) = self.replay.as_mut() {
            super::review_guide::guide_window(ctx, &mut r.guide);
        }
        if self.replay.as_ref().is_some_and(|r| r.job.is_some()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    fn replay_keys(&mut self, ctx: &egui::Context) {
        let Some(r) = self.replay.as_mut() else {
            return;
        };
        if ctx.wants_keyboard_input() {
            return;
        }
        ctx.input(|i| {
            let big = i.modifiers.shift;
            if i.key_pressed(egui::Key::ArrowRight) {
                r.nav.step(if big { 5 } else { 1 });
            }
            if i.key_pressed(egui::Key::ArrowLeft) {
                r.nav.step(if big { -5 } else { -1 });
            }
            if i.key_pressed(egui::Key::Home) {
                r.nav.start();
            }
            if i.key_pressed(egui::Key::End) {
                r.nav.end();
            }
            if i.key_pressed(egui::Key::Questionmark) || (big && i.key_pressed(egui::Key::Slash)) {
                r.guide = !r.guide;
            }
            if i.key_pressed(egui::Key::D) {
                let found = if big {
                    r.nav.prev_disagreement(&r.rec)
                } else {
                    r.nav.next_disagreement(&r.rec)
                };
                if !found {
                    r.msg = Some(no_disagreement(big).into());
                }
            }
        });
    }

    fn replay_nav(&mut self, ctx: &egui::Context) {
        let mut analyze = false;
        let mut close = false;
        let notice = self.notice.clone();
        let Some(r) = self.replay.as_mut() else {
            return;
        };
        egui::TopBottomPanel::top("replay_nav")
            .frame(theme::panel(theme::BG))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("⏮ Start").on_hover_text("Home").clicked() {
                        r.nav.start();
                    }
                    if ui
                        .button("−5")
                        .on_hover_text("Shift + Left arrow")
                        .clicked()
                    {
                        r.nav.step(-5);
                    }
                    if ui.button("◀ Prev").on_hover_text("Left arrow").clicked() {
                        r.nav.step(-1);
                    }
                    if ui.button("Next ▶").on_hover_text("Right arrow").clicked() {
                        r.nav.step(1);
                    }
                    if ui
                        .button("+5")
                        .on_hover_text("Shift + Right arrow")
                        .clicked()
                    {
                        r.nav.step(5);
                    }
                    if ui.button("End ⏭").on_hover_text("End").clicked() {
                        r.nav.end();
                    }
                    ui.label(theme::section(format!(
                        "Step {} / {}",
                        r.nav.idx + 1,
                        r.nav.len
                    )));
                    ui.separator();
                    let analyzed = r.analyzed();
                    if ui
                        .add_enabled(analyzed, egui::Button::new("◀ ⚑"))
                        .on_hover_text("Previous disagreement (Shift+D)")
                        .on_disabled_hover_text("Analyze the game first")
                        .clicked()
                        && !r.nav.prev_disagreement(&r.rec)
                    {
                        r.msg = Some(no_disagreement(true).into());
                    }
                    if ui
                        .add_enabled(analyzed, egui::Button::new("⚑ Next disagreement"))
                        .on_hover_text("D")
                        .on_disabled_hover_text("Analyze the game first")
                        .clicked()
                        && !r.nav.next_disagreement(&r.rec)
                    {
                        r.msg = Some(no_disagreement(false).into());
                    }
                    ui.separator();
                    match &r.job {
                        Some(job) => {
                            let done = job.progress.done.load(Ordering::Relaxed);
                            let total = job.progress.total.load(Ordering::Relaxed).max(1);
                            ui.add(
                                egui::ProgressBar::new(done as f32 / total as f32)
                                    .desired_width(160.0)
                                    .text(format!("Analyzing {done}/{total}")),
                            );
                            if ui.button("Cancel").clicked() {
                                job.progress.cancel.store(true, Ordering::Relaxed);
                            }
                        }
                        None => {
                            let label = if analyzed {
                                "Re-analyze"
                            } else {
                                "Analyze game"
                            };
                            if ui.button(label).clicked() {
                                analyze = true;
                            }
                        }
                    }
                    if ui
                        .selectable_label(r.guide, "? Guide")
                        .on_hover_text("What everything on this screen means (?)")
                        .clicked()
                    {
                        r.guide = !r.guide;
                    }
                    if ui.button("Close replay").clicked() {
                        close = true;
                    }
                });
                if let Some(i) = timeline(ui, &r.rec, r.nav.idx) {
                    r.nav.jump(i);
                }
                if let Some(m) = &r.msg {
                    ui.weak(m);
                }
                if let Some(n) = &notice {
                    ui.weak(n);
                }
            });
        if analyze {
            self.start_analysis(ctx);
        }
        if close {
            self.replay = None;
        }
    }

    fn current_step(&self) -> Option<Step> {
        let r = self.replay.as_ref()?;
        r.rec.steps.get(r.nav.idx).cloned()
    }

    /// The step's decision, the AI's opinion of it, and your hand.
    fn replay_turn(&mut self, ctx: &egui::Context, s: &Step, names: &[String], marks: &mut Marks) {
        let analyzed = self.replay.as_ref().is_some_and(|r| r.analyzed());
        widgets::bottom_panel(ctx, "replay_turn", |ui| {
            let you = &s.view.you;
            let hand = you.hand.as_deref().unwrap_or_default();
            match &s.decision {
                Some(d) => {
                    marks.point(decision_summary(ui, d, analyzed, names));
                    let extra: Vec<String> = review::extra_cards(d)
                        .into_iter()
                        .filter(|c| !hand.contains(c))
                        .collect();
                    if !extra.is_empty() {
                        ui.horizontal(|ui| {
                            let what = if d.shown.is_empty() {
                                "Offered"
                            } else {
                                "Shown"
                            };
                            ui.label(theme::caption(what));
                            self.cards(ui, &extra, &[], card_width(ctx), you, marks, false);
                        });
                    }
                }
                None => {
                    let t = match s.kind {
                        StepKind::Start => "Game start".to_string(),
                        StepKind::Phase => format!("{} phase begins", s.phase),
                        StepKind::End => "Game over".to_string(),
                        StepKind::Decision => String::new(),
                    };
                    ui.label(theme::title(t));
                }
            }
            self.cards(
                ui,
                hand,
                &[],
                card_width(ctx) * HAND_SCALE,
                you,
                marks,
                false,
            );
        });
    }

    /// Draw cards that are in `owner`'s hand or tableau, marked as `marks`
    /// says. `scrolls`: they are in the opponents' scrolling area.
    #[allow(clippy::too_many_arguments)]
    fn cards(
        &mut self,
        ui: &mut Ui,
        names: &[String],
        goods: &[String],
        width: f32,
        owner: &PlayerView,
        marks: &Marks,
        scrolls: bool,
    ) {
        let tableau = Tableau {
            designs: owner
                .tableau
                .iter()
                .filter_map(|n| design_of(&mut self.design_cache, n))
                .collect(),
            vp_chips: owner.vp_chips,
            military: owner.military,
            prestige: owner.prestige.unwrap_or(0),
            // Not recorded: Oort Cloud counts as no kind.
            oort_kind: GOOD_ANY,
        };
        // A choice naming one of two copies marks only one.
        let mut you = marks.picks.you.clone();
        let mut ai = marks.picks.ai.clone();
        let take = |v: &mut Vec<String>, n: &String| match v.iter().position(|x| x == n) {
            Some(i) => {
                v.remove(i);
                true
            }
            None => false,
        };
        let mut unknown = Vec::new();
        let mut looks = Vec::new();
        let mut vps = Vec::new();
        for n in names {
            let Some(d) = design_of(&mut self.design_cache, n) else {
                unknown.push(n.as_str());
                continue;
            };
            let vp = breakdown(d, &tableau);
            let mine = take(&mut you, n);
            let look = CardLook {
                goods: goods.contains(n) as i32,
                vp: vp.as_ref().map(|b| (b.total, b.if_played)),
                selected: mine,
                you_picked: mine,
                ai_picked: take(&mut ai, n),
                eligible: marks.picks.choosable.contains(n),
                highlight: marks
                    .hover
                    .as_ref()
                    .filter(|h| h.cards.contains(n))
                    .map(|h| h.color),
                ..Default::default()
            };
            looks.push((d, look));
            vps.push(vp);
        }
        let resps = self.card_fan(ui, &looks, width);
        for ((resp, (_, look)), vp) in resps.iter().zip(&looks).zip(vps) {
            if scrolls && look.highlight.is_some() && marks.hover_new() {
                resp.scroll_to_me(None);
            }
            if resp.secondary_clicked() {
                self.coach_vp = vp;
            }
        }
        if !unknown.is_empty() {
            ui.weak(format!("Unknown cards: {}", unknown.join(", ")));
        }
    }

    /// Your tableau, always visible, and the opponents' above it.
    fn replay_table(&mut self, ctx: &egui::Context, s: &Step, marks: &Marks) {
        widgets::bottom_panel(ctx, "replay_mine", |ui| {
            self.replay_player(ui, &s.view.you, card_width(ctx), marks, false);
        });
        widgets::opponents_area(ctx, s.view.players.len(), |ui, w| {
            for p in &s.view.players {
                self.replay_player(ui, p, w, marks, true);
            }
        });
    }

    fn replay_player(&mut self, ui: &mut Ui, p: &PlayerView, w: f32, marks: &Marks, scrolls: bool) {
        widgets::player_header(ui, p, PlayerExtra::default(), None);
        if p.tableau.is_empty() {
            ui.weak("No cards yet");
        } else {
            self.cards(ui, &p.tableau, &p.goods_on, w, p, marks, scrolls);
        }
    }
}

fn no_disagreement(back: bool) -> &'static str {
    if back {
        "No earlier steps where your choice differed from the AI's."
    } else {
        "No more steps where your choice differed from the AI's."
    }
}

/// The step's log; hovering a card's name points at the card.
fn replay_log(ctx: &egui::Context, s: &Step, names: &[String]) -> Option<Hover> {
    let mut hover = None;
    widgets::side_log(ctx, "Log for this step", false, |ui| {
        if s.log.is_empty() {
            ui.weak("Nothing logged");
        }
        for l in &s.log {
            let segs = review::split_names(l, names);
            let (_, card) = linked(ui, &segs, |t| RichText::new(t).color(theme::TEXT));
            if let Some(c) = card {
                hover = Some(Hover {
                    cards: vec![c],
                    color: theme::FOCUS,
                });
            }
        }
    });
    hover
}

/// Text whose card names are underlined; returns whether any of it is
/// hovered, and the hovered card's name.
fn linked(ui: &mut Ui, segs: &[Seg], style: impl Fn(&str) -> RichText) -> (bool, Option<String>) {
    let mut any = false;
    let mut card = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for s in segs {
            let t = style(&s.text);
            let t = if s.card.is_some() { t.underline() } else { t };
            if ui.label(t).hovered() {
                any = true;
                card = s.card.clone();
            }
        }
    });
    (any, card)
}

/// "caption value" for a choice; while it is hovered, points at the cards it
/// names (just one if its name is hovered) in `color`.
fn choice(
    ui: &mut Ui,
    caption: &str,
    value: &str,
    names: &[String],
    color: Color32,
) -> Option<Hover> {
    let segs = review::split_names(value, names);
    let mut caption_hovered = false;
    let (any, card) = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            caption_hovered = ui.label(theme::caption(format!("{caption} "))).hovered();
            linked(ui, &segs, |t| {
                RichText::new(t).size(theme::SIZE_SECTION).color(color)
            })
        })
        .inner;
    let cards = match card {
        Some(c) => vec![c],
        None if any || caption_hovered => review::cards_in(&segs),
        None => Vec::new(),
    };
    (!cards.is_empty()).then_some(Hover { cards, color })
}

/// Text whose card names point at their card while hovered.
fn plain_linked(
    ui: &mut Ui,
    text: &str,
    names: &[String],
    style: impl Fn(&str) -> RichText,
) -> Option<Hover> {
    let segs = review::split_names(text, names);
    linked(ui, &segs, style).1.map(|c| Hover {
        cards: vec![c],
        color: theme::FOCUS,
    })
}

/// A strip across the window: one tick per decision (green where you matched
/// the AI, red where you did not), the AI's estimate of your win chance as a
/// line, and rounds. Returns the step clicked or dragged to.
fn timeline(ui: &mut Ui, rec: &GameRecord, idx: usize) -> Option<usize> {
    const H: f32 = 60.0;
    let n = rec.steps.len();
    if n < 2 {
        return None;
    }
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), H), Sense::click_and_drag());
    let points = review::decision_points(rec);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, theme::RADIUS, theme::PANEL);
    let inner = rect.shrink2(Vec2::new(8.0, 4.0));
    let x_of = |i: usize| inner.left() + inner.width() * (i as f32 + 0.5) / n as f32;
    let step_at = |x: f32| {
        (((x - inner.left()) / inner.width() * n as f32)
            .floor()
            .max(0.0) as usize)
            .min(n - 1)
    };
    let plot = Rect::from_min_max(
        pos2(inner.left(), inner.top() + 13.0),
        pos2(inner.right(), inner.bottom() - 10.0),
    );
    let y_of = |p: f64| plot.bottom() - plot.height() * p.clamp(0.0, 1.0) as f32;

    // Rounds.
    let mut last_label = f32::NEG_INFINITY;
    for (i, r) in review::round_starts(rec) {
        let x = x_of(i) - inner.width() / n as f32 / 2.0;
        painter.vline(x, rect.y_range(), Stroke::new(1.0_f32, theme::LINE));
        if x - last_label > 22.0 {
            painter.text(
                pos2(x + 3.0, inner.top()),
                egui::Align2::LEFT_TOP,
                format!("R{r}"),
                egui::FontId::proportional(theme::SIZE_SMALL - 1.0),
                theme::TEXT_MUTED,
            );
            last_label = x;
        }
    }
    // Win chance, with 50% for reference.
    let line: Vec<_> = points
        .iter()
        .filter_map(|p| p.win_prob.map(|w| pos2(x_of(p.step), y_of(w))))
        .collect();
    if line.len() > 1 {
        painter.hline(plot.x_range(), y_of(0.5), Stroke::new(1.0_f32, theme::LINE));
        painter.add(egui::Shape::line(line, Stroke::new(1.5_f32, theme::COACH)));
    }
    // Decisions.
    for p in &points {
        let (color, h) = match p.agree {
            Some(true) => (theme::YOURS, 5.0),
            Some(false) => (theme::DANGER, 9.0),
            None => (theme::TEXT_MUTED, 5.0),
        };
        let x = x_of(p.step);
        painter.vline(
            x,
            (inner.bottom() - h)..=inner.bottom(),
            Stroke::new(2.0_f32, color),
        );
    }
    // Where you are.
    let x = x_of(idx);
    painter.vline(x, rect.y_range(), Stroke::new(2.0_f32, theme::TEXT_STRONG));
    if let Some(w) = points
        .iter()
        .find(|p| p.step == idx)
        .and_then(|p| p.win_prob)
    {
        painter.circle_filled(pos2(x, y_of(w)), 3.5, theme::TEXT_STRONG);
    }

    // The nearest decision if close, else the step under the pointer.
    let target = |x: f32| {
        let near = points
            .iter()
            .map(|p| (p.step, (x_of(p.step) - x).abs()))
            .filter(|&(_, d)| d <= 6.0)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        near.map_or_else(|| step_at(x), |(i, _)| i)
    };
    let hovered = resp.hover_pos().map(|p| target(p.x));
    if let Some(i) = hovered {
        painter.vline(x_of(i), rect.y_range(), Stroke::new(1.0_f32, theme::TEXT_MUTED));
    }
    let jump = if resp.clicked() || resp.dragged() {
        resp.interact_pointer_pos().map(|p| target(p.x))
    } else {
        None
    };
    if let Some(i) = hovered {
        // At once, without egui's delay: the strip is for scrubbing.
        egui::Tooltip::for_widget(&resp)
            .at_pointer()
            .show(|ui| step_tooltip(ui, &rec.steps[i]));
    }
    jump
}

fn step_tooltip(ui: &mut Ui, s: &Step) {
    ui.label(theme::caption(format!(
        "Step {} · round {} · {}",
        s.i + 1,
        s.round,
        s.phase
    )));
    let Some(d) = &s.decision else {
        ui.label(match s.kind {
            StepKind::Start => "Game start",
            StepKind::End => "Game over",
            _ => "Phase begins",
        });
        return;
    };
    ui.strong(&d.kind);
    ui.colored_label(theme::YOURS, format!("You: {}", d.you_chose));
    match (&d.ai_would_choose, d.agree) {
        (Some(_), Some(true)) => {
            ui.colored_label(theme::YOURS, "✔ the AI agrees");
        }
        (Some(ai), _) => {
            ui.colored_label(theme::COACH, format!("AI: {ai}"));
        }
        _ => {}
    }
    if let Some(w) = d.win_prob {
        ui.label(format!("Win chance before: {}", pct(w)));
    }
    ui.weak("Click to go there");
}

/// What you were asked and chose, and what the AI makes of it. Returns the
/// cards pointed at by hovering.
fn decision_summary(ui: &mut Ui, d: &Decision, analyzed: bool, names: &[String]) -> Option<Hover> {
    let mut hover = None;
    let mut point = |h: Option<Hover>| {
        if h.is_some() {
            hover = h;
        }
    };
    let title = format!("{} — {}", d.kind, d.prompt);
    point(plain_linked(ui, &title, names, |t| theme::title(t)));
    let options = format!("Options: {}", d.options.join(" · "));
    point(plain_linked(ui, &options, names, |t| theme::caption(t)));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = theme::GAP_GROUP;
        point(choice(ui, "You chose", &d.you_chose, names, theme::YOURS));
        match (&d.ai_would_choose, d.agree) {
            (Some(_), Some(true)) => {
                ui.colored_label(theme::YOURS, "✔ the AI agrees");
            }
            (Some(ai), Some(false)) => {
                point(choice(ui, "AI would choose", ai, names, theme::COACH));
                ui.colored_label(theme::DANGER, "✖ differs");
                if let Some(gap) = review::role_gap(d) {
                    widgets::stat_colored(
                        ui,
                        "AI rates yours",
                        format!("{gap:.0} pts lower"),
                        theme::DANGER,
                    )
                    .on_hover_text(
                        "How much lower the AI rates your role choice than its own: \
                             roughly the difference in win chance",
                    );
                }
            }
            _ if analyzed => {
                ui.weak("Not analyzed: the game ended here");
            }
            _ => {
                ui.weak("Not analyzed yet — use “Analyze game” above.");
            }
        }
        if let Some(w) = d.win_prob {
            widgets::stat(ui, "Win chance before this choice", pct(w))
                .on_hover_text("The AI's estimate");
        }
    });
    if let Some(scores) = &d.option_scores {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::GAP;
            ui.label(theme::caption("AI rating"));
            for o in scores {
                let yours = o.option == d.you_chose;
                let ais = Some(&o.option) == d.ai_would_choose.as_ref();
                let (color, note) = match (yours, ais) {
                    (true, true) => (Some(theme::YOURS), "Your pick and the AI's"),
                    (true, false) => (Some(theme::YOURS), "Your pick"),
                    (false, true) => (Some(theme::COACH), "The AI's pick"),
                    (false, false) => (None, "How highly the AI rates this role"),
                };
                let text = format!("{} {}", o.option, pct(o.score));
                widgets::pill(ui, &text, color.unwrap_or(theme::TEXT), color).on_hover_text(note);
            }
        });
    }
    hover
}
