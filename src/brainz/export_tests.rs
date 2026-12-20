use super::*;
use crate::brainz::events::{Event, Stamp};
use crate::brainz::verdict::TriageVerdict;

fn outcome(ts: u64, branch: &str) -> Event {
    Event::Outcome {
        ts,
        session: "s".into(),
        branch: branch.into(),
        stamp: Stamp {
            worktree: "checkout".into(),
            head: "abc".into(),
        },
        detector: "smells".into(),
        verdict: TriageVerdict::Debt,
        count: 1,
        detail: None,
    }
}

#[test]
fn exports_every_event_with_its_stamp() {
    let tmp = tempfile::tempdir().unwrap();
    store::append_events(tmp.path(), &[outcome(1, "a"), outcome(2, "b")]).unwrap();

    let events = export_events(tmp.path(), None).unwrap();

    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["worktree"], "checkout");
}

#[test]
fn branch_filter_keeps_only_that_branch() {
    let tmp = tempfile::tempdir().unwrap();
    store::append_events(tmp.path(), &[outcome(1, "a"), outcome(2, "b")]).unwrap();

    let events = export_events(tmp.path(), Some("b")).unwrap();

    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["branch"], "b");
}

#[test]
fn exports_nothing_when_metrics_are_disabled() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(
        tmp.path().join("sensez.toml"),
        "[self_improvement]\nenabled = false\n",
    )
    .unwrap();
    store::append_events(tmp.path(), &[outcome(1, "a")]).unwrap();

    assert!(export_events(tmp.path(), None).unwrap().is_empty());
}
