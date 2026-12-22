//! `mutated_parameter`: private collectors, mutation shapes and anchors.

use super::test_support::local_of;
use crate::config::smells::Smells;
use crate::report::{SmellFinding, SmellKind};

fn mutated(name: &str, body: &str) -> Vec<SmellFinding> {
    local_of(name, body, &Smells::default(), SmellKind::MutatedParameter)
}

#[test]
fn private_collector_with_leading_collection_param_is_quiet() {
    let body = "const appendTo = (groups: Map<string, number[]>, key: string, i: number) => {\n  groups.set(key, [i]);\n};\nconst addTrimmed = (into: Set<string>, value: string) => {\n  into.add(value.trim());\n};\nexport function g(words: string[]) { const m = new Map<string, number[]>(); const s = new Set<string>(); words.forEach((w, i) => { appendTo(m, w, i); addTrimmed(s, w); }); return { m, s }; }\n";
    assert!(mutated("a.ts", body).is_empty());
}

#[test]
fn python_private_collector_with_leading_dict_param_is_quiet() {
    let body = "def _add_word(index: dict[str, list[int]], word: str, position: int) -> None:\n    index.setdefault(word[:1], []).append(position)\n    index[word] = [position]\n";
    assert!(mutated("a.py", body).is_empty());
}

#[test]
fn exported_collector_still_fires() {
    let body = "export const appendTo = (groups: Map<string, number[]>, key: string) => {\n  groups.set(key, []);\n};\n";
    assert_eq!(mutated("a.ts", body).len(), 1);
}

#[test]
fn object_assign_on_a_param_is_a_mutation() {
    let body =
        "export function discount(order: Order) {\n  Object.assign(order, { total: 1 });\n}\n";
    assert_eq!(mutated("o.ts", body).len(), 1);
}

#[test]
fn deleting_a_param_property_is_a_mutation() {
    let body = "export function dropTotal(order: Partial<Order>) {\n  delete order.total;\n}\n";
    assert_eq!(mutated("d.ts", body).len(), 1);
}

#[test]
fn mutating_a_destructured_param_is_a_mutation() {
    let body = "export const sortInPlace = ({ items }: Order) => {\n  items.sort();\n};\n";
    let found = mutated("s.ts", body);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("items"), "{}", found[0].message);
}

#[test]
fn finding_is_anchored_at_the_first_mutation() {
    let body = "export function tag(rows: string[], extra: string[]) {\n  const n = rows.length;\n  if (n > 3) {\n    rows.push(\"x\");\n  }\n  extra.sort();\n}\n";
    let found = mutated("t.ts", body);
    assert_eq!(found[0].line, 4);
    assert_eq!(found[0].lines, vec![4, 6]);
}

fn assert_quiet(cases: &[(&str, &str)]) {
    for (name, body) in cases {
        let found = mutated(name, body);
        assert!(found.is_empty(), "{body}\n{found:?}");
    }
}

fn assert_fires(cases: &[(&str, &str)]) {
    for (name, body) in cases {
        assert_eq!(mutated(name, body).len(), 1, "{body}");
    }
}

#[test]
fn collected_arguments_belong_to_the_function() {
    assert_quiet(&[
        ("a.py", "def f(**options):\n    options[\"status\"] = \"new\"\n    options.pop(\"id\", None)\n    return options\n"),
        ("b.py", "def f(**options: str):\n    if options:\n        del options[\"id\"]\n    return options\n"),
        ("c.ts", "export function f({ id, ...options }: Order) {\n  delete options.draft;\n  return options;\n}\n"),
        ("d.ts", "export const f = (...names: string[]) => {\n  names.sort();\n  return names;\n};\n"),
    ]);
}

#[test]
fn writes_below_collected_arguments_reach_the_caller() {
    assert_fires(&[
        ("a.py", "def f(**options):\n    options[\"context\"][\"id\"] = 1\n"),
        ("b.py", "def f(**options):\n    options[\"names\"].append(1)\n"),
        ("c.ts", "export function f({ id, ...options }: Order) {\n  options[\"lines\"][0] = id;\n}\n"),
        ("d.ts", "export function f({ names, ...options }: Order) {\n  names.sort();\n  return options;\n}\n"),
    ]);
}

#[test]
fn parameter_replaced_by_a_copy_belongs_to_the_function() {
    assert_quiet(&[
        ("a.py", "def f(names):\n    names = list(names)\n    names.sort()\n    return names\n"),
        ("b.py", "def f(params):\n    params = params.copy()\n    if params:\n        params.pop(\"id\")\n    return params\n"),
        ("c.py", "def f(params):\n    params = {**params}\n    for key in KEYS:\n        params[key] = 1\n    return params\n"),
        ("d.py", "def f(params=None):\n    params = dict(params) if params else {}\n    params[\"id\"] = 1\n    return params\n"),
        ("e.py", "import copy\ndef f(tree):\n    tree = copy.deepcopy(tree)\n    tree[\"root\"][\"id\"] = 1\n    return tree\n"),
        ("f.ts", "export function f(names: string[]) {\n  names = [...names];\n  names.sort();\n  return names;\n}\n"),
        ("g.ts", "export function f(names: string[]) {\n  names = names.slice();\n  if (names.length) { names.push(\"x\"); }\n  return names;\n}\n"),
        ("h.ts", "export function f(tree: Record<string, any>) {\n  tree = structuredClone(tree);\n  tree[\"root\"][\"id\"] = 1;\n  return tree;\n}\n"),
    ]);
}

#[test]
fn parameter_that_may_still_be_the_callers_fires() {
    assert_fires(&[
        ("a.py", "def f(names):\n    names.sort()\n    names = list(names)\n    return names\n"),
        ("b.py", "def f(names):\n    if not names:\n        names = []\n    names.append(1)\n"),
        ("c.py", "def f(names):\n    names = names or []\n    names.append(1)\n"),
        ("d.py", "def f(names):\n    names = check(names)\n    names.append(1)\n"),
        ("e.py", "def f(params):\n    params = dict(params)\n    params[\"context\"][\"id\"] = 1\n"),
        ("f.ts", "export function f(names: string[]) {\n  names.sort();\n  names = [...names];\n  return names;\n}\n"),
        ("g.ts", "export function f(names: string[], other: string[]) {\n  other = [...names];\n  names.push(\"x\");\n  return other;\n}\n"),
    ]);
}

#[test]
fn rust_parameter_rebinding_is_quiet() {
    assert_quiet(&[(
        "a.rs",
        "pub fn f(mut rest: &[u8], mut total: usize) -> usize {\n    while !rest.is_empty() {\n        rest = &rest[1..];\n        total += 1;\n    }\n    total\n}\n",
    )]);
    assert_fires(&[("b.rs", "pub fn f(rows: &mut [u8]) {\n    rows[0] = 1;\n}\n")]);
}
