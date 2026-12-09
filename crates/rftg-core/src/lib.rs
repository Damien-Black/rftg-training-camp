//! Race for the Galaxy rules engine.
//!
//! A faithful Rust port of the engine from Keldon Jones' RFTG AI
//! (GPL-2.0-or-later). Behaviour, including the random number sequence and
//! the choice-log format, matches the original C implementation exactly so
//! that games and saves can be replayed bit-for-bit.

pub mod cards;
pub mod consts;
pub mod control;
pub mod engine;
pub mod error;
pub mod game;
pub mod init;
pub mod qsort;

pub use cards::{design, library, Campaign, Design, Library, Power, VpBonus};
pub use control::Control;
pub use game::{exp_info, Card, Game, Player};
