//! `rftg` — Race for the Galaxy with a neural-network AI.
//!
//! With no subcommand (or `play`) it opens the desktop GUI. Other
//! subcommands: `sim` (parallel AI-vs-AI simulation), `train` (self-play
//! training, compatible with the original `learner`), `bench`, `cards`.

mod nets;

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Result, bail};
use clap::{Args, Parser, Subcommand};
use rayon::prelude::*;
use rftg_ai::Ai;
use rftg_core::consts::*;
use rftg_core::engine::*;
use rftg_core::game::{EXP_INFO, Game, exp_info};
use rftg_core::init::init_game;
use rftg_core::{Control, library};

#[derive(Parser)]
#[command(
    name = "rftg",
    version,
    about = "Race for the Galaxy with neural-network AI"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Args, Clone)]
struct Setup {
    /// Expansion level: 0 base, 1 TGS, 2 RvI, 3 BoW, 4 AA, 5 XI, 6 RvI only
    #[arg(short, long, default_value_t = 0)]
    expansion: i32,
    /// Number of players
    #[arg(short, long, default_value_t = 2)]
    players: i32,
    /// Advanced 2-player game
    #[arg(short, long)]
    advanced: bool,
    /// Include promo start worlds
    #[arg(long)]
    promo: bool,
    /// Disable goals
    #[arg(long)]
    no_goals: bool,
    /// Disable takeovers
    #[arg(long)]
    no_takeovers: bool,
    /// Directory containing rftg.{eval,role}.*.net files
    #[arg(long, env = "RFTG_NET_DIR")]
    net_dir: Option<PathBuf>,
}

impl Setup {
    fn validate(&self) -> Result<()> {
        if !(0..MAX_EXPANSION).contains(&self.expansion) {
            bail!("expansion must be 0..{}", MAX_EXPANSION - 1);
        }
        let max = EXP_INFO[self.expansion as usize].max_players;
        if self.players < 2 || self.players > max {
            bail!(
                "{} supports 2..={} players",
                EXP_INFO[self.expansion as usize].name,
                max
            );
        }
        if self.advanced && self.players != 2 {
            bail!("the advanced game is for 2 players only");
        }
        Ok(())
    }

    fn new_game(&self, seed: u32) -> Game {
        let mut g = Game::new(self.players, self.expansion, self.advanced, seed);
        g.promo = self.promo as i32;
        g.goal_disabled = self.no_goals as i32;
        g.takeover_disabled = self.no_takeovers as i32;
        g
    }

    fn new_ai(&self, factor: f64, save_dir: Option<PathBuf>) -> Result<Ai> {
        let dirs = nets::search_dirs(self.net_dir.as_deref())?;
        let mut ai = Ai::new(rftg_ai::NetConfig { dirs, save_dir });
        ai.factor = factor;
        Ok(ai)
    }
}

#[derive(Subcommand)]
enum Cmd {
    /// Play against the AI in a desktop window (the default)
    Play {
        /// Directory containing rftg.{eval,role}.*.net files
        #[arg(long, env = "RFTG_NET_DIR")]
        net_dir: Option<PathBuf>,
        /// Card image bundle (images.data)
        #[arg(long, env = "RFTG_IMAGES")]
        images: Option<PathBuf>,
        /// Open a saved game log in the replay viewer
        #[arg(long)]
        replay: Option<PathBuf>,
    },
    /// Simulate AI-vs-AI games in parallel and report statistics
    Sim {
        #[command(flatten)]
        setup: Setup,
        /// Number of games
        #[arg(short, long, default_value_t = 100)]
        games: u32,
        /// First random seed (game i uses seed + i)
        #[arg(short, long, default_value_t = 1)]
        seed: u32,
        /// Worker threads (default: all cores)
        #[arg(short = 'j', long)]
        threads: Option<usize>,
        /// Print each game's result
        #[arg(short, long)]
        verbose: bool,
    },
    /// Self-play training (like the original `learner`)
    Train {
        #[command(flatten)]
        setup: Setup,
        /// Number of games
        #[arg(short = 'n', long, default_value_t = 100)]
        games: u32,
        /// Random seed
        #[arg(short, long, default_value_t = 0)]
        seed: u32,
        /// Learning rate factor
        #[arg(short, long, default_value_t = 1.0)]
        factor: f64,
        /// Directory to write the trained nets to
        #[arg(short, long, default_value = "network")]
        out: PathBuf,
        /// Print per-game results
        #[arg(short, long)]
        verbose: bool,
    },
    /// Measure engine + AI throughput
    Bench {
        #[command(flatten)]
        setup: Setup,
        #[arg(short, long, default_value_t = 20)]
        games: u32,
    },
    /// Analyze a recorded game with the AI coach (writes the file back)
    Analyze {
        /// Game record (.json) exported from the GUI
        file: PathBuf,
        /// Directory containing rftg.{eval,role}.*.net files
        #[arg(long, env = "RFTG_NET_DIR")]
        net_dir: Option<PathBuf>,
    },
    /// List cards available in an expansion
    Cards {
        #[arg(short, long, default_value_t = 0)]
        expansion: i32,
    },
}

