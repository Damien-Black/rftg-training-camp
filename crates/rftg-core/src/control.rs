//! The decision-maker interface (port of the C `decisions` vtable).
//!
//! The engine calls a [`Control`] whenever a player must make a choice. A
//! controller answers by appending a record to the player's choice log (see
//! [`Game::log_choice`]); the engine then reads the answer back from the log.
//! The same mechanism replays saved games and powers undo.
//!
//! A single controller serves all seats of a game; frontends that mix human
//! and AI players dispatch on `who` (see [`Seats`]).

use crate::game::Game;

pub trait Control {
    /// Player spots have been rotated.
    fn notify_rotation(&mut self, _g: &mut Game, _who: i32) {}

    /// Prepare for a phase.
    fn prepare_phase(&mut self, _g: &mut Game, _who: i32, _phase: i32, _arg: i32) {}

    /// Make a choice among those given. The implementation must append its
    /// answer to the player's choice log with [`Game::log_choice`].
    ///
    /// `list`/`special` hold `*nl`/`*ns` valid entries on input; `None` counts
    /// correspond to C `NULL` pointers.
    #[allow(clippy::too_many_arguments)]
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
    );

    /// Whether `explore_sample` should be called (C checks the pointer).
    fn has_explore_sample(&self, _who: i32) -> bool {
        false
    }

    /// Take sample cards into hand from Explore phase.
    fn explore_sample(&mut self, _g: &mut Game, _who: i32, _draw: i32, _keep: i32, _discard_any: i32) {}

    /// Game over.
    fn game_over(&mut self, _g: &mut Game, _who: i32) {}

    /// Shutdown.
    fn shutdown(&mut self, _g: &mut Game, _who: i32) {}

    /// Whether `private_message` is supported for this player.
    fn has_private_message(&self, _who: i32) -> bool {
        false
    }

    /// Private message to one player.
    fn private_message(&mut self, _g: &Game, _who: i32, _msg: &str, _tag: &str) {}

    /// Public game log message (C `message_add_formatted`; `tag` may be "").
    fn message(&mut self, _g: &Game, _msg: &str, _tag: &str) {}
}

