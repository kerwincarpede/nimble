import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const app = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const output = join(app, '.agent-check');
const require = createRequire(import.meta.url);

function snapshotPath(name) {
  if (!/^[a-zA-Z0-9][a-zA-Z0-9_-]{0,63}$/.test(name)) {
    throw new Error('Use a snapshot name of up to 64 letters, numbers, hyphens or underscores, starting with a letter or number.');
  }
  return join(output, `snapshot-${name}.json`);
}

function readJson(path) {
  return JSON.parse(readFileSync(path, 'utf8'));
}

function writeJson(path, value) {
  writeFileSync(path, JSON.stringify(value, null, 2) + '\n');
}

function measurements(rows, source) {
  if (!Array.isArray(rows) || !rows.length) throw new Error(`No benchmark measurements in ${source}`);
  const entries = new Map();
  for (const { benchmark, medianMs, noiseMs } of rows) {
    if (typeof benchmark !== 'string' || !benchmark || entries.has(benchmark) ||
        !Number.isFinite(medianMs) || medianMs <= 0 || !Number.isFinite(noiseMs) || noiseMs < 0) {
      throw new Error(`Invalid or duplicate benchmark measurement for "${benchmark}" in ${source}`);
    }
    entries.set(benchmark, { medianMs, noiseMs });
  }
  return entries;
}

export function criterionMeasurements(directory) {
  const files = readdirSync(directory, { withFileTypes: true, recursive: true });
  const rows = files
    .filter((entry) => entry.isFile() && entry.name === 'estimates.json' && basename(entry.parentPath) === 'new')
    .map(({ parentPath }) => {
      const { full_id: id } = readJson(join(parentPath, 'benchmark.json'));
      const { median } = readJson(join(parentPath, 'estimates.json'));
      const { point_estimate: estimate, confidence_interval: interval } = median;
      const noise = Math.max(estimate - interval.lower_bound, interval.upper_bound - estimate);
      return { benchmark: `rust/${id}`, medianMs: estimate / 1e6, noiseMs: noise / 1e6 };
    });
  measurements(rows, 'Criterion');
  return rows;
}

export function vitestMeasurements(path) {
  const rows = readJson(path).testResults
    .flatMap((file) => file.assertionResults)
    .flatMap((assertion) => assertion.benchmarks)
    .flatMap((benchmark) => benchmark.tasks)
    .map(({ name, latency }) => ({
      benchmark: `frontend/${name}`,
      medianMs: latency.p50,
      noiseMs: latency.mad,
    }));
  measurements(rows, 'Vitest');
  return rows;
}

function run(label, program, args, env = process.env) {
  console.log(`\nRunning ${label} benchmarks`);
  execFileSync(program, args, { cwd: app, env, stdio: 'inherit' });
}

export function savePerformance(name) {
  const destination = snapshotPath(name);
  mkdirSync(output, { recursive: true });
  const scratch = mkdtempSync(join(output, 'run-'));
  try {
    const criterion = join(scratch, 'criterion');
    const vitest = join(scratch, 'vitest.json');
    run('Rust', 'cargo', ['bench', '--manifest-path', join('src-tauri', 'Cargo.toml'), '--bench', 'performance'], {
      ...process.env, CRITERION_HOME: criterion,
    });
    const rust = criterionMeasurements(criterion);
    run('frontend', process.execPath, [
      join(dirname(require.resolve('vitest/package.json')), 'vitest.mjs'),
      'bench', '--run', '--reporter=json', `--outputFile=${vitest}`,
    ]);
    const benchmarks = [...rust, ...vitestMeasurements(vitest)].sort((a, b) => a.benchmark.localeCompare(b.benchmark));
    const staged = join(scratch, 'snapshot.json');
    writeJson(staged, { name, benchmarks });
    renameSync(staged, destination);
    console.log(`Saved ${benchmarks.length} benchmark medians to ${destination}`);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

function loadSnapshot(name) {
  const path = snapshotPath(name);
  return measurements(readJson(path).benchmarks, path);
}

function compareBenchmark(benchmark, before, after) {
  const beforeMs = before?.medianMs ?? null;
  const afterMs = after?.medianMs ?? null;
  if (!before || !after) {
    return { benchmark, beforeMs, afterMs, changePercent: null, verdict: before ? 'missing after' : 'missing before' };
  }
  const noise = before.noiseMs + after.noiseMs;
  const beyondNoise = afterMs > beforeMs + noise || afterMs < beforeMs - noise;
  return {
    benchmark,
    beforeMs,
    afterMs,
    changePercent: 100 * (afterMs - beforeMs) / beforeMs,
    verdict: beyondNoise ? 'beyond noise' : 'within noise',
  };
}

export function comparePerformance(beforeName, afterName) {
  const before = loadSnapshot(beforeName);
  const after = loadSnapshot(afterName);
  const names = [...new Set([...before.keys(), ...after.keys()])].sort((a, b) => a.localeCompare(b));
  const benchmarks = names.map((name) => compareBenchmark(name, before.get(name), after.get(name)));
  const path = join(output, `compare-${beforeName}.${afterName}.json`);
  writeJson(path, { before: beforeName, after: afterName, benchmarks });

  console.log('| Benchmark | Before (ms) | After (ms) | Change | Verdict |');
  console.log('| --- | ---: | ---: | ---: | --- |');
  for (const { benchmark, beforeMs, afterMs, changePercent, verdict } of benchmarks) {
    const label = benchmark.replaceAll('|', '\\|').replace(/[\r\n]+/g, ' ');
    const beforeTime = beforeMs?.toPrecision(4) ?? '—';
    const afterTime = afterMs?.toPrecision(4) ?? '—';
    const change = changePercent === null ? '—' : `${changePercent > 0 ? '+' : ''}${changePercent.toFixed(2)}%`;
    console.log(`| ${label} | ${beforeTime} | ${afterTime} | ${change} | ${verdict} |`);
  }
  console.log(`\nSaved comparison to ${path}`);
}
