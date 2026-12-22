from __future__ import annotations

import hashlib
from dataclasses import dataclass
from pathlib import Path
from typing import TypedDict, Optional, cast

from .config import FailureLevel
from .diff import ChangedLines


ACTION_ORDER = {"must_fix": 0, "warning": 1, "advisory": 2, "info": 3}


class Occurrence(TypedDict, total=False):
    file: str
    start_row: int
    end_row: int


class CloneClass(TypedDict, total=False):
    occurrences: list[Occurrence]
    token_length: int
    action: str


class Smell(TypedDict, total=False):
    kind: str
    file: str
    line: int
    symbol: str
    message: str
    action: str


class ScanMeta(TypedDict, total=False):
    analyzed_files: int


class ScanReport(TypedDict, total=False):
    meta: ScanMeta
    duplication: list[CloneClass]
    smells: list[Smell]


@dataclass(frozen=True)
class PeerTexts:
    values: tuple[str, ...]


@dataclass(frozen=True)
class Finding:
    file: str
    start_line: int
    end_line: int
    title: str
    message: str
    action: str
    marker: str


def flatten_smells(report: ScanReport, workspace: Path) -> list[Finding]:
    return [_smell_finding(smell, workspace) for smell in report.get("smells", [])]


def _smell_finding(smell: Smell, workspace: Path) -> Finding:
    path = _relative_path(smell.get("file"), workspace)
    line = int(smell.get("line") or 1)
    kind = smell["kind"]
    symbol = smell["symbol"]
    message = smell["message"]
    return Finding(
        file=path,
        start_line=line,
        end_line=line,
        title=f"Sensez {kind}",
        message=f"{symbol}: {message}" if symbol else message,
        action=str(smell.get("action") or "advisory"),
        marker=_marker(kind, [path, str(line), symbol]),
    )


def flatten_duplication(
    report: ScanReport, workspace: Path, changed: Optional[ChangedLines] = None
) -> list[Finding]:
    findings: list[Finding] = []
    for clone_class in report.get("duplication", []):
        clone_class = cast(CloneClass, clone_class)
        occurrences = clone_class.get("occurrences", [])
        token_length = int(clone_class.get("token_length") or 0)
        action = str(clone_class.get("action") or "advisory")
        for occurrence in occurrences:
            occurrence = cast(Occurrence, occurrence)
            path = _relative_path(occurrence.get("file"), workspace)
            start = int(occurrence.get("start_row") or 1)
            end = int(occurrence.get("end_row") or start)
            if changed is not None and not _touches_changed(path, start, end, changed):
                continue
            peers = PeerTexts(
                tuple(_peer_text(peer, workspace) for peer in occurrences if peer is not occurrence)
            )
            message = _message(token_length, peers)
            marker = _marker(
                "duplication",
                [path, str(start), str(end), str(token_length), *sorted(peers.values)],
            )
            findings.append(
                Finding(path, start, end, "Sensez duplication", message, action, marker)
            )
    return findings


def should_fail(report: ScanReport, fail_on_new: FailureLevel) -> bool:
    if fail_on_new is FailureLevel.DISABLED:
        return False
    threshold = ACTION_ORDER[fail_on_new.value]
    actions = [
        str(finding.get("action") or "advisory")
        for finding in (*report.get("duplication", []), *report.get("smells", []))
    ]
    return any(
        ACTION_ORDER.get(action, ACTION_ORDER["advisory"]) <= threshold for action in actions
    )


def _relative_path(value: Optional[str], workspace: Path) -> str:
    path = Path(value) if value is not None else Path()
    if path.is_absolute():
        try:
            return path.relative_to(workspace).as_posix()
        except ValueError:
            return path.as_posix()
    return path.as_posix()


def _peer_text(occurrence: Occurrence, workspace: Path) -> str:
    path = _relative_path(occurrence.get("file"), workspace)
    start = int(occurrence.get("start_row") or 1)
    end = int(occurrence.get("end_row") or start)
    return f"{path}:{start}-{end}"


def _message(token_length: int, peers: PeerTexts) -> str:
    suffix = ""
    if peers.values:
        suffix = " Also appears at " + ", ".join(peers.values[:5])
        if len(peers.values) > 5:
            suffix += f", and {len(peers.values) - 5} more"
    return f"Structural duplication detected ({token_length} tokens).{suffix}"


def _marker(kind: str, parts: list[str]) -> str:
    digest = hashlib.sha256("|".join(parts).encode("utf-8")).hexdigest()[:16]
    return f"<!-- sensez:{kind}:{digest} -->"


def _touches_changed(path: str, start: int, end: int, changed: ChangedLines) -> bool:
    lines = changed.get(path)
    if not lines:
        return False
    return any(line in lines for line in range(start, end + 1))
