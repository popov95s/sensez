//! Python containers a function creates for itself.

use crate::profiles::node_names::NodeNames;
use crate::profiles::own_container::{CopyDepth, OwnContainerSyntax};
use crate::profiles::walk::node_text;
use tree_sitter::Node;

pub(super) const OWN_CONTAINER: OwnContainerSyntax = OwnContainerSyntax {
    is_function: super::control_shapes::is_function,
    target_root: super::obsession::target_root,
    collects_arguments,
    assignment_kind: "assignment",
    copy_depth,
};

const COPYING_CALLS: &[&str] = &[
    "list",
    "dict",
    "set",
    "sorted",
    "bytearray",
    "deque",
    "defaultdict",
    "OrderedDict",
    "Counter",
];

/// `**name`: the call always builds a new dict.
fn collects_arguments(function: Node, name: &str, src: &[u8]) -> bool {
    let Some(params) = function.field("parameters") else {
        return false;
    };
    let mut cursor = params.walk();
    let collects = params
        .named_children(&mut cursor)
        .filter_map(|param| match param.kind_name() {
            "typed_parameter" => param.named_child(0),
            _ => Some(param),
        })
        .filter(|param| param.kind_name() == "dictionary_splat_pattern")
        .filter_map(|splat| splat.named_child(0))
        .any(|splat| node_text(splat, src) == Some(name));
    collects
}

fn copy_depth(value: Node, src: &[u8]) -> Option<CopyDepth> {
    match value.kind_name() {
        "list"
        | "dictionary"
        | "set"
        | "list_comprehension"
        | "dictionary_comprehension"
        | "set_comprehension" => Some(CopyDepth::Shallow),
        "parenthesized_expression" => copy_depth(value.named_child(0)?, src),
        "conditional_expression" => {
            let then = copy_depth(value.named_child(0)?, src)?;
            let otherwise = copy_depth(value.named_child(2)?, src)?;
            Some(then.min(otherwise))
        }
        "subscript" => value
            .field("subscript")
            .filter(|index| index.kind_name() == "slice")
            .map(|_| CopyDepth::Shallow),
        "call" => called_copy(value.field("function")?, src),
        _ => None,
    }
}

fn called_copy(callee: Node, src: &[u8]) -> Option<CopyDepth> {
    let is_builtin = callee.kind_name() == "identifier"
        && node_text(callee, src).is_some_and(|name| COPYING_CALLS.contains(&name));
    if is_builtin {
        return Some(CopyDepth::Shallow);
    }
    let function = callee.field("attribute").unwrap_or(callee);
    match node_text(function, src) {
        Some("copy") => Some(CopyDepth::Shallow),
        Some("deepcopy") => Some(CopyDepth::Deep),
        _ => None,
    }
}
