//! Running a game on a worker thread: the engine is synchronous and asks
//! for decisions deep inside its call stack, so the game runs on its own
//! thread and the human's decisions travel over channels.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use rftg_ai::{Ai, NetConfig};
use rftg_core::Control;
use rftg_core::consts::*;
use rftg_core::engine::*;
use rftg_core::game::{EXP_INFO, Game, Name};
use rftg_core::init::{apply_campaign, init_game};

use crate::decision::{Answer, DecisionRequest};
use crate::recorder::Recorder;

/// Stack size of the game thread (the AI's look-ahead recursion needs it).
pub const AI_STACK: usize = 256 << 20;

/// Player names used by the C GUI.
pub const PLAYER_NAMES: [&str; 6] = ["Blue", "Red", "Green", "Yellow", "Cyan", "Purple"];

/// Parameters of a new game (the C "New game" dialog).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GameSetup {
    pub name: String,
    pub players: i32,
    pub expansion: i32,
    pub advanced: bool,
    pub disable_goals: bool,
    pub disable_takeovers: bool,
    pub promo: bool,
    /// Index into `library().campaigns`.
    pub campaign: Option<usize>,
    /// Random seed (the GUI replaces 0 with a time-based seed).
    pub seed: u32,
}

impl Default for GameSetup {
    fn default() -> Self {
        GameSetup {
            name: "Player".into(),
            players: 2,
            expansion: 0,
            advanced: false,
            disable_goals: false,
            disable_takeovers: false,
            promo: false,
            campaign: None,
            seed: 1,
        }
    }
}

impl GameSetup {
    /// Build the game (C `apply_options` + `reset_gui` + `init_game`), with
    /// seat 0 human and every other seat AI.
    pub fn make_game(&self) -> Game {
        let exp = self.expansion.clamp(0, MAX_EXPANSION - 1);
        let players = self.players.clamp(2, EXP_INFO[exp as usize].max_players);
        let mut g = Game::new(players, exp, self.advanced, self.seed);
        g.promo = self.promo as i32;
        g.goal_disabled = self.disable_goals as i32;
        g.takeover_disabled = self.disable_takeovers as i32;
        g.camp = self
            .campaign
            .filter(|&c| c < rftg_core::library().campaigns.len());
        apply_campaign(&mut g);
        if g.num_players > 2 {
            g.advanced = 0;
        }
        for i in 0..rftg_core::game::NP {
            g.names[i] = Name::new(PLAYER_NAMES[i]);
            g.p[i].ai = (i != 0) as i32;
        }
        if !self.name.trim().is_empty() {
            g.names[0] = Name::new(self.name.trim());
            g.human_name = Some(g.names[0]);
        }
        g.session_id = -1;
        init_game(&mut g);
        for i in 0..g.num_players as usize {
            g.p[i].choice_size = 0;
            g.p[i].choice_pos = 0;
            g.p[i].choice_unread_pos = 0;
        }
        g
    }
}

/// Messages from the game thread to the UI.
#[derive(Debug)]
pub enum ToUi {
    /// Current game state (sent whenever something visible may have changed).
    Snapshot(Box<Game>),
    /// A log line with its format tag (`FORMAT_*` or "").
    Log(String, String),
    /// The human must decide.
    Decision(Box<DecisionRequest>),
    /// The game is over; final state.
    GameOver(Box<Game>),
    /// The game thread failed.
    Error(String),
}

/// Who answers the human's decisions.
pub trait Human {
    /// Answer a request; `None` aborts the game.
    fn decide(&mut self, req: DecisionRequest) -> Option<Answer>;
}

/// Human seat backed by channels to the UI thread.
pub struct ChannelHuman {
    pub tx: Sender<ToUi>,
    pub rx: Receiver<Answer>,
    pub notify: Arc<dyn Fn() + Send + Sync>,
}

impl Human for ChannelHuman {
    fn decide(&mut self, req: DecisionRequest) -> Option<Answer> {
        self.tx.send(ToUi::Decision(Box::new(req))).ok()?;
        (self.notify)();
        self.rx.recv().ok()
    }
}

