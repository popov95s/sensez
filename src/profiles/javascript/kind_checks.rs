//! JavaScript kind checks: `===` and `switch`.

use super::obsession::string_literal_text;
use crate::profiles::kind_checks::KindSyntax;
use crate::profiles::node_names::NodeNames;
use crate::spine::ir::KindCheck;
use tree_sitter::Node;

const SYNTAX: KindSyntax = KindSyntax {
    names: &["identifier", "member_expression"],
    string_text: string_literal_text,
};

pub(super) fn kind_check(node: Node, src: &[u8]) -> Option<KindCheck> {
    match node.kind_name() {
        "binary_expression"
            if matches!(
                node.field("operator")?.kind_name(),
                "===" | "==" | "!==" | "!="
            ) =>
        {
            SYNTAX.equality(node.field("left")?, node.field("right")?, src)
        }
        "switch_statement" => {
            let subject = node.field("value")?.named_child(0)?;
            SYNTAX.check(subject, &case_values(node), src)
        }
        _ => None,
    }
}

fn case_values(statement: Node) -> Vec<Node> {
    let Some(body) = statement.field("body") else {
        return Vec::new();
    };
    body.named_children(&mut body.walk())
        .filter_map(|case| case.field("value"))
        .collect()
}
