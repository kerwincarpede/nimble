// Records the Leader Cuts videos in ../public/videos from Nimble's production build, with sample data, in light and dark.
// 1. Build the frontend: in src/nimble, `npx vite build --outDir <dist>`.
// 2. node record-leader.mjs <dist folder> <chrome path> <out folder> [only names starting with this]
// It writes <name>-<theme>.mp4 and a poster, <name>-<theme>.webp, for each video.
// Needs playwright-core, which this package doesn't install, and ffmpeg and cwebp on the PATH. Copied elsewhere to find
// playwright-core, it reads the sample data from the file BACKEND names.
// Chrome's screencast gives frames only when the page changes, so each frame is held until the next one. Its frames can
// come at 1x and leave out the bottom 87 px of the viewport, so each viewport is 87 px taller than what's kept.
import { chromium } from 'playwright-core';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { extname, join } from 'node:path';
const [dist, executablePath, out, only = ''] = process.argv.slice(2);
const backendFile = process.env.BACKEND ?? new URL('./backend.js', import.meta.url);
const backend = eval(readFileSync(backendFile, 'utf8').replace(/^\/\/.*\n/, ''));
const types = { '.js': 'text/javascript', '.css': 'text/css', '.html': 'text/html', '.png': 'image/png', '.svg': 'image/svg+xml', '.woff2': 'font/woff2' };

// A leader with a menu inside it, as in the Leader Cuts walkthrough.
const none = { type: 'unavailable' };
const on = (macos) => ({ macos, windows: none, linux: none });
const app = (key, label) => ({ type: 'action', key, action: { id: 'go-' + key, label, targets: on({ type: 'app', app: { kind: 'bundleId', id: 'com.example.' + label } }) } });
const leader = { id: 'main', name: 'Main', trigger: { key: 'MetaRight', mode: 'tap', holdMs: 300 }, helpMode: 'always', helpDelayMs: 0, items: [
	app('b', 'Browser'), app('c', 'Code'), app('m', 'Music'),
	{ type: 'action', key: 't', action: { id: 'go-t', label: 'Start server', targets: on({ type: 'command', command: { mode: 'argv', program: 'npm', args: ['run', 'dev'], cwd: null, env: [], timeoutMs: 60000, maxOutputBytes: 65536 } }) } },
	{ type: 'workspace', key: 's', label: 'Online shop', profileId: 'shop', mode: 'switch' },
	{ type: 'submenu', key: 'w', label: 'Writing', items: [app('c', 'Calendar'), { type: 'action', key: 'd', action: { id: 'go-d', label: 'Drafts', targets: on({ type: 'folder', path: '/Users/you/Drafts' }) } }, app('n', 'Notes')] },
] };

