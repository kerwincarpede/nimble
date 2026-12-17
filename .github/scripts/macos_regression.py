#!/usr/bin/env python3
"""Time interleaved macOS Workspace switches with two real windows."""

from __future__ import annotations

import argparse
import bisect
import itertools
import json
import math
import os
import select
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

DEFAULT_SWITCHES = 90
DEFAULT_BLOCK_SIZE = 9
MAX_SLOWER_PCT = 25.0
MAX_SLOWER_MS = 25.0
# Switch times on a hosted runner spread from 30 ms to 800 ms, so two medians
# of one build often differ by more than the limits above.
MAX_P_VALUE = 0.01


@dataclass(frozen=True)
class TimingResult:
    base_samples_ms: list[float]
    branch_samples_ms: list[float]
    base_median_ms: float
    branch_median_ms: float
    delta_ms: float
    delta_pct: float
    p_value: float
    regressed: bool


def interleaved_schedule(total_switches: int = DEFAULT_SWITCHES, block_size: int = DEFAULT_BLOCK_SIZE) -> list[tuple[str, int]]:
    if total_switches <= 0:
        raise ValueError("total_switches must be positive")
    if block_size <= 0:
        raise ValueError("block_size must be positive")
    remaining = {"base": total_switches, "branch": total_switches}
    schedule: list[tuple[str, int]] = []
    sides = ("base", "branch")
    turn = 0
    while remaining["base"] > 0 or remaining["branch"] > 0:
        side = sides[turn % 2]
        turn += 1
        if remaining[side] <= 0:
            continue
        count = min(block_size, remaining[side])
        schedule.append((side, count))
        remaining[side] -= count
    return schedule


def chance_of_slower(base: list[float], branch: list[float]) -> float:
    """How likely noise alone makes branch look this much slower (a one-sided Mann-Whitney U test)."""
    ordered = sorted([*base, *branch])
    ranks: dict[float, float] = {}
    ties = 0
    for value, group in itertools.groupby(ordered):
        size = len(list(group))
        ranks[value] = bisect.bisect_left(ordered, value) + (size + 1) / 2
        ties += size**3 - size
    total = len(ordered)
    pairs = len(base) * len(branch)
    variance = pairs / 12 * (total + 1 - ties / (total * (total - 1)))
    if variance <= 0:
        return 1.0
    wins = sum(ranks[value] for value in branch) - len(branch) * (len(branch) + 1) / 2
    return 1.0 - statistics.NormalDist(pairs / 2, math.sqrt(variance)).cdf(wins)


def evaluate_timing(
    base_samples_ms: list[float],
    branch_samples_ms: list[float],
    max_slower_pct: float = MAX_SLOWER_PCT,
    max_slower_ms: float = MAX_SLOWER_MS,
) -> TimingResult:
    if not base_samples_ms or not branch_samples_ms:
        raise ValueError("Both base and branch timing samples are required")
    base_med = float(statistics.median(base_samples_ms))
    branch_med = float(statistics.median(branch_samples_ms))
    delta_ms = branch_med - base_med
    delta_pct = (delta_ms / base_med * 100.0) if base_med > 0.0 else 0.0
    p_value = chance_of_slower(base_samples_ms, branch_samples_ms)
    regressed = delta_ms > max_slower_ms and delta_pct > max_slower_pct and p_value < MAX_P_VALUE
    return TimingResult(
        base_samples_ms=list(base_samples_ms),
        branch_samples_ms=list(branch_samples_ms),
        base_median_ms=base_med,
        branch_median_ms=branch_med,
        delta_ms=delta_ms,
        delta_pct=delta_pct,
        p_value=p_value,
        regressed=regressed,
    )


