//! Per-branch rollup of the event log: what sensez caught and fixed on each branch.

use super::events::{Event, Resolved};
use super::hub::UNBRANCHED;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const MAX_BRANCHES: usize = 20;

#[derive(Default)]
struct BranchTally {
    worktrees: BTreeSet<String>,
    head: String,
    first_ts: u64,
    last_ts: u64,
    scans: u64,
    gate_blocks: u64,
    resolved: u64,
    reintroduced: u64,
    scan_findings: Vec<u64>,
}

impl BranchTally {
    fn absorb(&mut self, event: &Event) {
        let stamp = event.stamp();
        if !stamp.worktree.is_empty() {
            self.worktrees.insert(stamp.worktree.clone());
        }
        if !stamp.head.is_empty() {
            self.head = stamp.head.clone();
        }
        if self.first_ts == 0 {
            self.first_ts = event.ts();
        }
        self.last_ts = event.ts();
        match event {
            Event::Scan {
                reported,
                resolved,
                reintroduced,
                ..
            } => {
                self.scans += 1;
                self.resolved += total(resolved);
                self.reintroduced += total(reintroduced);
                self.scan_findings.push(reported.values().sum());
            }
            Event::AutoResolve {
                resolved,
                reintroduced,
                ..
            } => {
                self.resolved += total(resolved);
                self.reintroduced += total(reintroduced);
            }
            Event::GateBlock { .. } => self.gate_blocks += 1,
            Event::Search { .. } | Event::Outcome { .. } => {}
        }
    }

    /// Unknown for `unbranched`, which pools unrelated detached checkouts.
    fn findings_change(&self, branch: &str) -> Option<i64> {
        if branch == UNBRANCHED || self.scan_findings.len() < 2 {
            return None;
        }
        let first = i64::try_from(*self.scan_findings.first()?).ok()?;
        let last = i64::try_from(*self.scan_findings.last()?).ok()?;
        Some(last - first)
    }

    fn to_json(&self, branch: &str) -> Value {
        json!({
            "branch": branch,
            "worktrees": self.worktrees,
            "head": self.head,
            "first_unix": self.first_ts,
            "last_unix": self.last_ts,
            "scans": self.scans,
            "gate_blocks": self.gate_blocks,
            "resolved": self.resolved,
            "reintroduced": self.reintroduced,
            "findings_first_scan": self.scan_findings.first(),
            "findings_last_scan": self.scan_findings.last(),
            "findings_change": self.findings_change(branch),
        })
    }
}

fn total(tallies: &BTreeMap<String, Resolved>) -> u64 {
    tallies.values().map(|tally| tally.count).sum()
}

/// The most recently active branches with their scans, gate blocks and fixes.
pub fn by_branch(events: &[Event]) -> Value {
    let mut ordered: Vec<&Event> = events.iter().collect();
    ordered.sort_by_key(|event| event.ts());
    let mut tallies: BTreeMap<&str, BranchTally> = BTreeMap::new();
    for event in ordered {
        tallies.entry(event.branch()).or_default().absorb(event);
    }
    let mut recent: Vec<(&str, BranchTally)> = tallies.into_iter().collect();
    recent.sort_by_key(|(_, tally)| std::cmp::Reverse(tally.last_ts));
    recent.truncate(MAX_BRANCHES);
    Value::Array(
        recent
            .iter()
            .map(|(branch, tally)| tally.to_json(branch))
            .collect(),
    )
}

#[cfg(test)]
#[path = "branch_report_tests.rs"]
mod tests;
