// Records the Bench videos in ../public/videos from Nimble's production build, with the sample data in backend.js.
// 1. In src/nimble, run `npx vite build --outDir <dist folder>`.
// 2. node record-benches.mjs <dist folder> <chrome path> <out folder> [only names starting with this]
// It writes <name>-<theme>.mp4 (H.264, no sound) and a .webp poster for each theme, for ScreenVideo. Copy them to ../public/videos.
// Needs playwright-core, which this package doesn't install, ffmpeg and cwebp.
import { chromium } from 'playwright-core';
import { readFileSync, writeFileSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { extname, join } from 'node:path';
const [dist, executablePath, out, only = ''] = process.argv.slice(2);
const backend = eval(readFileSync(new URL('./backend.js', import.meta.url), 'utf8').replace(/^\/\/.*\n/, ''));
const origin = 'https://nimble.test';
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.json': 'application/json' };

// Runs after backend.js and answers what a run needs: Launch, its progress, saving, and the windows open now.
function bench() {
  const internals = window.__TAURI_INTERNALS__;
  const sample = internals.invoke;
  const none = { type: 'unavailable' };
  const app = (name) => ({ kind: 'bundleId', id: 'com.example.' + name });
  const server = { id: 'shop-server', label: 'Start server', targets: { macos: { type: 'command', command: { mode: 'shell', script: 'npm run dev &', cwd: '/Users/you/shop', env: [], timeoutMs: 60000, maxOutputBytes: 65536 } }, windows: none, linux: none } };
  let saved = null, run = null;
  const where = (n) => (n === 'Terminal' ? 'Built-in Retina Display' : 'Studio Display');
  const progress = () => {
    const step = 1100, elapsed = Date.now() - run.at;
    const items = run.items.map((item, i) => {
      const state = elapsed >= (i + 1) * step ? (item.command ? 'completed' : 'handedOff') : elapsed >= i * step ? 'running' : 'pending';
      return { id: item.id, label: item.label, result: { state }, placements: state === 'handedOff' ? [{ state: 'restored', message: `Window restored on ${where(item.label)}.` }] : [] };
    });
    const done = elapsed >= run.items.length * step + 300;
    return { id: run.id, profileId: run.profile.id, profileName: run.profile.name, mode: 'activate', state: done ? 'finished' : 'running', items, layout: done ? { state: 'restored', message: 'All windows are in place.' } : null };
  };
  const windows = [
    ['Browser', 'Shop admin – Orders', 'studio', { x: 0, y: 0, width: 50, height: 100 }],
    ['Code', 'shop – index.tsx', 'studio', { x: 50, y: 0, width: 50, height: 100 }],
    ['Terminal', 'shop — npm run dev', 'built-in', { x: 0, y: 0, width: 100, height: 100 }],
    ['Chat', 'Team chat', 'built-in', { x: 55, y: 8, width: 45, height: 80 }],
    ['Music', 'Music', 'built-in', { x: 10, y: 20, width: 40, height: 60 }],
  ].map(([name, title, displayId, rect], i) => ({ id: `window-${i + 1}`, app: app(name), appName: name, title, displayId, rect }));
  internals.invoke = async (cmd, args) => {
    const request = args?.request;
    if (cmd !== 'workspace_request') return sample(cmd, args);
    switch (request.kind) {
      case 'load': {
        const loaded = await sample(cmd, args);
        if (!saved) saved = { ...loaded, config: { profiles: loaded.config.profiles.map((p) => (p.id === 'shop' ? { ...p, items: [server, ...p.items] } : p)) } };
        return saved;
      }
      case 'save':
        saved = { ...saved, revision: saved.revision + '+', config: request.config };
        return saved;
      case 'activate': {
        const profile = saved.config.profiles.find((p) => p.id === request.profileId);
        run = { id: (run?.id ?? 0) + 1, at: Date.now(), profile, items: profile.items.map((item) => ({ id: item.id, label: item.label, command: item.targets.macos.type === 'command' })) };
        return progress();
      }
      case 'activation':
        return run && progress();
      case 'openWindows': {
        const { displays } = await sample('workspace_request', { request: { kind: 'displays' } });
        return { available: true, reason: null, displays, windows };
      }
      default:
        return sample(cmd, args);
    }
  };
  // A pointer you can see in the recording, since the real one isn't drawn.
  addEventListener('DOMContentLoaded', () => {
    // The Workspace bar's own .bench-run and .bench-details rules also reach the Benches page. Keep the page as designed.
    const fix = document.createElement('style');
    fix.textContent = '.wi-sec.bench-run { position: relative; inset: auto; z-index: auto; pointer-events: auto; container-type: normal; } aside.bench-details:hover { text-decoration: none; }';
    document.head.append(fix);
    const dot = document.createElement('div');
    dot.style.cssText = 'position:fixed;z-index:2147483647;left:0;top:0;width:22px;height:22px;pointer-events:none;transition:transform .08s;translate:-4px -3px;';
    dot.innerHTML = '<svg viewBox="0 0 24 24" width="22" height="22"><path d="M5 3l14 9-6.5 1.2L9 19z" fill="#fff" stroke="#16181c" stroke-width="1.6" stroke-linejoin="round"/></svg>';
    document.body.append(dot);
    addEventListener('mousemove', (e) => { dot.style.left = e.clientX + 'px'; dot.style.top = e.clientY + 'px'; }, true);
    addEventListener('mousedown', () => (dot.style.transform = 'scale(.82)'), true);
    addEventListener('mouseup', () => (dot.style.transform = ''), true);
  });
}

const browser = await chromium.launch({ executablePath });
mkdirSync(out, { recursive: true });

async function record(name, story, size = { width: 1180, height: 740 }) {
  if (!name.startsWith(only)) return;
  for (const theme of ['light', 'dark']) {
    const context = await browser.newContext({ viewport: size, colorScheme: theme, locale: 'en-GB', timezoneId: 'UTC' });
    await context.route(origin + '/**', (route) => {
      const path = new URL(route.request().url()).pathname;
      const file = join(dist, path === '/' ? 'index.html' : path);
      try { route.fulfill({ body: readFileSync(file), contentType: types[extname(file)] ?? 'application/octet-stream' }); }
      catch { route.fulfill({ status: 404, body: '' }); }
    });
    const page = await context.newPage();
    page.on('pageerror', (e) => console.log(name, theme, e.message));
    await page.addInitScript(backend, { theme, view: 'workspaces' });
    await page.addInitScript(bench);
    await page.goto(origin + '/');
    await page.mouse.move(600, 420);
    await page.waitForTimeout(1200);
    // Chrome's screencast sends a frame whenever the page changes; each frame lasts until the next.
    const frames = mkdtempSync(join(tmpdir(), 'nimble-video-')), shots = [];
    const cdp = await context.newCDPSession(page);
    let filming = true;
    cdp.on('Page.screencastFrame', ({ data, metadata, sessionId }) => {
      if (!filming) return;
      const file = join(frames, `${String(shots.length).padStart(5, '0')}.jpg`);
      writeFileSync(file, Buffer.from(data, 'base64'));
      shots.push({ file, at: metadata.timestamp });
      cdp.send('Page.screencastFrameAck', { sessionId }).catch(() => {});
    });
    await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 92, maxWidth: size.width, maxHeight: size.height });
    await page.waitForTimeout(400);
    await story(page);
    const end = Date.now() / 1000;
    filming = false;
    await cdp.send('Page.stopScreencast');
    await context.close();
    const list = shots.map(({ file, at }, i) => `file '${file}'\nduration ${((shots[i + 1]?.at ?? end) - at).toFixed(3)}`).join('\n');
    writeFileSync(join(frames, 'list.txt'), `ffconcat version 1.0\n${list}\nfile '${shots.at(-1).file}'\n`);
    const video = join(out, `${name}-${theme}.mp4`);
    // The frames are JPEG, so the MP4 is full range: Chrome needs all three colour tags, or it plays it as limited range.
    execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'concat', '-safe', '0', '-i', join(frames, 'list.txt'), '-vf', `scale=${size.width}:${size.height},${crop[name] ?? 'null'},fps=24,format=yuv420p`,
      '-c:v', 'libx264', '-crf', '26', '-preset', 'slow', '-an', '-bsf:v', 'h264_metadata=colour_primaries=1:transfer_characteristics=1:matrix_coefficients=5', '-movflags', '+faststart', video]);
    // Chrome can send frames that leave out the bottom of the window, and scaling those to size stretches the picture.
    const [wide, high] = String(execFileSync('ffprobe', ['-v', 'error', '-select_streams', 'v', '-show_entries', 'stream=sample_aspect_ratio', '-of', 'csv=p=0', video])).split(':').map(Number);
    if (Math.abs(wide / high - 1) > 0.01) throw new Error(`${name}-${theme} came out stretched; record it again.`);
    execFileSync('ffmpeg', ['-y', '-loglevel', 'error', ...(poster[name] ? ['-ss', poster[name]] : ['-sseof', '-0.3']), '-i', video, '-frames:v', '1', join(frames, 'poster.png')]);
    execFileSync('cwebp', ['-quiet', '-q', '80', join(frames, 'poster.png'), '-o', video.replace(/mp4$/, 'webp')]);
    rmSync(frames, { recursive: true });
  }
}

