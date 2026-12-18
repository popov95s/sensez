//! Command-line argument specification.

use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "sensez",
    version,
    about = "Sensez — the structural maintainability layer that complements your linter and type-checker",
    long_about = "Sensez — the structural maintainability layer for your codebase.\n\n\
        Finds the cross-file problems linters and type-checkers can't see: duplication, dead code, \
        import cycles, layering/boundary violations, and design smells. Opinionated guardrails that \
        keep a codebase coherent and maintainable as it grows.\n\n\
        Run it alongside your linter and type-checker (e.g. Ruff/ty for Python, ESLint/tsc for JS/TS), not instead of them."
)]
pub struct Cli {
    /// Root directory of the target project when no subcommand is supplied.
    pub path: Option<PathBuf>,
    #[command(flatten)]
    pub options: ScanOptions,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Code smell and structure checks. Defaults to scanning the given path.
    Noze(NozeArgs),
    /// Run only tests affected by current changes, using the existing test runner.
    Reflexez(ReflexezArgs),
    /// Set up a repository, or offer a global agent install outside Git.
    Init {
        /// Repository root (default: current directory).
        path: Option<PathBuf>,
        /// Coding agent: claude-code | cursor | cline | codex | opencode | pi | other.
        #[arg(long)]
        agent: Option<String>,
        /// Install the Claude Code Stop-gate hook.
        #[arg(long)]
        gate: bool,
        /// Disable local-only usage metrics.
        #[arg(long)]
        no_metrics: bool,
        /// Accept defaults for any question not answered by a flag.
        #[arg(short = 'y', long)]
        yes: bool,
    },
    /// MCP server commands.
    #[cfg(feature = "mcp")]
    Mcp(McpArgs),
    /// Language Server Protocol commands for editor integrations.
    #[cfg(feature = "lsp")]
    Server(ServerArgs),
    /// Local metrics and value reports.
    #[cfg(feature = "mcp")]
    Brainz(BrainzArgs),
    /// Docs/comment search commands.
    #[cfg(feature = "eyez")]
    Eyez(EyezArgs),
}

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  sensez reflexez .\n  sensez reflexez . --plan\n  sensez reflexez . --base origin/main\n  sensez reflexez . -- --maxfail=1"
)]
pub struct ReflexezArgs {
    /// Repository root (default: current directory).
    pub path: Option<PathBuf>,
    /// Compare committed changes with the merge-base of this Git revision.
    #[arg(long, conflicts_with = "staged")]
    pub base: Option<String>,
    /// Consider staged changes only.
    #[arg(long)]
    pub staged: bool,
    /// Analyze this changed path instead of consulting Git. Repeatable.
    #[arg(long = "changed-file", value_name = "PATH", conflicts_with_all = ["base", "staged"])]
    pub changed_files: Vec<PathBuf>,
    /// Print the test plan without executing it.
    #[arg(long)]
    pub plan: bool,
    /// Emit the plan as machine-readable JSON; implies --plan.
    #[arg(long)]
    pub json: bool,
    /// Select every discovered test while retaining runner discovery.
    #[arg(long)]
    pub full: bool,
    /// Run the full suite if any computed dynamic import remains unresolved.
    #[arg(long)]
    pub strict_dynamic: bool,
    /// Force one runner instead of auto-detecting it.
    #[arg(long, value_enum, default_value_t = RunnerChoice::Auto)]
    pub runner: RunnerChoice,
    /// Arguments passed unchanged to the selected test runner(s).
    #[arg(last = true)]
    pub runner_args: Vec<String>,
}

#[derive(clap::ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunnerChoice {
    #[default]
    Auto,
    Pytest,
    Vitest,
    Jest,
}

#[cfg(feature = "lsp")]
#[derive(Args, Debug)]
#[command(subcommand_required = true, arg_required_else_help = true)]
pub struct ServerArgs {
    #[command(subcommand)]
    pub action: ServerAction,
}

#[cfg(feature = "lsp")]
#[derive(Subcommand, Debug)]
pub enum ServerAction {
    /// Run the Language Server Protocol server over stdio.
    Stdio,
}

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  sensez noze . --diff --fail-on-new\n  sensez noze . --diff --fail-on-new warning\n  sensez noze . --diff --fail-on-new must_fix",
    args_conflicts_with_subcommands = true,
    subcommand_precedence_over_arg = true
)]
pub struct NozeArgs {
    #[command(subcommand)]
    pub action: Option<NozeAction>,
    /// Root directory of the target project (default: current directory).
    pub path: Option<PathBuf>,
    #[command(flatten)]
    pub options: ScanOptions,
}

#[derive(Subcommand, Debug)]
pub enum NozeAction {
    /// Explicit alias for `sensez noze [PATH]`.
    Sniff {
        /// Root directory of the target project (default: current directory).
        path: Option<PathBuf>,
        #[command(flatten)]
        options: ScanOptions,
    },
    /// Explain a finding category in plain English.
    Explain {
        /// Pillar key or smell kind. Omit to list all.
        term: Option<String>,
    },
}

