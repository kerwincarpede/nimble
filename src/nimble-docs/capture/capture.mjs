// Takes the screenshots in ../src/shots from Nimble's production build, with sample data.
// 1. Run `npm run build` in src/nimble and serve its dist folder.
// 2. node capture.mjs <dist url> <chrome path> <out folder> <version> [only names starting with this]
// 3. Convert each PNG to WebP: cwebp -q 82 <name>.png -o ../src/shots/<name>.webp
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
    const { scale = 2, ...viewport } = size;
    const page = await browser.newPage({ viewport, deviceScaleFactor: scale, colorScheme: theme, locale: 'en-GB', timezoneId: 'UTC', reducedMotion: 'reduce' });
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
// The Benches and Leader Cuts shots are smaller, at one and a half times the page's size.
const compact = { ...app, scale: 1.5 };
// As in record-benches.mjs: the Workspace bar's .bench-run rules also reach the Benches page and put the run over its heading.
const asDesigned = (p) => p.addStyleTag({ content: '.wi-sec.bench-run { position: relative; inset: auto; z-index: auto; pointer-events: auto; container-type: normal; }' });
for (const [bench, name] of ['Online shop', 'Photo edit', 'Week ahead'].entries()) {
  const choose = (p) => p.getByRole('button', { name: new RegExp('^' + name) }).first().click().then(() => p.mouse.move(0, 0)).then(() => p.waitForTimeout(300));
  const running = (p) => asDesigned(p).then(() => (bench ? choose(p) : null));
  for (const run of [0, 1, 2, 3]) await shot(`benches-${bench}-${run}`, { view: 'workspaces', bench, run }, compact, '', running);
}
await shot('benches', { view: 'workspaces' }, compact);
await shot('benches-tall', { view: 'workspaces' }, tall);
await shot('leader-cuts', { view: 'leaders' }, compact);
await shot('leader-cuts-tall', { view: 'leaders' }, tall);
await shot('workspaces', { view: 'live-workspaces' }, app);
// Nimble's own window width, where the two cards sit side by side, scaled to the others' picture size. It comes out a
// pixel tall, so convert it with: cwebp -q 82 -crop 0 0 2360 1480
const opening = { width: 1200, height: 753, scale: 2360 / 1200 };
await shot('layouts', { view: 'live-workspaces' }, opening, '', (p) => p.getByRole('button', { name: /Layout and spacing/ }).first().click().then(() => p.waitForTimeout(500)));
await shot('focus', { view: 'live-workspaces' }, app, '', (p) => p.getByRole('button', { name: /^Themes/ }).first().click().then(() => p.getByRole('button', { name: 'Change window focus' }).click()).then(() => p.waitForTimeout(500)));
// Setup on a new computer, then Change key style with the Vim style picked.
const onward = (name) => (p) => p.getByRole('button', { name }).first().click().then(() => p.waitForTimeout(700));
await shot('setup', { view: 'live-workspaces', fresh: true }, app);
await shot('setup-keys', { view: 'live-workspaces', fresh: true }, app, '', (p) => onward(/^Set it up my way/)(p).then(() => onward(/^Continue/)(p)));
// The menu in each bar theme, and where its keys are.
const keys = {};
for (const skin of ['monolith', 'ember', 'halo', 'capsule', 'overdrive', 'orchid', 'folio', 'transit', 'tide']) {
  await shot('menu-' + skin, { overlay: true, look: { theme: { skin } } }, { width: 424, height: 248 }, '?window=overlay', async (p) => {
    keys[skin] = await p.evaluate(() => Object.fromEntries([...document.querySelectorAll('.ov-tile')].map((b) => { const r = b.querySelector('kbd').getBoundingClientRect(), t = b.getBoundingClientRect(), n = (v) => Math.round(v * 10) / 10; return [b.textContent[0].toLowerCase(), [r.x, r.y, r.width, r.height, t.x, t.y, t.width, t.height].map(n)]; })));
  });
}
if (Object.keys(keys).length) writeFileSync(`${out}/menu-keys.json`, JSON.stringify(keys));
// The Workspace bar with one panel open, over a drawn sky. macOS draws the glass, so the blur is added here.
const sky = 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1440 900" preserveAspectRatio="xMidYMid slice"><defs><linearGradient id="s" x2="0" y2="1"><stop stop-color="#16225e"/><stop offset=".45" stop-color="#4d5fd0"/><stop offset=".78" stop-color="#e79a9c"/><stop offset="1" stop-color="#ffd49a"/></linearGradient></defs><rect width="1440" height="900" fill="url(#s)"/><path d="M0 640q190-120 400-40t430-60 610 50v310H0z" fill="#3c4396"/><path d="M0 730q240-90 520-10t920-60v240H0z" fill="#262b66"/><path d="M0 820q380-70 760 0t680-30v110H0z" fill="#14173d"/></svg>`);
const W = 1600;
// Monolith, Nimble's default theme, on a display without a notch, from the fixture the app's own tests use.
const monolith = { ...owner.displays[0].previews.monolith[0].display, id: 'built-in', notchWidth: 0, notchHeight: 0, notchOffset: 0 };
for (const [name, label, width, height, left] of [['cpu', /^CPU/, 700, 800], ['memory', /^Memory/, 700, 800], ['battery', /^Battery/, 700, 800], ['sound', /^Volume/, 700, 800], ['clock', /^Clock/, 700, 800], ['ai', /^AI/, 700, 850, 0], ['clock-small', /^Clock/, 440, 450]]) {
  await shot('panel-' + name, { bar: true, display: monolith, clip: { x: left ?? W - width, y: 0, width, height } }, { width: W, height: 900 }, '?window=bar', async (p) => {
    await p.addStyleTag({ content: `html { background: url("${sky}") center / cover !important; } .bar-cap, .bar-panel { backdrop-filter: blur(32px) saturate(1.45); }` });
    await p.getByRole('button', { name: label }).first().click();
    await p.mouse.move(700, 890); await p.waitForTimeout(900);
  });
}
await browser.close();
