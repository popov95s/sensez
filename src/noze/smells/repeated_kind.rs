//! `repeated_kind_dispatch`: the same kinds told apart in several functions.

use super::external_vocab::is_outside_kind;
use super::union_find::{find, union};
use super::{make, Measure};
use crate::config::smells::SmellConfig;
use crate::profiles::registry;
use crate::report::{Severity, SmellFinding, SmellKind};
use crate::spine::ir::{FunctionUnit, Language, ANONYMOUS};
use crate::spine::parser::ParsedFile;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Fewest kinds two functions share before they tell the same thing apart.
const MIN_SHARED_KINDS: usize = 2;

/// Kinds or places named in a message.
const MAX_LISTED: usize = 8;

type SubjectKey<'a> = (Language, &'a str);

/// One operation, whose versions may sit in several classes or sibling files.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Operation<'a> {
    Constructor(&'a Path, usize),
    Method(&'a str),
    Function {
        folder: Option<&'a Path>,
        parent: &'a str,
        name: &'a str,
    },
}

/// What one function compares a subject with.
#[derive(Default)]
struct Checks<'a> {
    lines: BTreeSet<usize>,
    kinds: BTreeSet<&'a str>,
}

/// An operation that compares the subject with several kinds.
struct Place<'a> {
    file: &'a ParsedFile,
    func: &'a FunctionUnit,
    checks: Checks<'a>,
    /// Files holding a version of the operation.
    files: BTreeSet<&'a Path>,
}

pub fn detect(files: &[&ParsedFile], cfg: &SmellConfig) -> Vec<SmellFinding> {
    places_by_subject(files, cfg)
        .into_iter()
        .flat_map(|((_, subject), operations)| {
            let scattered = operations
                .into_values()
                .filter(|place| !place.is_split_by_file())
                .collect();
            clusters(scattered)
                .into_iter()
                .filter_map(move |cluster| finding(subject, cluster, cfg))
        })
        .collect()
}

fn places_by_subject<'a>(
    files: &[&'a ParsedFile],
    cfg: &SmellConfig,
) -> BTreeMap<SubjectKey<'a>, BTreeMap<Operation<'a>, Place<'a>>> {
    let mut subjects: BTreeMap<SubjectKey<'a>, BTreeMap<Operation<'a>, Place<'a>>> =
        BTreeMap::new();
    for file in files.iter().copied().filter(|file| is_checked(file, cfg)) {
        let family = registry::clone_family(file.language);
        for func in &file.walked.units.functions {
            for (subject, checks) in checks_by_subject(file, func) {
                subjects
                    .entry((family, subject))
                    .or_default()
                    .entry(operation(file, func))
                    .or_insert_with(|| Place {
                        file,
                        func,
                        checks: Checks::default(),
                        files: BTreeSet::new(),
                    })
                    .add(&file.path, checks);
            }
        }
    }
    subjects
}

/// Subjects that `func` alone compares with several kinds of the project.
fn checks_by_subject<'a>(
    file: &'a ParsedFile,
    func: &'a FunctionUnit,
) -> BTreeMap<&'a str, Checks<'a>> {
    let compared = func
        .kind_checks
        .iter()
        .map(|check| (check.subject.as_str(), check.line, &check.kinds));
    let listed = func.literal_memberships.iter().filter_map(|test| {
        let subject = test.operand.as_deref()?.rsplit('.').next()?;
        Some((subject, test.line, &test.literals))
    });
    let outside = registry::smell_wording(file.language).platform_kinds;
    let mut subjects: BTreeMap<&str, Checks> = BTreeMap::new();
    for (subject, line, kinds) in compared.chain(listed) {
        let checks = subjects.entry(subject).or_default();
        checks.lines.insert(line);
        checks.kinds.extend(
            kinds
                .iter()
                .map(String::as_str)
                .filter(|kind| !is_outside_kind(kind) && !outside.contains(kind)),
        );
    }
    subjects.retain(|_, checks| checks.kinds.len() >= MIN_SHARED_KINDS);
    subjects
}

fn is_checked(file: &ParsedFile, cfg: &SmellConfig) -> bool {
    cfg.for_language(file.language)
        .is_enabled(SmellKind::RepeatedKindDispatch)
        && !registry::is_test_or_support_source(file.language, &file.path)
}

