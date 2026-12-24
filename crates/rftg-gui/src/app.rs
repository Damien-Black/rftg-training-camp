//! The egui application: new-game dialog, table view and decision panel.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align, Color32, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, Vec2,
};
use rftg_core::consts::*;
use rftg_core::game::{EXP_INFO, GOOD_PRINTABLE, Game};
use rftg_core::library;

mod coach_ui;
mod replay_ui;
mod review_guide;
mod widgets;

use crate::GuiOptions;
use crate::actions::{action_image, action_info};
use crate::control::{AiPool, GameHandle, GameSetup, ToUi, spawn_game};
use crate::decision::{DecisionRequest, Selection, Widget};
use crate::describe::TextPart;
use crate::images::{ImageBundle, ImageKey};
use crate::labels::ACTION_LABEL;
use crate::record::{GameRecord, View, phase_name, view_of};
use crate::recorder::{Recorder, autosave, autosave_dir, default_file_name};
use crate::theme;
use widgets::{Mark, PlayerExtra};

/// Width of a card in your tableau when the window is `CARD_WINDOW_H` high.
const CARD_W: f32 = 84.0;
const CARD_WINDOW_H: f32 = 900.0;
/// Card size in your hand, relative to your tableau.
const HAND_SCALE: f32 = 1.15;
const CARD_RATIO: f32 = 520.0 / 372.0;
const ZOOM_W: f32 = 300.0;

/// Card width for the window's height, so that the table fits on screen.
fn card_width(ctx: &egui::Context) -> f32 {
    let h = ctx.content_rect().height();
    (CARD_W * h / CARD_WINDOW_H).clamp(56.0, 120.0)
}

/// State of the "New game" dialog.
struct NewGameDialog {
    setup: GameSetup,
    custom_seed: bool,
    seed_text: String,
}

/// Visual state of a drawn card.
#[derive(Clone, Copy, Default)]
struct CardLook {
    eligible: bool,
    selected: bool,
    red: bool,
    goods: i32,
    /// Width not covered by the next card.
    visible: f32,
    /// Current value of a "?" VP card, and whether that is "if played now".
    vp: Option<(i32, bool)>,
    /// Pointed out from elsewhere (its name is hovered), in this color.
    highlight: Option<Color32>,
    /// Replay: you picked it at this step.
    you_picked: bool,
    /// The AI would pick it (replay, or live after "Coach Me").
    ai_picked: bool,
}

pub struct RftgApp {
    opts: GuiOptions,
    images: Option<ImageBundle>,
    /// Shown in the menu bar when there are no card images.
    image_note: &'static str,
    textures: HashMap<(ImageKey, bool), Option<TextureHandle>>,
    pool: AiPool,
    handle: Option<GameHandle>,
    game: Option<Game>,
    log: Vec<(String, String)>,
    request: Option<DecisionRequest>,
    sel: Selection,
    legal: Option<(Selection, bool)>,
    over: bool,
    error: Option<String>,
    dialog: Option<NewGameDialog>,
    last_setup: GameSetup,
    games_started: u32,
    /// Record of the current (or last) live game.
    live_rec: Option<Arc<Mutex<Recorder>>>,
    /// The live game was already autosaved.
    autosaved: bool,
    /// Where the live game was autosaved, if that worked.
    autosave_path: Option<PathBuf>,
    /// Last export/autosave message.
    notice: Option<String>,
    /// Saved game open in the replay viewer.
    replay: Option<replay_ui::ReplayState>,
    /// Card design index by name (replay viewer).
    design_cache: HashMap<String, Option<usize>>,
    /// Card shown in the coach modal (right-click on a card).
    coach_card: Option<usize>,
    /// Action card shown in the coach modal (right-click on an action).
    coach_action: Option<i32>,
    /// Itemized value of the right-clicked card, when it has "?" VP.
    coach_vp: Option<crate::vp::VpBreakdown>,
    recommendation_rx: Option<Receiver<Result<Vec<TextPart>, String>>>,
    recommendation: Option<Vec<TextPart>>,
    /// Card whose name is hovered in the recommendation (deck index).
    highlight: Option<i32>,
    /// `highlight` changed this frame: scroll the card into view.
    highlight_new: bool,
}

fn time_seed() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(1)
}