// A plain desktop behind the menu: a wallpaper and one window.
const desk = (dark) => 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 447"><defs><linearGradient id="s" x2="1" y2="1"><stop stop-color="${dark ? '#141a3a' : '#2b3a7a'}"/><stop offset=".55" stop-color="${dark ? '#3a4380' : '#6c78c9'}"/><stop offset="1" stop-color="${dark ? '#7a4d5c' : '#e9a8a0'}"/></linearGradient></defs><rect width="640" height="447" fill="url(#s)"/><rect x="60" y="60" width="330" height="320" rx="12" fill="${dark ? '#1e2026' : '#f4f5f8'}"/><path d="M60 90V72a12 12 0 0 1 12-12h306a12 12 0 0 1 12 12v18z" fill="${dark ? '#2a2d35' : '#e3e5ec'}"/><circle cx="80" cy="75" r="5" fill="#ef6b5e"/><circle cx="96" cy="75" r="5" fill="#f4be4f"/><circle cx="112" cy="75" r="5" fill="#61c554"/>${[250, 200, 270, 160, 240, 210, 230, 150, 220, 180].map((w, i) => `<rect x="90" y="${114 + i * 26}" width="${w}" height="9" rx="4.5" fill="${dark ? '#3a3e48' : '#cfd3de'}"/>`).join('')}</svg>`);

// A pointer people can see, since a screencast leaves it out.
const pointer = () => addEventListener('DOMContentLoaded', () => {
	const arrow = document.createElement('div');
	arrow.innerHTML = '<svg width="22" height="22" viewBox="0 0 24 24"><path d="M4 2l15 11-6.5 1 3.8 7.2-2.6 1.3-3.8-7.2L5 20z" fill="#fff" stroke="#111" stroke-width="1.5" stroke-linejoin="round"/></svg>';
	Object.assign(arrow.style, { position: 'fixed', left: '-40px', top: '-40px', zIndex: 2147483647, pointerEvents: 'none', margin: '-3px 0 0 -4px', transition: 'scale .1s' });
	document.body.append(arrow);
	addEventListener('pointermove', (e) => Object.assign(arrow.style, { left: e.clientX + 'px', top: e.clientY + 'px' }), true);
	addEventListener('pointerdown', () => (arrow.style.scale = '.85'), true);
	addEventListener('pointerup', () => (arrow.style.scale = '1'), true);
});

// Answers what running a key asks, and lets the script send the events Nimble's backend sends.
const events = () => {
	const internals = window.__TAURI_INTERNALS__;
	const invoke = internals.invoke;
	const heard = [];
	internals.invoke = async (cmd, args) => {
		if (cmd === 'plugin:event|listen') heard.push(args);
		if (cmd === 'leader_request' && ['run', 'handOff', 'dismiss', 'reveal'].includes(args?.request?.kind)) return null;
		return invoke(cmd, args);
	};
	window.__emit = (event, payload) => heard.filter((h) => h.event === event).forEach((h) => window['_' + h.handler]({ event, id: 0, payload }));
};

const browser = await chromium.launch({ executablePath });

async function record(name, { size, opts, query = '', crop, scale, poster }, play) {
	if (!name.startsWith(only)) return;
	for (const theme of ['light', 'dark']) {
		const page = await browser.newPage({ viewport: size, deviceScaleFactor: 2, colorScheme: theme, locale: 'en-GB', timezoneId: 'UTC' });
		page.on('pageerror', (e) => console.log(name, theme, e.message));
		// https, because crypto.randomUUID needs a secure origin.
		await page.route('https://nimble.test/**', (route) => {
			let path = new URL(route.request().url()).pathname;
			if (path === '/') path = '/index.html';
			try { route.fulfill({ body: readFileSync(join(dist, path)), contentType: types[extname(path)] ?? 'application/octet-stream' }); } catch { route.fulfill({ status: 404 }); }
		});
		await page.addInitScript(backend, { ...opts, theme: 'system', version: '1.0.0' });
		await page.addInitScript(events);
		await page.addInitScript(pointer);
		await page.goto('https://nimble.test/' + query);
		await page.waitForTimeout(1000);
		const frames = [];
		const cdp = await page.context().newCDPSession(page);
		cdp.on('Page.screencastFrame', ({ data, metadata, sessionId }) => {
			frames.push({ data, at: metadata.timestamp });
			cdp.send('Page.screencastFrameAck', { sessionId }).catch(() => {});
		});
		await play(page, theme, () => cdp.send('Page.startScreencast', { format: 'png', maxWidth: size.width * 2, maxHeight: size.height * 2 }).then(() => Date.now() / 1000));
		const end = Date.now() / 1000;
		await cdp.send('Page.stopScreencast');
		await page.close();
		encode(frames, end, join(out, `${name}-${theme}`), crop, scale, size.width, poster);
	}
}

/** `poster` is the second the poster is taken at, or the last frame. */
function encode(frames, end, file, [x, y, w, h], scale, width, poster) {
	const k = Buffer.from(frames[0].data, 'base64').readUInt32BE(16) / width;
	const dir = mkdtempSync(join(tmpdir(), 'nimble-video-'));
	const list = frames.map((frame, at) => {
		writeFileSync(join(dir, `${at}.png`), Buffer.from(frame.data, 'base64'));
		return `file '${at}.png'\nduration ${((frames[at + 1]?.at ?? end) - frame.at).toFixed(3)}`;
	});
	writeFileSync(join(dir, 'list.txt'), list.join('\n') + `\nfile '${frames.length - 1}.png'\n`);
	const filter = `crop=${w * k}:${h * k}:${x * k}:${y * k},scale=${Math.round(w * scale / 2) * 2}:-2:flags=lanczos,fps=30`;
	execFileSync('ffmpeg', ['-v', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', join(dir, 'list.txt'), '-vf', filter, '-an', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '30', '-preset', 'veryslow', '-tune', 'stillimage', '-movflags', '+faststart', file + '.mp4']);
	const still = poster === undefined ? frames.length - 1 : frames.findLastIndex((frame) => frame.at - frames[0].at <= poster);
	execFileSync('ffmpeg', ['-v', 'error', '-y', '-i', join(dir, `${still}.png`), '-vf', filter.replace(/,fps=30$/, ''), join(dir, 'poster.png')]);
	execFileSync('cwebp', ['-quiet', '-q', '82', join(dir, 'poster.png'), '-o', file + '.webp']);
	rmSync(dir, { recursive: true });
}

const wait = (page, ms) => page.waitForTimeout(ms);

// The leader menu opening, stepping into Writing and choosing Notes, then a key with nothing on it.
await record('leader-menu', { size: { width: 640, height: 447 }, opts: { overlay: true, leader, look: { theme: { skin: 'monolith' } }, menu: { motion: 'lively' } }, query: '?window=overlay', crop: [110, 120, 420, 230], scale: 1, poster: 2 }, async (page, theme, start) => {
	await page.addStyleTag({ content: `html { background: url("${desk(theme === 'dark')}") 0 0 / 640px 447px !important; }` });
	let capture = 1, seq = 0;
	const key = (k) => page.evaluate(([capture, seq, key]) => window.__emit('leader://native-input', { capture, seq, input: { kind: 'key', key } }), [capture, ++seq, k]);
	const open = () => { capture += 1; seq = 0; return page.evaluate(([leader, capture]) => window.__emit('leader://activate', { leader, revision: 'l1', path: [], capture }), [leader, capture]); };
	await key('Escape');
	await wait(page, 900);
	await start();
	await wait(page, 700);
	await open(); await wait(page, 1600);
	await key('w'); await wait(page, 1800);
	await key('n'); await wait(page, 1400);
	await open(); await wait(page, 1200);
	await key('x'); await wait(page, 1700);
	await key('Escape'); await wait(page, 900);
});

// Adding a cut: a dashed key, Open app, then an app from the list.
await record('add-a-cut', { size: { width: 1040, height: 927 }, opts: { view: 'leaders', saved: { 'nimble.leaderCuts.inspectorWidth': '740', 'nimble.leaderCuts.inspectorWidthCustom': 'true', 'nimble.leaderCuts.mapHeight': '0.5' } }, crop: [300, 56, 740, 784], scale: 1 }, async (page, theme, start) => {
	const mouse = async (target, click = true) => {
		await target.scrollIntoViewIfNeeded();
		const box = await target.boundingBox();
		await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 24 });
		await wait(page, 250);
		if (click) await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
	};
	await page.getByRole('button', { name: /^Keyboard:/ }).click();
	await page.getByRole('menuitemradio', { name: /MacBook keyboard/ }).click();
	await page.mouse.move(900, 600);
	await start();
	await wait(page, 600);
	await mouse(page.getByRole('button', { name: /^E,/ }).first()); await wait(page, 900);
	await mouse(page.getByRole('menuitem', { name: 'Open app' })); await wait(page, 1100);
	await mouse(page.getByRole('button', { name: /Choose from your apps/ })); await wait(page, 700);
	await page.keyboard.type('no', { delay: 140 }); await wait(page, 700);
	await mouse(page.getByRole('button', { name: /^Notes/ }).first()); await wait(page, 1200);
	await mouse(page.getByRole('button', { name: /^E,/ }).first(), false); await wait(page, 1600);
});

await browser.close();
