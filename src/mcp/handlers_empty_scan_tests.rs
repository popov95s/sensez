use super::super::protocol::handle_message;
use serde_json::json;

#[test]
fn scan_tool_says_when_no_source_file_was_read() {
    let _metrics = crate::test_support::metrics_guard();
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("main.go"), "package main\n").unwrap();
    let path = tmp.path().to_string_lossy().into_owned();

    let req = json!({"jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": {
        "name": "noze_sniff", "arguments": {"path": path, "diff": false}
    }});
    let resp = handle_message(&req).unwrap();

    let text = resp["result"]["content"][0]["text"].as_str().unwrap();
    let report: serde_json::Value = serde_json::from_str(text).unwrap();
    let issue = &report["meta"]["issues"][0];
    assert_eq!(issue["stage"], "analyze");
    assert!(
        issue["message"]
            .as_str()
            .unwrap()
            .starts_with("no files analyzed"),
        "{issue}"
    );
}