/** Where to take a poster from, when the last frame isn't the one to show. */
const poster = { 'bench-new': '5.6', 'bench-place': '3.4' };
/** What each video keeps of the window, as an ffmpeg crop. */
const crop = { 'bench-launch': 'crop=806:400:0:53', 'bench-new': 'crop=840:700:170:100,scale=720:-2', 'bench-place': 'crop=902:560:278:180,scale=800:-2' };

/** Glides the pointer to a control, then clicks it. */
async function press(page, locator, pause = 350) {
  const box = await locator.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 18 });
  await page.waitForTimeout(pause);
  await locator.click();
}

await record('bench-launch', async (page) => {
  await press(page, page.locator('.wi-actions').getByRole('button', { name: 'Launch', exact: true }), 600);
  await page.mouse.move(900, 600, { steps: 20 });
  await page.waitForTimeout(5200);
  await press(page, page.getByText(/^Step results/));
  await page.waitForTimeout(2600);
});

await record('bench-new', async (page) => {
  await press(page, page.getByRole('button', { name: 'New', exact: true }));
  await page.waitForTimeout(900);
  await press(page, page.getByRole('button', { name: /^From what's open now/ }));
  await page.waitForTimeout(900);
  for (const name of ['Browser', 'Code', 'Terminal']) {
    await press(page, page.getByRole('checkbox', { name: new RegExp('^' + name) }), 200);
    await page.waitForTimeout(350);
  }
  await page.waitForTimeout(700);
  await press(page, page.getByRole('button', { name: /^Continue with/ }));
  await page.waitForTimeout(600);
  await page.keyboard.type('Client work', { delay: 70 });
  await page.waitForTimeout(500);
  await press(page, page.getByRole('button', { name: /Arrange windows/ }));
  await page.waitForTimeout(1600);
  await press(page, page.getByRole('button', { name: 'Create Bench' }));
  await page.waitForTimeout(1000);
}, { width: 1180, height: 900 });

/** Drags with the mouse from one point to another, slowly enough to see. */
async function drag(page, from, to) {
  await page.mouse.move(from.x, from.y, { steps: 18 });
  await page.waitForTimeout(300);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 40 });
  await page.waitForTimeout(700);
  await page.mouse.up();
}

const middle = async (locator, x = 0.5, y = 0.5) => {
  const box = await locator.boundingBox();
  return { x: box.x + box.width * x, y: box.y + box.height * y };
};

await record('bench-place', async (page) => {
  const laptop = page.locator('[data-drop-display="built-in"]');
  const studio = page.locator('[data-drop-display="studio"]');
  await drag(page, await middle(page.getByRole('button', { name: /^Terminal window/ }), 0.5, 0.12), await middle(laptop, 0.08, 0.5));
  await page.waitForTimeout(900);
  await drag(page, await middle(page.getByRole('button', { name: /^Code window/ }), 0.5, 0.12), await middle(studio, 0.92, 0.9));
  await page.waitForTimeout(900);
  await press(page, page.getByRole('button', { name: /^Code window/ }));
  await page.waitForTimeout(1200);
  await press(page, page.getByRole('button', { name: 'Right half', exact: true }));
  await page.waitForTimeout(1800);
});

await browser.close();
