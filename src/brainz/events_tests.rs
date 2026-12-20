use super::*;

#[test]
fn absorb_aggregates_each_event_kind() {
    let mut t = Totals::default();
    t.absorb(&Event::Scan {
        ts: 10,
        session: "s".into(),
        branch: "main".into(),
        stamp: Stamp::default(),
        ms: 5,
        origin: Origin::Gate,
        reported: BTreeMap::from([("dead_code/function".into(), 3)]),
        resolved: BTreeMap::from([(
            "dead_code/function".into(),
            Resolved {
                count: 1,
                secs_total: 3600,
            },
        )]),
        reintroduced: BTreeMap::from([(
            "smells/god_module".into(),
            Resolved {
                count: 2,
                secs_total: 200,
            },
        )]),
        files: 120,
        loc: 9000,
        config_hash: Some(42),
    });
    t.absorb(&Event::Search {
        ts: 20,
        session: "s".into(),
        branch: "main".into(),
        stamp: Stamp::default(),
        ms: 5,
        query_len: 12,
        hits: 4,
        top_score: 0.7,
        first_on_repo: true,
        bytes_returned: 100,
        file_bytes_referenced: 5000,
    });
    t.absorb(&Event::Outcome {
        ts: 30,
        session: "s".into(),
        branch: "main".into(),
        stamp: Stamp::default(),
        detector: "duplication".into(),
        verdict: TriageVerdict::Debt,
        count: 2,
        detail: None,
    });

    assert_eq!((t.first_used, t.last_used), (10, 30));
    assert_eq!((t.scans, t.searches, t.first_searches), (1, 1, 1));
    assert_eq!(
        t.outcomes[&OutcomeKey::new(TriageVerdict::Debt, "duplication")],
        2
    );
    assert_eq!(t.est_context_bytes_saved, 4900);
    assert_eq!(t.scans_by_origin["gate"], 1);
    assert_eq!(t.reported_by_detector["dead_code/function"], 3);
    let ttr = &t.resolved_by_detector["dead_code/function"];
    assert_eq!((ttr.count, ttr.secs_total), (1, 3600));
    assert_eq!(t.reintroduced_by_detector["smells/god_module"].count, 2);
    assert_eq!(
        (t.scan_ms_total, t.scan_files_total, t.scan_loc_total),
        (5, 120, 9000)
    );
    // One scan → a config hash is anchored but no change is counted yet.
    assert_eq!((t.config_changes, t.last_config_hash), (0, Some(42)));
}

#[test]
fn outcome_event_keeps_its_on_disk_field_names() {
    let event = Event::Outcome {
        ts: 1,
        session: "s".into(),
        branch: "main".into(),
        stamp: Stamp::default(),
        detector: "dead_code/function".into(),
        verdict: TriageVerdict::FalsePositive,
        count: 1,
        detail: None,
    };

    let json = serde_json::to_string(&event).unwrap();

    assert!(json.contains(r#""pillar":"dead_code/function""#), "{json}");
    assert!(json.contains(r#""action":"false_positive""#), "{json}");
}

#[test]
fn outcome_tally_keys_round_trip_as_verdict_colon_detector() {
    let mut totals = Totals::default();
    totals
        .outcomes
        .insert(OutcomeKey::new(TriageVerdict::Debt, "smells/god_module"), 2);

    let json = serde_json::to_string(&totals).unwrap();
    let back: Totals = serde_json::from_str(&json).unwrap();

    assert!(json.contains(r#""debt:smells/god_module":2"#), "{json}");
    assert_eq!(back.outcomes, totals.outcomes);
}

#[test]
fn log_lines_written_before_stamps_still_parse() {
    let line =
        r#"{"event":"gate_block","ts":5,"session":"s","branch":"main","fingerprints":["a"]}"#;

    let event: Event = serde_json::from_str(line).unwrap();

    assert!(matches!(event, Event::GateBlock { stamp, .. } if stamp == Stamp::default()));
}

#[test]
fn stamp_is_written_flat_next_to_the_branch() {
    let event = Event::GateBlock {
        ts: 5,
        session: "s".into(),
        branch: "main".into(),
        stamp: Stamp {
            worktree: "checkout".into(),
            head: "abc123".into(),
        },
        scope: None,
        fingerprints: vec![],
    };

    let json = serde_json::to_value(&event).unwrap();

    assert_eq!(
        (json["worktree"].as_str(), json["head"].as_str()),
        (Some("checkout"), Some("abc123"))
    );
}
