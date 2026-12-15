// Takes the screenshots in ../src/shots from Nimble's production build, with sample data.
// 1. Run `npm run build` in src/nimble and serve its dist folder.
// 2. node capture.mjs <dist url> <chrome path> <out folder> <version> [only names starting with this]
// 3. Convert each PNG to WebP.
// Needs playwright-core, which this package doesn't install.
import { chromium } from 'playwright-core';
import { readFileSync, writeFileSync } from 'node:fs';
const [url, executablePath, out, version, only = ''] = process.argv.slice(2);
const backend = eval(readFileSync(new URL('./backend.js', import.meta.url), 'utf8').replace(/^\/\/.*\n/, ''));
const owner = JSON.parse(readFileSync(new URL('../../nimble/src/test/fixtures/bar-status-owner.json', import.meta.url), 'utf8'));
const places = [{ id: 'built-in', name: 'Built-in Retina Display', size: [1728, 1117] }, { id: 'studio', name: 'Studio Display', size: [2560, 1440] }];
const barStatus = { ...owner, displays: owner.displays.map((display, at) => {
  const stretch = places[at].size[0] / display.size[0];
  const fit = (bars) => bars.map((bar) => ({ ...bar, frame: bar.frame.map((edge, side) => side % 2 ? edge : edge * stretch) }));
  return { ...display, ...places[at], bars: fit(display.bars), previews: Object.fromEntries(Object.entries(display.previews).map(([theme, bars]) => [theme, fit(bars)])) };
}) };
const browser = await chromium.launch({ executablePath });
async function shot(name, opts, size, query = '', after) {
  if (!name.startsWith(only)) return;
  for (const theme of opts.bar ? ['dark'] : ['light', 'dark']) {
    const page = await browser.newPage({ viewport: size, deviceScaleFactor: 2, colorScheme: theme, locale: 'en-GB', timezoneId: 'UTC', reducedMotion: 'reduce' });
    page.on('pageerror', (e) => console.log(name, theme, e.message));
    await page.addInitScript(backend, { barStatus, ...opts, theme, version });
    await page.goto(url + query);
    await page.waitForTimeout(900);
    if (after) await after(page);
    await page.screenshot({ path: `${out}/${name}${opts.bar ? '' : '-' + theme}.png`, omitBackground: !!opts.overlay, clip: opts.clip });
    const missing = await page.evaluate(() => [...new Set(window.__missing)]);
    if (missing.length) console.log(name, theme, 'missing', missing.join(' '));
    await page.close();
  }
}
const app = { width: 1180, height: 740 }, tall = { width: 620, height: 760 };
for (const [bench, name] of ['Online shop', 'Photo edit', 'Week ahead'].entries()) {
  const choose = (p) => p.getByRole('button', { name: new RegExp('^' + name) }).first().click().then(() => p.mouse.move(0, 0)).then(() => p.waitForTimeout(300));
  for (const run of [0, 1, 2, 3]) await shot(`benches-${bench}-${run}`, { view: 'workspaces', bench, run }, app, '', bench ? choose : null);
}
await shot('benches', { view: 'workspaces' }, app);
await shot('benches-tall', { view: 'workspaces' }, tall);
await shot('leader-cuts', { view: 'leaders' }, app);
await shot('leader-cuts-tall', { view: 'leaders' }, tall);
await shot('workspaces', { view: 'live-workspaces' }, app);
await shot('layouts', { view: 'live-workspaces' }, app, '', (p) => p.getByRole('button', { name: /Layout and spacing/ }).first().click().then(() => p.waitForTimeout(500)));
await shot('focus', { view: 'live-workspaces' }, app, '', (p) => p.getByRole('button', { name: /^Themes/ }).first().click().then(() => p.getByRole('button', { name: 'Change window focus' }).click()).then(() => p.waitForTimeout(500)));
// Setup on a new computer, then Change key style with the Nimble style picked.
const onward = (name) => (p) => p.getByRole('button', { name }).first().click().then(() => p.waitForTimeout(700));
await shot('setup', { view: 'live-workspaces', fresh: true }, app);
await shot('setup-keys', { view: 'live-workspaces', fresh: true }, app, '', (p) => onward(/^Set it up my way/)(p).then(() => onward(/^Continue/)(p)));
// Each menu at the size Nimble gives its window (Style::size in menu.rs), and where its keys are.
const keys = {};
for (const [style, width, height] of [['glassList', 520, 360], ['keyGrid', 626, 346], ['dock', 760, 84], ['ring', 340, 340]]) {
  await shot('menu-' + style, { overlay: true, menu: { style } }, { width, height }, '?window=overlay', async (p) => {
    keys[style] = await p.evaluate(() => Object.fromEntries([...document.querySelectorAll('button')].filter((b) => /^[abcfmstw]/.test(b.textContent) && b.offsetWidth).map((b) => { const r = (b.querySelector('kbd') ?? b).getBoundingClientRect(), t = b.getBoundingClientRect(), n = (v) => Math.round(v * 10) / 10; return [b.textContent[0], { key: [r.x, r.y, r.width, r.height].map(n), hit: [t.x, t.y, t.width, t.height].map(n) }]; })));
  });
}
if (Object.keys(keys).length) writeFileSync(`${out}/menu-keys.json`, JSON.stringify(keys));
// The Workspace bar with one panel open, over a drawn sky. macOS draws the glass, so the blur is added here.
const sky = 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1440 900" preserveAspectRatio="xMidYMid slice"><defs><linearGradient id="s" x2="0" y2="1"><stop stop-color="#16225e"/><stop offset=".45" stop-color="#4d5fd0"/><stop offset=".78" stop-color="#e79a9c"/><stop offset="1" stop-color="#ffd49a"/></linearGradient></defs><rect width="1440" height="900" fill="url(#s)"/><path d="M0 640q190-120 400-40t430-60 610 50v310H0z" fill="#3c4396"/><path d="M0 730q240-90 520-10t920-60v240H0z" fill="#262b66"/><path d="M0 820q380-70 760 0t680-30v110H0z" fill="#14173d"/></svg>`);
const W = 1600;
for (const [name, label, width, height, left] of [['cpu', /^CPU/, 700, 800], ['memory', /^Memory/, 700, 800], ['battery', /^Battery/, 700, 800], ['sound', /^Volume/, 700, 800], ['clock', /^Clock/, 700, 800], ['ai', /^AI/, 700, 850, 0], ['clock-small', /^Clock/, 440, 450]]) {
  await shot('panel-' + name, { bar: true, clip: { x: left ?? W - width, y: 0, width, height } }, { width: W, height: 900 }, '?window=bar', async (p) => {
    await p.addStyleTag({ content: `html { background: url("${sky}") center / cover !important; } .bar-cap, .bar-panel { backdrop-filter: blur(32px) saturate(1.45); }` });
    await p.getByRole('button', { name: label }).first().click();
    await p.mouse.move(700, 890); await p.waitForTimeout(900);
  });
}
await browser.close();
