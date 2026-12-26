#!/usr/bin/env python3
"""Summarize fixed-key D1 analytics execution metadata without emitting identifiers."""

from __future__ import annotations

import math
import re
import sys
from collections import defaultdict
from pathlib import Path

PATTERN = re.compile(
    r"d1_analytics query=([a-z_.]+) duration_ms=(\d+) rows_read=(\d+) rows_written=(\d+)"
)
REQUIRED = (
    "personal.metrics",
    "personal.trends",
    "personal.blocked_reasons",
    "personal.blocked_events",
)


def percentile(values: list[int], ratio: float) -> int:
    ordered = sorted(values)
    index = max(0, math.ceil(len(ordered) * ratio) - 1)
    return ordered[index]


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: summarize-d1-analytics-meta.py LOG_FILE", file=sys.stderr)
        return 2

    groups: dict[str, dict[str, list[int]]] = defaultdict(
        lambda: {"duration": [], "rows_read": [], "rows_written": []}
    )
    for line in Path(sys.argv[1]).read_text(encoding="utf-8").splitlines():
        match = PATTERN.search(line)
        if match is None:
            continue
        key, duration, rows_read, rows_written = match.groups()
        groups[key]["duration"].append(int(duration))
        groups[key]["rows_read"].append(int(rows_read))
        groups[key]["rows_written"].append(int(rows_written))

    missing = [key for key in REQUIRED if not groups.get(key)]
    if missing:
        print(
            "Missing D1 analytics metadata query keys: " + ", ".join(missing),
            file=sys.stderr,
        )
        return 1

    for key in sorted(groups):
        values = groups[key]
        durations = values["duration"]
        print(
            "D1 analytics metadata "
            f"query={key} count={len(durations)} "
            f"duration_ms_p50={percentile(durations, 0.50)} "
            f"duration_ms_p95={percentile(durations, 0.95)} "
            f"duration_ms_max={max(durations)} "
            f"rows_read_p95={percentile(values['rows_read'], 0.95)} "
            f"rows_written_p95={percentile(values['rows_written'], 0.95)}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
