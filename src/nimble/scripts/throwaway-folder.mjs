import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';

export function createThrowawayFolder() {
  const path = mkdtempSync(join(realpathSync(tmpdir()), 'nimble-desktop-'));
  const runtime = join(path, 'run');
  const home = join(path, 'home');
  for (const folder of [runtime, home]) mkdirSync(folder, { mode: 0o700 });
  return {
    path,
    runtime,
    env: {
      HOME: home,
      XDG_RUNTIME_DIR: runtime,
      XDG_CONFIG_HOME: join(home, '.config'),
      XDG_DATA_HOME: join(home, '.local', 'share'),
      XDG_CACHE_HOME: join(home, '.cache'),
      XDG_STATE_HOME: join(home, '.local', 'state'),
    },
  };
}

// Holds the home of every Nimble a Windows run starts. WebView2 keeps files in a
// home open for a while after its Nimble closes, so some homes outlive the suite.
export function createHomesFolder() {
  return mkdtempSync(join(realpathSync(tmpdir()), 'nd-'));
}

export async function removeHomesFolder(path, { limit = 30000, remove = (folder) => rmSync(folder, { recursive: true, force: true }) } = {}) {
  const deadline = Date.now() + limit;
  for (;;) {
    try {
      remove(path);
      return;
    } catch (error) {
      if (Date.now() >= deadline) {
        console.error(`Left ${path} in place: ${error.message}`);
        return;
      }
      await delay(Math.min(250, limit));
    }
  }
}

function unescapeMount(path) {
  return path.replace(/\\([0-7]{3})/g, (_, code) => String.fromCharCode(parseInt(code, 8)));
}

function hasMounts(path) {
  return readFileSync('/proc/self/mountinfo', 'utf8')
    .split('\n')
    .map((line) => unescapeMount(line.split(' ')[4] ?? ''))
    .some((mount) => mount === path || mount.startsWith(`${path}/`));
}

// D-Bus services can mount folders such as the document portal in here, and
// unmount them only after the bus has closed. Deleting through a live mount
// would delete what it shows, so a mounted folder is left in place, and rm
// stays on one file system in case a mount appears after the check.
export async function removeThrowawayFolder(path, limit = 5000) {
  try {
    const deadline = Date.now() + limit;
    while (hasMounts(path)) {
      if (Date.now() >= deadline) throw new Error('something is still mounted inside it.');
      await delay(100);
    }
    execFileSync('rm', ['-rf', '--one-file-system', '--', path], { stdio: 'pipe' });
  } catch (error) {
    console.error(`Left ${path} in place: ${error.message}`);
  }
}
