//! The exported game record: what the human could see at each step, the
//! log, their decisions and (after analysis) the AI coach's opinion.

use std::path::Path;

use anyhow::{Context, bail};
use rftg_core::cards::GOAL_NAME;
use rftg_core::consts::*;
use rftg_core::engine::{count_player_area, goals_enabled, score_game_player, total_military};
use rftg_core::game::{EXP_INFO, Game, PLAIN_ACTNAME};
use serde::{Deserialize, Serialize};

use crate::control::GameSetup;
use crate::labels::action_name;

/// Value of the `format` field.
pub const FORMAT: &str = "rftg-training-log";
/// Current format version.
pub const VERSION: u32 = 1;
/// Build that wrote a record (replays are exact only within one build).
pub const BUILD: &str = concat!(env!("CARGO_PKG_VERSION"), "+", env!("RFTG_GIT_HASH"));

/// Explanation of the file for a reader (in particular an AI coach).
pub const README: &str = "Race for the Galaxy game record, exported to review and improve the play of the human player named in `you`. \
`steps` are in chronological order. Each step has `view`: exactly what the player could see at that moment (their own hand; every player's tableau, \
goods, VP chips, current score, military, prestige, revealed actions, claimed goals; opponents' hand sizes only; VP pool, deck and discard sizes, goals). \
`log` holds the game log lines that appeared after that snapshot, until the next step. Step kinds: start, phase (a new phase began), \
decision (the player made a choice), end (final position). A decision lists `kind`, `prompt`, the `options` offered, `shown` cards, and `you_chose`. \
After the game is analyzed, decisions also carry `ai_would_choose` (the choice of the neural-network AI playing the same seat with the same information), \
`agree` (whether the player's choice matched it), `win_prob` (the AI's estimate of the player's chance to win at that moment, before choosing) and, for \
role (action) choices, `option_scores`: the AI's rating of each role it considered, best first, roughly a win chance after playing out the round \
(roles pruned early by its search are underestimated); compare option_scores with each other only, they are not on the same scale as `win_prob`. \
Missing analysis fields mean the game has not been analyzed yet. `analysis` summarizes the analysis run (`partial` = the game \
was unfinished). `result` holds final scores. Ignore `replay`: it is opaque data the program uses to re-run the game, and it encodes hidden cards the \
player could not see.";

/// A whole exported game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GameRecord {
    pub format: String,
    pub version: u32,
    pub readme: String,
    pub setup: GameSetup,
    pub you: String,
    pub players: Vec<String>,
    pub steps: Vec<Step>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<GameResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analysis: Option<AnalysisInfo>,
    pub replay: ReplayInfo,
}

/// One point in the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub i: usize,
    pub round: i32,
    pub phase: String,
    pub kind: StepKind,
    pub log: Vec<String>,
    pub view: View,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<Decision>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Start,
    Phase,
    Decision,
    End,
}

