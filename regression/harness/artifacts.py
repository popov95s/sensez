import json
from pathlib import Path

from ..normalize import dump_json, normalize_artifact
from .models import RegressionRun, Target


def dump_metrics_schema(path: Path, repo: Path) -> None:
    metric_dir = repo / ".git" / "sensez" / "local-metrics"
    files = sorted(item.name for item in metric_dir.glob("*") if item.is_file())
    events = []
    event_log = metric_dir / "events.jsonl"
    if event_log.exists():
        for line in event_log.read_text().splitlines():
            events.append(json.loads(line).get("event"))
    dump_json(path, {"files": files, "events": sorted(set(events))})


def dump_normalized(path: Path, value: object, repo: Path, target: Target) -> None:
    dump_json(path, normalize_artifact(value, repo, target["name"]))


def dump_run_artifact(
    context: RegressionRun,
    repo: Path,
    artifact: str,
    value: object,
) -> None:
    dump_normalized(context.out / artifact, value, repo, context.target)


def dump_normalized_text(
    path: Path,
    text: str,
    repo: Path,
    target: Target,
) -> None:
    normalized = normalize_artifact(text, repo, target["name"])
    if not isinstance(normalized, str):
        raise TypeError("normalized command output must remain text")
    path.write_text(normalized)
