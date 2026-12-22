//! Rust kind checks on strings; enum matches are left to the compiler.

use super::calls::method_call;
use super::unit_helpers::{is_string, unquote};
use crate::profiles::kind_checks::KindSyntax;
use crate::profiles::node_names::NodeNames;
use crate::profiles::walk::node_text;
use crate::spine::ir::KindCheck;
use tree_sitter::Node;

const SYNTAX: KindSyntax = KindSyntax {
    names: &["identifier", "field_expression"],
    string_text,
};
const STRING_VIEWS: &[&str] = &["as_str", "as_ref", "as_deref"];

pub(super) fn kind_check(node: Node, src: &[u8]) -> Option<KindCheck> {
    match node.kind_name() {
        "binary_expression" if matches!(node.field("operator")?.kind_name(), "==" | "!=") => {
            SYNTAX.equality(node.field("left")?, node.field("right")?, src)
        }
        "match_expression" => {
            let subject = viewed(node.field("value")?, src);
            SYNTAX.check(subject, &arm_values(node), src)
        }
        _ => None,
    }
}

/// `kind` in `kind.as_str()`.
fn viewed<'t>(value: Node<'t>, src: &'t [u8]) -> Node<'t> {
    match method_call(value, src) {
        Some((method, receiver)) if STRING_VIEWS.contains(&method) => receiver,
        _ => value,
    }
}

fn arm_values(expression: Node) -> Vec<Node> {
    let Some(body) = expression.field("body") else {
        return Vec::new();
    };
    body.named_children(&mut body.walk())
        .filter_map(|arm| arm.field("pattern")?.named_child(0))
        .flat_map(alternatives)
        .collect()
}

/// The values of `"a"` or `"a" | "b" | "c"`, which nests to the left.
fn alternatives(pattern: Node) -> Vec<Node> {
    if pattern.kind_name() != "or_pattern" {
        return vec![pattern];
    }
    pattern
        .named_children(&mut pattern.walk())
        .flat_map(alternatives)
        .collect()
}

fn string_text(node: Node, src: &[u8]) -> Option<String> {
    is_string(node.kind_name())
        .then(|| node_text(node, src).map(unquote))
        .flatten()
}
