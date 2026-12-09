//! Locating the trained network weights.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

/// Directory of the networks shipped with the source tree (baked in at build
/// time so `cargo run` works from anywhere inside the repository).
const SOURCE_NET_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/network");

/// Candidate directories for `rftg.*.net` files, most specific first.
pub fn search_dirs(explicit: Option<&Path>) -> Result<Vec<PathBuf>> {
    if let Some(d) = explicit {
        if !d.is_dir() {
            bail!("network directory {} does not exist", d.display());
        }
        return Ok(vec![d.to_path_buf()]);
    }
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.join("network"));
        }
    }
    dirs.push(PathBuf::from("network"));
    dirs.push(PathBuf::from(SOURCE_NET_DIR));
    Ok(dirs.into_iter().filter(|d| d.is_dir()).collect())
}
