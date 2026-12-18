//! Where a repo's metrics live: one ledger shared by every worktree of the repo.

use crate::diff::git::{repo_location, RepoLocation};
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn dir(root: &Path) -> PathBuf {
    match repo_location(root) {
        Some(location) => shared_dir(&location),
        None => legacy_dir(root),
    }
}

pub(super) fn ensure(root: &Path) -> Result<PathBuf> {
    let Some(location) = repo_location(root) else {
        return crate::dotdir::ensure(root, Some("local-metrics"));
    };
    let shared = shared_dir(&location);
    if !shared.is_dir() {
        adopt_legacy(&legacy_dir(root), &shared)?;
        fs::create_dir_all(&shared).with_context(|| format!("creating {}", shared.display()))?;
    }
    Ok(shared)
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

fn adopt_legacy(legacy: &Path, shared: &Path) -> Result<()> {
    if !legacy.is_dir() {
        return Ok(());
    }
    if let Some(parent) = shared.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    match fs::rename(legacy, shared) {
        Err(_) if shared.is_dir() => Ok(()),
        outcome => outcome.with_context(|| format!("moving {}", legacy.display())),
    }
}

#[cfg(test)]
#[path = "ledger_tests.rs"]
mod tests;
