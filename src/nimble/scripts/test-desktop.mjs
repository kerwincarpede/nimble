import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { putBackSettings } from './changed-settings.mjs';
import { failedCases, firstFailure, mergeReports, warning } from './desktop-retry.mjs';
import { createHomesFolder, createThrowawayFolder, removeHomesFolder, removeThrowawayFolder } from './throwaway-folder.mjs';

const project = join(dirname(fileURLToPath(import.meta.url)), '..');
const report = join(project, '..', '..', '.playwright-mcp', 'desktop-tests');
const windows = process.platform === 'win32';
const features = windows ? 'desktop-tests,windows-cli' : 'desktop-tests';
const cargo = ['--manifest-path', join('src-tauri', 'Cargo.toml'), '--features', features];
const running = new Set();
let throwaway;
let shortRuntime;
let homes;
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

// Leaves the suite beside the app, for a container or virtual machine to run.
function keepBinary() {
  const messages = execFileSync('cargo', ['test', ...cargo, '--test', 'desktop', '--no-run', '--message-format=json'], {
    cwd: project, encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'inherit'],
  });
  const built = messages.split('\n').filter(Boolean).map((line) => JSON.parse(line))
    .find((message) => message.target?.name === 'desktop' && message.executable);
  const kept = join(process.env.CARGO_TARGET_DIR ?? join(project, 'src-tauri', 'target'), 'debug', 'desktop-tests');
  copyFileSync(built.executable, kept);
  console.log(`Built ${kept}`);
}

async function run(program, args, options) {
  const child = start(program, args, options);
  const code = await Promise.race([child.failed, child.closed]);
  if (code !== 0) throw new Error(`${program} ${args.join(' ')} failed with code ${code}.`);
}

const suiteCommand = (prebuilt, chosen) => (prebuilt ? [prebuilt, chosen] : ['cargo', ['test', ...cargo, '--test', 'desktop', '--', ...chosen]]);

// Runs the cases the arguments choose and gives the suite's exit code.
function suite(prebuilt, chosen, env) {
  const child = start(...suiteCommand(prebuilt, chosen), { env });
  return Promise.race([child.failed, child.closed]);
}