/// The controller for a mixed human/AI game.
pub struct GuiControl<H: Human> {
    pub ai: Ai,
    pub human: H,
    /// Event sink (None in headless use).
    pub tx: Option<Sender<ToUi>>,
    pub notify: Arc<dyn Fn() + Send + Sync>,
    /// Current seat of the human (changes when players are rotated).
    pub human_seat: i32,
    pub num_players: i32,
    /// Number of rotations seen.
    pub rotations: i32,
    /// Set when the UI went away: the game unwinds as an aborted game.
    pub cancelled: bool,
    /// Number of human decisions answered.
    pub decisions: usize,
    /// The game record being built (shared with the UI).
    pub recorder: Arc<Mutex<Recorder>>,
}

impl<H: Human> GuiControl<H> {
    pub fn new(
        ai: Ai,
        human: H,
        tx: Option<Sender<ToUi>>,
        notify: Arc<dyn Fn() + Send + Sync>,
        g: &Game,
        setup: GameSetup,
    ) -> Self {
        let human_seat = (0..g.num_players)
            .find(|&i| g.p[i as usize].ai == 0)
            .unwrap_or(0);
        GuiControl {
            ai,
            human,
            tx,
            notify,
            human_seat,
            num_players: g.num_players,
            rotations: 0,
            cancelled: false,
            decisions: 0,
            recorder: Arc::new(Mutex::new(Recorder::new(setup, g))),
        }
    }

    fn send(&mut self, m: ToUi) {
        if let Some(tx) = &self.tx {
            if tx.send(m).is_err() {
                self.cancelled = true;
            } else {
                (self.notify)();
            }
        }
    }

    fn rec(&self) -> std::sync::MutexGuard<'_, Recorder> {
        self.recorder.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn snapshot(&mut self, g: &Game) {
        if self.tx.is_some() {
            self.send(ToUi::Snapshot(Box::new(g.clone())));
        }
    }
}

impl<H: Human> Control for GuiControl<H> {
    fn notify_rotation(&mut self, g: &mut Game, who: i32) {
        if who == 0 {
            self.rotations += 1;
            self.rec().on_rotation();
            self.human_seat = (self.human_seat - 1).rem_euclid(g.num_players.max(1));
        }
        self.ai.notify_rotation(g, who);
    }

    fn prepare_phase(&mut self, g: &mut Game, who: i32, phase: i32, arg: i32) {
        if g.p[who as usize].ai != 0 {
            self.ai.prepare_phase(g, who, phase, arg);
        }
    }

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
        arg2: i32,
        arg3: i32,
    ) {
        if self.cancelled {
            g.game_over = 1;
            return;
        }
        if g.p[who as usize].ai != 0 {
            self.ai
                .make_choice(g, who, type_, list, nl, special, ns, arg1, arg2, arg3);
            self.snapshot(g);
            return;
        }
        self.snapshot(g);
        let req = DecisionRequest::new(
            g.clone(),
            who,
            type_,
            list,
            nl.as_deref().copied(),
            special,
            ns.as_deref().copied(),
            arg1,
            arg2,
            arg3,
        );
        let (answer, asked) = match req.auto.clone() {
            Some(a) => (a, None),
            None => {
                let asked = req.clone();
                match self.human.decide(req) {
                    Some(a) => (a, Some(asked)),
                    None => {
                        self.cancelled = true;
                        g.game_over = 1;
                        return;
                    }
                }
            }
        };
        self.decisions += 1;
        g.log_choice(
            who,
            type_,
            answer.rv,
            answer.list.as_deref(),
            answer.special.as_deref(),
        );
        let mut rec = self.rec();
        if let Some(req) = asked {
            rec.on_decision(&req, &answer);
        }
        rec.sync_logs(g);
    }

    fn has_explore_sample(&self, who: i32) -> bool {
        who != self.human_seat
    }

    fn explore_sample(&mut self, g: &mut Game, who: i32, draw: i32, keep: i32, discard_any: i32) {
        if g.p[who as usize].ai != 0 {
            self.ai.explore_sample(g, who, draw, keep, discard_any);
        }
    }

    fn has_private_message(&self, who: i32) -> bool {
        who == self.human_seat
    }

    fn private_message(&mut self, g: &Game, who: i32, msg: &str, tag: &str) {
        if g.p[who as usize].ai == 0 {
            self.rec().on_message(g, msg, tag);
            self.send(ToUi::Log(msg.to_string(), tag.to_string()));
        }
    }

    fn message(&mut self, g: &Game, msg: &str, tag: &str) {
        self.rec().on_message(g, msg, tag);
        self.send(ToUi::Log(msg.to_string(), tag.to_string()));
        self.snapshot(g);
    }
}

