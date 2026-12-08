//! Error types.

use thiserror::Error;

/// Error in a data file (cards, campaigns, saves).
#[derive(Debug, Error)]
#[error("line {line}: {msg}")]
pub struct DataError {
    pub line: usize,
    pub msg: String,
}

impl DataError {
    pub fn new(line: usize, msg: impl Into<String>) -> Self {
        DataError { line, msg: msg.into() }
    }
}
