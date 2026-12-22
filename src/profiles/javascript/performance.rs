//! JS/TS AST facts for performance-oriented smells.

use super::iteration::{iteration_call, loop_pass};
use crate::profiles::lineage::Lineage;
use crate::profiles::node_names::NodeNames;
use crate::profiles::walk;
use crate::spine::ir::{CallFact, PerfLine, PerformanceFacts};
use tree_sitter::Node;

const EXPENSIVE_LOOP_METHODS: &[&str] = &[
    "all", "execute", "fetch", "fetchOne", "find", "findOne", "load", "query", "request", "save",
];
const MUTATING_METHODS: &[&str] = &[
    "copyWithin",
    "fill",
    "pop",
    "push",
    "reverse",
    "shift",
    "sort",
    "splice",
    "unshift",
];
const STRONG_IO_METHODS: &[&str] = &["execute", "query", "request"];
const EXTERNAL_RECEIVER_NAMES: &[&str] = &[
    "api",
    "client",
    "connection",
    "db",
    "repo",
    "repository",
    "session",
];
const EXTERNAL_TYPE_PARTS: &[&str] = &[
    "client",
    "connection",
    "database",
    "repository",
    "session",
    "transport",
];
pub fn scan(facts: &mut PerformanceFacts, lineage: Lineage, src: &[u8], frame: Option<usize>) {
    let node = lineage.node();
    let kind = node.kind_name();
    match kind {
        "return_statement" | "throw_statement" => facts.exits.push(node.end_byte()),
        "variable_declarator" => {
            let names = super::loops::declared_names(node, src);
            let end = node.end_byte();
            facts
                .bindings
                .extend(names.iter().map(|name| (name.clone(), end)));
            if frame.is_some() {
                record_loop_declaration(facts, frame, node, &names, src);
            }
        }
        _ => {}
    }
    if let Some(pass) = loop_pass(lineage, src) {
        facts.iteration_calls.push(pass);
    }
    if kind != "call_expression" {
        return;
    }
    let Some(mut call) = call_fact(lineage, src) else {
        return;
    };
    facts.calls.push(call.clone());
    if let Some(iteration) = iteration_call(lineage, src, &call) {
        facts.iteration_calls.push(iteration);
    }
    if frame.is_none() {
        return;
    }
    call.frame = frame;
    if call.member && call.method == "sort" {
        if facts.in_loop_statement(frame) {
            facts.sorts_in_loops.push(PerfLine {
                line: call.line,
                subject: call.base.clone(),
                frame,
            });
        }
    } else {
        facts.loop_calls.push(call);
    }
}

pub fn is_loop(kind: &str) -> bool {
    matches!(
        kind,
        "for_statement" | "for_in_statement" | "while_statement" | "do_statement"
    )
}

fn call_fact(lineage: Lineage, src: &[u8]) -> Option<CallFact> {
    let node = lineage.node();
    let func = node.field("function")?;
    let line = node.start_position().row + 1;
    let mut call = match func.kind_name() {
        "identifier" => Some(CallFact::named(walk::node_text(func, src)?, line)),
        "member_expression" => {
            let base = func
                .field("object")
                .filter(stable_receiver)
                .and_then(|n| walk::node_text(n, src))?;
            let method = func
                .field("property")
                .and_then(|n| walk::node_text(n, src))?;
            Some(CallFact::member(base, method, line))
        }
        _ => None,
    }?;
    call.region = control_region(lineage);
    call.offset = node.start_byte();
    call.awaited = lineage
        .parent(node)
        .is_some_and(|parent| parent.kind_name() == "await_expression");
    call.argument_of = consuming_call(lineage);
    Some(call)
}

/// Start byte of the call that takes the node's value as an argument.
fn consuming_call(lineage: Lineage) -> Option<usize> {
    lineage
        .ancestors(lineage.node())
        .find(|parent| {
            !matches!(
                parent.kind_name(),
                "await_expression" | "as_expression" | "non_null_expression"
            )
        })
        .filter(|parent| parent.kind_name() == "arguments")
        .and_then(|arguments| lineage.parent(arguments))
        .map(|call| call.start_byte())
}

/// Names a loop body declares, and which of them hold call results.
fn record_loop_declaration(
    facts: &mut PerformanceFacts,
    frame: Option<usize>,
    declarator: Node,
    names: &[String],
    src: &[u8],
) {
    facts.note_declared(frame, names);
    if declarator
        .field("value")
        .is_some_and(|value| walk::fed_by_call(facts, frame, value, src, "call_expression"))
    {
        facts.note_call_results(frame, names);
    }
}

pub(super) fn stable_receiver(node: &Node<'_>) -> bool {
    matches!(node.kind_name(), "identifier" | "this")
        || (node.kind_name() == "member_expression"
            && node
                .field("object")
                .is_some_and(|base| stable_receiver(&base)))
}

pub(super) fn control_region(lineage: Lineage) -> usize {
    let mut current = lineage.node();
    while let Some(parent) = lineage.parent(current) {
        if matches!(
            parent.kind_name(),
            "if_statement" | "switch_case" | "ternary_expression"
        ) {
            let alternative = parent
                .field("alternative")
                .is_some_and(|branch| branch.id() == current.id());
            return if alternative {
                current.start_position().row + 1
            } else {
                parent.start_position().row + 1
            };
        }
        if super::units::is_function(parent.kind_name()) {
            break;
        }
        current = parent;
    }
    0
}

pub fn loop_line(node: Node, src: &[u8]) -> PerfLine {
    walk::perf_line(node, src, &["right", "value"])
}

pub(crate) fn is_mutating_call(method: &str) -> bool {
    MUTATING_METHODS.contains(&method)
}

pub(crate) fn receiver_root(receiver: &str) -> &str {
    receiver.split('.').next().unwrap_or(receiver)
}

pub(crate) fn is_bounded_loop(subject: &str) -> bool {
    let compact: String = subject.chars().filter(|ch| !ch.is_whitespace()).collect();
    !compact.is_empty()
        && ((compact.starts_with('[') && compact.ends_with(']'))
            || (compact
                .chars()
                .all(|ch| ch.is_ascii_uppercase() || ch == '_')))
        && compact.split(',').count() <= 12
}

pub(crate) fn is_external_loop_call(
    method: &str,
    receiver: &str,
    receiver_type: Option<&str>,
    _loops: &[PerfLine],
) -> bool {
    if !EXPENSIVE_LOOP_METHODS.contains(&method) {
        return false;
    }
    if STRONG_IO_METHODS.contains(&method) {
        return true;
    }
    receiver_type.is_some_and(|type_name| {
        let lower = type_name.to_ascii_lowercase();
        EXTERNAL_TYPE_PARTS.iter().any(|part| lower.contains(part))
    }) || EXTERNAL_RECEIVER_NAMES
        .iter()
        .any(|word| receiver.to_ascii_lowercase().contains(word))
}
