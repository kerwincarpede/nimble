import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { arch, cpus, homedir, platform, release, totalmem } from 'node:os';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';

const app = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const repo = resolve(app, '../..');
const output = join(app, '.agent-check');
const baselines = join(app, 'benchmarks', 'baselines');
const require = createRequire(import.meta.url);

/** A change counts only when it is beyond the measured noise and at least this large. */
export const DEFAULT_THRESHOLD = 10;

/** Sections of the report, in order. The first matching area wins. */
const AREAS = [
  { title: 'Window management', match: /^rust\/(?:tiling-step|tiling-settled|focus-move|focus-move-at-edge|focus-under-float|scrolling-focus-move|window-move|workspace-switch|drag-preview|drag-zones|glide-frame)\/|^rust\/(?:shortcut-press|move-key-resize)$/ },
  { title: 'Focus highlight', match: /^(?:frontend\/highlight\/|rust\/highlight-)/ },
  { title: 'Workspace bar', match: /^frontend\/bar\// },
  { title: 'Desktop map', match: /^frontend\/desktop-map\// },
  { title: 'Workspaces page', match: /^frontend\/workspaces-page\// },
  { title: 'Snippets', match: /^(?:frontend\/snippets\/|rust\/snippets-)/ },
  { title: 'Configuration', match: /^rust\/(?:config-load|tiling-config-read)/ },
  { title: 'Other', match: /./ },
];

const LABELS = [
  [/^rust\/tiling-step\/(\d+)$/, (n) => `Tile ${n} windows`],
  [/^rust\/tiling-settled\/(\d+)$/, (n) => `Check ${n} windows already in place`],
  [/^rust\/focus-move\/(\d+)$/, (n) => `Move focus right and back, ${n} windows`],
  [/^rust\/focus-move-at-edge\/(\d+)$/, (n) => `Move focus past the edge, ${n} windows`],
  [/^rust\/focus-under-float\/(\d+)$/, (n) => `Focus tiles under a floating window, ${n} windows`],
  [/^rust\/scrolling-focus-move\/(\d+)$/, (n) => `Scroll focus right and back, ${n} windows`],
  [/^rust\/window-move\/(\d+)$/, (n) => `Move a window right and back, ${n} windows`],
  [/^rust\/workspace-switch\/(\d+)$/, (n) => `Switch Workspace and back, ${n} windows each`],
  [/^rust\/drag-preview\/(\d+)$/, (n) => `Show where a dragged window would land, ${n} windows`],
  [/^rust\/drag-zones\/(\d+)$/, (n) => `Show the zones under a dragged window, ${n} windows`],
  [/^rust\/move-key-resize$/, () => 'Work out a move-key resize'],
  [/^rust\/glide-frame\/(\d+)$/, (n) => `Work out one animation frame, ${n} windows`],
  [/^rust\/shortcut-press$/, () => 'Notice a shortcut pressed and let go'],
  [/^rust\/config-load$/, () => 'Load the configuration'],
  [/^rust\/tiling-config-read$/, () => 'Read the tiling settings for a shortcut'],
  [/^rust\/highlight-rasterize$/, () => 'Draw the focus highlight'],
  [/^frontend\/highlight\/follow-focus$/, () => 'Follow 12 focus changes'],
  [/^frontend\/bar\/workspace-switch$/, () => 'Show a Workspace switch and back'],
  [/^frontend\/bar\/(\d+)$/, (n) => `Open the bar, ${n} windows`],
  [/^frontend\/bar\/island-ghost-frame$/, () => 'Draw a frame of the Halo island over fading details'],
  [/^frontend\/desktop-map\/(\d+)$/, (n) => `Draw the map, ${n} windows`],
  [/^frontend\/desktop-map\/first-(\d+)$/, (n) => `Draw the map for the first time, ${n} windows`],
  [/^rust\/snippets-open\/(\d+)$/, (n) => `Read the list for the menu, ${n} snippets`],
  [/^rust\/snippets-prepare\/(\d+)$/, (n) => `Get one ready to paste, ${n} snippets`],
  [/^frontend\/snippets\/open-(\d+)$/, (n) => `Open the menu, ${n} snippets`],
  [/^frontend\/snippets\/filter-(\d+)$/, (n) => `Search, ${n} snippets`],
  [/^frontend\/snippets\/choose-(\d+)$/, (n) => `Move the choice, ${n} snippets`],
  [/^frontend\/workspaces-page\/status-check-(\d+)$/, (n) => `Check for changes with none, ${n} windows`],
];

export function areaOf(benchmark) {
  return AREAS.find(({ match }) => match.test(benchmark)).title;
}

/** Sorts benchmarks by area, then in the order of LABELS, then by window count. */
export function orderOf(a, b) {
  const rank = (name) => {
    const area = AREAS.findIndex(({ match }) => match.test(name));
    const label = LABELS.findIndex(([pattern]) => pattern.test(name));
    const count = Number(/\/(\d+)$/.exec(name)?.[1] ?? 0);
    return [area, label < 0 ? LABELS.length : label, count];
  };
  const [x, y] = [rank(a), rank(b)];
  return x[0] - y[0] || x[1] - y[1] || x[2] - y[2] || a.localeCompare(b);
}

export function labelOf(benchmark) {
  for (const [pattern, label] of LABELS) {
    const found = pattern.exec(benchmark);
    if (found) return label(...found.slice(1));
  }
  return benchmark;
}

function snapshotPath(name) {
  if (!/^[a-zA-Z0-9][a-zA-Z0-9_-]{0,63}$/.test(name)) {
    throw new Error('Use a snapshot name of up to 64 letters, numbers, hyphens or underscores, starting with a letter or number.');
  }
  return join(output, `snapshot-${name}.json`);
}

/** This machine's operating system and processor architecture, such as `macos-arm64`. */
export function platformKey(system = platform(), processor = arch()) {
  const name = { darwin: 'macos', win32: 'windows' }[system] ?? system;
  return `${name}-${processor}`;
}

export function baselinePath(key = platformKey()) {
  return join(baselines, `${key}.json`);
}

/**
 * Finds a saved run: `baseline` is the committed baseline for this platform,
 * a path ending in `.json` is read as is, and anything else names a snapshot.
 */
export function resolveRun(reference) {
  if (reference === 'baseline') return baselinePath();
  if (reference.endsWith('.json')) return resolve(reference);
  return snapshotPath(reference);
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
    .flatMap((assertion) => assertion.benchmarks ?? [])
    .flatMap((benchmark) => benchmark.tasks)
    .map(({ name, latency }) => ({
      benchmark: `frontend/${name}`,
      medianMs: latency.p50,
      noiseMs: latency.mad,
    }));
  measurements(rows, 'Vitest');
  return rows;
}

function quiet(program, args) {
  try {
    return execFileSync(program, args, { cwd: repo, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  } catch {
    return null;
  }
}

/** Where a run came from, so a comparison can say whether two runs are comparable. */
export function machineInfo() {
  const processors = cpus();
  return {
    platform: platformKey(),
    os: `${platform()} ${release()}`,
    cpu: processors[0]?.model.trim() ?? 'unknown',
    cores: processors.length,
    memoryGb: Math.round(totalmem() / 1024 ** 3),
    node: process.version,
    rustc: quiet('rustc', ['--version']),
  };
}

function sourceInfo() {
  const status = quiet('git', ['status', '--porcelain', '--untracked-files=no']);
  return {
    commit: quiet('git', ['rev-parse', '--short=10', 'HEAD']),
    branch: quiet('git', ['rev-parse', '--abbrev-ref', 'HEAD']),
    dirty: status === null ? null : status.length > 0,
  };
}

/**
 * Picks the lines worth showing from `cargo bench`: the first build of the
 * benchmark, compiler errors and one line per Criterion result.
 */
export function criterionProgress({ results = true } = {}) {
  let pending = null;
  let building = false;
  return (line) => {
    if (/^\s*Compiling nimble /.test(line) && !building) {
      building = true;
      return '  Building the optimised benchmarks (the first build takes a few minutes)';
    }
    if (/^(?:error|warning)(?:\[|:)/.test(line)) return line;
    const result = /^(\S+)?\s+time:\s+\[\S+ \S+ (\S+) (\S+) \S+ \S+\]/.exec(line);
    if (result && results) {
      const id = result[1] ?? pending;
      pending = null;
      const scale = { ns: 1e-6, ps: 1e-9, µs: 1e-3, us: 1e-3, ms: 1, s: 1e3 }[result[3]] ?? Number.NaN;
      return `  ✓ ${labelOf(`rust/${id}`).padEnd(46)} ${formatTime(Number(result[2]) * scale)}`;
    }
    const name = /^(\S+)\s*$/.exec(line);
    if (!result && name && !name[1].includes(':')) pending = name[1];
    return null;
  };
}

/** Runs a benchmark command, showing only what `pick` returns unless `verbose` is set. */
function run(label, program, args, { env = process.env, verbose = false, pick = () => null } = {}) {
  if (verbose) {
    execFileSync(program, args, { cwd: app, env, stdio: 'inherit' });
    return Promise.resolve();
  }
  return new Promise((done, failed) => {
    const child = spawn(program, args, { cwd: app, env, stdio: ['ignore', 'pipe', 'pipe'] });
    const log = [];
    for (const stream of [child.stdout, child.stderr]) {
      createInterface({ input: stream }).on('line', (line) => {
        log.push(line);
        const shown = pick(line);
        if (shown) console.log(shown);
      });
    }
    child.once('error', failed);
    child.once('close', (code, signal) => {
      if (code === 0) return done();
      console.error(log.join('\n'));
      failed(new Error(`The ${label} benchmarks failed (${signal ?? `exit ${code}`}).`));
    });
  });
}

const median = (values) => {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
};

/**
 * Combines rounds of the same benchmarks: the middle of the round medians,
 * with noise wide enough to cover both the spread between rounds and the
 * typical variation within one.
 */
export function combineRounds(rounds) {
  const byName = new Map();
  for (const round of rounds) {
    for (const { benchmark, medianMs, noiseMs } of round) {
      if (!byName.has(benchmark)) byName.set(benchmark, []);
      byName.get(benchmark).push({ medianMs, noiseMs });
    }
  }
  return [...byName].map(([benchmark, runs]) => {
    const medians = runs.map((r) => r.medianMs);
    const middle = median(medians);
    const spread = Math.max(...medians.map((value) => Math.abs(value - middle)));
    const row = { benchmark, medianMs: middle, noiseMs: Math.max(spread, median(runs.map((r) => r.noiseMs))) };
    return runs.length > 1 ? { ...row, roundsMs: medians } : row;
  });
}

function showResults(rows) {
  for (const { benchmark, medianMs, noiseMs } of [...rows].sort((x, y) => orderOf(x.benchmark, y.benchmark))) {
    const spread = noiseMs / medianMs * 100;
    console.log(`  ✓ ${labelOf(benchmark).padEnd(46)} ${formatTime(medianMs).padStart(9)}  ± ${spread.toFixed(1)}%`);
  }
}

async function rounds(label, count, once) {
  console.log(`\nRunning the ${label} benchmarks${count > 1 ? ` in ${count} rounds` : ''}`);
  const results = [];
  for (let round = 1; round <= count; round += 1) {
    const started = Date.now();
    results.push(await once(round));
    if (count > 1) console.log(`  Round ${round} of ${count} done in ${Math.round((Date.now() - started) / 1000)} s`);
  }
  const combined = combineRounds(results);
  showResults(combined);
  return combined;
}

/** How many rounds a run makes unless --rounds says otherwise. */
export const DEFAULT_ROUNDS = 3;

const roundsOf = ({ quick = false, rounds = null } = {}) => rounds ?? (quick ? 1 : DEFAULT_ROUNDS);

const CRITERION_ARGS = ['--warm-up-time', '1', '--measurement-time', '2'];

/** Where this user's worktrees share full runs, or null with NIMBLE_PERF_CACHE=off. */
function sharedRuns() {
  const chosen = process.env.NIMBLE_PERF_CACHE;
  if (chosen === 'off') return null;
  if (chosen) return resolve(chosen);
  const caches = {
    darwin: join(homedir(), 'Library', 'Caches'),
    win32: process.env.LOCALAPPDATA ?? join(homedir(), 'AppData', 'Local'),
  }[platform()] ?? process.env.XDG_CACHE_HOME ?? join(homedir(), '.cache');
  return join(caches, 'nimble-perf');
}

function digest(path) {
  return existsSync(path) ? createHash('sha256').update(readFileSync(path)).digest('hex') : null;
}

/**
 * Everything that decides a full run's result: the commit, the machine and its
 * tools, and the settings. Null when the run must not be shared, because it is
 * partial or the checkout has changes, untracked files included.
 */
function sharedConditions(options) {
  if (options.only || !sharedRuns()) return null;
  const commit = quiet('git', ['rev-parse', 'HEAD']);
  if (!commit || quiet('git', ['status', '--porcelain', '--untracked-files=all']) !== '') return null;
  const cargoHome = process.env.CARGO_HOME ?? join(homedir(), '.cargo');
  return {
    commit,
    machine: { ...machineInfo(), rustc: quiet('rustc', ['--version', '--verbose']) },
    rounds: roundsOf(options),
    criterion: CRITERION_ARGS,
    packages: digest(join(repo, 'node_modules', '.package-lock.json')),
    cargoConfig: ['config.toml', 'config'].map((name) => digest(join(cargoHome, name))),
    environment: Object.fromEntries(Object.entries(process.env)
      .filter(([name]) => /^(?:RUST(?!UP_|_LOG$|_BACKTRACE$)|CARGO_(?:PROFILE|BUILD|TARGET|ENCODED|INCREMENTAL)|NODE_OPTIONS$|NIMBLE_(?!PERF_CACHE$))/.test(name))
      .sort(([a], [b]) => a.localeCompare(b))),
  };
}

function sharedPath(conditions) {
  const key = createHash('sha256').update(JSON.stringify(conditions)).digest('hex').slice(0, 16);
  return join(sharedRuns(), `${conditions.commit.slice(0, 10)}-${key}.json`);
}

/** A full run already made under the same conditions, in this or another worktree. */
function findShared(options) {
  const conditions = sharedConditions(options);
  if (!conditions || !existsSync(sharedPath(conditions))) return null;
  try {
    const { conditions: kept, ...snapshot } = readJson(sharedPath(conditions));
    if (JSON.stringify(kept) !== JSON.stringify(conditions)) return null;
    measurements(snapshot.benchmarks, sharedPath(conditions));
    return snapshot;
  } catch {
    return null;
  }
}

/** Measures, and keeps a full run of a clean commit for this user's other worktrees. */
async function measureAndShare(options) {
  const before = sharedConditions(options);
  const snapshot = await measure(options);
  if (before && JSON.stringify(before) === JSON.stringify(sharedConditions(options))) {
    store(sharedPath(before), { ...snapshot, conditions: before });
  }
  return snapshot;
}

/**
 * Runs the benchmarks and returns a snapshot. `only` limits the run to `rust`
 * or `frontend`. Each suite runs `rounds` times, one after the other, so one
 * busy or quiet moment cannot decide the result; `quick` makes one round.
 */
export async function measure({ only = null, quick = false, verbose = false, rounds: count = null } = {}) {
  if (only !== null && only !== 'rust' && only !== 'frontend') throw new Error('Use --only rust or --only frontend.');
  const total = roundsOf({ quick, rounds: count });
  mkdirSync(output, { recursive: true });
  const scratch = mkdtempSync(join(output, 'run-'));
  try {
    const benchmarks = [];
    if (only !== 'frontend') {
      benchmarks.push(...await rounds('Rust', total, async (round) => {
        const criterion = join(scratch, `criterion-${round}`);
        await run('Rust', 'cargo', [
          'bench', '--manifest-path', join('src-tauri', 'Cargo.toml'), '--bench', 'performance', '--',
          ...CRITERION_ARGS,
        ], { env: { ...process.env, CRITERION_HOME: criterion }, verbose, pick: criterionProgress({ results: false }) });
        return criterionMeasurements(criterion);
      }));
    }
    if (only !== 'rust') {
      benchmarks.push(...await rounds('frontend', total, async (round) => {
        const vitest = join(scratch, `vitest-${round}.json`);
        try {
          await run('frontend', process.execPath, [
            join(dirname(require.resolve('vitest/package.json')), 'vitest.mjs'),
            // A process for each file, as in older versions, so runs stay comparable.
            'bench', '--run', '--pool=forks', '--reporter=json', `--outputFile=${vitest}`,
          ], { verbose });
        } catch (error) {
          // The JSON reporter writes a failing benchmark's error to the report, not the console.
          if (existsSync(vitest)) console.error(readFileSync(vitest, 'utf8'));
          throw error;
        }
        return vitestMeasurements(vitest);
      }));
    }
    benchmarks.sort((a, b) => a.benchmark.localeCompare(b.benchmark));
    return {
      schema: 2,
      createdAt: new Date().toISOString(),
      partial: only !== null,
      rounds: total,
      source: sourceInfo(),
      machine: machineInfo(),
      benchmarks,
    };
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

function store(path, snapshot) {
  mkdirSync(dirname(path), { recursive: true });
  const staged = `${path}.${process.pid}.tmp`;
  writeJson(staged, snapshot);
  renameSync(staged, path);
}

/** Saves a run under `name`, and as `latest` with the run before it kept as `previous`. */
export function saveSnapshot(snapshot, name = null) {
  const latest = snapshotPath('latest');
  if (existsSync(latest)) renameSync(latest, snapshotPath('previous'));
  store(latest, { ...snapshot, name: 'latest' });
  if (name && name !== 'latest') store(snapshotPath(name), { ...snapshot, name });
  return name ? snapshotPath(name) : latest;
}

/** Saves a run under `name`, reusing one made under the same conditions unless `fresh` is set. */
export async function savePerformance(name, options = {}) {
  const shared = options.fresh ? null : findShared(options);
  if (shared) {
    console.log(`Reusing the run from ${localTime(shared.createdAt)}: commit ${shared.source.commit}, ${shared.rounds} round${shared.rounds === 1 ? '' : 's'}, on this machine.`);
    console.log('Nothing was measured now. Add --fresh to measure again.');
  }
  const path = saveSnapshot(shared ? { ...shared, reused: true } : await measureAndShare(options), name);
  console.log(`Saved the benchmark medians to ${relative(process.cwd(), path)}`);
}

/** Writes this platform's committed baseline from a full run. */
export function saveBaseline(snapshot) {
  if (snapshot.partial) throw new Error('A baseline needs every benchmark. Run without --only.');
  const path = baselinePath(snapshot.machine?.platform);
  store(path, { ...snapshot, name: 'baseline', reused: undefined });
  return path;
}

function loadRun(reference) {
  const path = resolveRun(reference);
  if (!existsSync(path)) {
    const hint = reference === 'baseline'
      ? `There is no baseline for ${platformKey()} yet. Record one with ./build.sh perf baseline.`
      : `Save it first with ./build.sh perf --save ${reference}.`;
    throw new Error(`No saved run at ${relative(process.cwd(), path)}. ${hint}`);
  }
  const snapshot = readJson(path);
  return { reference, path, snapshot, entries: measurements(snapshot.benchmarks, path) };
}

export function compareBenchmark(benchmark, before, after, threshold = DEFAULT_THRESHOLD) {
  const beforeMs = before?.medianMs ?? null;
  const afterMs = after?.medianMs ?? null;
  const base = { benchmark, area: areaOf(benchmark), label: labelOf(benchmark), beforeMs, afterMs };
  if (!before || !after) {
    return { ...base, changePercent: null, beyondNoise: null, verdict: before ? 'removed' : 'new' };
  }
  const noise = before.noiseMs + after.noiseMs;
  const beyondNoise = afterMs > beforeMs + noise || afterMs < beforeMs - noise;
  const changePercent = 100 * (afterMs - beforeMs) / beforeMs;
  let verdict = 'same';
  if (beyondNoise && changePercent >= threshold) verdict = 'slower';
  else if (beyondNoise && changePercent <= -threshold) verdict = 'faster';
  return { ...base, changePercent, beyondNoise, verdict };
}

/** Compares two runs. A partial `after` run leaves out what it did not measure. */
export function compareRuns(before, after, { threshold = DEFAULT_THRESHOLD } = {}) {
  const names = [...new Set([...before.entries.keys(), ...after.entries.keys()])]
    .filter((name) => !after.snapshot.partial || after.entries.has(name))
    .sort(orderOf);
  return names.map((name) => compareBenchmark(name, before.entries.get(name), after.entries.get(name), threshold));
}

export function summarise(rows) {
  const count = (verdict) => rows.filter((row) => row.verdict === verdict).length;
  return { slower: count('slower'), faster: count('faster'), same: count('same'), new: count('new'), removed: count('removed') };
}

/** Formats milliseconds with a unit that keeps three significant figures readable. */
export function formatTime(ms) {
  if (ms === null || ms === undefined) return '—';
  const [value, unit] = ms < 1e-3 ? [ms * 1e6, 'ns'] : ms < 1 ? [ms * 1e3, 'µs'] : ms < 1e3 ? [ms, 'ms'] : [ms / 1e3, 's'];
  return `${value >= 100 ? value.toFixed(0) : value >= 10 ? value.toFixed(1) : value.toFixed(2)} ${unit}`;
}

export function formatChange(percent) {
  if (percent === null || percent === undefined) return '—';
  return `${percent > 0 ? '+' : ''}${percent.toFixed(1)}%`;
}

function localTime(iso) {
  const date = new Date(iso);
  const two = (n) => String(n).padStart(2, '0');
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())} ${two(date.getHours())}:${two(date.getMinutes())}`;
}

const runTitle = (run) => (run.reference === 'baseline' ? 'Baseline' : 'Before');

function sameMachine(a, b) {
  return !!a && !!b && a.platform === b.platform && a.cpu === b.cpu && a.cores === b.cores;
}

function describeRun(run) {
  const { source, createdAt, machine } = run.snapshot;
  const commit = source?.commit ? `${source.commit}${source.dirty ? ' with local changes' : ''}` : 'unknown commit';
  const when = createdAt ? localTime(createdAt) : 'unknown time';
  const where = machine ? `${machine.cpu}, ${machine.platform}` : 'unknown machine';
  return { name: run.reference, path: relative(app, run.path), commit, when, where };
}

const VERDICTS = {
  slower: { mark: '▲', text: 'slower', colour: 31 },
  faster: { mark: '▼', text: 'faster', colour: 32 },
  same: { mark: '≈', text: 'same', colour: 2 },
  new: { mark: '+', text: 'new', colour: 36 },
  removed: { mark: '−', text: 'removed', colour: 33 },
};

function useColour(stream = process.stdout) {
  if (process.env.NO_COLOR) return false;
  if (process.env.FORCE_COLOR && process.env.FORCE_COLOR !== '0') return true;
  return !!stream.isTTY;
}

function paint(colour, enabled) {
  return (code, text) => (colour && enabled ? `\x1b[${code}m${text}\x1b[0m` : text);
}

const visible = (text) => text.replace(/\x1b\[[0-9;]*m/g, '');
const pad = (text, width, right = false) => {
  const gap = ' '.repeat(Math.max(0, width - [...visible(text)].length));
  return right ? gap + text : text + gap;
};

/**
 * The comparison as a terminal table grouped by area. `previous` adds a
 * column with the change since the last run.
 */
export function formatTable(rows, { before, after, previous = null, threshold = DEFAULT_THRESHOLD, colour = useColour() } = {}) {
  const c = paint(true, colour);
  const lines = [];
  // One short row per run, so the header fits beside the table below it.
  const runs = [[runTitle(before), before], ['Now', after]];
  if (previous) runs.push(['Previous', previous]);
  const cells = runs.map(([label, run]) => {
    const { source, createdAt, machine } = run.snapshot;
    const cpu = machine?.cpu ?? 'unknown machine';
    return [
      label,
      createdAt ? localTime(createdAt) : 'unknown time',
      source?.commit ? `${source.commit}${source.dirty ? '*' : ''}` : 'unknown',
      cpu.length > 24 ? `${cpu.slice(0, 23)}…` : cpu,
      relative(app, run.path),
    ];
  });
  const widths = [0, 1, 2, 3].map((i) => Math.max(...cells.map((row) => row[i].length)));
  for (const [label, ...rest] of cells) {
    const middle = rest.slice(0, 3).map((cell, i) => pad(cell, widths[i + 1])).join('  ');
    lines.push(`${c(1, pad(label, widths[0]))}  ${middle}  ${c(2, rest[3])}`);
  }
  if (runs.some(([, run]) => run.snapshot.source?.dirty)) lines.push(c(2, '* with uncommitted changes'));
  for (const [label, run] of runs) {
    if (run.snapshot.reused) lines.push(c(33, `⚠ ${label} is a reused run, measured on ${localTime(run.snapshot.createdAt)}. Save it again with --fresh if a change looks wrong.`));
  }
  if (!sameMachine(before.snapshot.machine, after.snapshot.machine)) {
    lines.push(c(33, '⚠ The runs come from different machines, so read the changes as a rough guide only.'));
  }
  lines.push('');

  const sinceLast = new Map(previous ? compareRuns(previous, after, { threshold }).map((row) => [row.benchmark, row]) : []);
  const labelWidth = Math.max(32, ...rows.map((row) => row.label.length + 2));
  const columns = [pad(runTitle(before), 10, true), pad('Now', 10, true), pad('Change', 9, true), pad('Verdict', 10)];
  if (previous) columns.push(pad('Since last', 10, true));
  lines.push(c(1, `${pad('', labelWidth)} ${columns.join('  ')}`));

  for (const area of AREAS.map(({ title }) => title)) {
    const group = rows.filter((row) => row.area === area);
    if (!group.length) continue;
    lines.push(c(1, area));
    for (const row of group) {
      const verdict = VERDICTS[row.verdict];
      const cells = [
        pad(formatTime(row.beforeMs), 10, true),
        pad(formatTime(row.afterMs), 10, true),
        pad(c(verdict.colour === 2 ? 0 : verdict.colour, formatChange(row.changePercent)), 9, true),
        pad(c(verdict.colour, `${verdict.mark} ${verdict.text}`), 10),
      ];
      if (previous) cells.push(pad(c(2, formatChange(sinceLast.get(row.benchmark)?.changePercent)), 10, true));
      lines.push(`${pad(`  ${row.label}`, labelWidth)} ${cells.join('  ')}`);
    }
  }

  const totals = summarise(rows);
  const parts = [`${totals.slower} slower`, `${totals.faster} faster`, `${totals.same} the same`];
  if (totals.new) parts.push(`${totals.new} new`);
  if (totals.removed) parts.push(`${totals.removed} removed`);
  const rule = `a change counts when it is beyond the measured noise and at least ${threshold}%`;
  lines.push('');
  lines.push(totals.slower
    ? c(31, `✖ ${totals.slower === 1 ? 'A benchmark is' : `${totals.slower} benchmarks are`} slower: ${parts.join(', ')}`)
    : c(32, `✔ No regressions: ${parts.join(', ')}`));
  lines.push(c(2, `  (${rule})`));
  return lines.join('\n');
}

/** The comparison as Markdown for a pull request. */
export function formatMarkdown(rows, { before, after, threshold = DEFAULT_THRESHOLD } = {}) {
  const b = describeRun(before);
  const a = describeRun(after);
  const totals = summarise(rows);
  const lines = [
    '### Performance',
    '',
    `${runTitle(before)}: \`${b.path}\` (${b.commit}, ${b.when}, ${b.where})  `,
    `Now: \`${a.path}\` (${a.commit}, ${a.when}, ${a.where})`,
    '',
  ];
  for (const [label, run] of [[runTitle(before), before], ['Now', after]]) {
    if (run.snapshot.reused) lines.push(`> ${label} is a reused run, measured on ${localTime(run.snapshot.createdAt)}.`, '');
  }
  if (!sameMachine(before.snapshot.machine, after.snapshot.machine)) {
    lines.push('> The runs come from different machines, so read the changes as a rough guide only.', '');
  }
  lines.push(`| Area | Benchmark | ${runTitle(before)} | Now | Change | Verdict |`, '| --- | --- | ---: | ---: | ---: | --- |');
  for (const row of rows) {
    const verdict = VERDICTS[row.verdict];
    const name = `${row.label}<br><sub>\`${row.benchmark.replaceAll('|', '\\|')}\`</sub>`;
    const text = row.verdict === 'slower' ? `**${verdict.mark} ${verdict.text}**` : `${verdict.mark} ${verdict.text}`;
    lines.push(`| ${row.area} | ${name} | ${formatTime(row.beforeMs)} | ${formatTime(row.afterMs)} | ${formatChange(row.changePercent)} | ${text} |`);
  }
  lines.push('', `**${totals.slower} slower, ${totals.faster} faster, ${totals.same} the same.** A change counts when it is beyond the measured noise and at least ${threshold}%.`);
  return lines.join('\n') + '\n';
}

/** Compares two saved runs, prints the table and writes JSON and Markdown reports. */
export function comparePerformance(beforeName, afterName, { threshold = DEFAULT_THRESHOLD, previous = null, markdown = false } = {}) {
  const before = loadRun(beforeName);
  const after = loadRun(afterName);
  const last = previous && existsSync(resolveRun(previous)) ? loadRun(previous) : null;
  const rows = compareRuns(before, after, { threshold });
  const label = (run) => (run.reference.endsWith('.json') ? basename(run.reference, '.json') : run.reference);
  const stem = `compare-${label(before)}.${label(after)}`;
  mkdirSync(output, { recursive: true });
  const report = formatMarkdown(rows, { before, after, threshold });
  writeJson(join(output, `${stem}.json`), {
    before: before.reference, after: after.reference, threshold, summary: summarise(rows), benchmarks: rows,
  });
  writeFileSync(join(output, `${stem}.md`), report);
  writeFileSync(join(output, 'report.md'), report);
  console.log(markdown ? report : formatTable(rows, { before, after, previous: last, threshold }));
  console.log(`\nSaved the report to ${relative(process.cwd(), join(output, 'report.md'))}`);
  return summarise(rows);
}

const USAGE = `Usage: ./build.sh perf [command] [options]

Commands:
  run                    Run the benchmarks, save them as "latest" and compare
                         them with this platform's baseline (the default)
  check                  Like run, but exit with an error when anything is slower
  save <name>            Run the benchmarks and save them as <name>. A clean
                         commit already measured in full on this machine is
                         reused, from any worktree
  compare <before> <after>
                         Compare two saved runs
  baseline               Run the benchmarks and record them as the committed
                         baseline in benchmarks/baselines/<platform>.json
  list                   List the saved runs

A run is "baseline", "latest", "previous", a saved name or a path to a .json file.

Options:
  --against <run>        What run and check compare with (default: baseline,
                         or previous when this platform has no baseline)
  --save <name>          Also save the run as <name>
  --from <run>           With baseline: record a saved run instead of running
  --only rust|frontend   Run only the Rust or only the frontend benchmarks
  --rounds <count>       How many times to run each suite (default ${DEFAULT_ROUNDS})
  --quick                One round, for a first look
  --fresh                With save: measure again instead of reusing a run
  --verbose              Show the full Cargo, Criterion and Vitest output
  --threshold <percent>  Smallest change that counts (default ${DEFAULT_THRESHOLD})
  --fail                 With compare: exit with an error when anything is slower
  --markdown             Print the Markdown report instead of the table`;

export function parsePerfArgs(args) {
  const options = { command: 'run', names: [], threshold: DEFAULT_THRESHOLD, quick: false, verbose: false, rounds: null, markdown: false, fail: false, fresh: false, only: null, against: null, save: null, from: null };
  const rest = [...args];
  if (rest[0] === '--save' || rest[0] === '--compare') {
    // The original flags: perf --save <name> and perf --compare <before> <after>.
    options.command = rest.shift().slice(2);
  } else if (rest.length && !rest[0].startsWith('-')) {
    options.command = rest.shift();
  }
  while (rest.length) {
    const arg = rest.shift();
    const value = () => {
      if (!rest.length || rest[0].startsWith('--')) throw new Error(`${arg} needs a value.\n\n${USAGE}`);
      return rest.shift();
    };
    if (arg === '--quick') options.quick = true;
    else if (arg === '--verbose') options.verbose = true;
    else if (arg === '--rounds') {
      options.rounds = Number(value());
      if (!Number.isInteger(options.rounds) || options.rounds < 1 || options.rounds > 20) throw new Error('Use from 1 to 20 rounds.');
    }
    else if (arg === '--fail') options.fail = true;
    else if (arg === '--fresh') options.fresh = true;
    else if (arg === '--markdown') options.markdown = true;
    else if (arg === '--only') options.only = value();
    else if (arg === '--against') options.against = value();
    else if (arg === '--save') options.save = value();
    else if (arg === '--from') options.from = value();
    else if (arg === '--threshold') {
      options.threshold = Number(value());
      if (!Number.isFinite(options.threshold) || options.threshold < 0) throw new Error('Use a threshold of zero or more percent.');
    } else if (arg === '--help' || arg === '-h') options.command = 'help';
    else if (arg.startsWith('-')) throw new Error(`Unknown option ${arg}.\n\n${USAGE}`);
    else options.names.push(arg);
  }
  const wanted = { run: 0, check: 0, save: 1, compare: 2, baseline: 0, list: 0, help: 0 }[options.command];
  if (wanted === undefined) throw new Error(`Unknown perf command "${options.command}".\n\n${USAGE}`);
  if (options.names.length !== wanted) {
    throw new Error(`perf ${options.command} takes ${wanted === 0 ? 'no names' : `${wanted} name${wanted > 1 ? 's' : ''}`}.\n\n${USAGE}`);
  }
  return options;
}

function listRuns() {
  const rows = [];
  const add = (label, path) => {
    if (!existsSync(path)) return;
    const { createdAt, source, machine, benchmarks, partial } = readJson(path);
    rows.push([label, createdAt ? localTime(createdAt) : '', source?.commit ?? '', machine?.platform ?? '', `${benchmarks.length}${partial ? ' (partial)' : ''}`]);
  };
  if (existsSync(baselines)) {
    for (const file of readdirSync(baselines).filter((name) => name.endsWith('.json')).sort()) {
      add(file === `${platformKey()}.json` ? 'baseline' : relative(process.cwd(), join(baselines, file)), join(baselines, file));
    }
  }
  if (existsSync(output)) {
    for (const file of readdirSync(output).filter((name) => /^snapshot-.+\.json$/.test(name)).sort()) {
      add(file.slice('snapshot-'.length, -'.json'.length), join(output, file));
    }
  }
  if (!rows.length) return console.log('No saved runs yet. Run ./build.sh perf to make one.');
  const widths = rows[0].map((_, i) => Math.max(...rows.map((row) => row[i].length), 4));
  for (const row of [['Run', 'Saved', 'Commit', 'Platform', 'Benchmarks'], ...rows]) {
    console.log(row.map((cell, i) => cell.padEnd(widths[i])).join('  '));
  }
}

/** Runs a perf command and returns the exit code. */
export async function perfCommand(args) {
  const options = parsePerfArgs(args);
  const { command, names, threshold, markdown } = options;
  // Check names before spending minutes on a run.
  if (command === 'save') snapshotPath(names[0]);
  if (options.save) snapshotPath(options.save);
  if (command === 'help') {
    console.log(USAGE);
    return 0;
  }
  if (command === 'list') {
    listRuns();
    return 0;
  }
  if (command === 'compare') {
    const totals = comparePerformance(names[0], names[1], { threshold, markdown });
    return options.fail && totals.slower ? 1 : 0;
  }
  if (command === 'save') {
    await savePerformance(names[0], options);
    return 0;
  }
  if (command === 'baseline') {
    const snapshot = options.from ? readJson(resolveRun(options.from)) : await measureAndShare(options);
    if (!options.from) saveSnapshot(snapshot, options.save);
    const path = saveBaseline(snapshot);
    console.log(`\nRecorded the baseline for ${snapshot.machine.platform} in ${relative(repo, path)}. Commit it with your change.`);
    return 0;
  }
  // run and check
  const against = options.against ?? (existsSync(baselinePath()) ? 'baseline' : 'previous');
  saveSnapshot(await measureAndShare(options), options.save);
  console.log('');
  if (!existsSync(resolveRun(against))) {
    console.log(`Saved this run as "latest". There is nothing to compare it with yet: record a baseline with ./build.sh perf baseline.`);
    return 0;
  }
  const totals = comparePerformance(against, 'latest', {
    threshold, markdown, previous: against === 'previous' ? null : 'previous',
  });
  return command === 'check' && totals.slower ? 1 : 0;
}
