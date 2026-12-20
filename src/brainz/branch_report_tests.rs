use super::*;
use crate::brainz::events::{Origin, Stamp};

fn stamp(worktree: &str, head: &str) -> Stamp {
    Stamp {
        worktree: worktree.into(),
        head: head.into(),
    }
}

fn scan(ts: u64, branch: &str, origin: Origin, findings: u64, fixed: u64) -> Event {
    Event::Scan {
        ts,
        session: "s".into(),
        branch: branch.into(),
        stamp: stamp("checkout", "abc"),
        ms: 1,
        origin,
        reported: BTreeMap::from([("smells/long_function".into(), findings)]),
        resolved: BTreeMap::from([(
            "smells/long_function".into(),
            Resolved {
                count: fixed,
                secs_total: 0,
            },
        )]),
        reintroduced: BTreeMap::new(),
        files: 1,
        loc: 1,
        config_hash: None,
    }
}

fn gate_block(ts: u64, branch: &str) -> Event {
    Event::GateBlock {
        ts,
        session: "s".into(),
        branch: branch.into(),
        stamp: stamp("checkout", "abc"),
        scope: None,
        fingerprints: vec![],
    }
}

#[test]
fn findings_change_compares_the_first_and_last_scan_from_any_origin() {
    let events = [
        scan(10, "feat", Origin::Gate, 5, 0),
        scan(30, "feat", Origin::Tool, 2, 3),
    ];

    let report = by_branch(&events);

    assert_eq!(report[0]["findings_first_scan"], 5);
    assert_eq!(report[0]["findings_last_scan"], 2);
    assert_eq!(report[0]["findings_change"], -3);
}

#[test]
fn findings_change_is_unknown_with_a_single_scan() {
    let report = by_branch(&[scan(10, "feat", Origin::Tool, 5, 0), gate_block(11, "feat")]);

    assert_eq!(report[0]["findings_change"], Value::Null);
}

#[test]
fn findings_change_is_unknown_for_detached_checkouts() {
    let events = [
        scan(10, "unbranched", Origin::Tool, 5, 0),
        scan(20, "unbranched", Origin::Tool, 2, 0),
    ];

    assert_eq!(by_branch(&events)[0]["findings_change"], Value::Null);
}

#[test]
fn counts_fixes_from_scans_and_auto_resolves_and_blocks() {
    let events = [
        scan(10, "feat", Origin::Tool, 5, 1),
        Event::AutoResolve {
            ts: 20,
            session: "s".into(),
            branch: "feat".into(),
            stamp: stamp("checkout", "def"),
            resolved: BTreeMap::from([(
                "dead_code/function".into(),
                Resolved {
                    count: 2,
                    secs_total: 0,
                },
            )]),
            reintroduced: BTreeMap::new(),
        },
        gate_block(30, "feat"),
    ];

    let report = by_branch(&events);

    assert_eq!(
        (
            &report[0]["resolved"],
            &report[0]["gate_blocks"],
            &report[0]["scans"]
        ),
        (&json!(3), &json!(1), &json!(1))
    );
}

#[test]
fn head_is_the_latest_commit_recorded_on_the_branch() {
    let mut later = gate_block(20, "feat");
    if let Event::GateBlock { stamp, .. } = &mut later {
        stamp.head = "def".into();
    }

    let report = by_branch(&[scan(10, "feat", Origin::Tool, 1, 0), later]);

    assert_eq!(report[0]["head"], "def");
}

#[test]
fn lists_every_worktree_a_branch_was_worked_in() {
    let mut other = scan(20, "feat", Origin::Tool, 1, 0);
    if let Event::Scan { stamp, .. } = &mut other {
        stamp.worktree = "second".into();
    }

    let report = by_branch(&[scan(10, "feat", Origin::Tool, 1, 0), other]);

    assert_eq!(report[0]["worktrees"], json!(["checkout", "second"]));
}

#[test]
fn most_recent_branch_comes_first_and_the_list_is_capped() {
    let mut events: Vec<Event> = (0..25)
        .map(|n| scan(100 + n, &format!("branch-{n}"), Origin::Tool, 1, 0))
        .collect();
    events.push(scan(10, "old", Origin::Tool, 1, 0));

    let report = by_branch(&events);

    assert_eq!(report.as_array().unwrap().len(), MAX_BRANCHES);
    assert_eq!(report[0]["branch"], "branch-24");
}
