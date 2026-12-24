#!/usr/bin/env python3
"""Benchmark two checkouts on this machine and fail when the newer one is slower."""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
from collections.abc import Callable
from pathlib import Path

ATTEMPTS = 2

# A perf command to run in a checkout, as performance_command does.
Perf = Callable[[Path, list[str]], None]


def performance_command(checkout: Path, args: list[str]) -> None:
    subprocess.run(
        ["node", "scripts/agent-check.mjs", "perf", *args],
        cwd=checkout / "src/nimble",
        # Each comparison is a second opinion, so it never reuses a run.
        env={**os.environ, "NIMBLE_PERF_CACHE": "off"},
        check=True,
    )


def compare_once(base: Path, head: Path, output: Path, attempt: int, perf: Perf) -> dict[str, str]:
    """Runs both checkouts and returns the label of each slower benchmark by name."""
    sides = [("base", base), ("head", head)]
    # Swapping the order keeps a runner that slows down from blaming one side twice.
    for side, checkout in sides if attempt % 2 else reversed(sides):
        perf(checkout, ["save", side])
        shutil.copy(
            checkout / f"src/nimble/.agent-check/snapshot-{side}.json",
            output / f"{side}-{attempt}.json",
        )
    runs = [str(output / f"{side}-{attempt}.json") for side, _ in sides]
    perf(head, ["compare", *runs])
    reports = head / "src/nimble/.agent-check"
    shutil.copy(reports / "report.md", output / f"comparison-{attempt}.md")
    comparison = json.loads(
        (reports / f"compare-base-{attempt}.head-{attempt}.json").read_text(encoding="utf-8")
    )
    return {
        row["benchmark"]: row["label"]
        for row in comparison["benchmarks"]
        if row["verdict"] == "slower"
    }


def compare(base: Path, head: Path, output: Path, perf: Perf = performance_command) -> list[str]:
    """Returns the benchmarks that were slower in every attempt, and writes report.md."""
    output.mkdir(parents=True, exist_ok=True)
    slower: dict[str, str] = {}
    for attempt in range(1, ATTEMPTS + 1):
        found = compare_once(base, head, output, attempt, perf)
        slower = found if attempt == 1 else {k: v for k, v in slower.items() if k in found}
        if not slower:
            break
    if slower:
        verdict = [f"Slower in {ATTEMPTS} of {ATTEMPTS} comparisons:", ""]
        verdict += [f"- {label}" for label in slower.values()]
    else:
        verdict = ["No benchmark got slower."]
        if attempt > 1:
            verdict[0] += " The first comparison found a slower one, but the second did not."
    table = (output / f"comparison-{attempt}.md").read_text(encoding="utf-8")
    (output / "report.md").write_text("\n".join([*verdict, "", table]), encoding="utf-8")
    return list(slower)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", type=Path, required=True)
    parser.add_argument("--head", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    slower = compare(args.base.resolve(), args.head.resolve(), output)
    report = (output / "report.md").read_text(encoding="utf-8")
    for variable, text in (
        ("GITHUB_STEP_SUMMARY", report),
        ("GITHUB_OUTPUT", f"slower={'true' if slower else 'false'}\n"),
    ):
        if path := os.environ.get(variable):
            with open(path, "a", encoding="utf-8") as handle:
                handle.write(text)
    print(report, flush=True)
    return 1 if slower else 0


if __name__ == "__main__":
    raise SystemExit(main())
