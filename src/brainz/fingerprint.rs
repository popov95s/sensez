//! Stable finding fingerprints.

mod types;

use crate::fingerprints::{self, Fingerprint};
use crate::report::SmellKind;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub use crate::report::Pillar;
pub use types::{Detector, Label};

/// One scan's findings: pillar → fingerprints in report order.
pub type Prints = fingerprints::Groups<Pillar, Label, Detector>;

/// A single finding's stable identity for a scan.
pub type Print = Fingerprint<Pillar, Label, Detector>;

/// A fingerprint persisted across scans with its age, label, and detector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgedEntry {
    pub first_seen: u64,
    pub label: Label,
    pub class: Detector,
}

/// Fingerprints banked as resolved, kept so a finding that later comes back is detected as a *reintroduction*.
pub type ResolvedHistory = BTreeMap<String, ResolvedRecord>;

/// One previously-resolved finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedRecord {
    pub class: Detector,
    pub resolved_ts: u64,
}

/// Pillar → fingerprint (hex string.
pub type Aged = BTreeMap<Pillar, BTreeMap<String, AgedEntry>>;

/// Fingerprint every pillar of a JSON-serialized `AnalysisReport`.
pub fn fingerprints(report: &Value) -> Prints {
    Pillar::ALL
        .into_iter()
        .map(|namespace| {
            let key_fn = key_fn(namespace);
            let prints = report
                .get(namespace.as_str())
                .and_then(Value::as_array)
                .map(|findings| {
                    findings
                        .iter()
                        .map(|finding| {
                            let key = key_fn(finding);
                            Print::identity(key.hash, key.namespace, key.label, key.detector)
                        })
                        .collect()
                })
                .unwrap_or_default();
            (namespace, prints)
        })
        .collect()
}

/// Moves baselines saved before whole modules were identified by name alone to their new keys.
pub fn rekey_whole_modules(mut aged: Aged) -> Aged {
    if let Some(entries) = aged.get_mut(&Pillar::DeadCode) {
        *entries = std::mem::take(entries)
            .into_iter()
            .map(|(key, entry)| {
                let renamed = entry.label.whole_module_hash().map(fingerprints::hex);
                (renamed.unwrap_or(key), entry)
            })
            .collect();
    }
    aged
}

/// Retain items whose fingerprint satisfies the predicate.
pub fn retain_by_fingerprint<T>(
    items: &mut Vec<T>,
    prints: Option<&Vec<Print>>,
    predicate: impl Fn(&Print) -> bool,
) {
    let Some(prints) = prints else {
        return;
    };
    let mut i = 0;
    items.retain(|_| {
        let keep = prints.get(i).map(&predicate).unwrap_or(true);
        i += 1;
        keep
    });
}

/// Partition items by fingerprint predicate, moving matching items to the end.
pub fn partition_by_fingerprint<T>(
    items: &mut Vec<T>,
    prints: Option<&Vec<Print>>,
    predicate: impl Fn(&Print) -> bool,
) {
    let Some(prints) = prints else {
        return;
    };
    let (mut trusted, mut sink) = (Vec::new(), Vec::new());
    for (i, item) in std::mem::take(items).into_iter().enumerate() {
        let matches = prints.get(i).map(&predicate).unwrap_or(false);
        if matches {
            sink.push(item);
        } else {
            trusted.push(item);
        }
    }
    trusted.append(&mut sink);
    *items = trusted;
}

/// Per-detector reported counts for a report (e.g.
pub fn detector_counts(report: &Value) -> BTreeMap<String, u64> {
    fingerprints::class_counts(&fingerprints(report))
}

/// Stable identity fields for one finding.
struct FingerprintKey {
    hash: u64,
    namespace: Pillar,
    label: Label,
    detector: Detector,
}

type KeyFn = fn(&Value) -> FingerprintKey;

fn key_fn(pillar: Pillar) -> KeyFn {
    match pillar {
        Pillar::Cycles => cycle_key,
        Pillar::DeadCode => dead_code_key,
        Pillar::Boundaries => boundary_key,
        Pillar::Duplication => clone_key,
        Pillar::Smells => smell_key,
    }
}

fn hash_parts(parts: &[&str]) -> u64 {
    fingerprints::hash_parts(parts)
}

fn field<'v>(finding: &'v Value, key: &str) -> &'v str {
    finding.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Identity: the set of modules in the cycle (order-independent).
fn cycle_key(finding: &Value) -> FingerprintKey {
    let mut modules: Vec<&str> = finding
        .get("modules")
        .and_then(Value::as_array)
        .map(|m| m.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    modules.sort_unstable();
    let label = modules.join(" ↔ ");
    FingerprintKey {
        hash: hash_parts(&modules),
        label: Label::Cycle { modules: label },
        namespace: Pillar::Cycles,
        detector: Detector::Cycles,
    }
}

/// Identity.
fn dead_code_key(finding: &Value) -> FingerprintKey {
    let (module, symbol, kind) = (
        field(finding, "module"),
        field(finding, "symbol"),
        field(finding, "kind"),
    );
    let label = Label::DeadCode {
        module: module.to_string(),
        symbol: symbol.to_string(),
        symbol_kind: kind.to_string(),
    };
    FingerprintKey {
        hash: label
            .whole_module_hash()
            .unwrap_or_else(|| hash_parts(&[module, symbol, kind])),
        label,
        namespace: Pillar::DeadCode,
        detector: Detector::DeadCode {
            symbol_kind: kind.to_string(),
        },
    }
}

/// Identity: the forbidden edge and the rule that forbids it.
fn boundary_key(finding: &Value) -> FingerprintKey {
    let (from, to, rule) = (
        field(finding, "from_module"),
        field(finding, "to_module"),
        field(finding, "rule"),
    );
    FingerprintKey {
        hash: hash_parts(&[from, to, rule]),
        label: Label::Boundary {
            from: from.to_string(),
            to: to.to_string(),
            rule: rule.to_string(),
        },
        namespace: Pillar::Boundaries,
        detector: Detector::Boundaries,
    }
}

/// Identity.
fn clone_key(finding: &Value) -> FingerprintKey {
    let mut files: Vec<&str> = finding
        .get("occurrences")
        .and_then(Value::as_array)
        .map(|occ| occ.iter().map(|o| field(o, "file")).collect())
        .unwrap_or_default();
    let arity = files.len().to_string();
    files.sort_unstable();
    files.dedup();
    let label = files.join(" + ");
    files.push(&arity);
    FingerprintKey {
        hash: hash_parts(&files),
        label: Label::Clone {
            arity: arity.parse().unwrap_or_default(),
            files: label,
        },
        namespace: Pillar::Duplication,
        detector: Detector::Duplication,
    }
}

/// Identity.
fn smell_key(finding: &Value) -> FingerprintKey {
    let (kind, file, symbol) = (
        field(finding, "kind"),
        field(finding, "file"),
        field(finding, "symbol"),
    );
    let smell = serde_json::from_value(finding.get("kind").cloned().unwrap_or(Value::Null))
        .unwrap_or(SmellKind::LongFunction);
    FingerprintKey {
        hash: hash_parts(&[kind, file, symbol]),
        label: Label::Smell {
            smell,
            file: file.to_string(),
            symbol: symbol.to_string(),
        },
        namespace: Pillar::Smells,
        detector: Detector::Smell { smell },
    }
}

#[cfg(test)]
#[path = "fingerprint_tests.rs"]
mod tests;
