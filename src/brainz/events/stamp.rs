use serde::{Deserialize, Serialize};
use std::path::Path;

/// Which worktree and commit an event was recorded from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stamp {
    pub worktree: String,
    pub head: String,
}

impl Stamp {
    pub fn of(root: &Path) -> Self {
        Self {
            worktree: crate::brainz::ledger::worktree_name(root),
            head: crate::diff::git::head_commit(root).unwrap_or_default(),
        }
    }
}
