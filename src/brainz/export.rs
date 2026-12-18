//! Raw event log export, for analysis outside sensez.

use super::{hub, store};
use anyhow::{Context, Result};
use serde_json::Value;
use std::path::Path;

/// Recorded events, oldest first, optionally limited to one branch.
pub fn export_events(root: &Path, branch: Option<&str>) -> Result<Vec<Value>> {
    if !hub::enabled(root) {
        return Ok(Vec::new());
    }
    store::load_events(root)
        .iter()
        .filter(|event| branch.is_none_or(|name| event.branch() == name))
        .map(|event| serde_json::to_value(event).context("serializing event"))
        .collect()
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
