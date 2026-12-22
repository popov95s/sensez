use super::repeated_kind;
use super::test_support::project;
use crate::config::smells::SmellConfig;
use crate::report::SmellFinding;

fn findings(files: &[(&str, &str)]) -> Vec<SmellFinding> {
    let (parsed, _) = project(files);
    let kept: Vec<_> = parsed.iter().collect();
    repeated_kind::detect(&kept, &SmellConfig::default())
}

fn only(files: &[(&str, &str)]) -> SmellFinding {
    let mut found = findings(files);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn python_check(name: &str, subject: &str, kinds: [&str; 2]) -> String {
    let [first, second] = kinds;
    format!(
        "def {name}(order, kind):\n    if {subject} == {first}:\n        return 1\n    if {subject} == {second}:\n        return 2\n\n\n"
    )
}

fn python_checks(names: &[&str], subject: &str, kinds: [&str; 2]) -> String {
    names
        .iter()
        .map(|name| python_check(name, subject, kinds))
        .collect()
}

const CARD_PAYPAL: [&str; 2] = ["\"card\"", "\"paypal\""];

#[test]
fn three_functions_in_different_files_make_one_finding() {
    let found = only(&[
        ("a/fee.py", &python_check("fee", "kind", CARD_PAYPAL)),
        (
            "b/icon.py",
            &python_check("icon", "order.kind", CARD_PAYPAL),
        ),
        ("c/label.py", &python_check("label", "kind", CARD_PAYPAL)),
    ]);
    assert!(found.file.ends_with("a/fee.py"));
    assert_eq!((found.metric, found.lines), (3, vec![2, 4]));
    for part in ["`kind` (card, paypal)", "b/icon.py:L1", "c/label.py:L1"] {
        assert!(found.message.contains(part), "{}", found.message);
    }
}

#[test]
fn two_functions_are_silent() {
    let source = python_checks(&["fee", "icon"], "kind", CARD_PAYPAL);
    assert!(findings(&[("a.py", &source)]).is_empty());
}

#[test]
fn one_shared_kind_is_silent() {
    let source = [
        python_check("fee", "kind", ["\"card\"", "\"cash\""]),
        python_check("icon", "kind", ["\"card\"", "\"bank\""]),
        python_check("label", "kind", ["\"card\"", "\"cheque\""]),
    ]
    .concat();
    assert!(findings(&[("a.py", &source)]).is_empty());
}

#[test]
fn unrelated_vocabularies_under_one_name_stay_apart() {
    let payments = python_checks(&["fee", "icon", "label"], "kind", CARD_PAYPAL);
    let shapes = python_checks(&["area", "edge", "draw"], "kind", ["\"circle\"", "\"box\""]);
    let found = findings(&[("pay.py", &payments), ("shape.py", &shapes)]);
    assert_eq!(found.len(), 2, "{found:?}");
}

#[test]
fn different_subjects_are_silent() {
    let source = [
        python_check("fee", "kind", CARD_PAYPAL),
        python_check("icon", "order.method", CARD_PAYPAL),
        python_check("label", "order.source", CARD_PAYPAL),
    ]
    .concat();
    assert!(findings(&[("a.py", &source)]).is_empty());
}

#[test]
fn python_enum_members_count_in_every_comparison_form() {
    let source = "\
def fee(order):
    match order.kind:
        case Kind.CARD | Kind.CASH:
            return 1
        case Kind.PAYPAL:
            return 2


def icon(kind):
    return kind in (Kind.CARD, Kind.PAYPAL)


def label(kind):
    if kind is Kind.CARD:
        return 1
    if Kind.PAYPAL != kind:
        return 2
";
    let found = only(&[("a.py", source)]);
    assert!(
        found.message.contains("`kind` (Kind.CARD, Kind.PAYPAL)"),
        "{}",
        found.message
    );
}

#[test]
fn typescript_switch_equality_and_inline_lists_count() {
    let source = "\
export function fee(order: Order) {
  switch (order.kind) {
    case \"card\":
      return 1;
    case \"paypal\":
      return 2;
  }
}
export const icon = (kind: Kind) => (kind === \"card\" ? 1 : kind !== \"paypal\" ? 2 : 3);
export function label(order: Order) {
  return [\"card\", \"paypal\"].includes(order.kind);
}
";
    assert_eq!(only(&[("a.ts", source)]).metric, 3);
}

#[test]
fn rust_string_checks_count() {
    let source = "\
fn fee(kind: &str) -> u8 {
    match kind {
        \"card\" | \"cash\" | \"paypal\" => 1,
        _ => 2,
    }
}
fn icon(order: &Order) -> u8 {
    match order.kind.as_str() {
        \"card\" => 1,
        \"paypal\" => 2,
        _ => 3,
    }
}
fn label(kind: &str) -> bool {
    kind == \"card\" || kind == \"paypal\"
}
";
    assert_eq!(only(&[("a.rs", source)]).metric, 3);
}

#[test]
fn methods_split_across_files_do_not_count() {
    let backend = |class: &str| {
        format!("class {class}:\n    def cast(self, kind):\n        return kind in (\"card\", \"paypal\")\n")
    };
    let pair = python_checks(&["fee", "icon"], "kind", CARD_PAYPAL);
    let files = [backend("A"), backend("B")];
    assert!(findings(&[("a.py", &files[0]), ("b.py", &files[1]), ("c.py", &pair)]).is_empty());
}

#[test]
fn functions_split_across_sibling_files_do_not_count() {
    let version = python_check("message", "kind", CARD_PAYPAL);
    let pair = python_checks(&["fee", "icon"], "kind", CARD_PAYPAL);
    let files = [
        ("en/a.py", version.as_str()),
        ("en/b.py", &version),
        ("c.py", &pair),
    ];
    assert!(findings(&files).is_empty());
}

#[test]
fn same_named_methods_in_one_file_count_once() {
    let class = |name: &str| {
        format!("class {name}:\n    def cast(self, kind):\n        return kind in (\"card\", \"paypal\")\n\n\n")
    };
    let pair = python_checks(&["fee", "icon"], "kind", CARD_PAYPAL);
    let source = [class("A"), class("B"), pair].concat();
    assert_eq!(only(&[("a.py", &source)]).metric, 3);
}

#[test]
fn single_kind_methods_do_not_add_up_to_one_place() {
    let class = |name: &str, kind: &str| {
        format!("class {name}:\n    def cast(self, kind):\n        return kind == \"{kind}\"\n\n\n")
    };
    let pair = python_checks(&["fee", "icon"], "kind", CARD_PAYPAL);
    let source = [class("A", "card"), class("B", "paypal"), pair].concat();
    assert!(findings(&[("a.py", &source)]).is_empty());
}

#[test]
fn constructors_of_different_classes_count_separately() {
    let class = |name: &str| {
        format!("class {name}:\n    def __init__(self, kind):\n        self.on = kind in (\"card\", \"paypal\")\n\n\n")
    };
    let source = [class("Fee"), class("Icon"), class("Label")].concat();
    assert_eq!(only(&[("a.py", &source)]).metric, 3);
}

#[test]
fn values_the_project_does_not_define_are_silent() {
    let cases = [
        ("request.method", ["\"GET\"", "\"POST\""]),
        ("operator", ["\"==\"", "\"!=\""]),
        ("mime", ["\"text/html\"", "\"text/css\""]),
        ("name", ["\"self\"", "\"cls\""]),
    ];
    for (subject, kinds) in cases {
        let source = python_checks(&["fee", "icon", "label"], subject, kinds);
        assert!(findings(&[("a.py", &source)]).is_empty(), "{subject}");
    }
}

#[test]
fn test_files_are_silent() {
    let source = python_checks(&["fee", "icon", "label"], "kind", CARD_PAYPAL);
    assert!(findings(&[("tests/test_pay.py", &source)]).is_empty());
}
