use crate::report::ScanStage;
use crate::test_support::write;

fn analyze_issues(files: &[(&str, &str)]) -> Vec<String> {
    let tmp = tempfile::tempdir().unwrap();
    for (name, text) in files {
        write(tmp.path(), name, text);
    }
    let (report, _) = crate::analyze_path(tmp.path(), None).unwrap();
    report
        .meta
        .issues
        .into_iter()
        .filter(|issue| issue.stage == ScanStage::Analyze)
        .map(|issue| issue.message)
        .collect()
}

#[test]
fn an_empty_scan_names_its_cause() {
    let too_deep = format!("x = {}1{}", "(".repeat(100_000), ")".repeat(100_000));
    let cases: [(&[(&str, &str)], &str); 3] = [
        (&[("main.go", "package main\n")], "found no ."),
        (
            &[
                ("app.py", "x = 1\n"),
                ("sensez.toml", "exclude = [\"**/*.py\"]\n"),
            ],
            "all 1 source file(s)",
        ),
        (&[("deep.py", &too_deep)], "none of the 1 source file(s)"),
    ];
    for (files, cause) in cases {
        let issues = analyze_issues(files);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(
            issues[0].starts_with(&format!("no files analyzed: {cause}")),
            "{issues:?}"
        );
    }
}

#[test]
fn one_readable_file_is_enough() {
    let too_deep = format!("x = {}1{}", "(".repeat(100_000), ")".repeat(100_000));
    let issues = analyze_issues(&[("deep.py", &too_deep), ("app.py", "x = 1\n")]);
    assert!(issues.is_empty(), "{issues:?}");
}
