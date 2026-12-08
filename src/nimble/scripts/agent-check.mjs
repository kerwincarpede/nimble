import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const app = fileURLToPath(new URL('../', import.meta.url));
const repo = fileURLToPath(new URL('../../../', import.meta.url));
const appPrefix = 'src/nimble/';
const rustPrefix = 'src-tauri/';
const cargoArgs = ['test', '--manifest-path', join('src-tauri', 'Cargo.toml')];

const git = (args) => execFileSync('git', args, { cwd: repo, encoding: 'utf8' });

function changedFiles() {
  const refs = git(['for-each-ref', '--format=%(refname)', 'refs/remotes/origin/main', 'refs/heads/main']).split('\n');
  const main = refs.includes('refs/remotes/origin/main') ? 'refs/remotes/origin/main' : 'refs/heads/main';
  const base = git(['merge-base', 'HEAD', main]).trim();
  const tracked = git(['diff', '--name-only', '-z', '--no-renames', base, '--']);
  const untracked = git(['ls-files', '--others', '--exclude-standard', '-z']);
  return [...new Set((tracked + untracked).split('\0').filter(Boolean))].sort();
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
    checks.push(['Rust', cargoArgs]);
  } else {
    if (modules.size) checks.push(['Rust modules', [...cargoArgs, '--lib', '--', ...modules]]);
    if (tests.size) checks.push(['Rust integration tests', [...cargoArgs, ...[...tests].flatMap((name) => ['--test', name])]]);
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
    return [label, 'FAIL (could not start)'];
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
    for (const [label, args] of rust.checks) results.push(check(label, 'cargo', () => args));
  } else {
    results.push(['Rust', 'SKIP (no related changes)']);
  }
  if (rust.desktop) results.push(['Desktop', 'SKIP (run npm run test:desktop for the desktop suite)']);

  console.log('\nChanged test results');
  for (const [label, result] of results) console.log(`${result} ${label}`);
  return results.some(([, result]) => result.startsWith('FAIL')) ? 1 : 0;
}

try {
  const args = process.argv.slice(2);
  if (args.length !== 1 || args[0] !== 'changed') throw new Error('Usage: node scripts/agent-check.mjs changed');
  process.exitCode = changed();
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