/// Play a whole game (as `play_game` in the `rftg` binary). Returns false if
/// the game was aborted.
pub fn play_game<H: Human>(g: &mut Game, ctl: &mut GuiControl<H>) -> bool {
    for i in 0..g.num_players {
        if g.p[i as usize].ai != 0 {
            let f = ctl.ai.factor;
            rftg_ai::ai::ai_initialize(&mut ctl.ai, g, i, f);
        }
    }
    begin_game(g, ctl);
    if g.game_over != 0 || ctl.cancelled {
        return false;
    }
    while game_round(g, ctl) != 0 {}
    if ctl.cancelled {
        return false;
    }
    score_game(g, ctl);
    declare_winner(g, ctl);
    if !ctl.cancelled {
        ctl.rec().finish(g);
    }
    !ctl.cancelled
}

/// A running game.
pub struct GameHandle {
    pub rx: Receiver<ToUi>,
    pub tx: Sender<Answer>,
    pub thread: Option<JoinHandle<()>>,
    /// The game record being built.
    pub recorder: Arc<Mutex<Recorder>>,
}

/// AIs kept between games so networks are not reloaded every time.
pub type AiPool = Arc<Mutex<Vec<Ai>>>;

/// Start a game on a worker thread.
pub fn spawn_game(
    setup: GameSetup,
    net_dirs: Vec<PathBuf>,
    pool: AiPool,
    notify: Arc<dyn Fn() + Send + Sync>,
) -> std::io::Result<GameHandle> {
    let g0 = setup.make_game();
    let recorder = Arc::new(Mutex::new(Recorder::new(setup.clone(), &g0)));
    let thread_rec = recorder.clone();
    let (to_ui, rx) = channel();
    let (tx, from_ui) = channel();
    let thread = std::thread::Builder::new()
        .name("rftg-game".into())
        .stack_size(AI_STACK)
        .spawn(move || {
            let err_tx = to_ui.clone();
            let n2 = notify.clone();
            let res = catch_unwind(AssertUnwindSafe(move || {
                let ai = pool
                    .lock()
                    .ok()
                    .and_then(|mut p| p.pop())
                    .unwrap_or_else(|| {
                        let mut ai = Ai::new(NetConfig {
                            dirs: net_dirs,
                            save_dir: None,
                        });
                        ai.factor = 0.0;
                        ai
                    });
                let mut g = g0;
                let human = ChannelHuman {
                    tx: to_ui.clone(),
                    rx: from_ui,
                    notify: notify.clone(),
                };
                let mut ctl = GuiControl::new(
                    ai,
                    human,
                    Some(to_ui.clone()),
                    notify.clone(),
                    &g,
                    setup.clone(),
                );
                ctl.recorder = thread_rec;
                ctl.snapshot(&g);
                let finished = play_game(&mut g, &mut ctl);
                if finished {
                    let _ = to_ui.send(ToUi::GameOver(Box::new(g)));
                    notify();
                }
                if let Ok(mut p) = pool.lock() {
                    p.push(ctl.ai);
                }
            }));
            if let Err(e) = res {
                let msg = e
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "unknown error".into());
                let _ = err_tx.send(ToUi::Error(msg));
                n2();
            }
        })?;
    Ok(GameHandle {
        rx,
        tx,
        thread: Some(thread),
        recorder,
    })
}