/// What the human could see.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub you: PlayerView,
    /// Opponents, in seat order after you.
    pub players: Vec<PlayerView>,
    pub vp_pool: i32,
    pub deck: usize,
    pub discard: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goals: Vec<GoalView>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerView {
    pub name: String,
    pub you: bool,
    /// Hand contents: only for you.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand: Option<Vec<String>>,
    pub hand_count: usize,
    pub tableau: Vec<String>,
    /// Tableau worlds holding a good.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goods_on: Vec<String>,
    pub vp_chips: i32,
    pub score: i32,
    pub military: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prestige: Option<i32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goals: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GoalView {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claimed_by: Vec<String>,
    pub available: bool,
}

/// A decision the human made (and, after analysis, the AI's opinion).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub index: usize,
    pub kind: String,
    pub prompt: String,
    pub options: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shown: Vec<String>,
    pub you_chose: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_would_choose: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agree: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win_prob: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_scores: Option<Vec<OptionScore>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OptionScore {
    pub option: String,
    pub score: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GameResult {
    pub scores: Vec<(String, i32)>,
    pub winners: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnalysisInfo {
    pub done: bool,
    pub partial: bool,
    pub decisions: usize,
    pub agreed: usize,
    pub at_unix: u64,
    pub nets: Vec<String>,
    pub build: String,
}

/// Everything needed to re-run the game (opaque to readers).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplayInfo {
    pub build: String,
    pub setup: GameSetup,
    /// Choice logs by original seat (seat 0 is the human).
    pub logs: Vec<Vec<i32>>,
}

impl GameRecord {
    pub fn new(
        setup: GameSetup,
        you: String,
        players: Vec<String>,
        steps: Vec<Step>,
        replay: ReplayInfo,
    ) -> GameRecord {
        GameRecord {
            format: FORMAT.into(),
            version: VERSION,
            readme: README.into(),
            setup,
            you,
            players,
            steps,
            result: None,
            analysis: None,
            replay,
        }
    }

    /// JSON text: pretty at the top level, one compact line per step.
    pub fn to_json(&self) -> String {
        let v = serde_json::to_value(self).expect("record serializes");
        let serde_json::Value::Object(map) = v else {
            unreachable!()
        };
        let mut out = String::from("{\n");
        let n = map.len();
        for (k, (key, val)) in map.iter().enumerate() {
            out.push_str(&format!("  {}: ", serde_json::to_string(key).unwrap()));
            if key == "steps" {
                let steps = val.as_array().expect("steps array");
                out.push_str("[\n");
                for (j, s) in steps.iter().enumerate() {
                    out.push_str("    ");
                    out.push_str(&serde_json::to_string(s).unwrap());
                    out.push_str(if j + 1 < steps.len() { ",\n" } else { "\n" });
                }
                out.push_str("  ]");
            } else {
                let pretty = serde_json::to_string_pretty(val).unwrap();
                out.push_str(&pretty.replace('\n', "\n  "));
            }
            out.push_str(if k + 1 < n { ",\n" } else { "\n" });
        }
        out.push_str("}\n");
        out
    }

    pub fn from_json(s: &str) -> anyhow::Result<GameRecord> {
        let v: serde_json::Value = serde_json::from_str(s).context("not a JSON file")?;
        match v.get("format").and_then(|f| f.as_str()) {
            Some(FORMAT) => {}
            _ => bail!("not a Race for the Galaxy game record"),
        }
        let ver = v.get("version").and_then(|f| f.as_u64()).unwrap_or(0);
        if ver == 0 || ver > VERSION as u64 {
            bail!("unsupported game record version {ver}");
        }
        serde_json::from_value(v).context("malformed game record")
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            if !dir.as_os_str().is_empty() {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("creating {}", dir.display()))?;
            }
        }
        std::fs::write(path, self.to_json()).with_context(|| format!("writing {}", path.display()))
    }

    pub fn load(path: &Path) -> anyhow::Result<GameRecord> {
        let s =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Self::from_json(&s).with_context(|| format!("loading {}", path.display()))
    }
}

/// Name of the current phase (as in the GUI status line).
pub fn phase_name(g: &Game) -> String {
    match g.cur_action {
        ACT_GAME_START => "Game start".to_string(),
        ACT_ROUND_START => "Choosing actions".to_string(),
        a if (0..=MAX_ACTION).contains(&a) => PLAIN_ACTNAME[a as usize].to_string(),
        _ => String::new(),
    }
}

fn card_name(g: &Game, c: i32) -> String {
    g.deck[c as usize].d().name.clone()
}

