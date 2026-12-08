//! The rules engine (port of `engine.c`).
//!
//! Function names and structure deliberately mirror the C original so the two
//! can be compared side by side; see `docs/rust-port/PORTING.md`.

pub(crate) use crate::cards::{design, library, num_design, Design, Power, VpBonus, GOAL_NAME};
pub(crate) use crate::consts::*;
pub(crate) use crate::control::Control;
pub(crate) use crate::game::*;

pub mod base;
pub mod search_explore;
pub mod develop;
pub mod settle;
pub mod takeover;
pub mod consume;
pub mod produce;
pub mod goals;
pub mod round;

pub use base::*;
pub use search_explore::*;
pub use develop::*;
pub use settle::*;
pub use takeover::*;
pub use consume::*;
pub use produce::*;
pub use goals::*;
pub use round::*;
