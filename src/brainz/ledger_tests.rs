use super::*;
use crate::brainz::events::{Event, Stamp};
use crate::brainz::store;
use crate::brainz::verdict::TriageVerdict;
use crate::test_support::GitTestRepo;

fn outcome(session: &str) -> Event {
    Event::Outcome {
        ts: 1,
        session: session.into(),
        branch: "main".into(),
        stamp: Stamp::default(),
        detector: "smells".into(),
        verdict: TriageVerdict::Debt,
        count: 1,
        detail: None,
    }
}

fn linked_worktree(repo: &GitTestRepo) -> (tempfile::TempDir, PathBuf) {
    let holder = tempfile::tempdir().unwrap();
    let linked = holder.path().join("linked");
    assert!(repo.git(&["worktree", "add", "-b", "other", linked.to_str().unwrap()]));
    (holder, linked)
}

#[test]
fn linked_worktrees_append_to_one_event_log() {
    let repo = GitTestRepo::new("t.py", "x = 1\n").unwrap();
    let (_holder, linked) = linked_worktree(&repo);

    store::append_events(&repo.root, &[outcome("main-session")]).unwrap();
    store::append_events(&linked, &[outcome("linked-session")]).unwrap();

    assert_eq!(dir(&repo.root), dir(&linked));
    assert_eq!(store::load_events(&linked).len(), 2);
}

#[test]
fn shared_ledger_stays_out_of_the_working_tree() {
    let repo = GitTestRepo::new("t.py", "x = 1\n").unwrap();

    store::append_events(&repo.root, &[outcome("s")]).unwrap();

    assert!(!repo.root.join(".sensez").exists());
    assert!(repo
        .root
        .join(".git/sensez/local-metrics/events.jsonl")
        .is_file());
}

#[test]
fn outside_git_the_ledger_stays_in_dot_sensez() {
    let tmp = tempfile::tempdir().unwrap();

    store::append_events(tmp.path(), &[outcome("s")]).unwrap();

    assert!(tmp
        .path()
        .join(".sensez/local-metrics/events.jsonl")
        .is_file());
}

#[test]
fn subdirectory_roots_keep_separate_ledgers() {
    let repo = GitTestRepo::new("t.py", "x = 1\n").unwrap();
    let package = repo.root.join("packages/api");
    std::fs::create_dir_all(&package).unwrap();

    store::append_events(&package, &[outcome("s")]).unwrap();

    assert!(store::load_events(&repo.root).is_empty());
    assert_eq!(store::load_events(&package).len(), 1);
}

#[test]
fn legacy_ledger_moves_into_the_shared_one() {
    let repo = GitTestRepo::new("t.py", "x = 1\n").unwrap();
    let legacy = repo.root.join(".sensez/local-metrics");
    std::fs::create_dir_all(&legacy).unwrap();
    std::fs::write(legacy.join("events.jsonl"), "{\"event\":\"outcome\",\"ts\":1,\"session\":\"old\",\"branch\":\"main\",\"pillar\":\"smells\",\"action\":\"debt\",\"count\":1}\n").unwrap();

    store::append_events(&repo.root, &[outcome("new")]).unwrap();

    assert!(!legacy.exists());
    assert_eq!(store::load_events(&repo.root).len(), 2);
}

#[test]
fn old_ledger_merges_into_a_shared_one_that_already_exists() {
    let repo = GitTestRepo::new("t.py", "x = 1\n").unwrap();
    let (_holder, linked) = linked_worktree(&repo);
    store::save_totals(&linked, &Default::default()).unwrap();
    store::append_events(&linked, &[outcome("linked")]).unwrap();
    let legacy = repo.root.join(".sensez/local-metrics");
    std::fs::create_dir_all(&legacy).unwrap();
    let old = serde_json::to_string(&outcome("old")).unwrap();
    std::fs::write(legacy.join("events.jsonl"), format!("{old}\n")).unwrap();

    let events = store::load_events(&repo.root);

    assert_eq!(events.len(), 2);
    assert_eq!(
        store::load_totals(&repo.root)
            .outcomes
            .values()
            .sum::<u64>(),
        1
    );
    assert!(!legacy.exists());
}

#[test]
fn a_subdirectory_root_is_stamped_with_its_checkout_name() {
    let repo = GitTestRepo::new("t.py", "x = 1\n").unwrap();
    let (_holder, linked) = linked_worktree(&repo);
    let package = linked.join("packages/api");
    std::fs::create_dir_all(&package).unwrap();

    assert_eq!(worktree_name(&package), "linked");
}
