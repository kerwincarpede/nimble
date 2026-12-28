// Records the docs' short videos of Nimble's real settings pages, from its production build and the sample backend.
// 1. In src/nimble, run `npx vite build --outDir <dist>`.
// 2. node record.mjs <dist folder> <chrome path> <out folder> [only names starting with this]
// 3. Each recording lands in <out>/<name>-<theme>.webm. Convert it with ffmpeg; see the end of this file.
// Needs playwright-core, which this package doesn't install.
import { chromium } from 'playwright-core';
import { readFileSync, readdirSync, renameSync, mkdirSync, rmSync } from 'node:fs';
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
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.json': 'application/json' };
// Served on https, where crypto.randomUUID exists.
const origin = 'https://nimble.test/';
const browser = await chromium.launch({ executablePath });

async function record(name, size, script) {
  if (!name.startsWith(only)) return;
  for (const theme of ['light', 'dark']) {
    const dir = join(out, `.${name}-${theme}`);
    rmSync(dir, { recursive: true, force: true });
    mkdirSync(dir, { recursive: true });
    const context = await browser.newContext({ viewport: size, colorScheme: theme, locale: 'en-GB', timezoneId: 'UTC', recordVideo: { dir, size } });
    await context.route(origin + '**', (route) => {
      const path = new URL(route.request().url()).pathname.replace(/^\/$/, '/index.html');
      try { route.fulfill({ body: readFileSync(join(dist, path)), contentType: TYPES[extname(path)] ?? 'application/octet-stream' }); }
      catch { route.fulfill({ body: readFileSync(join(dist, 'index.html')), contentType: 'text/html' }); }
    });
    const page = await context.newPage();
    page.on('pageerror', (e) => console.log(name, theme, e.message));
    await page.addInitScript(backend, { barStatus, view: 'live-workspaces', theme, version: '1.0.0' });
    const started = Date.now();
    await page.goto(origin);
    await page.waitForTimeout(900);
    const marks = await script(page, () => Date.now() - started);
    await page.mouse.move(0, 0);
    await context.close();
    const [file] = readdirSync(dir);
    renameSync(join(dir, file), join(out, `${name}-${theme}.webm`));
    rmSync(dir, { recursive: true, force: true });
    console.log(name, theme, JSON.stringify(marks));
  }
}

// Edit scrolling, from Configure… on Scrolling: the preview follows each change.
await record('edit-scrolling', { width: 1180, height: 1000 }, async (page, now) => {
  const pause = (ms) => page.waitForTimeout(ms);
  await page.getByRole('button', { name: /Layout and spacing/ }).first().click();
  await pause(500);
  await page.getByRole('button', { name: 'Configure Scrolling' }).click();
  await page.mouse.move(1170, 990);
  await pause(900);
  const dialog = page.getByRole('dialog');
  const box = await dialog.boundingBox();
  const start = now();
  await pause(800);
  for (let i = 0; i < 2; i++) { await dialog.getByRole('button', { name: 'Next window' }).click(); await pause(1000); }
  for (const choice of ['Run off the edge', 'Fit the space', 'Show their left side']) {
    await dialog.getByRole('radio', { name: choice }).click();
    await pause(1400);
  }
  await dialog.getByRole('radio', { name: 'Another on the right' }).click();
  await pause(1600);
  await dialog.getByRole('radio', { name: 'One display' }).click();
  await pause(1400);
  return { start, box };
});
await browser.close();
// To make the MP4s in ../public/videos, cut the page load (`start`, in ms) and crop to `box`, for example:
// ffmpeg -ss 2.6 -i edit-scrolling-light.webm -an -vf "crop=1136:819:22:22,scale=960:-2,setparams=range=tv:colorspace=bt470bg" -c:v libx264 -crf 30 -preset slow -pix_fmt yuv420p -movflags +faststart edit-scrolling-light.mp4
// and a poster from its last frame: ffmpeg -sseof -0.1 -i edit-scrolling-light.mp4 -frames:v 1 -c:v libwebp edit-scrolling-light.webp
