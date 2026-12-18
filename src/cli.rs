//! Command-line dispatch.

#[cfg(feature = "mcp")]
mod brainz;
pub(crate) mod output;
pub(crate) mod spec;

use crate::diff::ChangedLines;
use anyhow::{Context, Result};
use clap::Parser;
use spec::{Cli, Command, FailOnNewLevel, NozeAction, NozeArgs, ScanOptions};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    run_inner(cli)
}

fn run_inner(cli: Cli) -> Result<ExitCode> {
    match cli.command {
        Some(Command::Noze(args)) => run_noze(args),
        Some(Command::Reflexez(args)) => crate::reflexez::run(args),
        Some(Command::Init {
            path,
            agent,
            gate,
            no_metrics,
            yes,
        }) => crate::setup::run(crate::setup::InitOptions {
            path,
            agent,
            gate,
            no_metrics,
            yes,
        })
        .map(|()| ExitCode::SUCCESS),
        #[cfg(feature = "mcp")]
        Some(Command::Mcp(args)) => match args.action {
            spec::McpAction::Serve => serve_mcp(),
        },
        #[cfg(feature = "lsp")]
        Some(Command::Server(args)) => match args.action {
            spec::ServerAction::Stdio => crate::lsp::serve().map(|()| ExitCode::SUCCESS),
        },
        #[cfg(feature = "mcp")]
        Some(Command::Brainz(args)) => match args.action {
            spec::BrainzAction::Report { path, json } => {
                brainz::run_report(&path.unwrap_or_else(|| PathBuf::from(".")), json)
                    .map(|()| ExitCode::SUCCESS)
            }
            spec::BrainzAction::Export { path, branch } => brainz::run_export(
                &path.unwrap_or_else(|| PathBuf::from(".")),
                branch.as_deref(),
            )
            .map(|()| ExitCode::SUCCESS),
        },
        #[cfg(feature = "eyez")]
        Some(Command::Eyez(args)) => match args.action {
            spec::EyezAction::Search {
                path,
                query,
                top_k,
                json,
            } => run_search(&path, &query, top_k, json).map(|()| ExitCode::SUCCESS),
            spec::EyezAction::Reindex {
                path,
                force,
                semantic,
            } => run_reindex(&path, force, semantic).map(|()| ExitCode::SUCCESS),
        },
        None => {
            let path = cli.path.unwrap_or_else(|| PathBuf::from("."));
            run_scan(&path, &cli.options)
        }
    }
}

fn run_noze(args: NozeArgs) -> Result<ExitCode> {
    match args.action {
        Some(NozeAction::Sniff { path, options }) => {
            let path = path.unwrap_or_else(|| PathBuf::from("."));
            run_scan(&path, &options)
        }
        Some(NozeAction::Explain { term }) => {
            run_explain(term.as_deref()).map(|()| ExitCode::SUCCESS)
        }
        None => {
            let path = args.path.unwrap_or_else(|| PathBuf::from("."));
            run_scan(&path, &args.options)
        }
    }
}

#[cfg(feature = "mcp")]
fn serve_mcp() -> Result<ExitCode> {
    eprintln!("sensez MCP server running on stdio");
    tokio::runtime::Runtime::new()
        .context("starting tokio runtime")?
        .block_on(crate::mcp::serve())
        .map(|()| ExitCode::SUCCESS)
}

#[cfg(feature = "eyez")]
fn run_reindex(path: &Path, force: bool, semantic: bool) -> Result<()> {
    let report = crate::eyez::reindex(path, force, semantic)?;
    output::print_line(&format!(
        "Indexed {} doc/comment item(s).{}",
        report.docs,
        if report.semantic_warmed {
            " Semantic duplication cache warmed."
        } else {
            ""
        }
    ))?;
    Ok(())
}

/// Build/refresh the eyez index for `path` and print the top hits for `query`.
#[cfg(feature = "eyez")]
fn run_search(path: &Path, query: &str, top_k: usize, json: bool) -> Result<()> {
    let index = crate::eyez::Index::open(path)?;
    let hits = index.search(query, top_k);
    if json {
        output::print_line(&serde_json::to_string_pretty(&hits)?)?;
    } else if hits.is_empty() {
        output::print_line(&format!(
            "No indexed documentation matched (index size: {}).",
            index.len()
        ))?;
    } else {
        for hit in &hits {
            output::print_line(&format!(
                "{:.3}  {}:{}  {}  [{:?}]\n        {}",
                hit.score, hit.file, hit.line, hit.symbol_path, hit.kind, hit.text
            ))?;
        }
    }
    Ok(())
}

/// Print the plain-English definition of one finding category, or all of them.
fn run_explain(term: Option<&str>) -> Result<()> {
    use crate::noze::glossary;
    match term {
        Some(t) => match glossary::lookup(t) {
            Some(e) => {
                output::print_line(&format!("{} ({})\n  {}", e.title, e.term, e.explanation))?
            }
            None => {
                let known: Vec<String> = glossary::all().into_iter().map(|e| e.term).collect();
                anyhow::bail!("unknown term '{t}'. Known: {}", known.join(", "));
            }
        },
        None => {
            for e in glossary::all() {
                output::print_line(&format!("{} ({})\n  {}", e.title, e.term, e.explanation))?;
                output::print_line("")?;
            }
        }
    }
    Ok(())
}

