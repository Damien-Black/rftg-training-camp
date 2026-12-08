//! Neural-network AI for Race for the Galaxy.
//!
//! A faithful port of the AI from Keldon Jones' RFTG (GPL-2.0-or-later).

pub mod ai;
pub mod net;

pub use ai::{Ai, NetConfig};
pub use net::Net;
