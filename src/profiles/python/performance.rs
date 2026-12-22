//! Python AST facts for performance-oriented smells.

use crate::profiles::node_names::NodeNames;
use crate::profiles::walk;
use crate::spine::ir::{CallFact, IterationPass, PerfLine, PerformanceFacts};
use tree_sitter::Node;

const ITER_FUNCTIONS: [&str; 8] = ["any", "all", "sum", "min", "max", "sorted", "list", "set"];
const ITER_METHODS: [&str; 3] = ["count", "index", "copy"];
const AGGREGATES: [&str; 2] = ["sum", "count"];
const COMPREHENSIONS: [&str; 4] = [
    "list_comprehension",
    "set_comprehension",
    "dictionary_comprehension",
    "generator_expression",
];
const EXPENSIVE_LOOP_METHODS: &[&str] = &[
    "all", "execute", "fetch", "fetchone", "find", "load", "query", "request", "save", "select",
];
const MUTATING_METHODS: &[&str] = &[
    "add", "append", "clear", "discard", "extend", "insert", "pop", "remove", "reverse", "sort",
    "update",
];
const STRONG_IO_METHODS: &[&str] = &["execute", "query", "request", "select"];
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
pub fn scan(facts: &mut PerformanceFacts, node: Node, src: &[u8], frame: Option<usize>) {
    if let Some(pass) = comprehension_pass(node, src) {
        facts.iteration_calls.push(pass);
    }
    if node.kind_name() != "call" {
        return;
    }
    let Some(mut call) = call_fact(node, src) else {
        return;
    };
    facts.calls.push(call.clone());
    if let Some(iter) = iteration_call(node, src, &call) {
        facts.iteration_calls.push(iter);
    }
    if frame.is_none() {
        return;
    }
    call.frame = frame;
    if call.member && call.method == "sort" {
        facts.sorts_in_loops.push(PerfLine {
            line: call.line,
            subject: call.base.clone(),
            frame,
        });
    } else {
        facts.loop_calls.push(call);
    }
}

pub fn is_loop(kind: &str) -> bool {
    matches!(kind, "for_statement" | "while_statement")
}

fn call_fact(node: Node, src: &[u8]) -> Option<CallFact> {
    let func = node.field("function")?;
    let line = node.start_position().row + 1;
    let mut call = match func.kind_name() {
        "identifier" => Some(CallFact::named(walk::node_text(func, src)?, line)),
        "attribute" => {
            let base = func
                .field("object")
                .filter(|n| stable_receiver(n))
                .and_then(|n| walk::node_text(n, src))?;
            let method = func
                .field("attribute")
                .and_then(|n| walk::node_text(n, src))?;
            Some(CallFact::member(base, method, line))
        }
        _ => None,
    }?;
    call.region = control_region(node);
    call.offset = node.start_byte();
    call.awaited = node
        .parent()
        .is_some_and(|parent| parent.kind_name() == "await");
    call.argument_of = consuming_call(node);
    Some(call)
}

/// Start byte of the call that takes `node`'s value as an argument.
fn consuming_call(node: Node) -> Option<usize> {
    std::iter::successors(node.parent(), Node::parent)
        .find(|parent| !matches!(parent.kind_name(), "await" | "keyword_argument"))
        .filter(|parent| parent.kind_name() == "argument_list")
        .and_then(|arguments| arguments.parent())
        .map(|call| call.start_byte())
}

fn iteration_call(node: Node, src: &[u8], call: &CallFact) -> Option<CallFact> {
    let pass = pass_kind(&call.method);
    if call.member && ITER_METHODS.contains(&call.method.as_str()) {
        return Some(CallFact {
            pass,
            ..call.clone()
        });
    }
    if !call.member && ITER_FUNCTIONS.contains(&call.method.as_str()) {
        let base = iterated_argument(node, src)?;
        return Some(CallFact {
            base: base.to_string(),
            pass,
            ..call.clone()
        });
    }
    None
}

fn pass_kind(method: &str) -> IterationPass {
    if AGGREGATES.contains(&method) {
        IterationPass::Aggregate
    } else {
        IterationPass::Full
    }
}

/// A comprehension that is not already the argument of a counted builtin.
fn comprehension_pass(node: Node, src: &[u8]) -> Option<CallFact> {
    if !COMPREHENSIONS.contains(&node.kind_name()) || builtin_argument(node, src).is_some() {
        return None;
    }
    let base = comprehension_source(node, src)?;
    let mut pass = CallFact::member(base, "comprehension", node.start_position().row + 1);
    pass.region = control_region(node);
    pass.offset = node.start_byte();
    if enclosing_call_name(node, src) == Some("len") {
        pass.pass = IterationPass::Aggregate;
    }
    Some(pass)
}

