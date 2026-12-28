// Records the Workspace bar clips in ../public/videos from Nimble's production build, with sample data.
// 1. In src/nimble, run `npx vite build --outDir <dist>`.
// 2. node record-bar.mjs <dist folder> <chrome path> <out folder> [only clips starting with this]
// Needs playwright-core, which this package doesn't install, ffmpeg with libx264 and cwebp.
// The page is served from an https origin, because crypto.randomUUID needs one.
import { chromium } from 'playwright-core';
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { extname, join } from 'node:path';
const [dist, executablePath, out, only = ''] = process.argv.slice(2);
const backend = eval(readFileSync(new URL('./backend.js', import.meta.url), 'utf8').replace(/^\/\/.*\n/, ''));
const owner = JSON.parse(readFileSync(new URL('../../nimble/src/test/fixtures/bar-status-owner.json', import.meta.url), 'utf8'));
const ORIGIN = 'https://nimble.test/';
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.json': 'application/json' };

// A theme's bar on the built-in display, without the notch, from the fixture the app's own tests use.
const themed = (skin, extra = {}) => {
  const display = owner.displays[0].previews[skin][0].display;
  return { ...display, id: 'built-in', notchWidth: 0, notchHeight: 0, notchOffset: 0, ...extra };
};

// Runs after backend.js: answers what the bar needs beyond its readings, and draws a pointer, since videos leave it out.
const extras = (o) => {
  const base = window.__TAURI_INTERNALS__.invoke, handlers = [];
  const emit = (event, payload) => handlers.filter((h) => h.event === event).forEach((h) => window['_' + h.handler]({ event, id: 0, payload }));
  const tiles = { tiles: [[0, 0, .5, 1], [.5, 0, .5, .5], [.5, .5, .5, .5]], accordion: [[0, 0, .9, 1], [.05, 0, .9, 1], [.1, 0, .9, 1]], scrolling: [[-.3, 0, .45, 1], [.2, 0, .6, 1], [.85, 0, .45, 1]], zones: [[0, 0, .6, 1], [.6, 0, .4, .5], [.6, .5, .4, .5]] };
  const apps = { Code: ['Code', 'Terminal', 'Browser'], Design: ['Design', 'Notes'], Plan: ['Calendar', 'Mail'], Chat: ['Chat', 'Music'] };
  const layouts = { Code: 'tiles', Design: 'zones', Plan: 'tiles', Chat: 'accordion' }, override = {};
  let focused = 'Code', panel = null, revision = 10;
  const card = (name) => {
    const layout = override[name] ?? layouts[name];
    return { name, showing: name === focused, windows: apps[name].length, chord: `⌥ ${Object.keys(apps).indexOf(name) + 1}`, layout, layoutOverride: !!override[name], zoneLayoutName: layout === 'zones' ? 'Main and side' : null,
      tiles: apps[name].map((app, i) => { const [x, y, width, height] = tiles[layout][i]; return { id: i + 1, app, x, y, width, height }; }) };
  };
  const state = async () => {
    const s = await base('bar_state');
    s.revision = ++revision;
    s.workspaces.rows = s.workspaces.rows.map((r) => ({ ...r, focused: r.name === focused, showing: r.name === focused, windows: apps[r.name].length }));
    s.frontApp = { ...s.frontApp, name: apps[focused][0] };
    if (panel) s.panel = { session: revision, inset: 6, height: 800, overview: null, ...panel, ...(panel.id === 'overview' && { overview: { layoutChord: '⌥ ⇧ T', displays: [{ id: 'built-in', name: 'Built-in Retina Display', workspaces: Object.keys(apps).map(card) }] } }) };
    return s;
  };
  const push = async () => emit('bar://state-changed', await state());
  const X = {
    bar_state: state,
    bar_panel_open: ({ id }) => { const width = id === 'overview' ? 560 : id === 'aiUsage' ? 440 : 400; panel = { id, width, lastStart: id === 'overview' ? (innerWidth - width) / 2 : innerWidth - width - 6 }; setTimeout(push); },
    bar_panel_close: () => { panel = null; setTimeout(push); },
    bar_panel_closed: () => null, bar_panel_place: () => null, bar_parts_place: () => null, bar_panel_pin: () => null, bar_island_draw: () => null, bar_notice_place: () => null, bar_notice_expand: () => null, bar_bench_expand: () => null,
    bar_switch_workspace: ({ workspace }) => { focused = workspace; panel = null; setTimeout(push); },
    bar_set_workspace_layout: ({ workspace, layout }) => { if (layout) override[workspace] = layout; else delete override[workspace]; setTimeout(push); },
    set_volume: () => null, set_muted: () => null, set_audio_output: () => null,
    ...o.answers,
  };
  window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
    if (cmd === 'plugin:event|listen') handlers.push(args);
    if (o.debug) console.log('invoke', cmd, JSON.stringify(args ?? {}).slice(0, 120));
    const h = X[cmd];
    if (typeof h === 'function') return h(args ?? {});
    if (h !== undefined) return h;
    return base(cmd, args);
  };
  addEventListener('DOMContentLoaded', () => {
    const dot = document.createElement('div');
    dot.style.cssText = 'position:fixed;left:0;top:0;width:18px;height:18px;margin:-3px 0 0 -3px;z-index:2147483647;pointer-events:none;transition:transform .08s;background:no-repeat url("data:image/svg+xml,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18"><path d="M3 2l11 8-5 .6L6.6 16z" fill="#111" stroke="#fff" stroke-width="1.4" stroke-linejoin="round"/></svg>') + '")';
    document.documentElement.append(dot);
    addEventListener('mousemove', (e) => { dot.style.left = e.clientX + 'px'; dot.style.top = e.clientY + 'px'; }, true);
    addEventListener('mousedown', () => { dot.style.transform = 'scale(.85)'; }, true);
    addEventListener('mouseup', () => { dot.style.transform = ''; }, true);
  });
};