def render_timing_markdown(result: TimingResult) -> str:
    verdict = "FAIL (regression)" if result.regressed else "PASS"
    return "\n".join(
        [
            f"# macOS Workspace switch timing: {verdict}",
            "",
            f"- Switches per build: {len(result.base_samples_ms)} (interleaved)",
            f"- Base median: **{result.base_median_ms:.1f} ms**",
            f"- Branch median: **{result.branch_median_ms:.1f} ms**",
            f"- Difference: **{result.delta_ms:+.1f} ms** ({result.delta_pct:+.1f}%)",
            f"- Chance that noise explains it: **{result.p_value:.1%}**",
            f"- Failure threshold: over +{MAX_SLOWER_PCT:.0f}% and over +{MAX_SLOWER_MS:.0f} ms slower, "
            f"with a chance under {MAX_P_VALUE:.0%}",
            "",
        ]
    )


def build_test_app_bundle(root: Path, test_windows_bin: Path) -> Path:
    bundle = root / "TestWindowsBench.app"
    macos_dir = bundle / "Contents" / "MacOS"
    macos_dir.mkdir(parents=True, exist_ok=True)
    plist = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" '
        '"http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n'
        "<plist version=\"1.0\"><dict>\n"
        "<key>CFBundleExecutable</key><string>test-windows</string>\n"
        "<key>CFBundleIdentifier</key><string>com.kerwincarpede.nimble.test-windows</string>\n"
        "<key>CFBundleName</key><string>TestWindowsBench</string>\n"
        "<key>CFBundlePackageType</key><string>APPL</string>\n"
        "<key>NSHighResolutionCapable</key><true/>\n"
        "</dict></plist>\n"
    )
    (bundle / "Contents" / "Info.plist").write_text(plist, encoding="utf-8")
    target = macos_dir / "test-windows"
    shutil.copy2(test_windows_bin, target)
    return target


def write_throwaway_config(home: Path, bar_enabled: bool) -> None:
    config = home / ".config" / "nimble"
    config.mkdir(parents=True, exist_ok=True)
    bar_section = "[bar]\nenabled = true\n" if bar_enabled else "[bar]\nenabled = false\n"
    (config / "settings.toml").write_text(
        f'version = 1\n\n{bar_section}\n[highlight]\nenabled = true\ncolor = "#ff0000"\nwidth = 8\nplacement = "outside"\n',
        encoding="utf-8",
    )
    (config / "tiling.toml").write_text(
        'version = 1\ninner = 8\nouter = 8\nlayout = "tiles"\nzoneLayout = "halves"\n\n'
        '[workspaces]\noverlay = ""\n\n'
        '[[workspaces.named]]\nname = "1"\n\n'
        '[[workspaces.named]]\nname = "2"\n',
        encoding="utf-8",
    )


def run_cli(binary: Path, home: Path, args: list[str], timeout: float = 15.0) -> dict:
    env = {**os.environ, "HOME": str(home), "USERPROFILE": str(home)}
    result = subprocess.run(
        [str(binary), *args],
        env=env,
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )
    if result.returncode != 0:
        raise RuntimeError(
            f"{binary} {' '.join(args)} failed ({result.returncode}): {result.stderr.strip()} {result.stdout.strip()}"
        )
    text = result.stdout.strip()
    return json.loads(text) if text else {}


def start_nimble(binary: Path, home: Path) -> subprocess.Popen[str]:
    env = {**os.environ, "HOME": str(home), "USERPROFILE": str(home)}
    proc = subprocess.Popen([str(binary)], env=env, stdout=subprocess.DEVNULL, text=True)
    try:
        deadline = time.monotonic() + 20.0
        last_error = None
        while time.monotonic() < deadline:
            if proc.poll() is not None:
                raise RuntimeError(f"Nimble exited early with code {proc.returncode}")
            try:
                status = run_cli(binary, home, ["status"], timeout=2.0)
                if status.get("host") == "running":
                    break
            except (RuntimeError, subprocess.TimeoutExpired) as error:
                last_error = error
            time.sleep(0.1)
        else:
            raise RuntimeError(f"Timed out waiting for {binary} to answer status") from last_error

        enabled = run_cli(binary, home, ["enable"])
        if enabled.get("ownership") != "manager":
            raise RuntimeError(f"Nimble did not enter manager mode: {enabled}")

        deadline = time.monotonic() + 15.0
        while time.monotonic() < deadline:
            status = run_cli(binary, home, ["status"])
            if status.get("workspaceMode") == "isolated":
                return proc
            time.sleep(0.1)
        raise RuntimeError("Timed out waiting for Workspace isolation")
    except BaseException:
        stop_nimble(proc, binary, home)
        raise


