// Records the Start here videos in ../public/videos (setup, update, settings) from Nimble's production build, with the
// sample backend in backend.js. It films Chrome's screencast at twice the page's size, so text stays sharp.
// 1. In src/nimble: npx vite build --outDir <dist folder>
// 2. node record-start.mjs <dist folder> <chrome path> <out folder> <version> [only names starting with this]
// Needs playwright-core, which this package doesn't install, ffmpeg and cwebp. Each video is made in light and dark,
// as an MP4 with a WebP poster for ScreenVideo.astro.
import { chromium } from 'playwright-core';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { extname, join } from 'node:path';

const [dist, executablePath, out, version, only = ''] = process.argv.slice(2);
const backend = eval(readFileSync(new URL('./backend.js', import.meta.url), 'utf8').replace(/^\/\/.*\n/, ''));
const barStatus = JSON.parse(readFileSync(new URL('../../nimble/src/test/fixtures/bar-status-owner.json', import.meta.url), 'utf8'));
// Over http the page has no crypto.randomUUID, so the build is served on an https origin.
const ORIGIN = 'https://nimble.test/';
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.json': 'application/json' };

// Layered over backend.js: remembers what setup saves, offers an update, and draws the pointer, which videos leave out.
const extra = (o) => {
  const base = window.__TAURI_INTERNALS__.invoke;
  const workspaces = [], blank = (name) => ({ name, color: null, layout: null, displays: [], enter: [], leave: [], keys: [], benches: [], commands: [] });
  let tiling = null, leaders = null, enabled = !o.fresh, channel = 'stable';
  const edit = (change) => {
    const at = workspaces.findIndex(({ name }) => name === change.name);
    if (change.kind === 'create') workspaces.splice(change.position, 0, blank(change.name));
    if (change.kind === 'rename' && at >= 0) workspaces[at].name = change.target;
    if (change.kind === 'remove' && at >= 0) workspaces.splice(at, 1);
  };
  const tick = (ms) => new Promise((done) => setTimeout(done, ms));
  window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
    const request = args?.request, kind = request?.kind;
    if (o.fresh && cmd === 'live_workspace_request' && ['load', 'edit', 'manage', 'status'].includes(kind)) {
      if (kind === 'edit') edit(request.edit);
      if (kind === 'manage') enabled = request.action === 'enable';
      const live = await base(cmd, { request: { kind: 'load' } });
      const status = { ...live.status, enabled, ownership: enabled ? 'manager' : 'disabled' };
      return kind === 'status' ? status : { ...live, workspaces: [...workspaces], tiling: tiling ?? live.tiling, status };
    }
    if (cmd === 'runtime_request' && kind === 'saveNamespace' && request.namespace === 'tiling') { tiling = request.value; return { revision: 'r1' }; }
    if (cmd === 'leader_request' && kind === 'saveConfig') { leaders = request.config; return { revision: 'l1' }; }
    if (cmd === 'leader_request' && kind === 'load' && leaders) return { ...(await base(cmd, args)), config: leaders };
    if (cmd === 'leader_request' && kind === 'recordTrigger') return null;
    if (cmd === 'workspace_request' && kind === 'openWindows' && o.running) {
      return { available: true, reason: null, displays: [], windows: o.running.map((name) => ({ app: { kind: 'bundleId', id: 'com.example.' + name }, appName: name })) };
    }
    if (cmd === 'manage_nimble') return false;
    if (cmd === 'update_channel') return channel;
    if (cmd === 'set_update_channel') { channel = args.channel; return null; }
    if (cmd === 'check_update') { await tick(900); return null; }
    if (cmd === 'fake_update' && o.update) return { current: o.version, version: o.update, date: '2026-12-18T09:00:00Z', changes: [{ version: o.update, items: o.changes }] };
    if (cmd === 'install_update') {
      const report = window['_' + args.onProgress.id], total = 28_400_000;
      for (let step = 0; step <= 40; step++) { report({ index: step, message: { downloaded: Math.round((total * step) / 40), total } }); await tick(110); }
      await tick(1e6);
    }
    return base(cmd, args);
  };
  addEventListener('DOMContentLoaded', () => {
    const pointer = document.createElement('div');
    pointer.innerHTML = '<svg viewBox="0 0 24 24" width="22" height="22"><path d="M5 2.5v16.2l4.3-3.9 2.8 6.4 3.1-1.4-2.8-6.2 5.9-.5z" fill="#fff" stroke="#000" stroke-width="1.5" stroke-linejoin="round"/></svg>';
    Object.assign(pointer.style, { position: 'fixed', left: '-40px', top: '-40px', zIndex: 2147483647, pointerEvents: 'none', transition: 'transform 90ms ease-out' });
    document.body.append(pointer);
    addEventListener('mousemove', (e) => { pointer.style.left = e.clientX - 5 + 'px'; pointer.style.top = e.clientY - 3 + 'px'; }, true);
    addEventListener('mousedown', () => { pointer.style.transform = 'scale(.86)'; }, true);
    addEventListener('mouseup', () => { pointer.style.transform = ''; }, true);
  });
};

