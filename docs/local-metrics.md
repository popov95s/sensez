# Local metrics

Sensez records how it is used and how often its findings lead to real fixes, so it
can prove its worth and tune itself over time. **Everything is local-only.** It
lives in each repo's git directory, `.git/sensez/local-metrics/`, so every
worktree of the repo feeds one ledger and nothing is ever committed. There is no
OpenTelemetry, no network, nothing is uploaded. Disable per repo with:

```toml
[self_improvement]
enabled = false
```

Recording is automatic — the model is never asked to report (that would burn
tokens). The only user-initiated input is `triage_finding` (a debt /
false-positive verdict).

## Files on disk

| File | Contents | Growth bound |
| --- | --- | --- |
| `events.jsonl` | Append-only event log (one JSON object per line). The source of truth; everything else is derived. | Compacted on flush once it passes **4 MB**, keeping a **45-day** window. |
| `totals.json` | Aggregates rebuilt by folding events. Most fields are all-time; `reported_by_detector` is the latest scan's current finding set. | Bounded — keys are a finite `pillar/<detector>` space. |
| `baselines.json`, `baselines/` | Per-branch fingerprint baseline + resolved-history (for reintroduction detection): an index of branches by last update, and one file per branch, rewritten only when it changes. Replaces the single `last-scan.json` of earlier releases on the first write. | Capped at **64 branches** (LRU); resolved-history entries expire after **30 days**. |
| `triage.json` | The user's debt / false-positive verdicts, keyed by finding fingerprint. | Grows only on explicit user verdicts. |

A finding's **fingerprint** is its structural identity (symbols, modules, rules,
participating files) — never line numbers or metric values — so moving code
around never looks like a fix. A whole unused file is identified by its
module alone, not by the symbols in it. Its **detector** is `pillar/<kind>`
(e.g. `smells/god_module`, `dead_code/function`) or just the pillar for pillars
without sub-kinds (`cycles`, `boundaries`, `duplication`).

## Worktrees

The ledger sits in the repo's shared git directory, so the main checkout and all
linked worktrees append to the same files, and removing a worktree keeps its
history. A project in a repo subdirectory keeps its own ledger under
`.git/sensez/<subdirectory>/local-metrics/`. Outside git, the ledger stays in
`.sensez/local-metrics/`. A ledger left in `.sensez/local-metrics/` by an older
version is merged into the shared one the first time sensez reads or writes
metrics for that checkout, then removed. When a shared ledger already exists,
old branch baselines are dropped and totals gain only the events still in the
old log.

Every event carries `worktree` (the checkout's directory name) and `head` (its
`HEAD` commit), next to `session` and `branch`.

## Events (`events.jsonl`)

- **`scan`** — a scan ran. Carries `origin` (`tool` | `gate` | `cli`), per-detector
  `reported` counts for that scan, per-detector `resolved` (findings that vanished since the
  last full scan, with summed time-to-resolution), `reintroduced` (previously
  resolved findings that came back, with summed interval), `files`/`loc` (size),
  and a `config_hash`.
- **`search`** — a `search_docs` call: hit count, top score, bytes returned vs.
  referenced (context saved), and whether it was the first search on the repo.
- **`auto_resolve`** — the server re-ran the pipeline after files changed and
  found previously-reported findings gone (no agent involvement).
- **`gate_block`** — the end-of-turn gate blocked, with the fingerprints it
  flagged (input to block→fix conversion).
- **`outcome`** — a user triage verdict (`debt` / `false_positive`), keyed by
  detector so per-detector precision is derivable.

## `usage_report` output

Backed by `totals.json` plus read-time derivations (`brainz::report`):

- **`all_time.reported_by_detector`** — the latest persisted scan's current
  per-detector finding counts. Re-scanning unchanged code or switching away and
  back to the same branch must not inflate it as a lifetime counter.

- **`precision_by_detector`** — `(resolved + debt) / (resolved + debt + false_positive)`,
  with raw counts so a low-sample rate isn't mistaken for a confident one.
- **`mean_resolution_days`** — per detector + `_overall`; how fast findings get fixed.
- **`fix_reintroductions_by_detector`** — fixes that didn't stick:
  reintroduction count, reintroduction rate, and mean days a fix held.
- **`gate_funnel`** — scans by origin and the gate's share (edit-time enforcement).
- **`gate_conversion`** — of findings the gate blocked, how many were fixed vs.
  escaped open. `conversion_rate` is `null` until a full scan exists to measure
  against (the gate alone writes no baseline).
- **`search_health`** — zero-hit rate over all searches.
- **`self_health`** — `mean_scan_ms`, `ms_per_kfile`, `ms_per_kloc`: Sensez' own
  throughput, so a perf regression shows up in the same ledger as its findings.
- **`config_pressure`** — how often the effective config changed, plus current
  scope (exclusion globs, boundary rules, threshold).
- **`calibration`** — evidence-backed config-hygiene suggestions for the human
  to act on (Sensez never edits its own config).
- **`recent_30d`** — the trust signals recomputed over the trailing 30 days, so
  trend is visible, not just the all-time average.
- **`by_branch`** — the 20 most recently active branches: worktrees used, latest
  `head`, scans, gate blocks, findings fixed and reintroduced, and
  `findings_change` (findings in the last scan minus the first, so negative is
  an improvement). It is `null` until a branch has two scans, and for
  `unbranched`, which pools detached checkouts. Findings count as fixed when
  they vanish between scans, so code removed or merged in from another branch is
  counted too.
- **`stale_findings`** / **`triaged`** — findings unresolved > 7 days (triage
  candidates) and the verdicts already recorded.

## Exporting events

```bash
sensez brainz export .                  # every recorded event
sensez brainz export . --branch my-fix  # one branch
```

Prints `events.jsonl` as JSON lines, oldest first. Each line carries `session`,
`branch`, `worktree` and `head`, so it can be grouped by run, branch or commit
with any JSON tool.

## How the metrics feed back

The collected data changes presentation, never the rules:

- **Ranking** — findings from detectors below 0.5 precision (with ≥ 4
  adjudications) sink to the back of scan and gate output, so trusted findings
  lead. The rule still fires; only order changes.
- **Gate escalation** — a finding that was previously fixed (in the
  resolved-history, or blocked and then fixed within the gate's session) is
  flagged as a regression in the gate message.
- **Calibration** — noisy detectors, hotspots, and never-fired boundary rules
  are surfaced as suggestions; the human edits `sensez.toml`.
