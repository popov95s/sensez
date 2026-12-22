//! The issue a scan reports when it analyzed no source file.

use crate::profiles::registry;
use crate::report::{AnalysisReport, ScanIssue, ScanStage};
use crate::spine::crawler::Discovery;
use std::path::Path;

pub(super) fn note(root: &Path, discovery: &Discovery, report: &mut AnalysisReport) {
    if report.meta.analyzed_files > 0 {
        return;
    }
    report.meta.issues.push(ScanIssue {
        stage: ScanStage::Analyze,
        file: None,
        message: format!("no files analyzed: {}", reason(root, discovery)),
    });
}

fn reason(root: &Path, discovery: &Discovery) -> String {
    if !discovery.files.is_empty() {
        return format!(
            "none of the {} source file(s) under {} could be parsed",
            discovery.files.len(),
            root.display()
        );
    }
    if discovery.excluded > 0 {
        return format!(
            "all {} source file(s) under {} match an `exclude` pattern",
            discovery.excluded,
            root.display()
        );
    }
    format!(
        "found no .{} files under {} (files ignored by git are not read)",
        registry::supported_extensions().join(", ."),
        root.display()
    )
}

#[cfg(test)]
#[path = "pipeline_nothing_analyzed_tests.rs"]
mod tests;
