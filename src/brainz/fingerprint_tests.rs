use super::*;
use serde_json::json;

#[test]
fn cycle_identity_ignores_module_order() {
    let a = cycle_key(&json!({"modules": ["x", "y"]}));
    let b = cycle_key(&json!({"modules": ["y", "x"]}));
    assert_eq!(a.hash, b.hash);
    assert_eq!(a.detector, Detector::Cycles);
}

fn dead_code(symbol: &str, kind: &str) -> u64 {
    dead_code_key(&json!({"module": "app", "symbol": symbol, "kind": kind})).hash
}

#[test]
fn a_whole_module_finding_keeps_its_identity_when_its_symbols_change() {
    assert_eq!(dead_code("a", "module"), dead_code("a, b", "module"));
}

#[test]
fn single_symbols_in_one_module_stay_distinct() {
    assert_ne!(dead_code("a", "function"), dead_code("b", "function"));
}