def stop_nimble(proc: subprocess.Popen[str], binary: Path, home: Path) -> None:
    try:
        run_cli(binary, home, ["disable"], timeout=5.0)
    except Exception:
        pass
    proc.terminate()
    try:
        proc.wait(timeout=10.0)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait(timeout=5.0)


def fixture_windows(visible: bool, observer: subprocess.Popen[str]) -> bool:
    observer.stdin.write("frames\n")
    observer.stdin.flush()
    if not select.select([observer.stdout], [], [], 30.0)[0]:
        raise RuntimeError("The native window observer did not answer.")
    line = observer.stdout.readline()
    if not line:
        raise RuntimeError("The native window observer exited.")
    return fixture_frames_match(json.loads(line), visible)


def fixture_frames_match(state: dict, visible: bool) -> bool:
    if len(state["windows"]) != 2:
        return False
    dx, dy, wide, high = state["display"]
    for window in state["windows"]:
        if window is None:
            return False
        x, y, width, height = window
        if width < 1 or height < 1:
            return False
        if visible:
            if not (dx <= x and dy <= y and x + width <= dx + wide and y + height <= dy + high):
                return False
        else:
            overlap_width = max(0, min(x + width, dx + wide) - max(x, dx))
            overlap_height = max(0, min(y + height, dy + high) - max(y, dy))
            if overlap_width and overlap_height and not (
                overlap_width <= 64 and overlap_height <= high // 4
                and overlap_width * overlap_height <= 64 * 64
            ):
                return False
    return True


def wait_fixture_windows(visible: bool, observer: subprocess.Popen[str]) -> None:
    deadline = time.monotonic() + 8.0
    while time.monotonic() < deadline:
        if fixture_windows(visible, observer):
            return
        time.sleep(0.025)
    condition = "visible" if visible else "parked"
    raise RuntimeError(f"The two fixture windows were not {condition} after switching.")


def switch_workspace(binary: Path, home: Path, target: str, observer: subprocess.Popen[str]) -> float:
    started = time.perf_counter()
    status = run_cli(binary, home, ["workspace-switch", target])
    if not any(ws.get("name") == target and ws.get("focused") is True for ws in status.get("workspaces", [])):
        raise RuntimeError(f"{binary} did not switch to Workspace {target}: {status}")
    wait_fixture_windows(target == "1", observer)
    return (time.perf_counter() - started) * 1000.0


