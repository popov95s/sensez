//! Working-tree diffs and changed paths from `git`.

use super::ChangedLines;
use anyhow::{anyhow, Context, Result};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use wait_timeout::ChildExt;

/// Wall-clock cap on one `git` subprocess.
const GIT_TIMEOUT: Duration = Duration::from_secs(30);

/// Which edits a change scan reads.
#[derive(Debug, Clone, Copy)]
pub enum DiffSource {
    WorkingTree,
    Index,
}

#[derive(Debug)]
pub struct ChangedFiles {
    pub root: PathBuf,
    pub paths: Vec<PathBuf>,
    pub deleted: Vec<PathBuf>,
}

pub fn repository_root(scan_path: &Path) -> Result<PathBuf> {
    let root = run(&["rev-parse", "--show-toplevel"], scan_path)?;
    Ok(PathBuf::from(root.trim()))
}

/// Changed paths for test-impact analysis, including non-source manifests.
pub fn changed_paths(
    scan_path: &Path,
    base: Option<&str>,
    source: DiffSource,
) -> Result<ChangedFiles> {
    let root = repository_root(scan_path)?;
    let mut names = ChangedNames::default();
    if matches!(source, DiffSource::Index) {
        names.add_diff(&root, "--cached")?;
    } else if has_commits(&root) {
        if let Some(base) = base {
            validate_revision(base)?;
            names.add_diff(&root, &format!("{base}...HEAD"))?;
        }
        names.add_diff(&root, "HEAD")?;
        names.changed.extend(untracked_relative(&root)?);
    } else {
        extend_names(&mut names.changed, &run(&["ls-files", "-z"], &root)?);
        names.changed.extend(untracked_relative(&root)?);
    }
    Ok(ChangedFiles {
        paths: names
            .changed
            .into_iter()
            .map(|path| root.join(path))
            .collect(),
        deleted: names
            .deleted
            .into_iter()
            .map(|path| root.join(path))
            .collect(),
        root,
    })
}

#[derive(Default)]
struct ChangedNames {
    changed: BTreeSet<PathBuf>,
    deleted: BTreeSet<PathBuf>,
}

impl ChangedNames {
    /// Adds one `git diff` side; renames count as a deletion plus an addition.
    fn add_diff(&mut self, root: &Path, target: &str) -> Result<()> {
        let names = ["diff", "--no-renames", "--name-only", "-z", target];
        extend_names(&mut self.changed, &run(&names, root)?);
        let deletions = [
            "diff",
            "--no-renames",
            "--name-only",
            "--diff-filter=D",
            "-z",
            target,
        ];
        extend_names(&mut self.deleted, &run(&deletions, root)?);
        Ok(())
    }
}

fn has_commits(root: &Path) -> bool {
    run(&["rev-parse", "--verify", "--quiet", "HEAD"], root).is_ok()
}

fn extend_names(paths: &mut BTreeSet<PathBuf>, output: &str) {
    paths.extend(
        output
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(PathBuf::from),
    );
}

fn untracked_relative(root: &Path) -> Result<Vec<PathBuf>> {
    Ok(untracked_entries(root)?
        .into_iter()
        .map(PathBuf::from)
        .collect())
}

fn untracked_entries(root: &Path) -> Result<Vec<String>> {
    let listing = run(
        &["status", "--porcelain", "-z", "--untracked-files=all"],
        root,
    )?;
    Ok(listing
        .split('\0')
        .filter(|entry| entry.starts_with("?? "))
        .map(|entry| entry["?? ".len()..].to_string())
        .filter(|path| !path.is_empty())
        .collect())
}

/// Working-tree changes vs `HEAD`, including untracked source files; before the first commit, every file.
pub fn changed_vs_head(scan_path: &Path) -> Result<ChangedLines> {
    let root = run(&["rev-parse", "--show-toplevel"], scan_path)?;
    let root = Path::new(root.trim());

    let mut changed = if has_commits(root) {
        ChangedLines::from_unified(&run(&["diff", "--unified=0", "HEAD"], root)?, root)
    } else {
        staged_before_first_commit(root)?
    };
    for file in untracked_sources(root)? {
        changed.add_full_file(&file);
    }
    Ok(changed)
}