fn run_scan(path: &Path, options: &ScanOptions) -> Result<ExitCode> {
    if options.summary {
        output::print_line(&crate::config_summary::scan(path, options.threshold)?)?;
        return Ok(ExitCode::SUCCESS);
    }
    let wants_diff = options.diff || options.diff_from.is_some() || options.fail_on_new.is_some();
    let diff = build_diff(
        path,
        wants_diff && options.diff_from.is_none(),
        options.diff_from.as_deref(),
    );
    if wants_diff && diff.changed.is_none() && options.fail_on_new.is_some() {
        for issue in &diff.issues {
            eprintln!("[sensez] diff: {}", issue.message);
        }
        anyhow::bail!(
            "--fail-on-new requires a usable diff source; fix the diff error above or drop --fail-on-new"
        );
    }
    let (mut report, module_files) = crate::analyze_path(path, options.threshold)?;
    let report_started = std::time::Instant::now();
    if let Some(changed) = diff.changed.as_ref() {
        crate::diff::apply(&mut report, changed, &module_files);
    }
    report.meta.issues.extend(diff.issues);
    report.meta.files_skipped = report.meta.issues.len();
    for issue in &report.meta.issues {
        match &issue.file {
            Some(file) => eprintln!(
                "[sensez] {}: {}: {}",
                issue.stage,
                file.display(),
                issue.message
            ),
            None => eprintln!("[sensez] {}: {}", issue.stage, issue.message),
        }
    }
    crate::reporter::apply(&mut report, path, &options.output_glob)
        .context("applying output glob filter")?;
    let full_gate_fails = options
        .fail_on
        .is_some_and(|level| report_meets_fail_level(&report, level));
    output::apply(&mut report, options);

    let rendered = if options.json {
        crate::reporter::to_json(&report)?
    } else {
        crate::reporter::render(&report, options.explain)
    };
    if std::env::var_os("SENSEZ_TIMING").is_some() {
        eprintln!(
            "[timing] report           {:>7.1}ms",
            report_started.elapsed().as_secs_f64() * 1e3
        );
    }
    output::print_line(&rendered)?;

    if full_gate_fails {
        return Ok(ExitCode::FAILURE);
    }
    if let Some(level) = options.fail_on_new {
        if report.meta.mode == crate::report::ReportMode::Diff
            && report_meets_fail_level(&report, level)
        {
            return Ok(ExitCode::FAILURE);
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn report_meets_fail_level(report: &crate::report::AnalysisReport, level: FailOnNewLevel) -> bool {
    let threshold = match level {
        FailOnNewLevel::MustFix => crate::report::ActionLevel::MustFix,
        FailOnNewLevel::Warning => crate::report::ActionLevel::Warning,
        FailOnNewLevel::Advisory => crate::report::ActionLevel::Advisory,
        FailOnNewLevel::Info => crate::report::ActionLevel::Info,
    };
    report.actions().any(|action| action <= threshold)
}

struct DiffSelection {
    changed: Option<ChangedLines>,
    issues: Vec<crate::report::ScanIssue>,
}

/// Resolve the optional diff source into a [`ChangedLines`] set.
fn build_diff(path: &Path, diff: bool, diff_from: Option<&str>) -> DiffSelection {
    if diff {
        return match crate::diff::git::changed_vs_head(path) {
            Ok(changed) => DiffSelection {
                changed: Some(changed),
                issues: Vec::new(),
            },
            Err(err) => DiffSelection {
                changed: None,
                issues: vec![diff_issue(None, format!("{err:#}"))],
            },
        };
    }
    if let Some(src) = diff_from {
        let text = if src == "-" {
            let mut buf = String::new();
            match std::io::stdin().read_to_string(&mut buf) {
                Ok(_) => buf,
                Err(err) => {
                    return DiffSelection {
                        changed: None,
                        issues: vec![diff_issue(
                            None,
                            format!("reading unified diff from stdin: {err}"),
                        )],
                    };
                }
            }
        } else {
            match std::fs::read_to_string(src) {
                Ok(text) => text,
                Err(err) => {
                    return DiffSelection {
                        changed: None,
                        issues: vec![diff_issue(
                            Some(PathBuf::from(src)),
                            format!("reading diff file {src}: {err}"),
                        )],
                    };
                }
            }
        };
        return DiffSelection {
            changed: Some(ChangedLines::from_unified(&text, path)),
            issues: Vec::new(),
        };
    }
    DiffSelection {
        changed: None,
        issues: Vec::new(),
    }
}

fn diff_issue(file: Option<PathBuf>, message: String) -> crate::report::ScanIssue {
    crate::report::ScanIssue {
        stage: crate::report::ScanStage::Diff,
        file,
        message,
    }
}
#[cfg(test)]
mod reflexez_tests;
#[cfg(test)]
mod tests;