#[cfg(feature = "mcp")]
#[derive(Args, Debug)]
#[command(subcommand_required = true, arg_required_else_help = true)]
pub struct McpArgs {
    #[command(subcommand)]
    pub action: McpAction,
}

#[cfg(feature = "mcp")]
#[derive(Subcommand, Debug)]
pub enum McpAction {
    /// Run the MCP (Model Context Protocol) server over stdio.
    Serve,
}

#[cfg(feature = "mcp")]
#[derive(Args, Debug)]
#[command(subcommand_required = true, arg_required_else_help = true)]
pub struct BrainzArgs {
    #[command(subcommand)]
    pub action: BrainzAction,
}

#[cfg(feature = "mcp")]
#[derive(Subcommand, Debug)]
pub enum BrainzAction {
    /// Display local-only metrics showing what Sensez helped fix.
    Report {
        /// Repository root (default: current directory).
        path: Option<PathBuf>,
        /// Emit the raw machine-readable metrics payload.
        #[arg(long)]
        json: bool,
    },
    /// Print the recorded events as JSON lines, oldest first.
    Export {
        /// Repository root (default: current directory).
        path: Option<PathBuf>,
        /// Only events recorded on this branch.
        #[arg(long)]
        branch: Option<String>,
    },
}

#[cfg(feature = "eyez")]
#[derive(Args, Debug)]
#[command(subcommand_required = true, arg_required_else_help = true)]
pub struct EyezArgs {
    #[command(subcommand)]
    pub action: EyezAction,
}

#[cfg(feature = "eyez")]
#[derive(Subcommand, Debug)]
pub enum EyezAction {
    /// Semantic search over docstrings + comments.
    Search {
        /// Root directory of the target project.
        path: PathBuf,
        /// Natural-language intent query.
        query: String,
        /// Number of results to return.
        #[arg(long, default_value_t = 10)]
        top_k: usize,
        /// Emit machine-readable JSON instead of a human-readable list.
        #[arg(long)]
        json: bool,
    },
    /// Refresh eyez caches for the repository.
    Reindex {
        /// Root directory of the target project.
        path: PathBuf,
        /// Delete existing eyez caches before rebuilding.
        #[arg(long)]
        force: bool,
        /// Also warm semantic-duplication bundles when configured.
        #[arg(long)]
        semantic: bool,
    },
}

/// Flags shared by every scan invocation.
#[derive(Args, Debug)]
pub struct ScanOptions {
    /// Minimum structural-token run length for the duplication detector.
    #[arg(long)]
    pub threshold: Option<usize>,
    /// Emit aggregated per-rule JSON for configuration tuning.
    #[arg(long)]
    pub summary: bool,
    /// Emit machine-readable JSON instead of a human-readable report.
    #[arg(long)]
    pub json: bool,
    /// Cap each pillar to its top-N ranked findings (0 = unlimited).
    #[arg(long)]
    pub max: Option<usize>,
    /// Print every finding instead of the default top offenders.
    #[arg(long)]
    pub all: bool,
    /// Report only duplicate-code findings.
    #[arg(long = "duplicates")]
    pub duplicates: bool,
    /// Report only high-confidence dead-code findings by default.
    #[arg(long = "dead-code")]
    pub dead_code: bool,
    /// Report only circular-import findings.
    #[arg(long)]
    pub cycles: bool,
    /// Report only boundary violations.
    #[arg(long)]
    pub boundaries: bool,
    /// Report only design-smell findings.
    #[arg(long)]
    pub smells: bool,
    /// Keep only output findings whose source file matches GLOB. Repeatable.
    #[arg(long = "output-glob", alias = "filter", value_name = "GLOB")]
    pub output_glob: Vec<String>,
    /// Keep only findings touching the working-tree diff vs HEAD (uses git).
    #[arg(long)]
    pub diff: bool,
    /// Keep only findings touching a unified diff read from FILE ("-" = stdin).
    #[arg(long, value_name = "FILE", conflicts_with = "diff")]
    pub diff_from: Option<String>,
    /// Exit non-zero if any finding meets or exceeds the given action level.
    /// Defaults to `must_fix` when the flag is present without a value.
    #[arg(long, value_name = "LEVEL", default_missing_value = "must_fix", num_args = 0..=1, conflicts_with_all = ["diff", "diff_from", "fail_on_new"])]
    pub fail_on: Option<FailOnNewLevel>,
    /// Exit non-zero if diff-scoped findings meet or exceed the given action level.
    /// Defaults to `must_fix` when the flag is present without a value.
    #[arg(long, value_name = "LEVEL", default_missing_value = "must_fix", num_args = 0..=1)]
    pub fail_on_new: Option<FailOnNewLevel>,
    /// Append a plain-English legend defining each finding category shown.
    #[arg(long)]
    pub explain: bool,
}

#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailOnNewLevel {
    #[value(name = "must_fix", alias = "must-fix")]
    MustFix,
    Warning,
    Advisory,
    Info,
}