const sky = 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1440 900" preserveAspectRatio="xMidYMid slice"><defs><linearGradient id="s" x2="0" y2="1"><stop stop-color="#16225e"/><stop offset=".45" stop-color="#4d5fd0"/><stop offset=".78" stop-color="#e79a9c"/><stop offset="1" stop-color="#ffd49a"/></linearGradient></defs><rect width="1440" height="900" fill="url(#s)"/><path d="M0 640q190-120 400-40t430-60 610 50v310H0z" fill="#3c4396"/><path d="M0 730q240-90 520-10t920-60v240H0z" fill="#262b66"/><path d="M0 820q380-70 760 0t680-30v110H0z" fill="#14173d"/></svg>`);
mkdirSync(out, { recursive: true });

// Moves the drawn pointer to an element in a few steps, so the video shows it travel.
async function glide(page, locator, pause = 250) {
  const box = await locator.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 14 });
  await page.waitForTimeout(pause);
}

// Records the page through the DevTools screencast, which keeps the 2x pixels that Playwright's own recorder scales away.
async function clip(name, { display, answers = {}, viewport, crop, width, poster = 0 }, act) {
  if (!name.startsWith(only)) return;
  const raw = join(out, '.raw-' + name);
  rmSync(raw, { recursive: true, force: true });
  mkdirSync(raw);
  // A real 2x window rather than an emulated viewport, so the screencast sends every pixel.
  const browser = await chromium.launch({ executablePath, args: [`--window-size=${viewport.width},${viewport.height}`, '--force-device-scale-factor=2'] });
  const context = await browser.newContext({ viewport: null, colorScheme: 'dark', locale: 'en-GB', timezoneId: 'UTC' });
  await context.route(ORIGIN + '**', (route) => {
    const path = new URL(route.request().url()).pathname.replace(/^\/$/, '/index.html');
    try { route.fulfill({ body: readFileSync(join(dist, path)), contentType: TYPES[extname(path)] ?? 'application/octet-stream' }); } catch { route.fulfill({ status: 404 }); }
  });
  // The page's clock stops at the sample time, while its timers keep running.
  await context.clock.setFixedTime(new Date(NOW * 1000));
  const page = await context.newPage();
  page.on('pageerror', (e) => console.log(name, e.message));
  await page.addInitScript(backend, { barStatus: owner, bar: true, display, theme: 'dark', version: '1.0.0' });
  await page.addInitScript(extras, { answers, debug: !!process.env.DEBUG });
  if (process.env.DEBUG) page.on('console', (m) => console.log(name, m.text()));
  await page.goto(ORIGIN + '?window=bar');
  await page.addStyleTag({ content: `html { background: url("${sky}") center / cover !important; } .bar-cap, .bar-panel { backdrop-filter: blur(32px) saturate(1.45); }` });
  await page.mouse.move(viewport.width / 2, viewport.height - 40);
  await page.waitForTimeout(1200);
  const cdp = await context.newCDPSession(page), frames = [];
  cdp.on('Page.screencastFrame', ({ data, metadata, sessionId }) => {
    const file = join(raw, `${String(frames.length).padStart(5, '0')}.jpg`);
    writeFileSync(file, Buffer.from(data, 'base64'));
    frames.push({ file, at: metadata.timestamp });
    cdp.send('Page.screencastFrameAck', { sessionId }).catch(() => {});
  });
  await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 92, maxWidth: viewport.width * 2, maxHeight: viewport.height * 2 });
  await page.waitForTimeout(400);
  try { await act(page); } catch (e) { await page.screenshot({ path: join(out, name + '-failed.png') }); throw e; }
  const end = Date.now() / 1000;
  await cdp.send('Page.stopScreencast');
  await browser.close();
  // Each frame lasts until the next; the screencast sends one only when something changed.
  const list = frames.map((f, i) => `file '${f.file}'\nduration ${((frames[i + 1]?.at ?? end) - f.at).toFixed(4)}`).join('\n') + `\nfile '${frames.at(-1).file}'\n`;
  writeFileSync(join(raw, 'list.txt'), list);
  const [x, y, w, h] = crop.map((v) => v * 2);
  // The frames are JPEG, so the MP4 is full range: Chrome needs all three colour tags, or it plays it as limited range.
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'concat', '-safe', '0', '-i', join(raw, 'list.txt'), '-vf', `crop=${w}:${h}:${x}:${y},${width ? `scale=${width}:-2:flags=lanczos,` : ''}fps=30`, '-an', '-c:v', 'libx264', '-preset', 'veryslow', '-crf', '30', '-tune', 'stillimage', '-pix_fmt', 'yuv420p', '-bsf:v', 'h264_metadata=colour_primaries=1:transfer_characteristics=1:matrix_coefficients=5', '-movflags', '+faststart', join(out, name + '.mp4')]);
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-ss', String(poster), '-i', join(out, name + '.mp4'), '-frames:v', '1', join(out, name + '.png')]);
  execFileSync('cwebp', ['-quiet', '-q', '82', join(out, name + '.png'), '-o', join(out, name + '.webp')]);
  rmSync(join(out, name + '.png'));
  rmSync(raw, { recursive: true, force: true });
  console.log(name, 'done');
}