const ffmpeg = (args) => {
  try { execFileSync('ffmpeg', ['-y', '-loglevel', 'error', ...args]); } catch (error) { throw new Error(String(error.stderr)); }
};
const size = { width: 1100, height: 700 }, DPR = 2, SCALE = 1.4, CRF = 26;
// Without a window this size the screencast sends smaller frames than the page.
const browser = await chromium.launch({ executablePath, args: [`--window-size=${size.width},${size.height}`, `--force-device-scale-factor=${DPR}`] });

// Chrome's screencast sends a frame whenever the page changes; ffmpeg holds each one until the next.
async function record(name, opts, steps, { crop = { x: 0, y: 0, ...size }, poster = 0 } = {}) {
  if (!name.startsWith(only)) return;
  for (const theme of ['light', 'dark']) {
    const dir = mkdtempSync(join(tmpdir(), `nimble-record-${name}-${theme}-`));
    const page = await browser.newPage({ viewport: size, deviceScaleFactor: DPR, colorScheme: theme, locale: 'en-GB', timezoneId: 'UTC' });
    await page.route(ORIGIN + '**', (route) => {
      const path = new URL(route.request().url()).pathname.replace(/^\/$/, '/index.html');
      route.fulfill({ body: readFileSync(join(dist, path)), contentType: TYPES[extname(path)] ?? 'application/octet-stream' });
    });
    page.on('pageerror', (e) => console.log(name, theme, e.message));
    await page.addInitScript(backend, { barStatus, ...opts, theme, version });
    await page.addInitScript(extra, { ...opts, version });
    await page.goto(ORIGIN);
    await page.mouse.move(size.width / 2, size.height - 40);
    await page.waitForTimeout(700);
    const frames = [], cdp = await page.context().newCDPSession(page);
    cdp.on('Page.screencastFrame', ({ data, metadata, sessionId }) => {
      const file = join(dir, `${String(frames.length).padStart(5, '0')}.jpg`);
      writeFileSync(file, Buffer.from(data, 'base64'));
      frames.push({ file, at: metadata.timestamp });
      cdp.send('Page.screencastFrameAck', { sessionId }).catch(() => {});
    });
    await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 95, maxWidth: size.width * DPR, maxHeight: size.height * DPR });
    await steps(page);
    await cdp.send('Page.stopScreencast');
    const end = Date.now() / 1000;
    const missing = await page.evaluate(() => [...new Set(window.__missing)]);
    if (missing.length) console.log(name, theme, 'missing', missing.join(' '));
    await page.close();
    const list = frames.map(({ file, at }, i) => `file '${file}'\nduration ${((frames[i + 1]?.at ?? end) - at).toFixed(3)}`);
    writeFileSync(join(dir, 'list.txt'), `${list.join('\n')}\nfile '${frames.at(-1).file}'\n`);
    // Frames come at the size Chrome chooses, so the crop is measured against the first one.
    const shown = Number(execFileSync('ffprobe', ['-v', 'error', '-select_streams', 'v', '-show_entries', 'stream=width', '-of', 'csv=p=0', frames[0].file]));
    const k = shown / size.width, { x, y, width, height } = crop, wide = Math.round((width * SCALE) / 2) * 2;
    // The frames are JPEG, so the MP4 is full range: Chrome needs all three colour tags, or it plays it as limited range.
    ffmpeg(['-f', 'concat', '-safe', '0', '-i', join(dir, 'list.txt'), '-an',
      '-vf', `fps=30,crop=${Math.round(width * k)}:${Math.round(height * k)}:${Math.round(x * k)}:${Math.round(y * k)},scale=${wide}:-2:flags=lanczos`, '-c:v', 'libx264', '-preset', 'veryslow', '-crf', String(CRF),
      '-tune', 'animation', '-pix_fmt', 'yuv420p', '-bsf:v', 'h264_metadata=colour_primaries=1:transfer_characteristics=1:matrix_coefficients=5', '-movflags', '+faststart', `${out}/${name}-${theme}.mp4`]);
    ffmpeg(['-ss', String(poster), '-i', `${out}/${name}-${theme}.mp4`, '-frames:v', '1', join(dir, 'poster.png')]);
    execFileSync('cwebp', ['-quiet', '-q', '82', join(dir, 'poster.png'), '-o', `${out}/${name}-${theme}.webp`]);
    rmSync(dir, { recursive: true });
  }
}

