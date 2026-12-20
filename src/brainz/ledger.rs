//! Where a repo's metrics live: one ledger shared by every worktree of the repo.

use super::adoption::adopt_legacy;
use crate::diff::git::{repo_location, RepoLocation};
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

pub(super) fn dir(root: &Path) -> PathBuf {
    match cached_location(root) {
        Some(location) => shared_dir(&location),
        None => legacy_dir(root),
    }
}

pub(super) fn ensure(root: &Path) -> Result<PathBuf> {
    let Some(location) = cached_location(root) else {
        return crate::dotdir::ensure(root, Some("local-metrics"));
    };
    let shared = shared_dir(&location);
    fs::create_dir_all(&shared).with_context(|| format!("creating {}", shared.display()))?;
    Ok(shared)
}

/// Name of the checkout `root` belongs to.
pub(super) fn worktree_name(root: &Path) -> String {
    let top_level =
        cached_location(root).map_or_else(|| root.to_path_buf(), |found| found.top_level);
    top_level
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// [`repo_location`] once per process and root, adopting any old ledger on the first look.
fn cached_location(root: &Path) -> Option<RepoLocation> {
    static FOUND: OnceLock<Mutex<HashMap<PathBuf, RepoLocation>>> = OnceLock::new();
    let mut found = FOUND
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(location) = found.get(root) {
        return Some(location.clone());
    }
    let location = repo_location(root)?;
    if let Err(err) = adopt_legacy(&legacy_dir(root), &shared_dir(&location)) {
        eprintln!(
            "[sensez metrics] adopting {}: {err:#}",
            legacy_dir(root).display()
        );
    }
    found.insert(root.to_path_buf(), location.clone());
    Some(location)
}

fn shared_dir(location: &RepoLocation) -> PathBuf {
    location
        .common_dir
        .join("sensez")
        .join(&location.prefix)
        .join("local-metrics")
}

fn legacy_dir(root: &Path) -> PathBuf {
    root.join(".sensez").join("local-metrics")
}

#[cfg(test)]
#[path = "ledger_tests.rs"]
mod tests;