const W = 1440, H = 860;
// Invented AI usage at 09:41 on 14 May, the time backend.js shows, with Claude's session behind pace. Times are in seconds.
const NOW = Date.UTC(2026, 4, 14, 9, 41) / 1000;
const limit = (name, remaining, minutes, pace, behind = null, tone = 'ok') => ({ name, group: null, remaining, tone, resetsAt: NOW + minutes * 60, resetsInMinutes: minutes, pace, behind });
const account = (id, name, detail, limits, extra = {}) => ({ id, provider: id, name, detail, status: 'fresh', ageMinutes: 2, message: null, limits, warning: null, ...extra });
const balance = (id, name, percent, lim, tone = 'ok') => ({ id, provider: id, name, percent, tone, stale: false, ageMinutes: 2, limit: lim });
const aiUsage = {
  revision: 5, display: 'byProvider', refresh: { configured: true, running: false },
  summary: { percent: 34, tone: 'ok', stale: false, ageMinutes: 2, provider: 'Claude', limit: '5-hour', balances: [balance('claude', 'Claude', 34, '5-hour'), balance('codex', 'Codex', 88, '5-hour'), balance('copilot', 'Copilot', 81, 'Monthly')] },
  providers: [
    account('claude', 'Claude', 'Max', [limit('5-hour', 34, 130, 55, 21), limit('Weekly', 72, 5200, 52)], { warning: { limit: '5-hour', behind: 21, runsOutAt: NOW + 75 * 60 } }),
    account('codex', 'Codex', 'Plus', [limit('5-hour', 88, 250, 83), limit('Weekly', 58, 4600, 46)], { resets: 2 }),
    account('copilot', 'Copilot', null, [limit('Monthly', 81, 24500, null)]),
  ],
};
// Opening each reading's panel in turn, under Monolith.
await clip('bar-panels', { display: themed('monolith'), viewport: { width: W, height: H }, crop: [W - 600, 0, 600, 640], poster: 3.4 }, async (page) => {
  for (const label of [/^CPU/, /^Memory/, /^Battery/, /^Volume/, /^Clock/]) {
    const reading = page.getByRole('button', { name: label }).first();
    await glide(page, reading);
    await reading.click();
    await page.waitForTimeout(1500);
  }
  await page.keyboard.press('Escape');
  await page.mouse.move(W - 300, 560, { steps: 14 });
  await page.waitForTimeout(900);
});

