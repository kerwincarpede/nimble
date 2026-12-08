/// <reference types="node" />

import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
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

it("compares saved runs through the CLI and reports a slowdown beyond measured noise", () => {
  const app = mkdtempSync(join(tmpdir(), "nimble-perf-compare-"));
  try {
    const scripts = join(app, "scripts");
    const output = join(app, ".agent-check");
    mkdirSync(scripts);
    mkdirSync(output);
    for (const file of ["agent-check.mjs", "agent-check-perf.mjs"]) {
      copyFileSync(join(dirname(fileURLToPath(import.meta.url)), "../../scripts", file), join(scripts, file));
    }
    writeFileSync(join(output, "snapshot-before.json"), JSON.stringify({
      name: "before",
      benchmarks: [
        { benchmark: "rust/tiling/50", medianMs: 100, noiseMs: 0.1 },
        { benchmark: "frontend/bar/200", medianMs: 50, noiseMs: 0.75 },
      ],
    }));
    writeFileSync(join(output, "snapshot-after.json"), JSON.stringify({
      name: "after",
      benchmarks: [
        { benchmark: "rust/tiling/50", medianMs: 104, noiseMs: 0.1 },
        { benchmark: "frontend/bar/200", medianMs: 49, noiseMs: 0.5 },
      ],
    }));

    const markdown = execFileSync(process.execPath, ["scripts/agent-check.mjs", "perf", "--compare", "before", "after"], {
      cwd: app, encoding: "utf8",
    });
    expect(markdown.split(/\r?\n/).filter((line) => line.startsWith("| "))).toEqual([
      "| Benchmark | Before (ms) | After (ms) | Change | Verdict |",
      "| --- | ---: | ---: | ---: | --- |",
      "| frontend/bar/200 | 50.00 | 49.00 | -2.00% | within noise |",
      "| rust/tiling/50 | 100.0 | 104.0 | +4.00% | beyond noise |",
    ]);
    expect(JSON.parse(readFileSync(join(output, "compare-before.after.json"), "utf8"))).toEqual({
      before: "before",
      after: "after",
      benchmarks: [
        { benchmark: "frontend/bar/200", beforeMs: 50, afterMs: 49, changePercent: -2, verdict: "within noise" },
        { benchmark: "rust/tiling/50", beforeMs: 100, afterMs: 104, changePercent: 4, verdict: "beyond noise" },
      ],
    });
  } finally {
    rmSync(app, { recursive: true, force: true });
  }
});