/// Play one complete game with `ctl` controlling every seat.
pub fn play_game(g: &mut Game, ctl: &mut dyn Control) {
    init_game(g);
    begin_game(g, ctl);
    while game_round(g, ctl) != 0 {}
    score_game(g, ctl);
    declare_winner(g, ctl);
}

fn run_ai_game(ai: &mut Ai, setup: &Setup, seed: u32) -> Game {
    let mut g = setup.new_game(seed);
    for i in 0..g.num_players {
        rftg_ai::ai::ai_initialize(ai, &mut g, i, ai.factor);
    }
    g.session_id = -2;
    play_game(&mut g, ai);
    for i in 0..g.num_players {
        ai.game_over(&mut g, i);
    }
    g
}

/// `rftg analyze`: run the coach on a saved game and write it back.
fn analyze_file(file: &std::path::Path, net_dir: Option<&std::path::Path>) -> Result<()> {
    use rftg_gui::analyze::{Progress, analyze};
    use rftg_gui::record::GameRecord;
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    let rec = GameRecord::load(file)?;
    let dirs = nets::search_dirs(net_dir)?;
    let progress = Arc::new(Progress::default());
    let p2 = progress.clone();
    let ticker = std::thread::spawn(move || {
        let mut last = usize::MAX;
        while !p2.cancel.load(Ordering::Relaxed) {
            let (d, t) = (
                p2.done.load(Ordering::Relaxed),
                p2.total.load(Ordering::Relaxed),
            );
            if d != last {
                eprint!("\ranalyzing decision {d}/{t}");
                last = d;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        eprintln!();
    });
    let start = Instant::now();
    let res = analyze(&rec, &dirs, &progress);
    progress.cancel.store(true, Ordering::Relaxed);
    let _ = ticker.join();
    let out = res?;
    out.save(file)?;
    let info = out.analysis.as_ref().expect("analysis info");
    println!(
        "Agreed with the AI on {} of {} decisions{} ({:.1}s). Written to {}",
        info.agreed,
        info.decisions,
        if info.partial {
            " (unfinished game)"
        } else {
            ""
        },
        start.elapsed().as_secs_f64(),
        file.display()
    );
    Ok(())
}

/// Stack size for threads that run the AI (its look-ahead recursion uses
/// large frames; the default 8 MB main-thread stack is not always enough).
const AI_STACK: usize = 256 << 20;

fn main() -> Result<()> {
    let cli = Cli::parse();
    // The GUI must own the main thread (macOS requires it); its game
    // runs on its own large-stack worker thread.
    if let None | Some(Cmd::Play { .. }) = cli.cmd {
        let (net_dir, images, replay) = match cli.cmd {
            Some(Cmd::Play {
                net_dir,
                images,
                replay,
            }) => (net_dir, images, replay),
            _ => (
                std::env::var_os("RFTG_NET_DIR").map(PathBuf::from),
                None,
                None,
            ),
        };
        let net_dirs = nets::search_dirs(net_dir.as_deref())?;
        return rftg_gui::run(rftg_gui::GuiOptions {
            net_dirs,
            images,
            setup: None,
            replay,
        });
    }
    std::thread::Builder::new()
        .name("rftg-main".into())
        .stack_size(AI_STACK)
        .spawn(move || run(cli))?
        .join()
        .map_err(|_| anyhow::anyhow!("worker thread panicked"))?
}

fn run(cli: Cli) -> Result<()> {
    match cli.cmd {
        None | Some(Cmd::Play { .. }) => unreachable!("handled in main"),
        Some(Cmd::Analyze { file, net_dir }) => analyze_file(&file, net_dir.as_deref()),
        Some(Cmd::Cards { expansion }) => {
            for d in library().designs.iter() {
                let n = d.expand[expansion as usize];
                if n > 0 {
                    let kind = if d.type_ == TYPE_WORLD {
                        "world"
                    } else {
                        "devel"
                    };
                    println!("{n} x {:<40} {kind} cost {} vp {}", d.name, d.cost, d.vp);
                }
            }
            Ok(())
        }
        Some(Cmd::Sim {
            setup,
            games,
            seed,
            threads,
            verbose,
        }) => {
            setup.validate()?;
            // The AI's look-ahead recursion uses large stack frames.
            let mut pool = rayon::ThreadPoolBuilder::new().stack_size(AI_STACK);
            if let Some(t) = threads {
                pool = pool.num_threads(t);
            }
            pool.build_global()?;
            let np = setup.players as usize;
            let start = Instant::now();
            let results: Vec<(Vec<i32>, Vec<i32>, i32)> = (0..games)
                .into_par_iter()
                .map_init(
                    || setup.new_ai(0.0, None).expect("load nets"),
                    |ai, i| {
                        let g = run_ai_game(ai, &setup, seed.wrapping_add(i));
                        let vp: Vec<i32> = (0..np).map(|p| g.p[p].end_vp).collect();
                        let win: Vec<i32> = (0..np).map(|p| g.p[p].winner).collect();
                        if verbose {
                            println!("game {i}: VP {vp:?} winner {win:?} rounds {}", g.round);
                        }
                        (vp, win, g.round)
                    },
                )
                .collect();
            let secs = start.elapsed().as_secs_f64();
            let mut wins = vec![0f64; np];
            let mut vps = vec![0f64; np];
            let mut rounds = 0f64;
            for (vp, win, r) in &results {
                let n_win = win.iter().filter(|&&w| w != 0).count().max(1) as f64;
                for p in 0..np {
                    vps[p] += vp[p] as f64;
                    if win[p] != 0 {
                        wins[p] += 1.0 / n_win;
                    }
                }
                rounds += *r as f64;
            }
            let n = results.len().max(1) as f64;
            println!(
                "{} games of {} ({} players{}) in {:.2}s — {:.1} games/s",
                results.len(),
                exp_info(&setup.new_game(0)).name,
                np,
                if setup.advanced { ", advanced" } else { "" },
                secs,
                n / secs
            );
            println!("average rounds: {:.2}", rounds / n);
            for p in 0..np {
                println!(
                    "  seat {p}: win rate {:5.1}%  avg VP {:.2}",
                    100.0 * wins[p] / n,
                    vps[p] / n
                );
            }
            Ok(())
        }
        Some(Cmd::Train {
            setup,
            games,
            seed,
            factor,
            out,
            verbose,
        }) => {
            setup.validate()?;
            std::fs::create_dir_all(&out)?;
            let mut ai = setup.new_ai(factor, Some(out.clone()))?;
            ai.verbose = verbose;
            let mut g = setup.new_game(seed);
            for i in 0..g.num_players {
                rftg_ai::ai::ai_initialize(&mut ai, &mut g, i, factor);
            }
            let start = Instant::now();
            let names = g.names.clone();
            for _ in 0..games {
                // Like learner.c: the seed carries over from game to game.
                init_game(&mut g);
                g.session_id = -2;
                println!("Start seed: {}", g.start_seed);
                begin_game(&mut g, &mut ai);
                while game_round(&mut g, &mut ai) != 0 {}
                score_game(&mut g, &mut ai);
                for j in 0..g.num_players {
                    println!("{}: {}", g.name(j), g.p[j as usize].end_vp);
                }
                declare_winner(&mut g, &mut ai);
                for j in 0..g.num_players {
                    ai.game_over(&mut g, j);
                    g.p[j as usize].choice_size = 0;
                    g.p[j as usize].choice_pos = 0;
                    g.logs[j as usize].truncate(0);
                }
                // Players may have been rotated; restore names (as learner.c).
                g.names = names.clone();
            }
            for i in 0..g.num_players {
                ai.shutdown(&mut g, i);
            }
            eprintln!(
                "trained {games} games in {:.1}s; nets written to {}",
                start.elapsed().as_secs_f64(),
                out.display()
            );
            Ok(())
        }
        Some(Cmd::Bench { setup, games }) => {
            setup.validate()?;
            let mut ai = setup.new_ai(0.0, None)?;
            let start = Instant::now();
            for i in 0..games {
                run_ai_game(&mut ai, &setup, 1000 + i);
            }
            let secs = start.elapsed().as_secs_f64();
            println!(
                "{games} games, single thread: {:.3}s ({:.1} games/s)",
                secs,
                games as f64 / secs
            );
            Ok(())
        }
    }
}
