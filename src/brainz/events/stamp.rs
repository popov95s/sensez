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
            worktree: root
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            head: crate::diff::git::head_commit(root).unwrap_or_default(),
        }
    }
}
