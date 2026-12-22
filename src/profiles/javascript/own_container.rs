//! JS/TS containers a function creates for itself.

use crate::profiles::node_names::NodeNames;
use crate::profiles::own_container::{CopyDepth, OwnContainerSyntax};
use crate::profiles::walk::node_text;
use tree_sitter::Node;

pub(super) const OWN_CONTAINER: OwnContainerSyntax = OwnContainerSyntax {
    is_function: super::units::is_function,
    target_root: super::obsession::target_root,
    collects_arguments,
    assignment_kind: "assignment_expression",
    copy_depth,
};

const COPYING_METHODS: &[&str] = &[
    "concat",
    "filter",
    "flat",
    "flatMap",
    "map",
    "slice",
    "toReversed",
    "toSorted",
    "toSpliced",
];
const COPYING_CONSTRUCTORS: &[&str] = &["Array", "Map", "Set"];

/// `...name`, as a rest parameter or inside a destructured one.
fn collects_arguments(function: Node, name: &str, src: &[u8]) -> bool {
    function
        .field("parameters")
        .is_some_and(|params| binds_rest(params, name, src))
}

fn binds_rest(node: Node, name: &str, src: &[u8]) -> bool {
    if node.kind_name() == "rest_pattern" {
        return node
            .named_child(0)
            .is_some_and(|rest| node_text(rest, src) == Some(name));
    }
    let mut cursor = node.walk();
    let bound = node
        .named_children(&mut cursor)
        .any(|child| binds_rest(child, name, src));
    bound
}

fn copy_depth(value: Node, src: &[u8]) -> Option<CopyDepth> {
    match value.kind_name() {
        "array" | "object" => Some(CopyDepth::Shallow),
        "parenthesized_expression" | "as_expression" | "satisfies_expression" => {
            copy_depth(value.named_child(0)?, src)
        }
        "ternary_expression" => {
            let then = copy_depth(value.field("consequence")?, src)?;
            let otherwise = copy_depth(value.field("alternative")?, src)?;
            Some(then.min(otherwise))
        }
        "new_expression" => node_text(value.field("constructor")?, src)
            .filter(|constructor| COPYING_CONSTRUCTORS.contains(constructor))
            .map(|_| CopyDepth::Shallow),
        "call_expression" => called_copy(value, src),
        _ => None,
    }
}

fn called_copy(call: Node, src: &[u8]) -> Option<CopyDepth> {
    let callee = call.field("function")?;
    match node_text(callee, src)? {
        "structuredClone" => return Some(CopyDepth::Deep),
        "Array.from" => return Some(CopyDepth::Shallow),
        "Object.assign" => return copy_depth(call.field("arguments")?.named_child(0)?, src),
        _ => {}
    }
    node_text(callee.field("property")?, src)
        .filter(|method| COPYING_METHODS.contains(method))
        .map(|_| CopyDepth::Shallow)
}
