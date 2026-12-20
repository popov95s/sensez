//! Merges a checkout's pre-shared ledger into the shared one.

use super::events::{Event, Totals};
use super::{file_lock, json_file, store};
use anyhow::{Context, Result};
use serde_json::{Map, Value};
use std::fs;
use std::io::Write;
use std::path::Path;

pub(super) fn adopt_legacy(legacy: &Path, shared: &Path) -> Result<()> {
    if !legacy.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(shared).with_context(|| format!("creating {}", shared.display()))?;
    let _lock = file_lock::acquire_in(shared, "flush.lock")?;
    if !legacy.is_dir() {
        return Ok(());
    }
    merge_totals(legacy, shared)?;
    merge_triage(legacy, shared)?;
    append_events(legacy, shared)?;
    copy_missing(legacy, shared)?;
    fs::remove_dir_all(legacy).with_context(|| format!("removing {}", legacy.display()))
}

/// Folds the old events into existing totals, keeping the latest scan's finding counts.
fn merge_totals(legacy: &Path, shared: &Path) -> Result<()> {
    let target = shared.join("totals.json");
    if !target.exists() {
        return Ok(());
    }
    let mut totals: Totals = json_file::load_or_default(&target);
    let latest_reported = totals.reported_by_detector.clone();
    for line in read_events(legacy).lines() {
        if let Ok(event) = serde_json::from_str::<Event>(line) {
            totals.absorb(&event);
        }
    }
    totals.reported_by_detector = latest_reported;
    let json = serde_json::to_vec_pretty(&totals).context("serializing totals")?;
    store::write_durable(&target, &json)
}

fn merge_triage(legacy: &Path, shared: &Path) -> Result<()> {
    let target = shared.join("triage.json");
    if !target.exists() {
        return Ok(());
    }
    let mut verdicts: Map<String, Value> = json_file::load_or_default(&legacy.join("triage.json"));
    verdicts.extend(json_file::load_or_default::<Map<String, Value>>(&target));
    let json = serde_json::to_vec_pretty(&verdicts).context("serializing triage")?;
    store::write_durable(&target, &json)
}

fn append_events(legacy: &Path, shared: &Path) -> Result<()> {
    let target = shared.join("events.jsonl");
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&target)
        .with_context(|| format!("appending {}", target.display()))?;
    file.write_all(read_events(legacy).as_bytes())
        .and_then(|()| file.sync_all())
        .with_context(|| format!("appending {}", target.display()))
}

fn read_events(legacy: &Path) -> String {
    fs::read_to_string(legacy.join("events.jsonl")).unwrap_or_default()
}

/// Copies every file the shared ledger does not have yet, across filesystems too.
fn copy_missing(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    let entries = fs::read_dir(from).with_context(|| format!("reading {}", from.display()))?;
    for entry in entries {
        let source = entry?.path();
        let Some(name) = source.file_name() else {
            continue;
        };
        let target = to.join(name);
        if source.is_dir() {
            copy_missing(&source, &target)?;
        } else if !target.exists() {
            fs::copy(&source, &target).with_context(|| format!("copying {}", source.display()))?;
        }
    }
    Ok(())
}
