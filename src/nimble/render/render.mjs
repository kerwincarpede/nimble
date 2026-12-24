// Temporary: draws the real Workspace bar, panels, notices, Bench runs, Leader menu and Themes page
// in Chromium with sample data. See render/README.md.
import { createRequire } from 'node:module';
import { existsSync, mkdirSync, readFileSync, readdirSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const args = Object.fromEntries(process.argv.slice(2).map((arg) => { const [key, ...rest] = arg.replace(/^--/, '').split('='); return [key, rest.length ? rest.join('=') : 'true']; }));
const list = (key, fallback) => (args[key] ?? fallback).split(',');

const { chromium } = (() => {
  for (const from of [process.env.PLAYWRIGHT_FROM, '/opt/playwright-mcp/', root + '/'].filter(Boolean)) {
    try { return createRequire(join(from, 'x.js'))('playwright-core'); } catch { /* try the next place */ }
  }
  throw new Error('playwright-core was not found. Install it in a scratch folder and set PLAYWRIGHT_FROM to that folder.');
})();
const cache = join(homedir(), '.cache/ms-playwright');
const builds = existsSync(cache) ? readdirSync(cache).filter((name) => /^chromium-\d+$/.test(name)).sort() : [];
const executablePath = process.env.CHROME ?? ['chrome-linux64', 'chrome-linux'].flatMap((folder) => builds.map((build) => join(cache, build, folder, 'chrome'))).filter(existsSync).pop();

const read = (path) => eval(readFileSync(path, 'utf8').replace(/^\/\/.*\n/, ''));
const backend = read(join(root, '../nimble-docs/capture/backend.js'));
const scenes = read(join(here, 'scenes.js'));
const owner = JSON.parse(readFileSync(join(root, 'src/test/fixtures/bar-status-owner.json'), 'utf8'));

const places = [{ id: 'built-in', name: 'Built-in Retina Display', size: [1728, 1117] }, { id: 'studio', name: 'Studio Display', size: [2560, 1440] }];
const fitted = { ...owner, displays: owner.displays.map((display, at) => {
  const stretch = places[at].size[0] / display.size[0];
  const fit = (bars) => bars.map((bar) => ({ ...bar, frame: bar.frame.map((edge, side) => side % 2 ? edge : edge * stretch) }));
  return { ...display, ...places[at], bars: fit(display.bars), previews: Object.fromEntries(Object.entries(display.previews).map(([theme, bars]) => [theme, fit(bars)])) };
}) };

const themes = list('theme', 'folio,transit,tide');
const modes = list('mode', 'dark,light');
const palettes = list('palette', 'Original');
const edges = list('edge', 'top');
const notches = list('notch', 'none');
const panels = list('panel', 'none');
const scenesAsked = list('scene', 'default');
const widths = list('width', '1512').map(Number);
const height = Number(args.height ?? 900);
const what = args.what ?? 'bar';
const platform = args.platform ?? 'macos';
const widgets = args.widgets ?? 'default';
const hidden = args.percentages === 'off';
const out = resolve(args.out ?? join(root, '../../.playwright-mcp/render'));
const scale = Number(args.scale ?? 2);
const motion = args.motion === 'on' ? 'no-preference' : 'reduce';
const wait = Number(args.wait ?? 500);
mkdirSync(out, { recursive: true });

// A busy picture, so glass, rims and shadows show what they do over something real.
const picture = (light) => 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1440 900" preserveAspectRatio="xMidYMid slice"><defs><linearGradient id="s" x2="0" y2="1">${light ? '<stop stop-color="#bcd7f2"/><stop offset=".5" stop-color="#f3e3d3"/><stop offset="1" stop-color="#f7c9a4"/>' : '<stop stop-color="#16225e"/><stop offset=".45" stop-color="#4d5fd0"/><stop offset=".78" stop-color="#e79a9c"/><stop offset="1" stop-color="#ffd49a"/>'}</linearGradient></defs><rect width="1440" height="900" fill="url(#s)"/><path d="M0 640q190-120 400-40t430-60 610 50v310H0z" fill="${light ? '#8fb0c9' : '#3c4396'}"/><path d="M0 730q240-90 520-10t920-60v240H0z" fill="${light ? '#6a8fae' : '#262b66'}"/></svg>`);

const server = await createServer({ root, configFile: join(root, 'vite.config.ts'), logLevel: 'error', server: { port: 0, strictPort: false, hmr: false } });
await server.listen();
const url = `http://localhost:${server.httpServer.address().port}/`;
const mock = await server.ssrLoadModule('/src/test/mockBarSettings.ts');
const { themes: choices } = await (async () => {
  const paletteModule = await server.ssrLoadModule('/src/bar/themes/paletteChoices.ts');
  const themeModule = await server.ssrLoadModule('/src/bar/themes/themes.ts');
  return { themes: { option: (id, name) => paletteModule.paletteOf(themeModule.themeOf(id), name === 'Original' ? '' : name), names: (id) => paletteModule.paletteOptions(themeModule.themeOf(id)) } };
})();

function displayFor(theme, palette, edge, notch, width) {
  const camera = notch === 'camera' ? { width: 185, height: 32 } : undefined;
  const base = { id: 'built-in', name: 'Built-in Retina Display', size: [width, 982], origin: [0, 0], main: true, builtIn: true, kind: 'builtin', position: edge, ...(camera && { camera }), ...(notch === 'drawn' && { notch: 'notch' }) };
  const all = mock.CAPSULES;
  const enabled = widgets === 'all' ? all : widgets === 'default' ? null : widgets.split('+');
  const setup = { ...mock.ownerSetup(), theme, palettes: {}, displays: [enabled ? { ...base, widgets: all.map((id) => ({ id, enabled: enabled.includes(id) })) } : base] };
  if (hidden) setup.showPercentages = false;
  const { display } = mock.barsFor(setup, setup.displays[0], theme, edge)[0];
  const real = owner.displays[notch === 'none' ? 1 : 0].previews[theme][0].display;
  const { colours } = choices.option(theme, palette);
  const shape = { ...display.shape };
  if (edge === 'top') Object.assign(shape, { thickness: real.shape.thickness, margin: real.shape.margin, radius: real.shape.radius, length: real.shape.length });
  return { ...display, narrow: width < 1500, preset: { ...real.preset, ...(colours && { dark: colours.dark, light: colours.light }) }, shape };
}

const browser = await chromium.launch({ executablePath });
let shots = 0;
const problems = new Set();

async function shoot(name, mode, size, query, options, scene, after) {
  const context = await browser.newContext({ viewport: size, deviceScaleFactor: scale, colorScheme: mode, locale: 'en-GB', timezoneId: 'UTC', reducedMotion: motion });
  const page = await context.newPage();
  page.on('pageerror', (error) => problems.add(`${name}: ${error.message}`));
  await page.addInitScript(backend, { version: '1.0.0', theme: mode, barStatus: owner, ...options });
  if (scene) await page.addInitScript(scenes, scene);
  await page.goto(url + query, { waitUntil: 'load' });
  try {
    const clip = await after(page);
    await page.screenshot({ path: join(out, `${name}.png`), ...(clip && { clip }) });
    shots += 1;
  } catch (error) { problems.add(`${name}: ${error.message.split('\n')[0]}`); }
  for (const missing of await page.evaluate(() => window.__missing ?? [])) problems.add(`${name}: no sample for ${missing}`);
  await context.close();
}

const jobs = [];
const add = (...job) => jobs.push(() => shoot(...job));
const slug = (...parts) => parts.filter((part) => part && !['none', 'default', 'Original'].includes(part)).join('-').toLowerCase().replace(/[^a-z0-9+-]+/g, '-');
const named = (theme) => palettes[0] === 'all' ? ['Original', ...choices.names(theme).map(({ name }) => name).filter((name) => name && name !== 'Original')] : palettes;

for (const theme of themes) for (const mode of modes) for (const palette of named(theme)) {
  const { colours } = choices.option(theme, palette);
  if (what === 'menu') for (const scene of scenesAsked) {
    const parts = scene.split('+');
    const open = (key, label) => ({ type: 'action', key, action: { id: `go-${label}`, label, targets: { macos: { type: 'url', url: 'https://example.com' }, windows: { type: 'none' }, linux: { type: 'none' } } } });
    const group = { type: 'submenu', key: 'g', label: 'Go to', items: [open('m', 'Mail'), { type: 'submenu', key: 'w', label: 'Work projects', items: [open('a', 'Agenda'), open('s', 'Server'), open('d', 'Design files')] }, open('n', 'Notes')] };
    const items = parts.includes('long') ? Array.from({ length: 22 }, (_, i) => open('abcdefghijklmnopqrstuvwxyz'[i], i === 3 ? 'A command with a very long name' : `Command ${i + 1}`))
      : parts.includes('widest') ? ['NumpadEnter', 'PageUp', 'Insert', 'NumpadMultiply', 'F12', 'Space'].map((key) => open(key, 'Settings')).concat(group, open('Home', 'Browser'))
      : parts.includes('three') ? [open('F10', 'Browser'), open('F11', 'Code'), group, open('p', 'Photos'), open('F12', 'Tools'), open('Tab', 'Mail'), open('n', 'Notes')]
      : parts.includes('caps') ? [open('Space', 'Search'), open('ArrowLeft', 'Previous'), open('ArrowRight', 'Next'), group, open('Backquote', 'Terminal'), open('F12', 'Tools'), open('PageDown', 'Last page'), open('Comma', 'Settings')]
        : [open('b', 'Browser'), open('c', 'Code'), group, open('p', 'Photos')];
    const leader = scene === 'none' ? undefined : { id: 'main', name: 'Main', trigger: { key: 'MetaRight', mode: 'tap', holdMs: 300 }, helpMode: 'always', helpDelayMs: 0, items };
    add(slug('menu', theme, palette, scene, mode), mode, { width: 520, height: parts.includes('long') ? 480 : 330 }, '?window=overlay', { overlay: true, ...(leader && { leader }), look: { theme: { skin: theme, ...(colours && { dark: colours.dark, light: colours.light }) } } }, null, async (page) => {
      await page.addStyleTag({ content: `html { background: url("${picture(mode === 'light')}") center / cover !important; }` });
      await page.locator('.ov-tile').first().waitFor();
      await page.waitForTimeout(wait);
      for (const label of ['Go to', 'Work projects'].slice(0, parts.includes('nested') ? 2 : parts.includes('group') ? 1 : 0)) { await page.getByRole('button', { name: label }).click(); await page.waitForTimeout(wait); }
      if (parts.includes('hover')) { await page.locator('.ov-tile').nth(1).hover(); await page.waitForTimeout(wait); } else await page.mouse.move(2, 2);
    });
  }
  if (what === 'menu') continue;
  if (what === 'page') {
    const status = { ...fitted, theme, palettes: palette === 'Original' ? {} : { [theme]: palette }, displays: fitted.displays.map((entry) => ({ ...entry, bars: entry.previews[theme] })) };
    add(slug('page', theme, palette, mode), mode, { width: 1440, height: 1000 }, '', { view: 'live-workspaces', barStatus: status }, null, async (page) => {
      await page.getByRole('button', { name: /^Themes/ }).first().click();
      await page.waitForTimeout(900);
    });
    continue;
  }
  for (const edge of edges) for (const notch of notches) for (const width of widths) for (const panel of panels) for (const scene of scenesAsked) {
    const display = displayFor(theme, palette, edge, notch, width);
    const parts = scene.split('+');
    add(slug(theme, palette, edge, notch, widths.length > 1 && String(width), panel, scene, hidden && 'nopercent', widgets !== 'default' && widgets, mode), mode, { width, height }, '?window=bar', { bar: true }, { bar: true, display, scene: parts, platform }, async (page) => {
      await page.addStyleTag({ content: `html { background: url("${picture(mode === 'light')}") center / cover !important; }` });
      await page.locator('.workspace-bar').waitFor();
      await page.waitForTimeout(wait);
      const go = page.evaluate.bind(page);
      if (panel !== 'none') {
        const trigger = { overview: '.bar-workspace[aria-current], .bar-overflow', cpu: '.bar-system-cpu', memory: '.bar-system-memory', aiUsage: '.bar-ai-reading', battery: '.bar-device-battery', volume: '.bar-device-volume', clock: '.bar-device-clock', network: '.bar-network', bluetooth: '.bar-bluetooth', teams: '.bar-teams', github: '.bar-github' }[panel];
        const button = page.locator(trigger).first();
        await (await button.evaluate((node) => node.matches('button')) ? button : button.locator('xpath=ancestor-or-self::button[1] | .//button').first()).click();
        await page.locator('.bar-panel').waitFor();
        await page.waitForTimeout(wait + 500);
      }
      if (parts.includes('fail') && panel !== 'none') { await page.locator({ cpu: '.bar-system-footer button', memory: '.bar-system-footer button', aiUsage: '.bar-ai-panel .bar-btn', network: '.bar-network-settings', bluetooth: '.bar-bluetooth-settings', teams: '.bar-teams-open', volume: '.bar-device-output:last-child' }[panel] ?? '.bar-panel').last().click(); await page.waitForTimeout(wait); }
      if (parts.includes('error')) { await page.locator('.bar-workspace:not([aria-current])').first().click(); await page.waitForTimeout(wait); }
      if (parts.includes('caught')) { await go(() => window.__scene.catchBench()); await page.waitForTimeout(320); }
      if (parts.some((part) => /^bench(fail|done)$/.test(part))) { await go(() => window.__scene.finishBench()); await page.waitForTimeout(400); }
      const notice = parts.find((part) => /^notice(drop|bar|all|sent|step|sentbar)$/.test(part))?.slice(6);
      if (notice) {
        await go((style) => window.__scene.notice(['sent', 'step'].includes(style) ? 'drop' : style === 'sentbar' ? 'bar' : style, style.startsWith('sent') ? { sent: { window: 9, app: 'Browser', workspace: 'Plan' } } : style === 'step' ? { step: 'Undid Move left' } : {}), notice);
        await page.waitForTimeout(wait + 500);
      }
      if (parts.includes('hover')) { await page.locator('.bar-workspace:not([aria-current])').first().hover(); await page.waitForTimeout(wait); }
      if (parts.includes('focus')) { await page.locator('.bar-workspace').first().focus(); await page.keyboard.press('ArrowRight'); await page.waitForTimeout(wait); }
      if (args.full !== 'true' && panel !== 'none') {
        const box = await page.locator('.bar-panel').first().boundingBox();
        const pad = 26;
        const left = edge === 'left' ? 0 : Math.max(0, box.x - pad), right = edge === 'right' ? width : Math.min(width, box.x + box.width + pad);
        const top = edge === 'top' ? 0 : Math.max(0, box.y - pad), bottom = edge === 'bottom' ? height : Math.min(height, box.y + box.height + pad);
        return { x: left, y: top, width: right - left, height: bottom - top };
      }
      if (args.full === 'true' || edge === 'left' || edge === 'right') return undefined;
      const deep = parts.some((part) => /^(bench|caught|notice)/.test(part)) ? 190 : 70;
      return { x: 0, y: edge === 'bottom' ? height - deep : 0, width, height: deep };
    });
  }
}
if (args.list === 'true') console.log(`${jobs.length} pictures`);
const next = jobs.values();
await Promise.all(Array.from({ length: Number(args.jobs ?? 4) }, async () => { for (const job of next) await job(); }));
await browser.close();
await server.close();
console.log(`${shots} of ${jobs.length} pictures in ${out}`);
for (const problem of problems) console.log(problem);