// Moves the pointer to a control in a few steps, then clicks it.
async function press(page, locator, pause = 500) {
  const box = await locator.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 14 });
  await page.waitForTimeout(220);
  await page.mouse.down();
  await page.mouse.up();
  await page.waitForTimeout(pause);
}

// Set it up my way on a new Mac: tile windows, Vim keys, three named Workspaces, a leader and two apps.
await record('setup', { view: 'live-workspaces', fresh: true, running: ['Browser', 'Code', 'Chat'] }, async (page) => {
  const button = (name) => page.getByRole('button', { name }).first();
  await page.waitForTimeout(2600);
  await press(page, button(/^Set it up my way/), 1200);
  await press(page, page.getByRole('radio', { name: 'Tile my windows' }), 700);
  await press(page, button(/^Continue/), 1300);
  await press(page, page.getByRole('button', { name: /^Focus right with/ }), 700);
  await page.waitForTimeout(900);
  await press(page, button(/^Continue/), 1100);
  await press(page, button('Remove a Workspace'), 600);
  for (const [at, name] of ['Code', 'Design', 'Plan'].entries()) {
    const field = page.getByLabel(`Workspace ${at + 1}`, { exact: true });
    await press(page, field, 150);
    await field.fill('');
    await page.keyboard.type(name, { delay: 70 });
  }
  await page.waitForTimeout(700);
  await press(page, button(/^Continue/), 1400);
  await press(page, page.getByRole('checkbox', { name: /Chat/ }).or(page.locator('.ob-apps li', { hasText: 'Chat' }).locator('input')).first(), 1000);
  await press(page, button(/^Finish/), 2200);
  await press(page, button(/^Continue/), 2200);
  await page.waitForTimeout(1600);
});

// An update arrives: the toolbar says so, the dialog lists what's new, and Install and restart shows its progress.
await record('update', { view: 'live-workspaces', update: '0.82.0', changes: [
  'Snap keys put a window in a third of the display.',
  'The Workspace bar shows your GitHub pull requests.',
  'The leader menu takes its look from your bar theme.',
] }, async (page) => {
  await page.waitForTimeout(1500);
  await press(page, page.getByRole('button', { name: /^Update available/ }), 2600);
  await press(page, page.getByRole('button', { name: 'Install and restart' }), 5200);
}, { crop: { x: 250, y: 0, width: 850, height: 580 }, poster: 3.5 });

// Settings: how Nimble starts, what it may do and where updates come from.
await record('settings', { view: 'live-workspaces' }, async (page) => {
  const section = (name) => page.getByRole('navigation', { name: 'Settings sections' }).getByRole('button', { name: new RegExp('^' + name) });
  await page.waitForTimeout(900);
  await press(page, page.getByRole('button', { name: 'Settings' }), 1800);
  await press(page, section('Appearance'), 1800);
  await press(page, section('Permissions'), 1700);
  await press(page, section('Updates'), 1200);
  await press(page, page.getByRole('radio', { name: 'Edge' }).or(page.getByRole('button', { name: 'Edge' })).first(), 2400);
}, { poster: 2.2 });

await browser.close();
