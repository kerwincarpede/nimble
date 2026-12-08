import { spawn } from 'node:child_process';
import { rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createThrowawayFolder, removeThrowawayFolder } from './throwaway-folder.mjs';

const project = join(dirname(fileURLToPath(import.meta.url)), '..');
const report = join(project, '..', '..', '.playwright-mcp', 'desktop-tests');
const windows = process.platform === 'win32';
const features = windows ? 'desktop-tests,windows-cli' : 'desktop-tests';
const cargo = ['--manifest-path', join('src-tauri', 'Cargo.toml'), '--features', features];
const running = new Set();
let throwaway;
let stopping;

function start(program, args, options = {}) {
  if (stopping) throw new Error('Stopped.');
  const child = spawn(program, args, { cwd: project, stdio: 'inherit', ...options });
  running.add(child);
  child.closed = new Promise((resolve) => {
    child.once('close', (code) => {
      running.delete(child);
      resolve(code ?? 1);
    });
  });
  child.failed = new Promise((_, reject) => {
    child.once('error', (error) => {
      running.delete(child);
      reject(new Error(`Could not start ${program}: ${error.message}`));
    });
  });
  child.failed.catch(() => {});
  return child;
}

async function run(program, args, options) {
  const child = start(program, args, options);
  const code = await Promise.race([child.failed, child.closed]);
  if (code !== 0) throw new Error(`${program} ${args.join(' ')} failed with code ${code}.`);
}

// Starts a server that writes its address to file descriptor 3 once it is ready.
async function serve(program, args, env) {
  const server = start(program, args, { env, stdio: ['ignore', 'ignore', 'inherit', 'pipe'] });
  const address = new Promise((resolve) => {
    server.stdio[3].once('data', (data) => resolve(String(data).trim()));
  });
  const closed = server.closed.then(() => {
    throw new Error(`${program} closed before it was ready.`);
  });
  closed.catch(() => {});
  return Promise.race([address, server.failed, closed]);
}

// The tests move windows and press keys, so Linux always gets its own display.
// D-Bus services inherit the bus's environment, so the bus gets a throwaway
// home: none of them may reach this login's files or session.
async function virtualDesktop() {
  throwaway = createThrowawayFolder();
  const real = { ...process.env };
  for (const name of ['WAYLAND_DISPLAY', 'XAUTHORITY', 'DBUS_SESSION_BUS_ADDRESS']) delete real[name];
  const screen = ['-screen', '0', '1280x800x24', '-nolisten', 'tcp'];
  real.DISPLAY = `:${await serve('Xvfb', ['-displayfd', '3', ...screen], real)}`;
  const isolated = { ...real, ...throwaway.env };
  const manager = start('openbox', ['--config-file', '/etc/xdg/openbox/rc.xml'], { env: isolated });
  await Promise.race([new Promise((resolve) => manager.once('spawn', resolve)), manager.failed]);
  const bus = await serve('dbus-daemon', ['--session', '--nofork', '--print-address=3'], isolated);
  return { ...real, XDG_RUNTIME_DIR: throwaway.runtime, DBUS_SESSION_BUS_ADDRESS: bus };
}

function stop() {
  stopping ??= (async () => {
    const children = [...running].reverse();
    for (const child of children) child.kill();
    const force = setTimeout(() => children.forEach((child) => child.kill('SIGKILL')), 5000);
    await Promise.all(children.map((child) => child.closed));
    clearTimeout(force);
    if (throwaway) await removeThrowawayFolder(throwaway.path);
  })();
  return stopping;
}

for (const signal of ['SIGINT', 'SIGTERM']) {
  process.on(signal, () => {
    process.exitCode = 1;
    void stop();
  });
}

try {
  if (!['linux', 'win32', 'darwin'].includes(process.platform)) {
    throw new Error('The desktop tests run on Linux X11, Windows and macOS.');
  }
  if (process.platform === 'darwin' &&
      !(process.env.GITHUB_ACTIONS === 'true' && process.env.RUNNER_ENVIRONMENT === 'github-hosted') &&
      process.env.NIMBLE_MACOS_DESKTOP_VM !== '1') {
    throw new Error('Run the macOS desktop suite on GitHub-hosted runners or in an isolated macOS VM only.');
  }
  rmSync(report, { recursive: true, force: true });
  if (process.env.NIMBLE_DESKTOP_TESTS_KEEP_DIST !== '1') {
    await run(process.execPath, [process.env.npm_execpath, 'run', 'build']);
  }
  const companion = windows ? ['--bin', 'nimble-cli'] : [];
  await run('cargo', ['build', ...cargo, '--bin', 'nimble', ...companion, '--example', 'test-windows', '--test', 'desktop']);
  const env = process.platform === 'linux' ? await virtualDesktop() : process.env;
  await run('cargo', ['test', ...cargo, '--test', 'desktop', '--', ...process.argv.slice(2)], { env });
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
} finally {
  await stop();
}
