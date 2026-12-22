//! The lines where an installed double is active.

use super::symbols;
use crate::profiles::node_names::NodeNames;
use crate::spine::ir::MockReach;
use tree_sitter::Node;

const CLASS_SETUP: &[&str] = &["setUp", "setUpClass", "setup_method", "setup_class"];

/// The `with` block, decorated definition, test class or function that `call` patches for.
pub(super) fn mock_reach(call: Node, src: &[u8]) -> MockReach {
    let mut current = call;
    while let Some(parent) = current.parent() {
        match parent.kind_name() {
            "with_item" => return enclosing(parent, "with_statement"),
            "decorator" => return enclosing(parent, "decorated_definition"),
            "function_definition" if is_class_setup(parent, src) => {
                return enclosing(parent, "class_definition")
            }
            "function_definition" => return lines(parent),
            _ => current = parent,
        }
    }
    MockReach::File
}

fn is_class_setup(function: Node, src: &[u8]) -> bool {
    symbols::def_name(function, src).is_some_and(|name| CLASS_SETUP.contains(&name.as_str()))
}

fn enclosing(node: Node, kind: &str) -> MockReach {
    std::iter::successors(node.parent(), Node::parent)
        .find(|ancestor| ancestor.kind_name() == kind)
        .map_or(MockReach::File, lines)
}

fn lines(node: Node) -> MockReach {
    MockReach::Lines {
        first: node.start_position().row + 1,
        last: node.end_position().row + 1,
    }
}