fn staged_before_first_commit(root: &Path) -> Result<ChangedLines> {
    let mut changed = ChangedLines::default();
    run(&["ls-files", "-z"], root)?
        .split('\0')
        .filter(|path| !path.is_empty())
        .for_each(|path| changed.add_full_file(&root.join(path)));
    Ok(changed)
}

fn untracked_sources(root: &Path) -> Result<Vec<PathBuf>> {
    Ok(untracked_entries(root)?
        .into_iter()
        .map(|rel| root.join(rel))
        .filter(|abs| crate::profiles::registry::parse_for_path(abs).is_some())
        .collect())
}

#[cfg(feature = "mcp")]
/// Current branch name, or `None` outside a git repo or on a detached HEAD.
pub fn current_branch(path: &Path) -> Option<String> {
    let output = run_with_timeout(
        Command::new("git").args(["rev-parse", "--abbrev-ref", "HEAD"]),
        path,
    )
    .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if name.is_empty() || name == "HEAD" {
        None
    } else {
        Some(name)
    }
}

#[cfg(feature = "mcp")]
/// Where a path sits in its repository: the git directory shared by every
/// worktree, this worktree's top level, and the path from there down to `path`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoLocation {
    pub common_dir: PathBuf,
    pub prefix: PathBuf,
    pub top_level: PathBuf,
}

#[cfg(feature = "mcp")]
pub fn repo_location(path: &Path) -> Option<RepoLocation> {
    let args = ["--git-common-dir", "--show-prefix", "--show-toplevel"];
    let output = rev_parse(&args, path)?;
    let mut lines = output.split('\n');
    let common_dir = path.join(lines.next()?).canonicalize().ok()?;
    let prefix = PathBuf::from(lines.next().unwrap_or_default());
    let top_level = PathBuf::from(lines.next()?);
    Some(RepoLocation {
        common_dir,
        prefix,
        top_level,
    })
}

#[cfg(feature = "mcp")]
/// Full commit id of `HEAD`, or `None` outside git or before the first commit.
pub fn head_commit(path: &Path) -> Option<String> {
    rev_parse(&["HEAD"], path)
}

#[cfg(feature = "mcp")]
fn rev_parse(args: &[&str], cwd: &Path) -> Option<String> {
    let output = run_with_timeout(Command::new("git").arg("rev-parse").args(args), cwd).ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Some(text.trim_end_matches('\n').to_string())
}

fn validate_revision(rev: &str) -> Result<()> {
    if rev.is_empty()
        || rev.starts_with('-')
        || rev.chars().any(|ch| ch.is_whitespace() || ch.is_control())
    {
        anyhow::bail!("invalid revision '{rev}': must be a git ref without options");
    }
    Ok(())
}

fn run(args: &[&str], cwd: &Path) -> Result<String> {
    if !cwd.is_dir() {
        anyhow::bail!("{} is not an existing directory", cwd.display());
    }
    let output = run_with_timeout(
        Command::new("git")
            .args(["-c", "core.quotePath=false"])
            .args(args),
        cwd,
    )
    .context("failed to run `git` (is it installed and on PATH?)")?;
    if !output.status.success() {
        return Err(anyhow!(
            "`git {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Run `cmd` in `cwd`, waiting up to [`GIT_TIMEOUT`] and killing the child on timeout.
fn run_with_timeout(cmd: &mut Command, cwd: &Path) -> std::io::Result<std::process::Output> {
    use std::io::Read;
    use std::process::Stdio;
    cmd.current_dir(cwd);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    let mut child = cmd.spawn()?;
    fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut buf);
            }
            buf
        })
    }
    // Drain both pipes concurrently: a full pipe buffer would block the child forever.
    let stdout_reader = drain(child.stdout.take());
    let stderr_reader = drain(child.stderr.take());
    match child.wait_timeout(GIT_TIMEOUT) {
        Ok(Some(status)) => {
            let stdout = stdout_reader.join().unwrap_or_default();
            let stderr = stderr_reader.join().unwrap_or_default();
            Ok(std::process::Output {
                status,
                stdout,
                stderr,
            })
        }
        Ok(None) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!("`git` exceeded {GIT_TIMEOUT:?}"),
            ))
        }
        Err(err) => Err(err),
    }
}

#[cfg(test)]
#[path = "git_tests.rs"]
mod tests;
