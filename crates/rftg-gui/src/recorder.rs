//! Builds the [`GameRecord`] while a game is played (on the game thread),
//! shared with the UI so it can export or autosave at any moment.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use rftg_core::consts::FORMAT_PHASE;
use rftg_core::game::Game;

use crate::control::GameSetup;
use crate::decision::{Answer, DecisionRequest};
use crate::describe::{decision_kind, describe_answer, describe_options};
use crate::record::{
    BUILD, Decision, GameRecord, GameResult, ReplayInfo, Step, StepKind, phase_name, view_of,
};

/// Seat of the human player (the only seat without AI).
pub fn human_seat(g: &Game) -> i32 {
    (0..g.num_players)
        .find(|&i| g.p[i as usize].ai == 0)
        .unwrap_or(0)
}

/// Records one game.
#[derive(Clone, Debug)]
pub struct Recorder {
    setup: GameSetup,
    you: String,
    players: Vec<String>,
    steps: Vec<Step>,
    num_players: i32,
    rotations: i32,
    /// Choice logs by original seat.
    logs: Vec<Vec<i32>>,
    result: Option<GameResult>,
    decisions: usize,
}

impl Recorder {
    /// Start recording a freshly initialized game (human in seat 0).
    pub fn new(setup: GameSetup, g: &Game) -> Recorder {
        let me = human_seat(g);
        let mut r = Recorder {
            setup,
            you: g.name(me).to_string(),
            players: (0..g.num_players).map(|i| g.name(i).to_string()).collect(),
            steps: Vec::new(),
            num_players: g.num_players,
            rotations: 0,
            logs: vec![Vec::new(); g.num_players as usize],
            result: None,
            decisions: 0,
        };
        r.push(g, StepKind::Start, None);
        r
    }

    fn push(&mut self, g: &Game, kind: StepKind, decision: Option<Decision>) {
        let phase = match kind {
            StepKind::End => "Game over".to_string(),
            _ => phase_name(g),
        };
        self.steps.push(Step {
            i: self.steps.len(),
            round: g.round,
            phase,
            kind,
            log: Vec::new(),
            view: view_of(g, human_seat(g)),
            decision,
        });
    }

    /// A game log line (public, or private to the human).
    pub fn on_message(&mut self, g: &Game, msg: &str, tag: &str) {
        let line = msg.trim_end().to_string();
        if tag == FORMAT_PHASE {
            self.push(g, StepKind::Phase, None);
        }
        if line.is_empty() {
            return;
        }
        if let Some(s) = self.steps.last_mut() {
            s.log.push(line);
        }
    }

    /// The human answered a (non-automatic) decision.
    pub fn on_decision(&mut self, req: &DecisionRequest, answer: &Answer) {
        let g = &req.game;
        let d = Decision {
            index: self.decisions,
            kind: decision_kind(req.type_).to_string(),
            prompt: req.prompt.clone(),
            options: describe_options(req),
            shown: req
                .shown
                .iter()
                .map(|&c| g.deck[c as usize].d().name.clone())
                .collect(),
            you_chose: describe_answer(
                req,
                answer.rv,
                answer.list.as_deref(),
                answer.special.as_deref(),
            ),
            ai_would_choose: None,
            agree: None,
            win_prob: None,
            option_scores: None,
        };
        self.decisions += 1;
        self.push(g, StepKind::Decision, Some(d));
    }

    /// Players were rotated one seat (called once per rotation).
    pub fn on_rotation(&mut self) {
        self.rotations += 1;
    }

    /// Copy the choice logs (by original seat).
    pub fn sync_logs(&mut self, g: &Game) {
        let n = self.num_players;
        for j in 0..n {
            let seat = (j - self.rotations).rem_euclid(n) as usize;
            self.logs[j as usize] = g.logs[seat].as_slice().to_vec();
        }
    }

    /// The game ended normally.
    pub fn finish(&mut self, g: &Game) {
        self.sync_logs(g);
        self.push(g, StepKind::End, None);
        self.result = Some(GameResult {
            scores: (0..g.num_players)
                .map(|i| (g.name(i).to_string(), g.p[i as usize].end_vp))
                .collect(),
            winners: (0..g.num_players)
                .filter(|&i| g.p[i as usize].winner != 0)
                .map(|i| g.name(i).to_string())
                .collect(),
        });
    }

    /// Number of human decisions recorded.
    pub fn decisions(&self) -> usize {
        self.decisions
    }

    /// The record so far (usable mid-game).
    pub fn record(&self) -> GameRecord {
        let mut rec = GameRecord::new(
            self.setup.clone(),
            self.you.clone(),
            self.players.clone(),
            self.steps.clone(),
            ReplayInfo {
                build: BUILD.to_string(),
                setup: self.setup.clone(),
                logs: self.logs.clone(),
            },
        );
        rec.result = self.result.clone();
        rec
    }
}

/// Where games are saved automatically.
pub fn autosave_dir() -> PathBuf {
    PathBuf::from("/tmp/rftg-coach")
}

/// `rftg-YYYYMMDD-HHMMSS-seed<seed>.json` (UTC time).
pub fn default_file_name(seed: u32) -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    let t = secs % 86_400;
    format!(
        "rftg-{y:04}{m:02}{d:02}-{:02}{:02}{:02}-seed{seed}.json",
        t / 3600,
        t / 60 % 60,
        t % 60
    )
}

/// Days since 1970-01-01 → (year, month, day) (H. Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y, m, d)
}

/// Save a record into [`autosave_dir`].
pub fn autosave(rec: &GameRecord) -> anyhow::Result<PathBuf> {
    let path = autosave_dir().join(default_file_name(rec.setup.seed));
    rec.save(&path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_795), (2026, 12, 8));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }
}