/// The counted builtin (`sum`, `any`, …) that takes `node` as its argument.
fn builtin_argument<'a>(node: Node, src: &'a [u8]) -> Option<&'a str> {
    enclosing_call_name(node, src).filter(|name| ITER_FUNCTIONS.contains(name))
}

fn enclosing_call_name<'a>(node: Node, src: &'a [u8]) -> Option<&'a str> {
    let parent = node.parent()?;
    let call = match parent.kind_name() {
        "call" => parent,
        "argument_list" => parent.parent()?,
        _ => return None,
    };
    call.field("function")
        .filter(|func| func.kind_name() == "identifier")
        .and_then(|func| walk::node_text(func, src))
}

/// `xs` in `sum(xs)`, `sum(x.n for x in xs)` and `len([x for x in xs])`.
fn iterated_argument<'a>(call: Node, src: &'a [u8]) -> Option<&'a str> {
    let args = call.field("arguments")?;
    if COMPREHENSIONS.contains(&args.kind_name()) {
        return comprehension_source(args, src);
    }
    let mut cursor = args.walk();
    let first = args.named_children(&mut cursor).next()?;
    match first.kind_name() {
        kind if COMPREHENSIONS.contains(&kind) => comprehension_source(first, src),
        _ if stable_receiver(&first) => walk::node_text(first, src),
        _ => None,
    }
}

/// `xs` in `[x for x in xs]`.
fn comprehension_source<'a>(node: Node, src: &'a [u8]) -> Option<&'a str> {
    let mut cursor = node.walk();
    let clause = node
        .named_children(&mut cursor)
        .find(|child| child.kind_name() == "for_in_clause")?;
    clause
        .field("right")
        .filter(|right| stable_receiver(right))
        .and_then(|right| walk::node_text(right, src))
}

fn stable_receiver(node: &Node<'_>) -> bool {
    matches!(node.kind_name(), "identifier" | "attribute")
        && node.named_child_count() <= 2
        && (node.kind_name() == "identifier"
            || node
                .field("object")
                .is_some_and(|base| stable_receiver(&base)))
}

fn control_region(node: Node<'_>) -> usize {
    let mut current = node;
    while let Some(parent) = current.parent() {
        if matches!(
            parent.kind_name(),
            "if_statement" | "elif_clause" | "conditional_expression"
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
        if parent.kind_name() == "function_definition" {
            break;
        }
        current = parent;
    }
    0
}

pub fn loop_line(node: Node, src: &[u8]) -> PerfLine {
    walk::perf_line(node, src, &["right"])
}

pub(crate) fn is_mutating_call(method: &str) -> bool {
    MUTATING_METHODS.contains(&method)
}

pub(crate) fn receiver_root(receiver: &str) -> &str {
    receiver.split('.').next().unwrap_or(receiver)
}

pub(crate) fn is_bounded_loop(subject: &str) -> bool {
    let compact: String = subject.chars().filter(|ch| !ch.is_whitespace()).collect();
    is_constant_name(&compact)
        || is_small_literal_range(&compact)
        || is_literal_collection(&compact)
}

pub(crate) fn is_external_loop_call(
    method: &str,
    receiver: &str,
    receiver_type: Option<&str>,
    loops: &[PerfLine],
) -> bool {
    if !EXPENSIVE_LOOP_METHODS.contains(&method) {
        return false;
    }
    if STRONG_IO_METHODS.contains(&method) {
        return true;
    }
    if method == "load"
        && loops.iter().any(|loop_fact| {
            let subject = loop_fact.subject.to_ascii_lowercase();
            subject.contains("entry_points") || subject.contains("metadata")
        })
    {
        return true;
    }
    has_external_receiver(receiver, receiver_type)
}

fn is_constant_name(subject: &str) -> bool {
    !subject.is_empty()
        && subject
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch == '_')
}

fn is_small_literal_range(subject: &str) -> bool {
    let body = subject
        .strip_prefix("range(")
        .and_then(|text| text.strip_suffix(')'));
    body.is_some_and(|args| {
        args.split(',').all(|part| part.parse::<i32>().is_ok())
            && args
                .split(',')
                .filter_map(|part| part.parse::<i32>().ok())
                .all(|value| value.unsigned_abs() <= 100)
    })
}

fn is_literal_collection(subject: &str) -> bool {
    let wrapped = (subject.starts_with('[') && subject.ends_with(']'))
        || (subject.starts_with('(') && subject.ends_with(')'));
    wrapped && subject.split(',').count() <= 12
}

fn has_external_receiver(receiver: &str, receiver_type: Option<&str>) -> bool {
    receiver_type.is_some_and(|type_name| {
        let lower = type_name.to_ascii_lowercase();
        EXTERNAL_TYPE_PARTS.iter().any(|part| lower.contains(part))
    }) || EXTERNAL_RECEIVER_NAMES
        .iter()
        .any(|word| receiver.to_ascii_lowercase().contains(word))
}
