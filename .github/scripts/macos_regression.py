#!/usr/bin/env python3
"""Time interleaved macOS Workspace switches and capture base-vs-branch screenshots."""

from __future__ import annotations

import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

DEFAULT_SWITCHES = 30
DEFAULT_BLOCK_SIZE = 3
MAX_SLOWER_PCT = 25.0
MAX_SLOWER_MS = 25.0


@dataclass(frozen=True)
class TimingResult:
    base_samples_ms: list[float]
    branch_samples_ms: list[float]
    base_median_ms: float
    branch_median_ms: float
    delta_ms: float
    delta_pct: float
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
    regressed = delta_ms > max_slower_ms and delta_pct > max_slower_pct
    return TimingResult(
        base_samples_ms=list(base_samples_ms),
        branch_samples_ms=list(branch_samples_ms),
        base_median_ms=base_med,
        branch_median_ms=branch_med,
        delta_ms=delta_ms,
        delta_pct=delta_pct,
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
            f"- Failure threshold: over +{MAX_SLOWER_PCT:.0f}% and over +{MAX_SLOWER_MS:.0f} ms slower",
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


def switch_workspace(binary: Path, home: Path, target: str) -> float:
    started = time.perf_counter()
    status = run_cli(binary, home, ["workspace-switch", target])
    elapsed_ms = (time.perf_counter() - started) * 1000.0
    if not any(ws.get("name") == target and ws.get("focused") is True for ws in status.get("workspaces", [])):
        raise RuntimeError(f"{binary} did not switch to Workspace {target}: {status}")
    return elapsed_ms


def capture_screenshot(path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["/usr/sbin/screencapture", "-x", "-t", "png", str(path)], check=True)


def run_comparison(
    base_bin: Path,
    branch_bin: Path,
    test_windows_bin: Path,
    output_dir: Path,
    switches: int = DEFAULT_SWITCHES,
    block_size: int = DEFAULT_BLOCK_SIZE,
) -> TimingResult:
    output_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="nm-", dir="/tmp") as tmp:
        tmp_path = Path(tmp)
        app_bin = build_test_app_bundle(tmp_path, test_windows_bin)
        homes = {
            "base": tmp_path / "b",
            "branch": tmp_path / "p",
        }
        binaries = {"base": base_bin, "branch": branch_bin}
        for home in homes.values():
            write_throwaway_config(home, bar_enabled=False)

        windows_proc = subprocess.Popen(
            [str(app_bin), "2"],
            stdin=subprocess.PIPE,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            text=True,
        )
        time.sleep(1.5)
        try:
            samples: dict[str, list[float]] = {"base": [], "branch": []}
            for side, count in interleaved_schedule(switches, block_size):
                binary = binaries[side]
                home = homes[side]
                proc = start_nimble(binary, home)
                try:
                    switch_workspace(binary, home, "2")
                    switch_workspace(binary, home, "1")
                    target = "2"
                    for _ in range(count):
                        samples[side].append(switch_workspace(binary, home, target))
                        target = "1" if target == "2" else "2"
                finally:
                    stop_nimble(proc, binary, home)

            compare_dir = output_dir / "compare"
            for side in ("base", "branch"):
                shot_home = tmp_path / f"s-{side[0]}"
                write_throwaway_config(shot_home, bar_enabled=True)
                proc = start_nimble(binaries[side], shot_home)
                try:
                    time.sleep(1.0)
                    capture_screenshot(compare_dir / side / "bar-and-highlight.png")
                finally:
                    stop_nimble(proc, binaries[side], shot_home)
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

    result = run_comparison(
        base_bin=args.base_bin,
        branch_bin=args.branch_bin,
        test_windows_bin=args.test_windows,
        output_dir=args.output,
        switches=args.switches,
        block_size=args.block_size,
    )
    return 1 if result.regressed else 0


if __name__ == "__main__":
    raise SystemExit(main())