impl RftgApp {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: GuiOptions) -> Self {
        theme::apply(&cc.egui_ctx);
        let (images, image_note) = match ImageBundle::load(opts.images.as_deref()) {
            Some((b, _)) => (Some(b), ""),
            None => (None, "images.data not found: showing text cards"),
        };
        let last_setup = opts.setup.clone().unwrap_or_default();
        let mut app = RftgApp {
            opts,
            images,
            image_note,
            textures: HashMap::new(),
            pool: Arc::new(Mutex::new(Vec::new())),
            handle: None,
            game: None,
            log: Vec::new(),
            request: None,
            sel: Selection::default(),
            legal: None,
            over: false,
            error: None,
            dialog: None,
            last_setup,
            games_started: 0,
            live_rec: None,
            autosaved: false,
            autosave_path: None,
            notice: None,
            replay: None,
            design_cache: HashMap::new(),
            coach_card: None,
            coach_action: None,
            coach_vp: None,
            recommendation_rx: None,
            recommendation: None,
            highlight: None,
            highlight_new: false,
        };
        // A replay file opens the viewer; a preset setup starts a game right
        // away; otherwise ask.
        if let Some(path) = app.opts.replay.clone() {
            match GameRecord::load(&path) {
                Ok(rec) => app.replay = Some(replay_ui::ReplayState::new(rec, Some(path))),
                Err(e) => app.notice = Some(format!("Could not open: {e:#}")),
            }
            return app;
        }
        match app.opts.setup.clone() {
            Some(setup) => app.start_game(&cc.egui_ctx, setup),
            None => app.open_dialog(),
        }
        app
    }

    fn open_dialog(&mut self) {
        self.dialog = Some(NewGameDialog {
            setup: self.last_setup.clone(),
            custom_seed: false,
            seed_text: String::new(),
        });
    }

    fn start_game(&mut self, ctx: &egui::Context, mut setup: GameSetup) {
        self.autosave_live();
        self.replay = None;
        self.handle = None; // disconnects (and so aborts) any running game
        self.games_started += 1;
        self.last_setup = setup.clone();
        if setup.seed == 0 {
            setup.seed = time_seed().wrapping_add(self.games_started);
        }
        self.game = None;
        self.log.clear();
        self.request = None;
        self.recommendation_rx = None;
        self.recommendation = None;
        self.sel = Selection::default();
        self.legal = None;
        self.over = false;
        self.error = None;
        let ctx2 = ctx.clone();
        let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(move || ctx2.request_repaint());
        self.log.push((
            format!("Starting game (seed {}).\n", setup.seed),
            String::new(),
        ));
        match spawn_game(setup, self.opts.net_dirs.clone(), self.pool.clone(), notify) {
            Ok(h) => {
                self.live_rec = Some(h.recorder.clone());
                self.autosaved = false;
                self.autosave_path = None;
                self.handle = Some(h);
            }
            Err(e) => self.error = Some(format!("Could not start game thread: {e}")),
        }
    }

    fn poll(&mut self) {
        let Some(h) = &self.handle else { return };
        let mut disconnected = false;
        let mut finished = false;
        loop {
            match h.rx.try_recv() {
                Ok(ToUi::Snapshot(g)) => self.game = Some(*g),
                Ok(ToUi::Log(m, t)) => self.log.push((m, t)),
                Ok(ToUi::Decision(r)) => {
                    self.game = Some(r.game.clone());
                    self.sel = r.initial.clone();
                    self.legal = None;
                    self.request = Some(*r);
                    self.recommendation_rx = None;
                    self.recommendation = None;
                }
                Ok(ToUi::GameOver(g)) => {
                    self.game = Some(*g);
                    self.over = true;
                    finished = true;
                }
                Ok(ToUi::Error(e)) => self.error = Some(e),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if disconnected && !self.over && self.error.is_none() {
            self.error = Some("The game thread stopped unexpectedly.".into());
        }
        if disconnected {
            self.handle = None;
        }
        if finished {
            self.autosave_live();
        }
    }

    /// The live game's record so far, if any decision was made.
    fn live_record(&self) -> Option<GameRecord> {
        let r = self.live_rec.as_ref()?.lock().ok()?;
        (r.decisions() > 0).then(|| r.record())
    }

    fn poll_recommendation(&mut self) {
        let Some(rx) = &self.recommendation_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.recommendation = Some(match result {
                    Ok(mut parts) => {
                        parts.insert(0, TextPart::plain("AI recommends: "));
                        parts
                    }
                    Err(error) => vec![TextPart::plain(format!(
                        "Could not get recommendation: {error}"
                    ))],
                });
                self.recommendation_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.recommendation = Some(vec![TextPart::plain("Could not get recommendation.")]);
                self.recommendation_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    /// Whether the shown recommendation names something matching `pred`.
    fn recommends(&self, pred: impl Fn(&TextPart) -> bool) -> bool {
        self.recommendation.iter().flatten().any(pred)
    }

    fn request_recommendation(&mut self) {
        let Some(req) = self.request.clone() else {
            return;
        };
        if self.recommendation_rx.is_some() {
            return;
        }
        let dirs = self.opts.net_dirs.clone();
        let (tx, rx) = channel();
        self.recommendation = None;
        self.recommendation_rx = Some(rx);
        let _ = std::thread::Builder::new()
            .name("rftg-coach".into())
            .stack_size(crate::control::AI_STACK)
            .spawn(move || {
                let result = crate::analyze::recommend(&req, &dirs).map_err(|e| format!("{e:#}"));
                let _ = tx.send(result);
            });
    }

    /// Save the live game to the autosave folder (once per game).
    fn autosave_live(&mut self) {
        if self.autosaved {
            return;
        }
        let Some(rec) = self.live_record() else {
            return;
        };
        self.autosaved = true;
        self.notice = Some(match autosave(&rec) {
            Ok(p) => {
                let msg = format!("Game saved to {}", p.display());
                self.autosave_path = Some(p);
                msg
            }
            Err(e) => format!("Autosave failed: {e:#}"),
        });
    }

    /// The record that Export writes.
    fn export_record(&self) -> Option<GameRecord> {
        match &self.replay {
            Some(r) => Some(r.rec.clone()),
            None => self.live_record(),
        }
    }

    fn export(&mut self) {
        let Some(rec) = self.export_record() else {
            return;
        };
        let _ = std::fs::create_dir_all(autosave_dir());
        let Some(path) = rfd::FileDialog::new()
            .set_title("Export game log")
            .set_directory(autosave_dir())
            .set_file_name(default_file_name(rec.setup.seed))
            .add_filter("Game log (JSON)", &["json"])
            .save_file()
        else {
            return;
        };
        self.notice = Some(match rec.save(&path) {
            Ok(()) => format!("Exported to {}", path.display()),
            Err(e) => format!("Export failed: {e:#}"),
        });
    }

    fn texture(
        &mut self,
        ctx: &egui::Context,
        key: ImageKey,
        full: bool,
    ) -> Option<egui::TextureId> {
        if let Some(t) = self.textures.get(&(key, full)) {
            return t.as_ref().map(|t| t.id());
        }
        let img = self
            .images
            .as_ref()
            .and_then(|b| b.decode(key, if full { None } else { Some(186) }));
        let tex = img.map(|(w, h, px)| {
            let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
            ctx.load_texture(format!("{key:?}{full}"), ci, TextureOptions::LINEAR)
        });
        let id = tex.as_ref().map(|t| t.id());
        self.textures.insert((key, full), tex);
        id
    }

    fn tex_size(&self, key: ImageKey, full: bool) -> Option<Vec2> {
        let t = self.textures.get(&(key, full))?.as_ref()?;
        let [w, h] = t.size();
        Some(Vec2::new(w as f32, h as f32))
    }

    /// Draw a card at `rect`; returns the click response.
    fn card(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        id: egui::Id,
        design: usize,
        look: CardLook,
    ) -> egui::Response {
        let w = rect.width();
        // Every card senses clicks: right-click opens the coach modal. Left
        // clicks only count on eligible cards (see `card_row`).
        let resp = ui.interact(rect, id, Sense::click());
        if resp.secondary_clicked() {
            self.coach_card = Some(design);
            self.coach_action = None;
            self.coach_vp = None;
        }
        let ctx = ui.ctx().clone();
        let tex = self.texture(&ctx, ImageKey::Card(design), false);
        let painter = ui.painter().clone();
        let d = &library().designs[design];
        let lift = if look.selected { -widgets::LIFT } else { 0.0 };
        let r = rect.translate(Vec2::new(0.0, lift));
        match tex {
            Some(id) => {
                painter.image(
                    id,
                    r,
                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            None => {
                let kind = if d.type_ == TYPE_WORLD {
                    theme::good_color(d.good_type)
                } else {
                    theme::PRESTIGE
                };
                let fill = theme::BG.lerp_to_gamma(kind, 0.3);
                painter.rect(
                    r,
                    theme::RADIUS,
                    fill,
                    Stroke::new(1.0_f32, theme::BG),
                    StrokeKind::Inside,
                );
                let mut text = format!("{}\n", d.name);
                if d.type_ == TYPE_WORLD {
                    if d.flags & FLAG_MILITARY != 0 {
                        text.push_str(&format!("Military {}\n", d.cost));
                    } else {
                        text.push_str(&format!("Cost {}\n", d.cost));
                    }
                    if d.good_type > 0 {
                        text.push_str(&format!(
                            "{}{}\n",
                            GOOD_PRINTABLE[d.good_type as usize],
                            if d.flags & FLAG_WINDFALL != 0 {
                                " (windfall)"
                            } else {
                                ""
                            }
                        ));
                    }
                } else {
                    text.push_str(&format!("Dev cost {}\n", d.cost));
                }
                text.push_str(&format!("{} VP", d.vp));
                let galley = painter.layout(
                    text,
                    FontId::proportional((w / 8.0).clamp(8.0, 12.0)),
                    theme::TEXT_STRONG,
                    r.width() - 6.0,
                );
                painter.galley(r.min + Vec2::new(3.0, 3.0), galley, theme::TEXT_STRONG);
            }
        }
        if look.goods > 0 {
            // In the part that the next card leaves visible.
            let c = egui::pos2(r.min.x + look.visible / 2.0, r.min.y + r.height() * 0.6);
            let size = Vec2::new((w * 0.5).min(look.visible - 4.0), w * 0.24);
            let gr = Rect::from_center_size(c, size);
            painter.rect(
                gr,
                theme::RADIUS,
                theme::good_color(d.good_type),
                Stroke::new(1.5_f32, theme::BG),
                StrokeKind::Outside,
            );
            let label = if look.goods > 1 {
                format!("good ×{}", look.goods)
            } else {
                "good".into()
            };
            painter.with_clip_rect(gr.intersect(ui.clip_rect())).text(
                gr.center(),
                egui::Align2::CENTER_CENTER,
                label,
                FontId::proportional((w / 7.0).clamp(9.0, 13.0)),
                theme::BG,
            );
        }
        if look.selected {
            let mark = if look.red { Mark::Losing } else { Mark::Chosen };
            widgets::outline(&painter, r, mark);
        } else if look.ai_picked {
            widgets::outline(&painter, r, Mark::Coach);
        } else if look.eligible {
            widgets::outline(&painter, r, Mark::Choosable);
        }
        if let Some(color) = look.highlight {
            // Inside the card, so that the selection outline stays visible.
            painter.rect(
                r,
                theme::RADIUS,
                color.gamma_multiply(0.25),
                Stroke::new(6.0_f32, color),
                StrokeKind::Inside,
            );
        }
        let badges = [
            (look.you_picked, "You", theme::YOURS),
            (look.ai_picked, "AI", theme::COACH),
        ];
        let mut at = r.min + Vec2::splat(4.0);
        for (_, text, color) in badges.into_iter().filter(|b| b.0) {
            at.y += widgets::badge(&painter, at, look.visible - 8.0, text, color) + 2.0;
        }
        let full = self.texture(&ctx, ImageKey::Card(design), true);
        let resp = resp.on_hover_ui(|ui| {
            if let Some(id) = full {
                ui.add(egui::Image::new((
                    id,
                    Vec2::new(ZOOM_W, ZOOM_W * CARD_RATIO),
                )));
            } else {
                card_text(ui, design);
            }
            if let Some((vp, if_played)) = look.vp {
                let when = if if_played { "if played now" } else { "now" };
                ui.label(theme::section(format!("Worth {vp} VP {when}")).color(theme::POINTS));
                ui.weak("Right-click for the breakdown");
            }
        });
        // Replay cards are only outlined: they cannot be picked.
        if look.eligible && self.replay.is_none() {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        }
    }

    /// Draw a list of cards in a row; returns the clicked card.
    fn card_row(&mut self, ui: &mut Ui, cards: &[i32], width: f32) -> Option<i32> {
        let mut clicked = None;
        let game = self.game.clone();
        let Some(g) = game.as_ref() else { return None };
        let me = Self::human_seat(g);
        // "?" VP cards: value for the owner of a tableau card, else for you.
        let vp_of = |c: i32| {
            let card = &g.deck[c as usize];
            if !crate::vp::has_bonus(card.d as usize) {
                return None;
            }
            let who = if card.where_ as i32 == WHERE_ACTIVE {
                card.owner as i32
            } else {
                me
            };
            crate::vp::breakdown(card.d as usize, &crate::vp::Tableau::from_game(g, who))
        };
        let vps: Vec<_> = cards.iter().map(|&c| vp_of(c)).collect();
        let looks: Vec<(usize, CardLook)> = cards
            .iter()
            .zip(&vps)
            .map(|(&c, vp)| {
                let card = &g.deck[c as usize];
                let (eligible, red) = match self.request.as_ref().and_then(|r| r.eligible_for(c)) {
                    Some(e) => (true, e.red),
                    None => (false, false),
                };
                let look = CardLook {
                    eligible,
                    selected: self.sel.cards.contains(&c),
                    red,
                    goods: if card.where_ as i32 == WHERE_ACTIVE {
                        card.num_goods as i32
                    } else {
                        0
                    },
                    vp: vp.as_ref().map(|b| (b.total, b.if_played)),
                    ai_picked: self.recommends(|p| p.card == Some(c)),
                    highlight: (self.highlight == Some(c)).then_some(theme::COACH),
                    ..Default::default()
                };
                (card.d as usize, look)
            })
            .collect();
        let resps = self.card_fan(ui, &looks, width);
        for (((resp, &c), (_, look)), vp) in resps.iter().zip(cards).zip(&looks).zip(vps) {
            // Only the opponents' area scrolls.
            let card = &g.deck[c as usize];
            let scrolls = card.where_ as i32 == WHERE_ACTIVE && card.owner as i32 != me;
            if look.highlight.is_some() && self.highlight_new && scrolls {
                resp.scroll_to_me(None);
            }
            if resp.secondary_clicked() {
                self.coach_vp = vp;
            }
            if resp.clicked() && look.eligible {
                clicked = Some(c);
            }
        }
        clicked
    }

    fn click_card(&mut self, c: i32) {
        if let Some(r) = &self.request {
            r.click(&mut self.sel, c);
        }
    }

    fn is_legal(&mut self) -> bool {
        let Some(r) = &self.request else { return false };
        if let Some((s, ok)) = &self.legal
            && *s == self.sel
        {
            return *ok;
        }
        let ok = r.is_legal(&self.sel);
        self.legal = Some((self.sel.clone(), ok));
        ok
    }

    fn submit(&mut self) {
        let Some(r) = self.request.take() else { return };
        self.recommendation_rx = None;
        self.recommendation = None;
        let ans = r.answer(&self.sel);
        if let Some(h) = &self.handle
            && h.tx.send(ans).is_err()
        {
            self.error = Some("The game thread is gone.".into());
        }
        self.sel = Selection::default();
        self.legal = None;
    }

    fn human_seat(g: &Game) -> i32 {
        (0..g.num_players)
            .find(|&i| g.p[i as usize].ai == 0)
            .unwrap_or(0)
    }

    fn menu(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("Game", |ui| {
                    if ui.button("New game…").clicked() {
                        self.open_dialog();
                        ui.close();
                    }
                    let can_export = self.export_record().is_some();
                    if ui
                        .add_enabled(can_export, egui::Button::new("Export game log…"))
                        .clicked()
                    {
                        ui.close();
                        self.export();
                    }
                    if ui.button("Open game log…").clicked() {
                        ui.close();
                        self.open_replay();
                    }
                    if self.replay.is_some() && ui.button("Close replay").clicked() {
                        ui.close();
                        self.replay = None;
                    }
                    ui.separator();
                    if ui.button("Quit").clicked() {
                        ui.close();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.weak(self.image_note);
                });
            });
        });
    }

    fn dialog(&mut self, ctx: &egui::Context) {
        let Some(dlg) = self.dialog.as_mut() else {
            return;
        };
        let mut start = false;
        let mut cancel = false;
        egui::Window::new("New game")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let s = &mut dlg.setup;
                ui.horizontal(|ui| {
                    ui.label("Player name:");
                    ui.text_edit_singleline(&mut s.name);
                });
                let camp = s.campaign.map(|c| &library().campaigns[c]);
                ui.add_enabled_ui(camp.is_none(), |ui| {
                    ui.columns(2, |cols| {
                        cols[0].label(theme::section("Expansion level"));
                        let mut exps: Vec<usize> = (0..EXP_INFO.len()).collect();
                        exps.sort_by_key(|&i| EXP_INFO[i].display_order);
                        for i in exps {
                            cols[0].radio_value(&mut s.expansion, i as i32, EXP_INFO[i].name);
                        }
                        cols[1].label(theme::section("Number of players"));
                        let max = EXP_INFO[s.expansion as usize].max_players;
                        s.players = s.players.clamp(2, max);
                        for n in 2..=max {
                            cols[1].radio_value(&mut s.players, n, format!("{n} players"));
                        }
                    });
                    ui.separator();
                    ui.label(theme::section("Game options"));
                    let info = &EXP_INFO[s.expansion as usize];
                    if s.players != 2 {
                        s.advanced = false;
                    }
                    ui.add_enabled(
                        s.players == 2,
                        egui::Checkbox::new(&mut s.advanced, "Two-player advanced"),
                    );
                    ui.checkbox(&mut s.promo, "Include promo cards");
                    ui.add_enabled(
                        info.has_goals,
                        egui::Checkbox::new(&mut s.disable_goals, "Disable goals"),
                    );
                    ui.add_enabled(
                        info.has_takeovers,
                        egui::Checkbox::new(&mut s.disable_takeovers, "Disable takeovers"),
                    );
                });
                ui.separator();
                ui.label(theme::section("Campaign"));
                let label = camp
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "None".into());
                egui::ComboBox::from_id_salt("campaign")
                    .selected_text(label)
                    .width(300.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.campaign, None, "None");
                        for (i, c) in library().campaigns.iter().enumerate() {
                            let sep = c.name.starts_with("===") || c.name.starts_with("---");
                            ui.add_enabled_ui(!sep, |ui| {
                                ui.selectable_value(&mut s.campaign, Some(i), &c.name);
                            });
                        }
                    });
                if let Some(c) = s.campaign.map(|c| &library().campaigns[c]) {
                    ui.label(RichText::new(&c.desc).small());
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.checkbox(&mut dlg.custom_seed, "Custom seed");
                    ui.add_enabled(
                        dlg.custom_seed,
                        egui::TextEdit::singleline(&mut dlg.seed_text).desired_width(100.0),
                    );
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add(widgets::primary_button("Start game")).clicked() {
                        start = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if start {
            let mut setup = dlg.setup.clone();
            setup.seed = if dlg.custom_seed {
                dlg.seed_text.trim().parse().unwrap_or(0)
            } else {
                0
            };
            self.dialog = None;
            let mut remembered = setup.clone();
            remembered.seed = 0;
            self.start_game(ctx, setup);
            self.last_setup = remembered;
        } else if cancel {
            self.dialog = None;
        }
    }

    fn log_panel(&mut self, ctx: &egui::Context) {
        widgets::side_log(ctx, "Game log", true, |ui| {
            for (m, tag) in &self.log {
                let rt = RichText::new(m.trim_end());
                let rt = match tag.as_str() {
                    FORMAT_EM | FORMAT_PHASE => rt.strong(),
                    FORMAT_TAKEOVER => rt.color(theme::DANGER),
                    FORMAT_GOAL => rt.color(theme::POINTS),
                    FORMAT_PRESTIGE => rt.color(theme::PRESTIGE),
                    FORMAT_VERBOSE | FORMAT_DRAW | FORMAT_DISCARD => rt.weak(),
                    _ => rt,
                };
                ui.label(rt);
            }
        });
    }

    /// Everything about your current decision, from the top: messages and
    /// advice, what you can choose from, the prompt with its buttons, and your
    /// hand. The prompt keeps its place on screen whatever is above it.
    fn turn_panel(&mut self, ctx: &egui::Context) {
        let legal = self.is_legal();
        let mut done = false;
        let mut review = false;
        widgets::bottom_panel(ctx, "turn", |ui| {
            if let Some(e) = &self.error {
                ui.colored_label(theme::DANGER, format!("Error: {e}"));
            }
            if let Some(n) = &self.notice {
                ui.weak(n);
            }
            self.recommendation_line(ui);
            self.decision_widgets(ui);
            let prompt = match (&self.request, &self.game) {
                (Some(r), _) => r.prompt.clone(),
                _ if self.over => "Game over".into(),
                (None, Some(_)) if self.handle.is_some() => "Waiting for opponents…".into(),
                _ => "Choose “New game…” in the Game menu to start.".into(),
            };
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    ui.add(egui::Label::new(theme::title(prompt)).wrap());
                },
                // Laid out from the right edge.
                |ui| {
                    if self.request.is_some() {
                        done = ui
                            .add_enabled(legal, widgets::primary_button("Done"))
                            .on_hover_text("Enter")
                            .clicked();
                        let busy = self.recommendation_rx.is_some();
                        let label = if busy { "Thinking…" } else { "Coach Me" };
                        let coach = egui::Button::new(label).min_size(Vec2::new(84.0, 28.0));
                        if ui.add_enabled(!busy, coach).clicked() {
                            self.request_recommendation();
                        }
                        if !legal {
                            ui.label(theme::caption("Select a legal choice"));
                        }
                    } else if self.over {
                        let can = self.live_record().is_some();
                        review = ui
                            .add_enabled(can, widgets::primary_button("Review game"))
                            .on_hover_text("Open this game in the replay viewer and analyze it")
                            .clicked();
                    } else if self.handle.is_some() {
                        ui.spinner();
                    }
                },
            );
            self.hand_area(ui);
        });
        if done {
            self.submit();
        }
        if review {
            self.review_live_game(ctx);
        }
        if self.request.is_some()
            && ctx.input(|i| i.key_pressed(egui::Key::Enter))
            && self.is_legal()
        {
            self.submit();
        }
    }

    /// The AI's recommendation; hovering a card name highlights that card.
    /// Drawn before the cards, so the highlight shows in the same frame.
    fn recommendation_line(&mut self, ui: &mut Ui) {
        let before = self.highlight.take();
        if let Some(parts) = &self.recommendation {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for p in parts {
                    let text = RichText::new(&p.text).color(theme::COACH);
                    if p.card.is_none() {
                        ui.label(text);
                    } else if ui.label(text.underline()).hovered() {
                        self.highlight = p.card;
                    }
                }
            });
        }
        self.highlight_new = self.highlight.is_some() && self.highlight != before;
    }

    fn decision_widgets(&mut self, ui: &mut Ui) {
        let Some(r) = self.request.clone() else {
            return;
        };
        match &r.widget {
            Widget::Actions {
                buttons,
                previous,
                prestige_toggle,
                ..
            } => {
                let mut click = None;
                let mut prest = false;
                let w = card_width(ui.ctx()) * 0.85;
                ui.horizontal_wrapped(|ui| {
                    for &a in buttons {
                        let chosen = self.sel.actions.contains(&a);
                        let fixed = *previous >= 0 && previous & ACT_MASK == a;
                        let mut label = ACTION_LABEL[a as usize].to_string();
                        if self.sel.prestige == a {
                            label = format!("★ {label}");
                        }
                        let key = ImageKey::Action(action_image(a));
                        let ctx = ui.ctx().clone();
                        let tex = self.texture(&ctx, key, false);
                        let full = self.texture(&ctx, key, true);
                        let boosted = self.sel.prestige == a;
                        let ai_pick = self.recommends(|p| p.action == Some(a));
                        ui.vertical(|ui| {
                            let resp = if let Some(id) = tex {
                                let img = egui::Image::new((id, Vec2::new(w, w * CARD_RATIO)));
                                ui.add_enabled(
                                    !fixed,
                                    egui::Button::image(img).selected(chosen || fixed),
                                )
                            } else {
                                ui.add_enabled(
                                    !fixed,
                                    egui::Button::new(&label).selected(chosen || fixed),
                                )
                            };
                            if chosen || fixed {
                                widgets::outline(ui.painter(), resp.rect.shrink(3.0), Mark::Chosen);
                            } else if ai_pick {
                                widgets::outline(ui.painter(), resp.rect.shrink(3.0), Mark::Coach);
                            }
                            if ai_pick {
                                let at = resp.rect.min + Vec2::splat(7.0);
                                let max_w = resp.rect.width() - 14.0;
                                widgets::badge(ui.painter(), at, max_w, "AI", theme::COACH);
                            }
                            let name = theme::caption(&label);
                            ui.label(if chosen || fixed { name.strong() } else { name });
                            if resp.clicked() {
                                click = Some(a);
                            }
                            // An action that is already fixed is disabled and
                            // senses nothing, so cover it with its own sensor.
                            let resp = if fixed {
                                ui.interact(resp.rect, resp.id.with("info"), Sense::click())
                            } else {
                                resp
                            };
                            if resp.secondary_clicked() {
                                self.coach_action = Some(a);
                                self.coach_card = None;
                            }
                            resp.on_hover_ui(|ui| action_tooltip(ui, a, full, boosted));
                        });
                    }
                    if *prestige_toggle {
                        ui.add_space(10.0);
                        if ui
                            .add(
                                egui::Button::new("Prestige boost")
                                    .selected(self.sel.prestige >= 0),
                            )
                            .on_hover_text("Use your prestige action on one of the chosen actions")
                            .clicked()
                        {
                            prest = true;
                        }
                    }
                });
                if let Some(a) = click {
                    r.click_action(&mut self.sel, a);
                }
                if prest {
                    r.click_prestige(&mut self.sel);
                }
            }
            Widget::Options { labels } => {
                ui.horizontal_wrapped(|ui| {
                    for (i, l) in labels.iter().enumerate() {
                        ui.radio_value(&mut self.sel.option, i, l);
                    }
                });
            }
            Widget::Number => {
                ui.horizontal(|ui| {
                    ui.label("Number (1-7):");
                    ui.add(egui::DragValue::new(&mut self.sel.number).range(1..=7));
                });
            }
            Widget::Cards => {}
        }
        // Cards offered that are not in the hand or tableau, and cards shown.
        let extra: Vec<i32> = r
            .eligible
            .iter()
            .filter(|e| e.extra)
            .map(|e| e.card)
            .collect();
        if !extra.is_empty() || !r.shown.is_empty() {
            ui.horizontal(|ui| {
                ui.label(theme::caption("Choices"));
                let mut all = extra.clone();
                all.extend(r.shown.iter().copied());
                if let Some(c) = self.card_row(ui, &all, card_width(ui.ctx())) {
                    self.click_card(c);
                }
            });
        }
    }

    fn hand_area(&mut self, ui: &mut Ui) {
        let Some(g) = self.game.clone() else { return };
        let me = Self::human_seat(&g);
        let mut hand: Vec<i32> = (0..g.deck_size)
            .filter(|&i| {
                let c = &g.deck[i as usize];
                c.owner as i32 == me && c.where_ as i32 == WHERE_HAND
            })
            .collect();
        hand.sort_by_key(|&i| {
            let d = g.d(i);
            (
                if d.type_ == TYPE_WORLD { 0 } else { 1 },
                d.cost,
                d.name.clone(),
            )
        });
        // Exclude cards already shown in the choices strip.
        if let Some(r) = &self.request {
            hand.retain(|&c| !r.eligible.iter().any(|e| e.card == c && e.extra));
        }
        let w = card_width(ui.ctx()) * HAND_SCALE;
        if let Some(c) = self.card_row(ui, &hand, w) {
            self.click_card(c);
        }
    }

    /// The live game: status, log, your turn, your tableau, the opponents.
    fn play_ui(&mut self, ctx: &egui::Context) {
        let game = self.game.clone();
        let view = game.as_ref().map(|g| view_of(g, Self::human_seat(g)));
        if let (Some(g), Some(v)) = (&game, &view) {
            let mut note = EXP_INFO[g.expanded as usize].name.to_string();
            if g.advanced != 0 {
                note.push_str(", advanced");
            }
            if let Some(c) = g.campaign() {
                note.push_str(&format!(" · Campaign: {}", c.name));
            }
            self.status_bar(ctx, (g.round, &phase_name(g)), v, &note, Some(g));
        }
        self.log_panel(ctx);
        self.turn_panel(ctx);
        let (Some(g), Some(v)) = (game, view) else {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.centered_and_justified(|ui| ui.heading("Race for the Galaxy"));
            });
            return;
        };
        let me = Self::human_seat(&g);
        widgets::bottom_panel(ctx, "mine", |ui| {
            self.player_area(ui, &g, &v, me, card_width(ctx));
        });
        widgets::opponents_area(ctx, v.players.len(), |ui, w| {
            // In seat order after us.
            for k in 1..g.num_players {
                self.player_area(ui, &g, &v, (me + k) % g.num_players, w);
            }
        });
    }

    /// One player's numbers and tableau.
    fn player_area(&mut self, ui: &mut Ui, g: &Game, v: &View, who: i32, w: f32) {
        let k = (who - Self::human_seat(g)).rem_euclid(g.num_players) as usize;
        let view = if k == 0 { &v.you } else { &v.players[k - 1] };
        let p = &g.p[who as usize];
        let extra = PlayerExtra {
            winner: self.over && p.winner != 0,
            prestige_used: p.prestige_action_used != 0,
        };
        widgets::player_header(ui, view, extra, Some(g));
        let mut table: Vec<i32> = (0..g.deck_size)
            .filter(|&i| {
                let c = &g.deck[i as usize];
                c.owner as i32 == who && c.where_ as i32 == WHERE_ACTIVE
            })
            .collect();
        table.sort_by_key(|&i| g.deck[i as usize].order);
        if table.is_empty() {
            ui.weak("No cards yet");
        } else if let Some(c) = self.card_row(ui, &table, w) {
            self.click_card(c);
        }
    }
}