// Opening the overview from the current Workspace, choosing Scrolling, then switching to another Workspace.
await clip('bar-overview', { display: themed('monolith'), viewport: { width: W, height: H }, crop: [W / 2 - 419, 0, 838, 430], width: 1520, poster: 2.2 }, async (page) => {
  const current = page.getByRole('button', { name: /^Workspace Code/ }).first();
  await glide(page, current);
  await current.click();
  await page.waitForTimeout(1300);
  const scrolling = page.getByRole('button', { name: /^Scrolling/ }).first();
  await glide(page, scrolling);
  await scrolling.click();
  await page.waitForTimeout(1300);
  const design = page.getByRole('button', { name: /Design/ }).last();
  await glide(page, design);
  await design.click();
  await page.waitForTimeout(1500);
  await page.mouse.move(W / 2, 480, { steps: 14 });
  await page.waitForTimeout(700);
});

// Opening AI usage under Ember, whose panel leads with the limit closest to running out.
await clip('bar-ai-usage', { display: themed('ember'), answers: { ai_usage: aiUsage, ai_usage_refresh: null }, viewport: { width: W, height: H }, crop: [0, 0, 470, 570], poster: 2.6 }, async (page) => {
  const ai = page.getByRole('button', { name: /^AI usage/ }).first();
  await glide(page, ai);
  await ai.click();
  await page.waitForTimeout(3200);
  await page.keyboard.press('Escape');
  await page.mouse.move(300, 600, { steps: 14 });
  await page.waitForTimeout(900);
});

// GitHub with two repositories: hovering shows the summary, a click opens the panel.
const secs = NOW, repo = 'https://github.com/northwind/';
const commits = (name, checks) => checks.map((check, i) => ({ oid: name + i, url: `${repo}${name}/commit/${i}`, check }));
const pr = (name, number, check, draft = false) => ({ number, url: `${repo}${name}/pull/${number}`, draft, check });
const github = {
  revision: 3, status: 'ready', login: 'sam', checkedAt: secs - 60, stale: false, checking: false,
  repositories: [
    { name: 'northwind/lens', card: { name: 'northwind/lens', url: repo + 'lens', pushedAt: secs - 50 * 60, branch: 'main', commits: commits('lens', ['passed', 'passed', 'passed', 'passed', 'passed', 'passed', 'passed', 'failed', 'failed', 'failed']), brokenSince: secs - 140 * 60, brokenAtLeast: false, failing: { name: 'Tests', url: repo + 'lens/actions' }, pullRequests: 6, drafts: 1, reviews: [pr('lens', 482, 'passed'), pr('lens', 479, 'running')], yours: [pr('lens', 485, 'failed'), pr('lens', 471, 'passed', true)], partial: false, issues: 23, assigned: 2 } },
    { name: 'northwind/atlas', card: { name: 'northwind/atlas', url: repo + 'atlas', pushedAt: secs - 3 * 3600, branch: 'main', commits: commits('atlas', ['passed', 'failed', 'passed', 'passed', 'passed', 'passed', 'passed', 'passed', 'passed', 'running']), brokenSince: null, brokenAtLeast: false, failing: null, pullRequests: 2, drafts: 0, reviews: [], yours: [pr('atlas', 96, 'passed')], partial: false, issues: 4, assigned: 0 } },
  ],
};
const monolith = themed('monolith');
const withGithub = { ...monolith, widgets: monolith.widgets.map((w) => (w.id === 'github' ? { ...w, enabled: true } : w)), shape: { ...monolith.shape, end: ['github', ...monolith.shape.end] } };
await clip('bar-github', { display: withGithub, answers: { github_reading: github, github_refresh: null, github_account: { status: 'ready', login: 'sam' } }, viewport: { width: W, height: H }, crop: [W - 720, 0, 720, 540], poster: 3 }, async (page) => {
  const mark = page.getByRole('button', { name: /^GitHub/ }).first();
  await glide(page, mark);
  await mark.click();
  await page.waitForTimeout(3400);
  await page.keyboard.press('Escape');
  await page.mouse.move(W - 300, 560, { steps: 14 });
  await page.waitForTimeout(900);
});

for (const f of readdirSync(out)) if (f.startsWith('.raw-')) rmSync(join(out, f), { recursive: true, force: true });

