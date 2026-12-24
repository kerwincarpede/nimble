/// <reference types="node" />

import { spawnSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, it, vi } from "vitest";

type Measurement = { benchmark: string; medianMs: number; noiseMs: number };

it("reads benchmark report medians and variation in milliseconds", async () => {
  const { criterionMeasurements, vitestMeasurements } = await vi.importActual<{
    criterionMeasurements: (directory: string) => Measurement[];
    vitestMeasurements: (path: string) => Measurement[];
  }>("../../scripts/agent-check-perf.mjs");
  const root = mkdtempSync(join(tmpdir(), "nimble-perf-reports-"));
  try {
    const criterion = join(root, "criterion");
    const run = join(criterion, "tiling", "50", "new");
    mkdirSync(run, { recursive: true });
    writeFileSync(join(run, "benchmark.json"), JSON.stringify({ full_id: "tiling/50" }));
    writeFileSync(join(run, "estimates.json"), JSON.stringify({
      mean: { point_estimate: 14_000_000 },
      median: {
        point_estimate: 12_500_000,
        confidence_interval: { lower_bound: 11_250_000, upper_bound: 13_000_000 },
      },
    }));
    const vitest = join(root, "vitest.json");
    writeFileSync(vitest, JSON.stringify({
      testResults: [{
        assertionResults: [{
          benchmarks: [{
            tasks: [{ name: "bar/200", latency: { p50: 1.5, mean: 2, mad: 0.125 } }],
          }],
        }],
      }],
    }));

    expect(criterionMeasurements(criterion)).toEqual([
      { benchmark: "rust/tiling/50", medianMs: 12.5, noiseMs: 1.25 },
    ]);
    expect(vitestMeasurements(vitest)).toEqual([
      { benchmark: "frontend/bar/200", medianMs: 1.5, noiseMs: 0.125 },
    ]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

type Perf = {
  combineRounds: (rounds: Measurement[][]) => (Measurement & { roundsMs?: number[] })[];
  compareBenchmark: (name: string, before: object | undefined, after: object | undefined, threshold?: number) => { verdict: string };
  criterionProgress: (options?: { results: boolean }) => (line: string) => string | null;
  formatTime: (ms: number | null) => string;
  parsePerfArgs: (args: string[]) => Record<string, unknown>;
  platformKey: (system: string, processor: string) => string;
};

const perf = () => vi.importActual<Perf>("../../scripts/agent-check-perf.mjs");

const machine = { platform: "macos-arm64", cpu: "Apple M5 Pro", cores: 12 };

function snapshot(name: string, benchmarks: Measurement[], extra: object = {}) {
  return JSON.stringify({
    schema: 2, name, createdAt: "2026-12-10T04:00:00.000Z", partial: false,
    source: { commit: "abc1234", dirty: false }, machine, benchmarks, ...extra,
  });
}

function sandbox() {
  const app = mkdtempSync(join(tmpdir(), "nimble-perf-compare-"));
  const scripts = join(app, "scripts");
  const output = join(app, ".agent-check");
  mkdirSync(scripts);
  mkdirSync(output);
  for (const file of ["agent-check.mjs", "agent-check-perf.mjs"]) {
    copyFileSync(join(dirname(fileURLToPath(import.meta.url)), "../../scripts", file), join(scripts, file));
  }
  const cli = (...args: string[]) => spawnSync(process.execPath, ["scripts/agent-check.mjs", "perf", ...args], {
    cwd: app, encoding: "utf8", env: { ...process.env, NO_COLOR: "1" },
  });
  return { app, output, cli };
}

it("compares saved runs through the CLI, grouped by area, and writes a Markdown report", () => {
  const { app, output, cli } = sandbox();
  try {
    writeFileSync(join(output, "snapshot-before.json"), snapshot("before", [
      { benchmark: "rust/tiling-step/50", medianMs: 0.1, noiseMs: 0.0001 },
      { benchmark: "rust/focus-move/50", medianMs: 0.002, noiseMs: 0.00001 },
      { benchmark: "rust/scrolling-focus-move/50", medianMs: 0.004, noiseMs: 0.00001 },
      { benchmark: "frontend/bar/200", medianMs: 50, noiseMs: 0.75 },
      { benchmark: "frontend/highlight/follow-focus", medianMs: 1, noiseMs: 0.5 },
      { benchmark: "rust/config-load", medianMs: 0.07, noiseMs: 0.001 },
    ]));
    writeFileSync(join(output, "snapshot-after.json"), snapshot("after", [
      { benchmark: "rust/tiling-step/50", medianMs: 0.125, noiseMs: 0.0001 },
      { benchmark: "rust/focus-move/50", medianMs: 0.001, noiseMs: 0.00001 },
      { benchmark: "rust/scrolling-focus-move/50", medianMs: 0.004, noiseMs: 0.00001 },
      { benchmark: "frontend/bar/200", medianMs: 49, noiseMs: 0.5 },
      { benchmark: "frontend/highlight/follow-focus", medianMs: 1.3, noiseMs: 0.5 },
      { benchmark: "frontend/desktop-map/200", medianMs: 2, noiseMs: 0.1 },
    ]));

    const result = cli("compare", "before", "after");
    expect(result.status).toBe(0);
    const table = result.stdout.split(/\r?\n/);
    const row = (label: string) => table.find((line) => line.trimStart().startsWith(label))?.trim().split(/\s{2,}/);
    expect(table.filter((line) => /^[A-Z]/.test(line) && !line.includes("  ") && !line.startsWith("Saved"))).toEqual([
      "Window management", "Focus highlight", "Workspace bar", "Desktop map", "Configuration",
    ]);
    expect(row("Tile 50 windows")).toEqual(["Tile 50 windows", "100 µs", "125 µs", "+25.0%", "▲ slower"]);
    expect(row("Move focus right and back, 50 windows")).toEqual(["Move focus right and back, 50 windows", "2.00 µs", "1.00 µs", "-50.0%", "▼ faster"]);
    expect(row("Scroll focus right and back, 50 windows")).toEqual(["Scroll focus right and back, 50 windows", "4.00 µs", "4.00 µs", "0.0%", "≈ same"]);
    expect(row("Open the bar, 200 windows")).toEqual(["Open the bar, 200 windows", "50.0 ms", "49.0 ms", "-2.0%", "≈ same"]);
    expect(row("Follow 12 focus changes")).toEqual(["Follow 12 focus changes", "1.00 ms", "1.30 ms", "+30.0%", "≈ same"]);
    expect(row("Draw the map, 200 windows")).toEqual(["Draw the map, 200 windows", "—", "2.00 ms", "—", "+ new"]);
    expect(row("Load the configuration")).toEqual(["Load the configuration", "70.0 µs", "—", "—", "− removed"]);
    expect(result.stdout).toContain("✖ A benchmark is slower: 1 slower, 1 faster, 3 the same, 1 new, 1 removed");
    expect(result.stdout).not.toContain("different machines");

    const report = readFileSync(join(output, "report.md"), "utf8");
    expect(report).toBe(readFileSync(join(output, "compare-before.after.md"), "utf8"));
    expect(report).toContain("| Window management | Tile 50 windows<br><sub>`rust/tiling-step/50`</sub> | 100 µs | 125 µs | +25.0% | **▲ slower** |");
    expect(report).toContain("**1 slower, 1 faster, 3 the same.**");
    const json = JSON.parse(readFileSync(join(output, "compare-before.after.json"), "utf8"));
    expect(json.summary).toEqual({ slower: 1, faster: 1, same: 3, new: 1, removed: 1 });
    expect(json.benchmarks[0]).toEqual({
      benchmark: "rust/tiling-step/50", area: "Window management", label: "Tile 50 windows",
      beforeMs: 0.1, afterMs: 0.125, changePercent: expect.closeTo(25), beyondNoise: true, verdict: "slower",
    });

    expect(cli("compare", "before", "after", "--fail").status).toBe(1);
    expect(cli("compare", "before", "after", "--fail", "--threshold", "30").status).toBe(0);
    expect(cli("compare", "after", "before", "--fail").status).toBe(1);
  } finally {
    rmSync(app, { recursive: true, force: true });
  }
});

it("keeps the original --save and --compare flags and warns when runs come from different machines", () => {
  const { app, output, cli } = sandbox();
  try {
    const rows = [{ benchmark: "rust/tiling-step/50", medianMs: 0.1, noiseMs: 0.0001 }];
    writeFileSync(join(output, "snapshot-pre.json"), snapshot("pre", rows));
    writeFileSync(join(output, "snapshot-post.json"), snapshot("post", rows, { machine: { ...machine, cpu: "Intel Core i7" } }));
    const result = cli("--compare", "pre", "post", "--markdown");
    expect(result.status).toBe(0);
    expect(result.stdout).toContain("> The runs come from different machines");
    expect(result.stdout).toContain("| Window management | Tile 50 windows<br><sub>`rust/tiling-step/50`</sub> | 100 µs | 100 µs | 0.0% | ≈ same |");

    const missing = cli("compare", "pre", "baseline");
    expect(missing.status).toBe(1);
    expect(missing.stderr).toMatch(/There is no baseline for \S+ yet\. Record one with \.\/build\.sh perf baseline\./);
    expect(cli("compare", "pre").stderr).toContain("perf compare takes 2 names.");
    expect(cli("frobnicate").stderr).toContain('Unknown perf command "frobnicate".');
    for (const args of [["save", "../escape"], ["run", "--save", "../escape"]]) {
      const refused = cli(...args);
      expect(refused.stderr).toContain("Use a snapshot name of up to 64 letters");
      expect(refused.stdout).not.toContain("Running");
    }
  } finally {
    rmSync(app, { recursive: true, force: true });
  }
});

it("parses perf options and names platforms", async () => {
  const { parsePerfArgs, platformKey } = await perf();
  expect(parsePerfArgs([])).toMatchObject({ command: "run", names: [], threshold: 10, quick: false, only: null });
  expect(parsePerfArgs(["--save", "pre"])).toMatchObject({ command: "save", names: ["pre"] });
  expect(parsePerfArgs(["check", "--against", "before", "--only", "rust", "--quick", "--threshold", "5"]))
    .toMatchObject({ command: "check", against: "before", only: "rust", quick: true, threshold: 5 });
  expect(parsePerfArgs(["run", "--save", "after"])).toMatchObject({ command: "run", save: "after" });
  expect(() => parsePerfArgs(["run", "--threshold", "-1"])).toThrow("Use a threshold of zero or more percent.");
  expect(() => parsePerfArgs(["run", "--against"])).toThrow("--against needs a value.");
  expect(() => parsePerfArgs(["run", "--fast"])).toThrow("Unknown option --fast.");
  expect(parsePerfArgs(["run", "--rounds", "5"])).toMatchObject({ rounds: 5 });
  expect(() => parsePerfArgs(["run", "--rounds", "0"])).toThrow("Use from 1 to 20 rounds.");
  expect(() => parsePerfArgs(["run", "--rounds", "1.5"])).toThrow("Use from 1 to 20 rounds.");
  expect(platformKey("darwin", "arm64")).toBe("macos-arm64");
  expect(platformKey("win32", "x64")).toBe("windows-x64");
  expect(platformKey("linux", "x64")).toBe("linux-x64");
});

it("counts a change only beyond the measured noise and the threshold", async () => {
  const { compareBenchmark, formatTime } = await perf();
  const at = (medianMs: number, noiseMs = 0) => ({ medianMs, noiseMs });
  expect(compareBenchmark("rust/x", at(100, 1), at(115, 1)).verdict).toBe("slower");
  expect(compareBenchmark("rust/x", at(100, 10), at(115, 10)).verdict).toBe("same");
  expect(compareBenchmark("rust/x", at(100), at(105)).verdict).toBe("same");
  expect(compareBenchmark("rust/x", at(100), at(105), 5).verdict).toBe("slower");
  expect(compareBenchmark("rust/x", at(100), at(80)).verdict).toBe("faster");
  expect(compareBenchmark("rust/x", undefined, at(1)).verdict).toBe("new");
  expect(compareBenchmark("rust/x", at(1), undefined).verdict).toBe("removed");
  expect([0.0000004, 0.00042, 0.0254, 1.5, 152, 2500, null].map(formatTime))
    .toEqual(["0.40 ns", "420 ns", "25.4 µs", "1.50 ms", "152 ms", "2.50 s", "—"]);
});

it("shows one line per Criterion result while the benchmarks run", async () => {
  const { criterionProgress } = await perf();
  const pick = criterionProgress();
  const shown = [
    "   Compiling serde v1.0.0",
    "   Compiling nimble v0.1.0 (/src)",
    "   Compiling nimble v0.1.0 (/src)",
    "Benchmarking tiling-step/50: Warming up for 3.0000 s",
    "tiling-step/50          time:   [5.7417 µs 5.7540 µs 5.7672 µs]",
    "Found 5 outliers among 100 measurements (5.00%)",
    "workspace-switch/50",
    "                        time:   [38.222 µs 38.305 µs 38.395 µs]",
    "config-load             time:   [68.046 µs 1.2345 ms 68.405 µs]",
    "error[E0425]: cannot find value `x` in this scope",
  ].map(pick).filter(Boolean);
  expect(shown).toEqual([
    "  Building the optimised benchmarks (the first build takes a few minutes)",
    `  ✓ ${"Tile 50 windows".padEnd(46)} 5.75 µs`,
    `  ✓ ${"Switch Workspace and back, 50 windows each".padEnd(46)} 38.3 µs`,
    `  ✓ ${"Load the configuration".padEnd(46)} 1.23 ms`,
    "error[E0425]: cannot find value `x` in this scope",
  ]);
});

it("keeps the middle of several rounds and widens the noise to cover the spread between them", async () => {
  const { combineRounds } = await perf();
  const round = (tiling: number, bar: number) => [
    { benchmark: "rust/tiling-step/50", medianMs: tiling, noiseMs: 0.1 },
    { benchmark: "frontend/bar/200", medianMs: bar, noiseMs: 0.5 },
  ];
  expect(combineRounds([round(10, 2), round(12, 2.1), round(11, 2.05)])).toEqual([
    { benchmark: "rust/tiling-step/50", medianMs: 11, noiseMs: 1, roundsMs: [10, 12, 11] },
    { benchmark: "frontend/bar/200", medianMs: 2.05, noiseMs: 0.5, roundsMs: [2, 2.1, 2.05] },
  ]);
  expect(combineRounds([round(10, 2)])).toEqual(round(10, 2));
  expect(combineRounds([round(10, 2), round(14, 2)])[0]).toMatchObject({ medianMs: 12, noiseMs: 2 });
});

it("shows only the build and errors from Criterion when rounds report the results", async () => {
  const { criterionProgress } = await perf();
  const pick = criterionProgress({ results: false });
  expect([
    "   Compiling nimble v0.1.0 (/src)",
    "tiling-step/50          time:   [5.7417 µs 5.7540 µs 5.7672 µs]",
    "error: could not compile `nimble`",
  ].map(pick).filter(Boolean)).toEqual([
    "  Building the optimised benchmarks (the first build takes a few minutes)",
    "error: could not compile `nimble`",
  ]);
});

const scriptsFolder = join(dirname(fileURLToPath(import.meta.url)), "../../scripts");

/** A repository with two worktrees, whose stand-in cargo and Vitest count their runs. */
function worktrees() {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "nimble-perf-shared-")));
  const [first, second, bin, cache] = ["first", "second", "bin", "cache"].map((name) => join(root, name));
  const counter = join(root, "runs");
  const git = (cwd: string, ...args: string[]) => {
    const result = spawnSync("git", ["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", ...args], { cwd, encoding: "utf8" });
    expect(result.stderr + result.status).toMatch(/0$/);
  };
  const scripts = join(first, "src/nimble/scripts");
  const vitest = join(first, "src/nimble/node_modules/vitest");
  for (const folder of [scripts, vitest, bin]) mkdirSync(folder, { recursive: true });
  for (const file of ["agent-check.mjs", "agent-check-perf.mjs"]) copyFileSync(join(scriptsFolder, file), join(scripts, file));
  writeFileSync(join(first, ".gitignore"), ".agent-check/\n");
  writeFileSync(join(vitest, "package.json"), "{}");
  writeFileSync(join(vitest, "vitest.mjs"), `
    import { appendFileSync, writeFileSync } from "node:fs";
    appendFileSync(${JSON.stringify(counter)}, "vitest\\n");
    const output = process.argv.find((arg) => arg.startsWith("--outputFile=")).slice("--outputFile=".length);
    const tasks = [{ name: "bar/200", latency: { p50: 1.5, mad: 0.1 } }];
    writeFileSync(output, JSON.stringify({ testResults: [{ assertionResults: [{ benchmarks: [{ tasks }] }] }] }));
  `);
  writeFileSync(join(bin, "cargo"), `#!${process.execPath}
    const { appendFileSync, mkdirSync, writeFileSync } = require("node:fs");
    appendFileSync(${JSON.stringify(counter)}, "cargo\\n");
    const run = process.env.CRITERION_HOME + "/tiling-step/50/new";
    mkdirSync(run, { recursive: true });
    writeFileSync(run + "/benchmark.json", JSON.stringify({ full_id: "tiling-step/50" }));
    writeFileSync(run + "/estimates.json", JSON.stringify({ median: { point_estimate: 5000, confidence_interval: { lower_bound: 4990, upper_bound: 5010 } } }));
  `);
  writeFileSync(join(bin, "rustc"), "#!/bin/sh\necho rustc ${TEST_RUSTC:-1.0.0}\n");
  for (const program of ["cargo", "rustc"]) chmodSync(join(bin, program), 0o755);
  git(first, "init", "--quiet");
  git(first, "add", "--all");
  git(first, "commit", "--quiet", "--message", "first");
  git(first, "worktree", "add", "--quiet", "--detach", second);
  const save = (worktree: string, args: string[] = [], env: NodeJS.ProcessEnv = {}) => {
    const before = runs();
    const result = spawnSync(process.execPath, ["scripts/agent-check.mjs", "perf", "save", "before", ...args], {
      cwd: join(worktree, "src/nimble"), encoding: "utf8",
      env: { ...process.env, NO_COLOR: "1", NIMBLE_PERF_CACHE: cache, PATH: `${bin}${delimiter}${process.env.PATH}`, ...env },
    });
    expect(result.stderr).toBe("");
    return { measured: runs() - before, output: result.stdout };
  };
  const runs = () => existsSync(counter) ? readFileSync(counter, "utf8").split("\n").length - 1 : 0;
  const saved = (worktree: string) => JSON.parse(readFileSync(join(worktree, "src/nimble/.agent-check/snapshot-before.json"), "utf8"));
  return { root, first, second, git, save, saved };
}

const FULL_RUN = 6;
// Each save starts a dozen processes.
const PROCESSES = { timeout: 60_000 };

it.skipIf(process.platform === "win32")("reuses a full run of a clean commit in another worktree, and says so", PROCESSES, () => {
  const { root, first, second, save, saved } = worktrees();
  try {
    expect(save(first).measured).toBe(FULL_RUN);

    const reused = save(second);
    expect(reused.measured).toBe(0);
    expect(reused.output).toMatch(/Reusing the run from .+: commit [0-9a-f]{10}, 3 rounds, on this machine\./);
    expect(reused.output).toContain("Add --fresh to measure again.");
    expect(saved(second)).toMatchObject({ reused: true, createdAt: saved(first).createdAt, benchmarks: saved(first).benchmarks });

    const fresh = save(second, ["--fresh"]);
    expect(fresh.measured).toBe(FULL_RUN);
    expect(fresh.output).not.toContain("Reusing");
    expect(saved(second)).not.toHaveProperty("reused");
    expect(save(first).measured).toBe(0);
    expect(saved(first).createdAt).toBe(saved(second).createdAt);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

it.skipIf(process.platform === "win32")("measures again when the commit, tools or settings differ, and never shares changed or partial runs", PROCESSES, () => {
  const { root, first, second, git, save } = worktrees();
  try {
    expect(save(first, ["--only", "rust"]).measured).toBe(3);
    writeFileSync(join(first, "untracked.txt"), "");
    expect(save(first).measured).toBe(FULL_RUN);
    rmSync(join(first, "untracked.txt"));
    writeFileSync(join(first, ".gitignore"), ".agent-check/\n*.log\n");
    expect(save(first).measured).toBe(FULL_RUN);

    expect(save(second).measured).toBe(FULL_RUN);
    expect(save(second).measured).toBe(0);
    expect(save(first).measured).toBe(FULL_RUN);
    expect(save(second, ["--only", "rust"]).measured).toBe(3);
    expect(save(second, ["--quick"]).measured).toBe(2);
    expect(save(second, [], { RUSTFLAGS: "-C target-cpu=native" }).measured).toBe(FULL_RUN);
    expect(save(second, [], { TEST_RUSTC: "2.0.0" }).measured).toBe(FULL_RUN);
    expect(save(second, [], { NIMBLE_PERF_CACHE: "off" }).measured).toBe(FULL_RUN);

    git(first, "commit", "--quiet", "--all", "--message", "second");
    expect(save(first).measured).toBe(FULL_RUN);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

it("marks a reused run in a comparison", () => {
  const { app, output, cli } = sandbox();
  try {
    const rows = [{ benchmark: "rust/tiling-step/50", medianMs: 0.1, noiseMs: 0.0001 }];
    writeFileSync(join(output, "snapshot-before.json"), snapshot("before", rows, { reused: true }));
    writeFileSync(join(output, "snapshot-after.json"), snapshot("after", rows));
    expect(cli("compare", "before", "after").stdout).toMatch(/⚠ Before is a reused run, measured on .+\. Save it again with --fresh/);
    const markdown = cli("compare", "before", "after", "--markdown").stdout;
    expect(markdown).toContain("> Before is a reused run, measured on ");
    expect(markdown).not.toContain("Now is a reused run");
  } finally {
    rmSync(app, { recursive: true, force: true });
  }
});
