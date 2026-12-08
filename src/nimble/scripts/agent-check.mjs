import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const app = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const repo = resolve(app, '../..');
const appPrefix = 'src/nimble/';
const rustPrefix = 'src-tauri/';
const cargoArgs = ['test', '--manifest-path', join('src-tauri', 'Cargo.toml')];

function changedFiles() {
  const git = (args) => execFileSync('git', args, { cwd: repo, encoding: 'utf8' });
  const refs = git(['for-each-ref', '--format=%(refname)', 'refs/remotes/origin/main', 'refs/heads/main']).split('\n');
  const main = refs.includes('refs/remotes/origin/main') ? 'refs/remotes/origin/main' : 'refs/heads/main';
  const base = git(['merge-base', 'HEAD', main]).trim();
  const diff = ['diff', '--name-only', '-z', '--no-renames'];
  const changes = [
    git([...diff, base, 'HEAD', '--']),
    git([...diff, '--cached', 'HEAD', '--']),
    git([...diff, '--']),
    git(['ls-files', '--others', '--exclude-standard', '-z']),
  ];
  return [...new Set(changes.flatMap((names) => names.split('\0')).filter(Boolean))].sort();
}

function frontendArgs(files, shared) {
  const sources = files.filter((file) => file.startsWith('src/'));
  const config = files.some((file) => /^(?:package(?:-lock)?\.json|\w+\.config\.[^/]+|tsconfig[^/]*\.json|index\.html|public\/)/.test(file));
  if (shared || config || sources.some((file) =>
    file.startsWith('src/test/') || file.endsWith('.d.ts') || !existsSync(resolve(app, file)))) {
    return ['run'];
  }
  return sources.length ? ['related', '--run', ...sources] : null;
}

export function rustModuleFilters(modules, listing) {
  const tests = listing.split(/\r?\n/).filter((line) => line.endsWith(': test'));
  if (!tests.length) throw new Error('No Rust unit tests were listed.');
  const filters = new Set();
  for (let filter of modules) {
    while (!tests.some((test) => test.startsWith(filter))) {
      const parent = filter.slice(0, -2).lastIndexOf('::');
      if (parent < 0) return [];
      filter = filter.slice(0, parent + 2);
    }
    filters.add(filter);
  }
  return [...filters];
}

function rustModuleArgs(modules) {
  const args = [...cargoArgs, '--lib', '--'];
  const listing = execFileSync('cargo', [...args, '--list', '--format', 'terse'], {
    cwd: app, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'],
  });
  return [...args, ...rustModuleFilters(modules, listing)];
}

function rustPlan(files, shared) {
  const tests = new Set();
  const modules = new Set();
  let all = shared;
  let desktop = false;

  for (const file of files) {
    if (file.startsWith('tests/desktop/')) {
      desktop = true;
    } else if (file.startsWith('src/') && !file.startsWith('src/bin/') && file.endsWith('.rs') &&
        !['src/lib.rs', 'src/main.rs', 'src/test_build.rs'].includes(file) &&
        existsSync(resolve(app, rustPrefix, file))) {
      const stem = file.slice('src/'.length, -'.rs'.length);
      const parts = stem.split('/');
      if (parts.at(-1) === 'mod') parts.pop();
      modules.add(parts.join('::') + '::');
    } else {
      const target = /^tests\/([^/]+)(?:\.rs|\/main\.rs)$/.exec(file)?.[1];
      if (target && target !== 'desktop' && existsSync(resolve(app, rustPrefix, file))) tests.add(target);
      else all = true;
    }
  }

  const checks = [];
  if (all) {
    checks.push(['Rust', () => cargoArgs]);
  } else {
    if (modules.size) checks.push(['Rust modules', () => rustModuleArgs(modules)]);
    if (tests.size) checks.push(['Rust integration tests', () => [...cargoArgs, ...[...tests].flatMap((name) => ['--test', name])]]);
  }
  return { checks, desktop };
}

function check(label, program, args) {
  console.log(`\nRunning ${label}`);
  try {
    const result = spawnSync(program, args(), { cwd: app, stdio: 'inherit' });
    if (result.error) throw result.error;
    return [label, result.status === 0 ? 'PASS' : `FAIL (${result.signal ?? `exit ${result.status}`})`];
  } catch (error) {
    console.error(error.message);
    return [label, 'FAIL (could not run)'];
  }
}

function changed() {
  const files = changedFiles();
  const appFiles = files.filter((file) => file.startsWith(appPrefix)).map((file) => file.slice(appPrefix.length));
  const frontend = frontendArgs(
    appFiles.filter((file) => !file.startsWith(rustPrefix)),
    files.includes('package.json') || files.includes('package-lock.json'),
  );
  const rust = rustPlan(
    appFiles.filter((file) => file.startsWith(rustPrefix)).map((file) => file.slice(rustPrefix.length)),
    files.some((file) => file.startsWith('.cargo/') || /^rust-toolchain(?:\.toml)?$/.test(file)),
  );
  const results = [];
  if (frontend) {
    const require = createRequire(import.meta.url);
    results.push(check('Frontend', process.execPath, () => [
      join(dirname(require.resolve('vitest/package.json')), 'vitest.mjs'),
      ...frontend,
    ]));
  } else {
    results.push(['Frontend', 'SKIP (no related changes)']);
  }
  if (rust.checks.length) {
    for (const [label, args] of rust.checks) results.push(check(label, 'cargo', args));
  } else {
    results.push(['Rust', 'SKIP (no related changes)']);
  }
  if (rust.desktop) results.push(['Desktop', 'SKIP (run npm run test:desktop for the desktop suite)']);

  console.log('\nChanged test results');
  for (const [label, result] of results) console.log(`${result} ${label}`);
  return results.some(([, result]) => result.startsWith('FAIL')) ? 1 : 0;
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  try {
    const [command, flag, ...names] = process.argv.slice(2);
    if (command === 'changed' && flag === undefined) {
      process.exitCode = changed();
    } else if (command === 'perf' && flag === '--save' && names.length === 1) {
      const { savePerformance } = await import('./agent-check-perf.mjs');
      savePerformance(names[0]);
    } else if (command === 'perf' && flag === '--compare' && names.length === 2) {
      const { comparePerformance } = await import('./agent-check-perf.mjs');
      comparePerformance(names[0], names[1]);
    } else {
      throw new Error('Usage: node scripts/agent-check.mjs changed | perf --save <name> | perf --compare <before> <after>');
    }
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