/// Hover preview of an action card: the picture and your bonus in words.
fn action_tooltip(ui: &mut Ui, a: i32, image: Option<egui::TextureId>, boosted: bool) {
    let Some(info) = action_info(a) else { return };
    ui.set_max_width(ZOOM_W);
    match image {
        Some(id) => {
            ui.add(egui::Image::new((
                id,
                Vec2::new(ZOOM_W, ZOOM_W * CARD_RATIO),
            )));
        }
        None => {
            ui.strong(info.title);
        }
    }
    for l in info.bonus {
        ui.label(*l);
    }
    if boosted {
        ui.label(
            RichText::new("★ Prestige boost")
                .strong()
                .color(theme::PRESTIGE),
        );
        for l in info.boost {
            ui.label(*l);
        }
    }
    ui.weak("Right-click for details");
}

/// Text description of a card (tooltip fallback when there are no images).
fn card_text(ui: &mut Ui, design: usize) {
    let d = &library().designs[design];
    ui.strong(&d.name);
    let kind = if d.type_ == TYPE_WORLD {
        "World"
    } else {
        "Development"
    };
    ui.label(format!("{kind} — cost {} — {} VP", d.cost, d.vp));
    if d.type_ == TYPE_WORLD {
        if d.flags & FLAG_MILITARY != 0 {
            ui.label("Military world");
        }
        if d.good_type > 0 {
            ui.label(format!(
                "Good: {}{}",
                GOOD_PRINTABLE[d.good_type as usize],
                if d.flags & FLAG_WINDFALL != 0 {
                    " (windfall)"
                } else {
                    ""
                }
            ));
        }
    }
    for b in &d.bonuses {
        ui.label(format!("Bonus: {} ({} VP)", b.name, b.point));
    }
}

impl eframe::App for RftgApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        self.poll_recommendation();
        self.poll_analysis();
        self.menu(ctx);
        if self.replay.is_some() {
            self.replay_ui(ctx);
        } else {
            self.play_ui(ctx);
        }
        self.dialog(ctx);
        self.coach_ui(ctx);
        if self.handle.is_some() && self.request.is_none() && !self.over {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        if self.recommendation_rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.autosave_live();
    }
}
