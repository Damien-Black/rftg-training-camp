//! Replay viewer state: navigation through a game record and the
//! background analysis job.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::analyze::{Progress, analyze};
use crate::control::AI_STACK;
use crate::record::GameRecord;

/// Position in a record's steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplayNav {
    pub idx: usize,
    pub len: usize,
}

impl ReplayNav {
    pub fn new(len: usize) -> ReplayNav {
        ReplayNav { idx: 0, len }
    }

    pub fn start(&mut self) {
        self.idx = 0;
    }

    pub fn end(&mut self) {
        self.idx = self.len.saturating_sub(1);
    }

    /// Move by `delta` steps, clamped to the record.
    pub fn step(&mut self, delta: isize) {
        let last = self.len.saturating_sub(1) as isize;
        self.idx = (self.idx as isize + delta).clamp(0, last) as usize;
    }

    /// Jump to the next step where your choice differed from the AI's.
    /// Returns false (and stays put) if there is none.
    pub fn next_disagreement(&mut self, rec: &GameRecord) -> bool {
        let hit = (self.idx + 1..rec.steps.len()).find(|&i| differs(rec, i));
        self.go(hit)
    }

    /// Jump to the previous step where your choice differed from the AI's.
    pub fn prev_disagreement(&mut self, rec: &GameRecord) -> bool {
        let hit = (0..self.idx.min(rec.steps.len()))
            .rev()
            .find(|&i| differs(rec, i));
        self.go(hit)
    }

    /// Go to step `i`, clamped to the record.
    pub fn jump(&mut self, i: usize) {
        self.idx = i.min(self.len.saturating_sub(1));
    }

    fn go(&mut self, hit: Option<usize>) -> bool {
        if let Some(i) = hit {
            self.idx = i;
        }
        hit.is_some()
    }
}

fn differs(rec: &GameRecord, i: usize) -> bool {
    rec.steps[i].decision.as_ref().and_then(|d| d.agree) == Some(false)
}

/// A running analysis.
pub struct AnalysisJob {
    pub progress: Arc<Progress>,
    pub result: Arc<Mutex<Option<anyhow::Result<GameRecord>>>>,
    pub thread: Option<JoinHandle<()>>,
}

impl AnalysisJob {
    /// Whether the job has finished (successfully or not).
    pub fn finished(&self) -> bool {
        self.result.lock().map(|r| r.is_some()).unwrap_or(true)
    }

    /// Take the result once finished.
    pub fn take(&mut self) -> Option<anyhow::Result<GameRecord>> {
        let r = self.result.lock().ok()?.take();
        if r.is_some() {
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
        r
    }
}

impl Drop for AnalysisJob {
    fn drop(&mut self) {
        self.progress
            .cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Analyze `rec` on a large-stack worker thread.
pub fn spawn_analysis(
    rec: GameRecord,
    net_dirs: Vec<PathBuf>,
    notify: Arc<dyn Fn() + Send + Sync>,
) -> std::io::Result<AnalysisJob> {
    let progress = Arc::new(Progress::default());
    let result = Arc::new(Mutex::new(None));
    let (p, r) = (progress.clone(), result.clone());
    let thread = std::thread::Builder::new()
        .name("rftg-analysis".into())
        .stack_size(AI_STACK)
        .spawn(move || {
            let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                analyze(&rec, &net_dirs, &p)
            }))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("the analysis crashed")));
            if let Ok(mut slot) = r.lock() {
                *slot = Some(out);
            }
            notify();
        })?;
    Ok(AnalysisJob {
        progress,
        result,
        thread: Some(thread),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::GameSetup;
    use crate::record::{Decision, PlayerView, ReplayInfo, Step, StepKind, View};

    #[test]
    fn nav_clamps() {
        let mut n = ReplayNav::new(10);
        n.idx = 2;
        n.step(-5);
        assert_eq!(n.idx, 0);
        n.idx = 8;
        n.step(5);
        assert_eq!(n.idx, 9);
        n.start();
        assert_eq!(n.idx, 0);
        n.end();
        assert_eq!(n.idx, 9);
        let mut e = ReplayNav::new(0);
        e.step(3);
        e.end();
        assert_eq!(e.idx, 0);
    }

    fn rec_with(agree: &[Option<bool>]) -> GameRecord {
        let pv = PlayerView {
            name: "Player".into(),
            you: true,
            hand: Some(vec![]),
            hand_count: 0,
            tableau: vec![],
            goods_on: vec![],
            vp_chips: 0,
            score: 0,
            military: 0,
            prestige: None,
            actions: vec![],
            goals: vec![],
        };
        let view = View {
            you: pv,
            players: vec![],
            vp_pool: 24,
            deck: 100,
            discard: 0,
            goals: vec![],
        };
        let steps = agree
            .iter()
            .enumerate()
            .map(|(i, a)| Step {
                i,
                round: 1,
                phase: String::new(),
                kind: StepKind::Decision,
                log: vec![],
                view: view.clone(),
                decision: Some(Decision {
                    index: i,
                    kind: "Discard".into(),
                    prompt: String::new(),
                    options: vec![],
                    shown: vec![],
                    you_chose: "x".into(),
                    ai_would_choose: a.map(|_| "y".into()),
                    agree: *a,
                    win_prob: None,
                    option_scores: None,
                }),
            })
            .collect();
        GameRecord::new(
            GameSetup::default(),
            "Player".into(),
            vec![],
            steps,
            ReplayInfo {
                build: String::new(),
                setup: GameSetup::default(),
                logs: vec![],
            },
        )
    }

    #[test]
    fn next_disagreement_finds_and_stops() {
        let rec = rec_with(&[None, Some(true), Some(false), Some(false)]);
        let mut n = ReplayNav::new(rec.steps.len());
        assert!(n.next_disagreement(&rec));
        assert_eq!(n.idx, 2);
        assert!(n.next_disagreement(&rec));
        assert_eq!(n.idx, 3);
        assert!(!n.next_disagreement(&rec));
        assert_eq!(n.idx, 3);
        assert!(n.prev_disagreement(&rec));
        assert_eq!(n.idx, 2);
        assert!(!n.prev_disagreement(&rec));
        assert_eq!(n.idx, 2);
        n.jump(99);
        assert_eq!(n.idx, 3);
    }
}
