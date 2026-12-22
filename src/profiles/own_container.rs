//! Parameters bound to a container the function owns, so writes to it never reach the caller.

use super::node_names::NodeNames;
use super::walk::{node_text, TargetRootFn};
use crate::spine::ir::FunctionUnit;
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CopyDepth {
    /// A new container whose elements are still shared.
    Shallow,
    Deep,
}

pub(crate) struct OwnContainerSyntax {
    pub is_function: fn(&str) -> bool,
    pub target_root: TargetRootFn,
    /// The function gathers leftover arguments into a new container called `name`.
    pub collects_arguments: fn(Node, &str, &[u8]) -> bool,
    pub assignment_kind: &'static str,
    /// How deep the assigned value copies, if it is a copy.
    pub copy_depth: fn(Node, &[u8]) -> Option<CopyDepth>,
}

/// Whether writing into `container` changes only what `unit` itself created.
pub(crate) fn is_own_container(
    unit: &FunctionUnit,
    container: Node,
    src: &[u8],
    syntax: &OwnContainerSyntax,
) -> bool {
    let Some(target) = (syntax.target_root)(container, src) else {
        return false;
    };
    let name = target.root();
    let is_param = |params: &[String]| params.iter().any(|param| param == name);
    if !is_param(&unit.param_names) && !is_param(&unit.destructured_params) {
        return false;
    }
    match owned_depth(container, name, src, syntax) {
        Some(CopyDepth::Deep) => true,
        Some(CopyDepth::Shallow) => container.kind_name() == "identifier",
        None => false,
    }
}

/// Copy depth of `name` where `node` runs, from the statements that always run before it.
fn owned_depth(
    node: Node,
    name: &str,
    src: &[u8],
    syntax: &OwnContainerSyntax,
) -> Option<CopyDepth> {
    let mut current = node;
    loop {
        if (syntax.is_function)(current.kind_name()) {
            return (syntax.collects_arguments)(current, name, src).then_some(CopyDepth::Shallow);
        }
        let copied = std::iter::successors(current.prev_named_sibling(), Node::prev_named_sibling)
            .find_map(|statement| assigned_copy(statement, name, src, syntax));
        if copied.is_some() {
            return copied;
        }
        current = current.parent()?;
    }
}

/// Copy depth of the value when `statement` is `name = <copy>`.
fn assigned_copy(
    statement: Node,
    name: &str,
    src: &[u8],
    syntax: &OwnContainerSyntax,
) -> Option<CopyDepth> {
    let assignment = Some(statement)
        .filter(|statement| statement.kind_name() == "expression_statement")?
        .named_child(0)
        .filter(|child| child.kind_name() == syntax.assignment_kind)?;
    let left = assignment.field("left")?;
    if left.kind_name() != "identifier" || node_text(left, src) != Some(name) {
        return None;
    }
    (syntax.copy_depth)(assignment.field("right")?, src)
}
