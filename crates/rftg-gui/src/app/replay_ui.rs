//! Replay mode: step through a saved game record and run the AI coach.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use eframe::egui::{self, Ui};
use rftg_core::library;

use super::widgets::{self, PlayerExtra};
use super::{CardLook, HAND_SCALE, RftgApp, card_width};
use crate::record::{Decision, GameRecord, PlayerView, Step, StepKind};
use crate::recorder::autosave_dir;
use crate::replay::{AnalysisJob, ReplayNav, spawn_analysis};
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
            self.status_bar(ctx, (s.round, &s.phase), &s.view, "", None);
            self.replay_log(ctx, &s);
            self.replay_turn(ctx, &s);
            self.replay_table(ctx, &s);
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
                    if ui.button("−5").on_hover_text("Shift+←").clicked() {
                        r.nav.step(-5);
                    }
                    if ui.button("◀ Prev").on_hover_text("←").clicked() {
                        r.nav.step(-1);
                    }
                    if ui.button("Next ▶").on_hover_text("→").clicked() {
                        r.nav.step(1);
                    }
                    if ui.button("+5").on_hover_text("Shift+→").clicked() {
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
                        .add_enabled(analyzed, egui::Button::new("⚑ Next disagreement"))
                        .on_disabled_hover_text("Analyze the game first")
                        .clicked()
                        && !r.nav.next_disagreement(&r.rec)
                    {
                        r.msg =
                            Some("No more steps where your choice differed from the AI's.".into());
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
                    if ui.button("Close replay").clicked() {
                        close = true;
                    }
                });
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

    fn replay_log(&self, ctx: &egui::Context, s: &Step) {
        widgets::side_log(ctx, "Log for this step", false, |ui| {
            if s.log.is_empty() {
                ui.weak("Nothing logged");
            }
            for l in &s.log {
                ui.label(l);
            }
        });
    }

    /// The step's decision, the AI's opinion of it, and your hand.
    fn replay_turn(&mut self, ctx: &egui::Context, s: &Step) {
        let analyzed = self.replay.as_ref().is_some_and(|r| r.analyzed());
        widgets::bottom_panel(ctx, "replay_turn", |ui| {
            match &s.decision {
                Some(d) => decision_summary(ui, d, analyzed),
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
            let you = &s.view.you;
            let hand = you.hand.as_deref().unwrap_or_default();
            self.cards(ui, hand, &[], card_width(ctx) * HAND_SCALE, you);
        });
    }

    /// Draw cards that are in `owner`'s hand or tableau.
    fn cards(
        &mut self,
        ui: &mut Ui,
        names: &[String],
        goods: &[String],
        width: f32,
        owner: &PlayerView,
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
        let mut unknown = Vec::new();
        let mut looks = Vec::new();
        let mut vps = Vec::new();
        for n in names {
            let Some(d) = design_of(&mut self.design_cache, n) else {
                unknown.push(n.as_str());
                continue;
            };
            let vp = breakdown(d, &tableau);
            let look = CardLook {
                goods: goods.contains(n) as i32,
                vp: vp.as_ref().map(|b| (b.total, b.if_played)),
                ..Default::default()
            };
            looks.push((d, look));
            vps.push(vp);
        }
        for (resp, vp) in self.card_fan(ui, &looks, width).iter().zip(vps) {
            if resp.secondary_clicked() {
                self.coach_vp = vp;
            }
        }
        if !unknown.is_empty() {
            ui.weak(format!("Unknown cards: {}", unknown.join(", ")));
        }
    }

    /// Your tableau, always visible, and the opponents' above it.
    fn replay_table(&mut self, ctx: &egui::Context, s: &Step) {
        widgets::bottom_panel(ctx, "replay_mine", |ui| {
            self.replay_player(ui, &s.view.you, card_width(ctx));
        });
        widgets::opponents_area(ctx, s.view.players.len(), |ui, w| {
            for p in &s.view.players {
                self.replay_player(ui, p, w);
            }
        });
    }

    fn replay_player(&mut self, ui: &mut Ui, p: &PlayerView, w: f32) {
        widgets::player_header(ui, p, PlayerExtra::default(), None);
        if p.tableau.is_empty() {
            ui.weak("No cards yet");
        } else {
            self.cards(ui, &p.tableau, &p.goods_on, w, p);
        }
    }
}

/// What you were asked and chose, and what the AI makes of it.
fn decision_summary(ui: &mut Ui, d: &Decision, analyzed: bool) {
    ui.label(theme::title(format!("{} — {}", d.kind, d.prompt)));
    ui.label(theme::caption(format!(
        "Options: {}",
        d.options.join(" · ")
    )));
    if !d.shown.is_empty() {
        ui.label(theme::caption(format!("Shown: {}", d.shown.join(", "))));
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = theme::GAP_GROUP;
        widgets::stat_colored(ui, "You chose", &d.you_chose, theme::YOURS);
        match (&d.ai_would_choose, d.agree) {
            (Some(_), Some(true)) => {
                ui.colored_label(theme::YOURS, "✔ the AI agrees");
            }
            (Some(ai), Some(false)) => {
                widgets::stat_colored(ui, "AI would choose", ai, theme::COACH);
                ui.colored_label(theme::DANGER, "✖ differs");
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
}
