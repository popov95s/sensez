//! Calls through which a test may reach the code it tests.

use super::SmellContext;
use crate::spine::ir::{CallFact, FunctionUnit};
use crate::spine::parser::ParsedFile;

pub(super) struct SubjectCall<'a> {
    pub target: &'a str,
    pub line: usize,
}

/// Calls in test cases and the callbacks nested inside them.
pub(super) fn subject_calls<'a>(
    file: &'a ParsedFile,
    ctx: &SmellContext<'_>,
) -> Vec<SubjectCall<'a>> {
    let units = &file.walked.units.functions;
    let tests: Vec<_> = units
        .iter()
        .filter(|unit| unit.review_risks.is_test_case)
        .map(|unit| unit.start_line..=unit.end_line)
        .collect();
    units
        .iter()
        .filter(|unit| {
            tests
                .iter()
                .any(|span| span.contains(&unit.start_line) && span.contains(&unit.end_line))
        })
        .flat_map(|unit| unit.performance.calls.iter().map(move |call| (unit, call)))
        .filter(|(_, call)| !has_prefixed_segment(&call.target, ctx.wording.double_api_prefixes))
        .filter(|(unit, call)| !feeds_imported_code(file, unit, call, ctx))
        .map(|(_, call)| SubjectCall {
            target: &call.target,
            line: call.line,
        })
        .collect()
}

/// The call's result goes straight into another imported function, which is the one under test.
fn feeds_imported_code(
    file: &ParsedFile,
    unit: &FunctionUnit,
    call: &CallFact,
    ctx: &SmellContext<'_>,
) -> bool {
    let Some(consumer) = call.argument_of.and_then(|offset| {
        unit.performance
            .calls
            .iter()
            .find(|consumer| consumer.offset == offset)
    }) else {
        return false;
    };
    let root = consumer.target.split('.').next();
    let is_imported = file
        .walked
        .symbols
        .imports
        .iter()
        .flat_map(|import| &import.bindings)
        .any(|binding| Some(binding.as_str()) == root);
    is_imported && !has_prefixed_segment(&consumer.target, ctx.wording.assertion_prefixes)
}

fn has_prefixed_segment(target: &str, prefixes: &[&str]) -> bool {
    target
        .split('.')
        .any(|segment| prefixes.iter().any(|prefix| segment.starts_with(prefix)))
}
