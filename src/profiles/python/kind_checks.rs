//! Python kind checks: `==`, `is`, `in (...)` and `match`.

use super::obsession::string_literal_text;
use crate::profiles::kind_checks::KindSyntax;
use crate::profiles::node_names::NodeNames;
use crate::spine::ir::KindCheck;
use tree_sitter::Node;

const SYNTAX: KindSyntax = KindSyntax {
    names: &["identifier", "attribute", "dotted_name"],
    string_text: string_literal_text,
};

pub(super) fn kind_check(node: Node, src: &[u8]) -> Option<KindCheck> {
    match node.kind_name() {
        "comparison_operator" => comparison(node, src),
        "match_statement" => SYNTAX.check(node.field("subject")?, &case_values(node), src),
        _ => None,
    }
}

fn comparison(node: Node, src: &[u8]) -> Option<KindCheck> {
    if node.named_child_count() != 2 {
        return None;
    }
    let (left, right) = (node.named_child(0)?, node.named_child(1)?);
    match node.field("operators")?.kind_name() {
        "==" | "!=" | "is" | "is not" => SYNTAX.equality(left, right, src),
        "in" | "not in" if matches!(right.kind_name(), "tuple" | "list" | "set") => {
            let members: Vec<Node> = right.named_children(&mut right.walk()).collect();
            SYNTAX.check(left, &members, src)
        }
        _ => None,
    }
}

fn case_values(statement: Node) -> Vec<Node> {
    let Some(body) = statement.field("body") else {
        return Vec::new();
    };
    body.named_children(&mut body.walk())
        .filter(|clause| clause.kind_name() == "case_clause")
        .flat_map(|clause| {
            clause
                .named_children(&mut clause.walk())
                .filter(|child| child.kind_name() == "case_pattern")
                .flat_map(alternatives)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The values of `"a"` or `"a" | "b"`.
fn alternatives(pattern: Node) -> Vec<Node> {
    pattern
        .named_children(&mut pattern.walk())
        .flat_map(|value| match value.kind_name() {
            "union_pattern" => value.named_children(&mut value.walk()).collect(),
            _ => vec![value],
        })
        .collect()
}