fn operation<'a>(file: &'a ParsedFile, func: &'a FunctionUnit) -> Operation<'a> {
    if func.is_constructor {
        return Operation::Constructor(&file.path, func.start_line);
    }
    if func.is_method {
        return Operation::Method(&func.name);
    }
    Operation::Function {
        folder: file.path.parent(),
        parent: &func.parent,
        name: &func.name,
    }
}

impl<'a> Place<'a> {
    fn add(&mut self, path: &'a Path, checks: Checks<'a>) {
        self.checks.lines.extend(checks.lines);
        self.checks.kinds.extend(checks.kinds);
        self.files.insert(path);
    }

    fn is_split_by_file(&self) -> bool {
        self.files.len() > 1
    }

    fn shares_kinds(&self, other: &BTreeSet<&str>) -> bool {
        self.checks.kinds.intersection(other).count() >= MIN_SHARED_KINDS
    }
}

/// Places linked by shared kinds, so two vocabularies under one name stay apart.
fn clusters(places: Vec<Place>) -> Vec<Vec<Place>> {
    let mut parent: Vec<usize> = (0..places.len()).collect();
    for left in 0..places.len() {
        for right in left + 1..places.len() {
            if places[left].shares_kinds(&places[right].checks.kinds) {
                union(&mut parent, left, right);
            }
        }
    }
    let mut clusters: BTreeMap<usize, Vec<Place>> = BTreeMap::new();
    for (index, place) in places.into_iter().enumerate() {
        clusters
            .entry(find(&mut parent, index))
            .or_default()
            .push(place);
    }
    clusters.into_values().collect()
}

fn finding(subject: &str, cluster: Vec<Place>, cfg: &SmellConfig) -> Option<SmellFinding> {
    let min_places = cfg
        .for_language(cluster.first()?.file.language)
        .repeated_kind_min_places;
    let repeated = repeated_kinds(&cluster, min_places);
    let mut places: Vec<Place> = cluster
        .into_iter()
        .filter(|place| place.shares_kinds(&repeated))
        .collect();
    if places.len() < min_places {
        return None;
    }
    places.sort_by_key(|place| (place.file.path.as_path(), place.func.start_line));
    let anchor = places.first()?;
    let kinds: Vec<String> = repeated.iter().map(|kind| kind.to_string()).collect();
    let sites: Vec<String> = places.iter().map(|place| place.label(anchor)).collect();
    let mut found = make(
        SmellKind::RepeatedKindDispatch,
        format!(
            "`{subject}` ({}) is told apart in {} functions: {} — keep each kind's behaviour in one place and pick it once",
            listed(&kinds),
            places.len(),
            listed(&sites),
        ),
        &anchor.file.path,
        *anchor.checks.lines.first()?,
        &anchor.func.name,
        Severity::Info,
        Measure::new(places.len(), min_places),
    );
    found.lines = anchor.checks.lines.iter().copied().collect();
    Some(found)
}

/// The first few items, then how many were left out.
fn listed(items: &[String]) -> String {
    let shown = items[..items.len().min(MAX_LISTED)].join(", ");
    match items.len().saturating_sub(MAX_LISTED) {
        0 => shown,
        hidden => format!("{shown} and {hidden} more"),
    }
}

/// Kinds that at least `min_places` of the places check.
fn repeated_kinds<'a>(places: &[Place<'a>], min_places: usize) -> BTreeSet<&'a str> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for kind in places.iter().flat_map(|place| &place.checks.kinds) {
        *counts.entry(kind).or_default() += 1;
    }
    counts
        .into_iter()
        .filter(|(_, count)| *count >= min_places)
        .map(|(kind, _)| kind)
        .collect()
}

impl Place<'_> {
    /// `fee (L3)`, with the file name when it is not the anchor's.
    fn label(&self, anchor: &Place) -> String {
        let name = match self.func.name.as_str() {
            "" => ANONYMOUS.to_string(),
            name => name.to_string(),
        };
        let line = self.func.start_line;
        if self.file.path == anchor.file.path {
            return format!("{name} (L{line})");
        }
        format!("{name} ({}:L{line})", self.file.path.display())
    }
}