fn player_view(g: &Game, scored: &Game, who: i32, me: bool) -> PlayerView {
    let w = who as usize;
    let p = &g.p[w];
    let mut gc = g.clone();
    let mut table: Vec<i32> = (0..g.deck_size)
        .filter(|&i| {
            let c = &g.deck[i as usize];
            c.owner as i32 == who && c.where_ as i32 == WHERE_ACTIVE
        })
        .collect();
    table.sort_by_key(|&i| g.deck[i as usize].order);
    let hand_cards: Vec<i32> = (0..g.deck_size)
        .filter(|&i| {
            let c = &g.deck[i as usize];
            c.owner as i32 == who && c.where_ as i32 == WHERE_HAND
        })
        .collect();
    let revealed = g.cur_action >= ACT_SEARCH;
    PlayerView {
        name: g.name(who).to_string(),
        you: me,
        hand: me.then(|| hand_cards.iter().map(|&c| card_name(g, c)).collect()),
        hand_count: count_player_area(&mut gc, who, WHERE_HAND) as usize,
        goods_on: table
            .iter()
            .filter(|&&c| g.deck[c as usize].num_goods > 0)
            .map(|&c| card_name(g, c))
            .collect(),
        tableau: table.iter().map(|&c| card_name(g, c)).collect(),
        vp_chips: p.vp,
        score: if g.game_over != 0 {
            p.end_vp
        } else {
            scored.p[w].end_vp
        },
        military: total_military(&mut gc, who),
        prestige: EXP_INFO[g.expanded as usize]
            .has_prestige
            .then_some(p.prestige),
        actions: if revealed {
            p.action
                .iter()
                .filter(|&&a| a >= 0)
                .map(|&a| action_name(a))
                .collect()
        } else {
            Vec::new()
        },
        goals: (0..MAX_GOAL as usize)
            .filter(|&i| p.goal_claimed[i] != 0)
            .map(|i| GOAL_NAME[i].to_string())
            .collect(),
    }
}

