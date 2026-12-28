// Records the Themes page and shoots the Workspace bar in each theme, from Nimble's production build with sample data.
// 1. In src/nimble: npx vite build --outDir <dist folder>
// 2. node themes.mjs <dist folder> <chrome path> <out folder> [page|bars]
// 3. Make the files the docs use:
//    ffmpeg -ss 1.8 -i themes-page-<light|dark>.webm -vf "crop=1120:484:285:186,fps=30" -c:v libx264 -crf 23 -preset slow -pix_fmt yuv420p -movflags +faststart -an ../public/videos/themes-page-<light|dark>.mp4
//    then a frame after Ember is chosen as its poster, ../public/videos/themes-page-<light|dark>.webp,
//    and cwebp -q 85 bar-<theme>-<light|dark>.png -o ../src/shots/bar-<theme>-<light|dark>.webp
// Needs playwright-core, which this package doesn't install. The page is served on an https origin, as crypto.randomUUID needs one.
import { chromium } from 'playwright-core';
import { existsSync, readFileSync, readdirSync, renameSync } from 'node:fs';
import { extname, join } from 'node:path';

const [dist, executablePath, out, only = ''] = process.argv.slice(2);
const backend = eval(readFileSync(new URL('./backend.js', import.meta.url), 'utf8').replace(/^\/\/.*\n/, ''));
const owner = JSON.parse(readFileSync(new URL('../../nimble/src/test/fixtures/bar-status-owner.json', import.meta.url), 'utf8'));
const places = [{ id: 'built-in', name: 'Built-in Retina Display', size: [1728, 1117] }, { id: 'studio', name: 'Studio Display', size: [2560, 1440] }];
const barStatus = { ...owner, displays: owner.displays.map((display, at) => {
  const stretch = places[at].size[0] / display.size[0];
  const fit = (bars) => bars.map((bar) => ({ ...bar, frame: bar.frame.map((edge, side) => side % 2 ? edge : edge * stretch) }));
  return { ...display, ...places[at], bars: fit(display.bars), previews: Object.fromEntries(Object.entries(display.previews).map(([theme, bars]) => [theme, fit(bars)])) };
}) };
const ORIGIN = 'https://nimble.test';
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.woff': 'font/woff', '.png': 'image/png', '.json': 'application/json' };

// Makes the sample backend remember the theme and colours the page chooses, and draws a pointer the video can show.
function remember() {
  const { invoke } = window.__TAURI_INTERNALS__;
  window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
    if (cmd !== 'bar_settings') return invoke(cmd, args);
    const status = await invoke(cmd, {});
    if (args?.theme) {
      status.theme = args.theme;
      for (const display of status.displays) display.bars = display.previews[args.theme] ?? display.bars;
    }
    if (args?.palette) status.palettes = { ...status.palettes, [args.palette.theme]: args.palette.name };
    return { ...status, displays: status.displays.map((display) => ({ ...display })) };
  };
  addEventListener('DOMContentLoaded', () => {
    const dot = document.createElement('div');
    dot.style.cssText = 'position:fixed;z-index:99999;left:0;top:0;width:18px;height:18px;margin:-9px 0 0 -9px;border-radius:50%;background:rgb(130 151 255 / 45%);border:2px solid #fff;box-shadow:0 1px 6px rgb(0 0 0 / 40%);pointer-events:none;transition:transform 120ms;transform:translate(-40px,-40px)';
    document.body.append(dot);
    addEventListener('mousemove', (event) => { dot.style.transform = `translate(${event.clientX}px, ${event.clientY}px)`; });
    addEventListener('mousedown', () => { dot.style.scale = '0.7'; });
    addEventListener('mouseup', () => { dot.style.scale = '1'; });
  });
}

const browser = await chromium.launch({ executablePath });

async function open(theme, size, options, extra = {}) {
  const context = await browser.newContext({ viewport: size, colorScheme: theme, locale: 'en-GB', timezoneId: 'UTC', ...extra });
  const page = await context.newPage();
  await page.route(`${ORIGIN}/**`, (route) => {
    let path = new URL(route.request().url()).pathname;
    if (path === '/') path = '/index.html';
    const file = join(dist, path);
    if (!existsSync(file)) return route.fulfill({ status: 404 });
    return route.fulfill({ body: readFileSync(file), contentType: TYPES[extname(file)] ?? 'application/octet-stream' });
  });
  page.on('pageerror', (error) => console.log(theme, error.message));
  await page.addInitScript(backend, { barStatus: structuredClone(barStatus), theme, version: '1.0.0', ...options });
  return { context, page };
}

// Glides the pointer to the middle of an element, as a person would.
async function point(page, locator, steps = 14) {
  const box = await locator.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps });
}

// The Themes page: point at each theme to try it on the map, then choose Ember.
for (const theme of only === 'bars' ? [] : ['dark', 'light']) {
  const size = { width: 1440, height: 900 };
  const { context, page } = await open(theme, size, { view: 'live-workspaces' }, { recordVideo: { dir: out, size } });
  await page.addInitScript(remember);
  await page.goto(ORIGIN + '/');
  await page.waitForTimeout(900);
  await page.getByRole('button', { name: /^Themes/ }).first().click();
  await page.waitForTimeout(600);
  await page.mouse.move(700, 300);
  await page.waitForTimeout(1200);
  const card = (name) => page.getByRole('radiogroup', { name: 'Theme', exact: true }).getByRole('radio', { name, exact: true });
  // Three themes show at a time: try the first page, turn to the other two, then come back.
  const turn = async (button) => {
    await point(page, page.getByRole('button', { name: button }));
    await page.mouse.down(); await page.mouse.up();
    await page.waitForTimeout(600);
  };
  for (const [next, names] of [[null, ['Ember', 'Halo']], ['Next themes', ['Dynamic Capsule', 'Overdrive', 'Orchid']], ['Next themes', ['Folio', 'Transit', 'Tide']]]) {
    if (next) await turn(next);
    for (const name of names) {
      await point(page, card(name));
      await page.waitForTimeout(1000);
    }
  }
  await turn('Previous themes');
  await turn('Previous themes');
  await point(page, card('Ember'));
  await page.waitForTimeout(500);
  await page.mouse.down(); await page.mouse.up();
  await page.waitForTimeout(1800);
  await page.mouse.move(1000, 760, { steps: 10 });
  await page.waitForTimeout(600);
  const video = page.video();
  await context.close();
  renameSync(await video.path(), join(out, `themes-page-${theme}.webm`));
}

// The Workspace bar in each theme, on a display without a notch.
const studio = barStatus.displays[1];
for (const skin of only === 'page' ? [] : ['monolith', 'ember', 'halo', 'capsule', 'overdrive', 'orchid', 'folio', 'transit', 'tide']) {
  for (const theme of ['dark', 'light']) {
    const { context, page } = await open(theme, { width: 1200, height: 720 }, { bar: true, display: { ...studio.previews[skin][0].display, id: 'built-in' } }, { deviceScaleFactor: 2, reducedMotion: 'reduce' });
    await page.goto(ORIGIN + '/?window=bar');
    await page.waitForTimeout(1200);
    await page.screenshot({ path: join(out, `bar-${skin}-${theme}.png`), omitBackground: true, clip: { x: 0, y: 0, width: 1200, height: 60 } });
    await context.close();
  }
}
await browser.close();
console.log(readdirSync(out).join('\n'));