def run_comparison(
    base_bin: Path,
    branch_bin: Path,
    test_windows_bin: Path,
    output_dir: Path,
    observer: subprocess.Popen[str],
    switches: int = DEFAULT_SWITCHES,
    block_size: int = DEFAULT_BLOCK_SIZE,
) -> TimingResult:
    output_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="nm-", dir="/tmp") as tmp:
        tmp_path = Path(tmp)
        app_bin = build_test_app_bundle(tmp_path, test_windows_bin)
        binaries = {"base": base_bin, "branch": branch_bin}

        windows_proc = subprocess.Popen(
            [str(app_bin), "2"],
            stdin=subprocess.PIPE,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            text=True,
        )
        try:
            wait_fixture_windows(True, observer)
            samples: dict[str, list[float]] = {"base": [], "branch": []}
            for index, (side, count) in enumerate(interleaved_schedule(switches, block_size)):
                binary = binaries[side]
                home = tmp_path / f"h{index}"
                write_throwaway_config(home, bar_enabled=False)
                proc = start_nimble(binary, home)
                try:
                    deadline = time.monotonic() + 8.0
                    while True:
                        status = run_cli(binary, home, ["status"])
                        if status.get("tiledWindows") == 2:
                            break
                        if status.get("tiledWindows", 0) > 2 or time.monotonic() >= deadline:
                            raise RuntimeError(f"Expected exactly two managed fixture windows for {side}: {status}")
                        time.sleep(0.05)
                    switch_workspace(binary, home, "2", observer)
                    switch_workspace(binary, home, "1", observer)
                    target = "2"
                    for _ in range(count):
                        samples[side].append(switch_workspace(binary, home, target, observer))
                        target = "1" if target == "2" else "2"
                finally:
                    stop_nimble(proc, binary, home)

            return report_timing(samples, output_dir)
        finally:
            if windows_proc.stdin:
                try:
                    windows_proc.stdin.write("quit\n")
                    windows_proc.stdin.flush()
                    windows_proc.stdin.close()
                except Exception:
                    pass
            try:
                windows_proc.wait(timeout=5.0)
            except subprocess.TimeoutExpired:
                windows_proc.kill()
                windows_proc.wait(timeout=5.0)


def report_timing(samples: dict[str, list[float]], output_dir: Path) -> TimingResult:
    result = evaluate_timing(samples["base"], samples["branch"])
    report = render_timing_markdown(result)
    (output_dir / "timing.md").write_text(report, encoding="utf-8")
    (output_dir / "timing.json").write_text(
        json.dumps(
            {
                "baseMedianMs": result.base_median_ms,
                "branchMedianMs": result.branch_median_ms,
                "deltaMs": result.delta_ms,
                "deltaPct": result.delta_pct,
                "pValue": result.p_value,
                "regressed": result.regressed,
                "baseSamplesMs": result.base_samples_ms,
                "branchSamplesMs": result.branch_samples_ms,
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    summary_file = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary_file:
        with open(summary_file, "a", encoding="utf-8") as handle:
            handle.write("\n" + report + "\n")
    print(report, flush=True)
    return result


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base-bin", type=Path, required=True)
    parser.add_argument("--branch-bin", type=Path, required=True)
    parser.add_argument("--test-windows", type=Path, required=True)
    parser.add_argument("--output", type=Path, default=Path(".playwright-mcp/desktop-tests"))
    parser.add_argument("--switches", type=int, default=DEFAULT_SWITCHES)
    parser.add_argument("--block-size", type=int, default=DEFAULT_BLOCK_SIZE)
    args = parser.parse_args(argv)

    hosted = os.environ.get("GITHUB_ACTIONS") == "true" and os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted"
    if sys.platform != "darwin" or not (hosted or os.environ.get("NIMBLE_MACOS_DESKTOP_VM") == "1"):
        parser.error("Run the comparison on a GitHub-hosted macOS runner or in an isolated macOS VM.")

    manifest = Path(__file__).resolve().parents[2] / "src/nimble/src-tauri/Cargo.toml"
    observer = subprocess.Popen(
        ["cargo", "test", "--manifest-path", str(manifest), "--features", "desktop-tests", "--test", "desktop", "--", "--observe-windows"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
    )
    try:
        result = run_comparison(
            base_bin=args.base_bin,
            branch_bin=args.branch_bin,
            test_windows_bin=args.test_windows,
            output_dir=args.output,
            observer=observer,
            switches=args.switches,
            block_size=args.block_size,
        )
    finally:
        observer.stdin.close()
        try:
            observer.wait(timeout=8.0)
        except subprocess.TimeoutExpired:
            observer.kill()
            observer.wait(timeout=5.0)
        observer.stdout.close()
    return 1 if result.regressed else 0


if __name__ == "__main__":
    raise SystemExit(main())