/// The game as seen by the player in seat `human_seat`.
pub fn view_of(g: &Game, human_seat: i32) -> View {
    let mut scored = g.clone();
    for i in 0..g.num_players {
        score_game_player(&mut scored, i);
    }
    let count = |w: i32| {
        (0..g.deck_size as usize)
            .filter(|&i| g.deck[i].where_ as i32 == w)
            .count()
    };
    let n = g.num_players;
    let goals = if goals_enabled(&mut g.clone()) != 0 {
        (0..MAX_GOAL as usize)
            .filter(|&i| g.goal_active[i] != 0)
            .map(|i| GoalView {
                name: GOAL_NAME[i].to_string(),
                claimed_by: (0..n)
                    .filter(|&p| g.p[p as usize].goal_claimed[i] != 0)
                    .map(|p| g.name(p).to_string())
                    .collect(),
                available: g.goal_avail[i] != 0,
            })
            .collect()
    } else {
        Vec::new()
    };
    View {
        you: player_view(g, &scored, human_seat, true),
        players: (1..n)
            .map(|k| player_view(g, &scored, (human_seat + k) % n, false))
            .collect(),
        vp_pool: g.vp_pool,
        deck: count(WHERE_DECK),
        discard: count(WHERE_DISCARD),
        goals,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::GameSetup;
    use rftg_core::Control;
    use rftg_core::consts::{WHERE_ACTIVE, WHERE_HAND};
    use rftg_core::engine::*;
    use rftg_core::game::Game;

    /// AI for every seat; keeps a copy of the game at the first real
    /// decision in round 3.
    struct Grab {
        ai: rftg_ai::Ai,
        got: Option<Game>,
    }

    impl Control for Grab {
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
            if self.got.is_none() && g.simulation == 0 && g.round >= 3 {
                self.got = Some(g.clone());
            }
            self.ai
                .make_choice(g, who, type_, list, nl, special, ns, arg1, arg2, arg3);
        }
    }

    fn mid_game() -> Game {
        let setup = GameSetup {
            players: 3,
            expansion: 1,
            seed: 5,
            ..Default::default()
        };
        let mut g = setup.make_game();
        let mut ai = rftg_ai::Ai::new(rftg_ai::NetConfig {
            dirs: vec![crate::SOURCE_NET_DIR.into()],
            save_dir: None,
        });
        for i in 0..g.num_players {
            rftg_ai::ai::ai_initialize(&mut ai, &mut g, i, 0.0);
        }
        let mut ctl = Grab { ai, got: None };
        begin_game(&mut g, &mut ctl);
        while ctl.got.is_none() && game_round(&mut g, &mut ctl) != 0 {}
        ctl.got.expect("reached round 3")
    }

    fn names_where(g: &Game, who: i32, w: i32) -> Vec<String> {
        let mut v: Vec<String> = (0..g.deck_size as usize)
            .filter(|&i| g.deck[i].owner as i32 == who && g.deck[i].where_ as i32 == w)
            .map(|i| g.deck[i].d().name.clone())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn view_hides_opponent_hands() {
        let g = mid_game();
        let me = (0..g.num_players)
            .find(|&i| g.p[i as usize].ai == 0)
            .unwrap();
        let v = view_of(&g, me);
        assert!(v.you.you);
        assert_eq!(v.you.name, g.name(me));
        let mut hand = v.you.hand.clone().expect("own hand shown");
        hand.sort();
        assert_eq!(hand, names_where(&g, me, WHERE_HAND));
        assert_eq!(v.players.len(), g.num_players as usize - 1);
        for p in &v.players {
            assert!(!p.you);
            assert!(p.hand.is_none(), "opponent hand revealed");
            let who = (0..g.num_players).find(|&i| g.name(i) == p.name).unwrap();
            assert_eq!(p.hand_count, names_where(&g, who, WHERE_HAND).len());
            let mut t = p.tableau.clone();
            t.sort();
            assert_eq!(t, names_where(&g, who, WHERE_ACTIVE));
        }
        let mut t = v.you.tableau.clone();
        t.sort();
        assert_eq!(t, names_where(&g, me, WHERE_ACTIVE));
    }

    fn sample_record() -> GameRecord {
        let g = mid_game();
        let v = view_of(&g, 0);
        let step = |i, kind| Step {
            i,
            round: 3,
            phase: phase_name(&g),
            kind,
            log: vec!["Red chooses Develop.".into()],
            view: v.clone(),
            decision: None,
        };
        let mut s2 = step(1, StepKind::Decision);
        s2.decision = Some(Decision {
            index: 0,
            kind: "Choose action".into(),
            prompt: "Choose action".into(),
            options: vec!["Explore +5".into(), "Develop".into()],
            shown: vec![],
            you_chose: "Develop".into(),
            ai_would_choose: Some("Explore +5".into()),
            agree: Some(false),
            win_prob: Some(0.4),
            option_scores: Some(vec![OptionScore {
                option: "Explore +5".into(),
                score: 0.45,
            }]),
        });
        GameRecord::new(
            GameSetup::default(),
            "Player".into(),
            vec!["Player".into(), "Red".into()],
            vec![step(0, StepKind::Start), s2],
            ReplayInfo {
                build: BUILD.into(),
                setup: GameSetup::default(),
                logs: vec![vec![1, 2], vec![]],
            },
        )
    }

    #[test]
    fn json_round_trip() {
        let rec = sample_record();
        let s = rec.to_json();
        let back = GameRecord::from_json(&s).expect("parse");
        assert_eq!(back, rec);
        // One compact line per step.
        let step_lines = s
            .lines()
            .filter(|l| l.trim_start().starts_with("{\"i\":"))
            .count();
        assert_eq!(step_lines, 2);
        assert!(s.contains("\"format\": \"rftg-training-log\""));
    }

    #[test]
    fn load_rejects_garbage() {
        assert!(GameRecord::from_json("not json").is_err());
        assert!(GameRecord::from_json("{}").is_err());
        let s = sample_record()
            .to_json()
            .replace("rftg-training-log", "something-else");
        assert!(GameRecord::from_json(&s).is_err());
    }
}