// Runs the chosen cases, then the failed ones once more on the same desktop.
// A case that passes the second time is reported as flaky and does not fail
// the run. A case that fails twice does.
async function test(prebuilt, chosen, env) {
  const summary = join(report, 'report.md');
  const read = () => (existsSync(summary) ? readFileSync(summary, 'utf8') : '');
  if (await suite(prebuilt, chosen, env) === 0) return;
  const first = read();
  const failed = failedCases(first);
  if (failed.length === 0) throw new Error('The desktop tests failed.');
  // The second run writes its own report and screenshots over the first.
  for (const { screenshot } of failed) {
    if (screenshot && existsSync(join(report, screenshot))) renameSync(join(report, screenshot), join(report, firstFailure(screenshot)));
  }
  rmSync(summary);
  console.log(`\nRunning again: ${failed.map(({ name }) => name).join(', ')}`);
  const code = await suite(prebuilt, ['--exact', ...failed.map(({ name }) => name)], env);
  const joined = mergeReports(first, read());
  writeFileSync(summary, joined.text);
  for (const flaky of joined.flaky) console.log(warning(flaky));
  if (joined.failed.length > 0) throw new Error(`Failed twice: ${joined.failed.join(', ')}`);
  if (code !== 0) throw new Error('The desktop tests failed.');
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

function shaderCache() {
  return { MESA_SHADER_CACHE_DIR: join(throwaway.path, 'shaders') };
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
  const bus = await serve('dbus-daemon', ['--session', '--nofork', '--print-address=3'], isolated);
  const managers = {
    openbox: ['openbox', ['--config-file', '/etc/xdg/openbox/rc.xml']],
    xfwm4: ['xfwm4', ['--compositor=off']],
  };
  const [program, options] = managers[process.env.NIMBLE_DESKTOP_WINDOW_MANAGER ?? 'openbox'];
  const manager = start(program, options, { env: { ...isolated, DBUS_SESSION_BUS_ADDRESS: bus } });
  await Promise.race([new Promise((resolve) => manager.once('spawn', resolve)), manager.failed]);
  if (process.env.NIMBLE_DESKTOP_COMPOSITOR === '1') {
    const compositor = start('picom', ['--backend', 'xrender', '--config', '/dev/null'], { env: isolated });
    await Promise.race([new Promise((resolve) => compositor.once('spawn', resolve)), compositor.failed]);
  }
  return {
    ...real,
    ...shaderCache(),
    XDG_RUNTIME_DIR: throwaway.runtime,
    DBUS_SESSION_BUS_ADDRESS: bus,
    NIMBLE_DESKTOP_WINDOW_MANAGER_PID: String(manager.pid),
  };
}

// A headless Sway session for the layer-shell cases. Sway runs one command
// once it is ready, which writes the Wayland and IPC socket names.
async function swayDesktop() {
  throwaway = createThrowawayFolder();
  const real = { ...process.env };
  for (const name of ['DISPLAY', 'WAYLAND_DISPLAY', 'SWAYSOCK', 'XAUTHORITY', 'DBUS_SESSION_BUS_ADDRESS']) delete real[name];
  const isolated = { ...real, ...throwaway.env, XDG_RUNTIME_DIR: throwaway.runtime };
  const bus = await serve('dbus-daemon', ['--session', '--nofork', '--print-address=3'], isolated);
  const ready = join(throwaway.path, 'sway-ready');
  const config = join(throwaway.path, 'sway-config');
  writeFileSync(config, [
    'output HEADLESS-1 resolution 1280x800 position 0 0 bg #3a6ea5 solid_color',
    'output HEADLESS-2 resolution 1000x700 position 1280 0 bg #3a6ea5 solid_color',
    'focus output HEADLESS-1',
    'xwayland disable',
    `exec sh -c 'echo "$WAYLAND_DISPLAY $SWAYSOCK" > "${ready}"'`,
    '',
  ].join('\n'));
  const headless = { WLR_BACKENDS: 'headless', WLR_HEADLESS_OUTPUTS: '2', WLR_LIBINPUT_NO_DEVICES: '1', WLR_RENDERER: 'pixman' };
  const sway = start('sway', ['--config', config], { env: { ...isolated, ...headless, DBUS_SESSION_BUS_ADDRESS: bus } });
  const deadline = Date.now() + 20000;
  while (!existsSync(ready) || !readFileSync(ready, 'utf8').trim()) {
    if (Date.now() > deadline) throw new Error('Sway did not start within 20 seconds.');
    await Promise.race([new Promise((resolve) => setTimeout(resolve, 100)), sway.failed]);
  }
  const [wayland, socket] = readFileSync(ready, 'utf8').trim().split(' ');
  // Cargo and rustup need the real home; Nimble gets its own from the suite.
  return { ...real, ...shaderCache(), XDG_RUNTIME_DIR: throwaway.runtime, DBUS_SESSION_BUS_ADDRESS: bus, WAYLAND_DISPLAY: wayland, SWAYSOCK: socket, NIMBLE_DESKTOP_SESSION: 'sway' };
}

async function appears(check, failed, problem) {
  const deadline = Date.now() + 20000;
  for (;;) {
    const found = check();
    if (found) return found;
    if (Date.now() > deadline) throw new Error(problem);
    await Promise.race([new Promise((resolve) => setTimeout(resolve, 100)), failed]);
  }
}

// A real KWin with two outputs on its own session bus. Its outputs are windows
// on a private X display, where the suite can read the screen and press keys:
// without a graphics device KWin's virtual outputs cannot be captured.
async function kwinDesktop(virtual) {
  throwaway = createThrowawayFolder();
  const real = { ...process.env };
  for (const name of ['DISPLAY', 'WAYLAND_DISPLAY', 'XAUTHORITY', 'DBUS_SESSION_BUS_ADDRESS']) delete real[name];
  const session = { XDG_RUNTIME_DIR: throwaway.runtime, XDG_SESSION_TYPE: 'wayland', XDG_CURRENT_DESKTOP: 'KDE' };
  const isolated = { LANG: 'C.UTF-8', ...real, ...throwaway.env, ...session };
  session.DBUS_SESSION_BUS_ADDRESS = await serve('dbus-daemon', ['--session', '--nofork', '--print-address=3'], isolated);
  const output = ['--virtual'];
  if (!virtual) {
    session.NIMBLE_DESKTOP_SCREEN = `:${await serve('Xvfb', ['-displayfd', '3', '-screen', '0', '2560x800x24', '-nolisten', 'tcp'], real)}`;
    output.splice(0, 1, '--x11-display', session.NIMBLE_DESKTOP_SCREEN);
  }
  const socket = 'wayland-desktop-tests';
  const kwin = start('kwin_wayland', [...output, '--width', '1280', '--height', '800', '--output-count', '2', '--socket', socket, '--no-lockscreen'], {
    env: { ...isolated, ...session, QT_LOGGING_RULES: '*.debug=false' },
  });
  await appears(() => existsSync(join(throwaway.runtime, socket)), kwin.failed, 'KWin did not start within 20 seconds.');
  if (!virtual) {
    const screen = { env: { ...real, DISPLAY: session.NIMBLE_DESKTOP_SCREEN }, encoding: 'utf8' };
    const [second] = await appears(() => {
      const outputs = execFileSync('xwininfo', ['-root', '-children'], screen).match(/0x[0-9a-f]+(?= "KDE Wayland Compositor)/g) ?? [];
      return outputs.length === 2 && outputs;
    }, kwin.failed, 'KWin did not show its two outputs within 20 seconds.');
    execFileSync('xdotool', ['windowmove', second, '1280', '0'], screen);
  }
  // Set for apps only: KWin itself crashes on them without the rest of Plasma.
  const plasma = { KDE_FULL_SESSION: 'true', KDE_SESSION_VERSION: '6' };
  return { ...real, ...session, ...plasma, WAYLAND_DISPLAY: socket, NIMBLE_DESKTOP_SESSION: 'kwin' };
}

// A real Hyprland with two displays. It needs a graphics device, which the
// machine or virtual machine running this must have.
async function hyprlandDesktop() {
  throwaway = createThrowawayFolder();
  const real = { ...process.env };
  for (const name of ['DISPLAY', 'WAYLAND_DISPLAY', 'HYPRLAND_INSTANCE_SIGNATURE', 'XAUTHORITY', 'DBUS_SESSION_BUS_ADDRESS']) delete real[name];
  // Hyprland adds 80 characters to this folder, and a socket path holds 107.
  shortRuntime = mkdtempSync(join(tmpdir(), 'nd-'));
  const session = { XDG_RUNTIME_DIR: shortRuntime, XDG_SESSION_TYPE: 'wayland', XDG_CURRENT_DESKTOP: 'Hyprland' };
  const isolated = { ...real, ...throwaway.env, ...session };
  session.DBUS_SESSION_BUS_ADDRESS = await serve('dbus-daemon', ['--session', '--nofork', '--print-address=3'], isolated);
  const ready = join(throwaway.path, 'hyprland-ready');
  const config = join(throwaway.path, 'hyprland.lua');
  const second = 'HEADLESS-1';
  const monitors = ['', second].map((output, index) =>
    `hl.monitor({ output = "${output}", mode = "1280x800", position = "${index * 1280}x0", scale = 1 })`);
  writeFileSync(config, [
    ...monitors,
    'hl.config({',
    '  general = { gaps_in = 0, gaps_out = 0, border_size = 0 },',
    '  animations = { enabled = false },',
    '  decoration = { shadow = { enabled = false }, blur = { enabled = false } },',
    '  misc = { disable_hyprland_logo = true, disable_splash_rendering = true, background_color = "rgb(3a6ea5)" },',
    '  ecosystem = { no_update_news = true, no_donation_nag = true },',
    '})',
    `hl.on("hyprland.start", function() hl.exec_cmd([[sh -c 'echo "$WAYLAND_DISPLAY $HYPRLAND_INSTANCE_SIGNATURE" > "${ready}"']]) end)`,
    '',
  ].join('\n'));
  const hyprland = start('Hyprland', ['--config', config], {
    env: { ...isolated, ...session },
    stdio: ['ignore', 'ignore', 'inherit'],
  });
  await appears(() => existsSync(ready) && readFileSync(ready, 'utf8').trim(), hyprland.failed, 'Hyprland did not start within 20 seconds.');
  const [wayland, signature] = readFileSync(ready, 'utf8').trim().split(' ');
  Object.assign(session, { WAYLAND_DISPLAY: wayland, HYPRLAND_INSTANCE_SIGNATURE: signature });
  const hyprctl = (...args) => {
    try {
      return execFileSync('hyprctl', args, { env: { ...isolated, ...session }, encoding: 'utf8' });
    } catch {
      return '';
    }
  };
  await appears(() => {
    if (hyprctl('-j', 'monitors').includes(`"${second}"`)) return true;
    hyprctl('output', 'create', 'headless', second);
    return false;
  }, hyprland.failed, 'Hyprland did not add its second display within 20 seconds.');
  return { ...real, ...session, NIMBLE_DESKTOP_SESSION: 'hyprland' };
}

// A headless GNOME Shell with two displays and Nimble's extension, on its own
// session bus. GNOME Shell needs logind on the system bus, which a container
// lacks, so a stand-in answers on a private bus. `older` installs the
// extension from before the Workspace bar instead of the bundled one.
async function gnomeDesktop(older) {
  throwaway = createThrowawayFolder();
  const real = { ...process.env };
  for (const name of ['DISPLAY', 'WAYLAND_DISPLAY', 'XAUTHORITY', 'DBUS_SESSION_BUS_ADDRESS', 'DBUS_SYSTEM_BUS_ADDRESS']) delete real[name];
  const session = { XDG_RUNTIME_DIR: throwaway.runtime, XDG_SESSION_TYPE: 'wayland', XDG_CURRENT_DESKTOP: 'GNOME' };
  const isolated = { LANG: 'C.UTF-8', ...real, ...throwaway.env, ...session, GSETTINGS_BACKEND: 'keyfile' };
  const uuid = 'nimble@kerwincarpede.github.io';
  const source = older ? join(project, 'src-tauri', 'tests', 'desktop', 'gnome', 'older-extension') : join(project, 'src-tauri', 'gnome', uuid);
  cpSync(source, join(throwaway.env.XDG_DATA_HOME, 'gnome-shell', 'extensions', uuid), { recursive: true });
  const settings = join(throwaway.env.XDG_CONFIG_HOME, 'glib-2.0', 'settings');
  mkdirSync(settings, { recursive: true });
  writeFileSync(join(settings, 'keyfile'), [
    '[org/gnome/shell]',
    `enabled-extensions=['${uuid}']`,
    "welcome-dialog-last-shown-version='999'",
    '[org/gnome/desktop/interface]',
    'enable-animations=false',
    'enable-hot-corners=false',
    '',
  ].join('\n'));
  const bus = () => serve('dbus-daemon', ['--session', '--nofork', '--print-address=3'], isolated);
  const system = { DBUS_SYSTEM_BUS_ADDRESS: await bus() };
  const logind = start('python3', ['-m', 'dbusmock', '--system', '--template', 'logind'], { env: { ...isolated, ...system }, stdio: 'ignore' });
  await appears(() => {
    try {
      execFileSync('gdbus', ['call', '--system', '--dest', 'org.freedesktop.login1', '--object-path', '/org/freedesktop/login1', '--method', 'org.freedesktop.DBus.Peer.Ping'], { env: { ...isolated, ...system }, stdio: 'ignore' });
      return true;
    } catch {
      return false;
    }
  }, logind.failed, 'The stand-in for logind did not start within 20 seconds.');
  session.DBUS_SESSION_BUS_ADDRESS = await bus();
  const displays = ['--virtual-monitor', '1280x800', '--virtual-monitor', '1280x800'];
  const shell = start('gnome-shell', ['--headless', '--wayland', '--no-x11', '--unsafe-mode', ...displays], {
    env: { ...isolated, ...session, ...system },
    stdio: ['ignore', 'ignore', process.env.NIMBLE_DESKTOP_SHELL_LOG === '1' ? 'inherit' : 'ignore'],
  });
  const [socket] = await appears(() => {
    const sockets = readdirSync(throwaway.runtime).filter((name) => /^wayland-\d+$/.test(name));
    return sockets.length > 0 && sockets;
  }, shell.failed, 'GNOME Shell did not start within 20 seconds.');
  // Without a graphics device WebKit's DMA-BUF renderer draws a frame every few
  // seconds, so the bar's animations would never finish.
  const drawing = { WEBKIT_DISABLE_DMABUF_RENDERER: '1' };
  return { ...real, ...session, ...drawing, WAYLAND_DISPLAY: socket, NIMBLE_DESKTOP_SESSION: older ? 'gnome-older-extension' : 'gnome' };
}

function stop() {
  stopping ??= (async () => {
    const children = [...running].reverse();
    for (const child of children) child.kill();
    const force = setTimeout(() => children.forEach((child) => child.kill('SIGKILL')), 5000);
    await Promise.all(children.map((child) => child.closed));
    clearTimeout(force);
    if (windows) putBackSettings((flag) => spawnSync(...suiteCommand(process.env.NIMBLE_DESKTOP_TESTS_BINARY, [flag]), { cwd: project, stdio: 'inherit' }));
    if (throwaway) await removeThrowawayFolder(throwaway.path);
    if (homes) await removeHomesFolder(homes);
    if (shortRuntime) rmSync(shortRuntime, { recursive: true, force: true });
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
  const prebuilt = process.env.NIMBLE_DESKTOP_TESTS_BINARY;
  if (!prebuilt && process.env.NIMBLE_DESKTOP_TESTS_KEEP_DIST !== '1') {
    await run(process.execPath, [process.env.npm_execpath, 'run', 'build']);
  }
  const companion = windows ? ['--bin', 'nimble-cli'] : [];
  if (!prebuilt) await run('cargo', ['build', ...cargo, '--bin', 'nimble', ...companion, '--example', 'test-windows', '--test', 'desktop']);
  if (process.argv[2] === '--build') {
    keepBinary();
  } else {
    const sessions = {
      sway: swayDesktop, hyprland: hyprlandDesktop, kwin: () => kwinDesktop(false), 'kwin-virtual': () => kwinDesktop(true),
      gnome: () => gnomeDesktop(false), 'gnome-older-extension': () => gnomeDesktop(true),
    };
    const env = process.platform === 'linux' ? await (sessions[process.env.NIMBLE_DESKTOP_SESSION] ?? virtualDesktop)() : { ...process.env };
    if (windows) env.NIMBLE_DESKTOP_HOMES = homes = createHomesFolder();
    await test(prebuilt, process.argv.slice(2), env);
  }
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
} finally {
  await stop();
}
