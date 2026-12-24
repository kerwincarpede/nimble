// The sample apps, window layouts, springs and leader menu that the docs demos and walkthroughs share.
export const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
export const $ = (s, r = document) => r.querySelector(s);
export const $$ = (s, r = document) => [...r.querySelectorAll(s)];
export const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const lerp = (a, b, t) => a + (b - a) * t;
export const wait = (ms) => new Promise((r) => setTimeout(r, ms));

const code = (lines) => `<div class="ap ap-code">${lines.map((l, i) => `<s>${i + 1}</s><span>${l || ' '}</span>`).join('')}</div>`;
const pot = (bg, fg, d) => `<div class="pot" style="background:${bg}"><svg viewBox="0 0 60 60" fill="${fg}"><path d="${d}"/></svg></div>`;
const MUG = 'M12 14h30v6h4a9 9 0 0 1 0 22h-5a14 14 0 0 1-8 14H21a14 14 0 0 1-9-13zM42 26v10h4a5 5 0 0 0 0-10z';
const VASE = 'M24 6h12v10c0 5 12 10 12 24 0 10-6 16-9 18H21c-3-2-9-8-9-18 0-14 12-19 12-24z';
const BOWL = 'M6 26h48c0 16-9 25-17 28H23C15 51 6 42 6 26z';

export const APPS = {
  editor: { title: 'Code', dark: true, hue: '#4b62e3', body: code([
    '<b class="k1">import</b> { kiln } <b class="k1">from</b> <b class="k3">"./studio"</b>;', '', '<b class="k4">// Fire the glaze, then let it cool</b>',
    '<b class="k1">export async function</b> <b class="k2">fire</b>(pots) {', '  <b class="k1">const</b> batch = pots.filter(p => p.dry);', '  <b class="k1">await</b> kiln.<b class="k2">heat</b>(<b class="k5">1240</b>);',
    '  <b class="k1">for</b> (<b class="k1">const</b> pot <b class="k1">of</b> batch) {', '    pot.glaze = <b class="k3">"celadon"</b>;', '    <b class="k1">await</b> kiln.<b class="k2">load</b>(pot);', '  }', '  <b class="k1">return</b> kiln.<b class="k2">cool</b>({ hours: <b class="k5">9</b> });', '}',
    '', '<b class="k1">export const</b> shelves = [', '  { name: <b class="k3">"Mugs"</b>, count: <b class="k5">24</b> },', '  { name: <b class="k3">"Vases"</b>, count: <b class="k5">6</b> },', '  { name: <b class="k3">"Bowls"</b>, count: <b class="k5">18</b> },', '];']) },
  terminal: { title: 'Terminal', dark: true, hue: '#23262d', body: `<div class="ap ap-term"><b class="k3">~/clay-shop</b> npm run dev

  <b class="k1">ready</b> in 212 ms

  Local  <b class="k2">http://localhost:4321</b>

<b class="k4">10:42:07</b> /            200  6ms
<b class="k4">10:42:09</b> /mugs        200  4ms
<b class="k4">10:42:15</b> /vases       200  5ms
<b class="k3">~/clay-shop</b> ▍</div>` },
  browser: { title: 'Browser', hue: '#2c7a68', body: `<div class="ap ap-web"><header><span>Clay Shop</span><span>Basket 2</span></header><main><h4>Thrown by hand.</h4><div class="pots">${pot('#d9563f', '#f6d9b8', MUG)}${pot('#2c7a68', '#cfe8d6', VASE)}${pot('#f2a30f', '#5a3208', BOWL)}</div></main></div>` },
  chat: { title: 'Chat', hue: '#99486f', body: `<div class="ap ap-chat"><p><em style="background:#99486f">M</em><b>Mina</b><span>The new glaze photos are up.</span></p><p><em style="background:#2c7a68">J</em><b>Jo</b><span>That celadon! Put it on the home page.</span></p><p><em style="background:#4b62e3">A</em><b>Ade</b><span>On it. Give me ten minutes.</span></p><p><em style="background:#99486f">M</em><b>Mina</b><span>Kiln is at 1240. No peeking.</span></p></div>` },
  calendar: { title: 'Calendar', hue: '#d13b44', body: `<div class="ap ap-cal"><u></u><b>Mon 7</b><b>Tue 8</b><b>Wed 9</b>${[9, 10, 11, 12, 13].map((h, r) => `<u style="grid-row:${r + 2};grid-column:1">${h}:00</u>`).join('')}<div class="ev" style="grid-area:2/2/4/3;background:#4b62e3;color:#fff">Glaze test</div><div class="ev" style="grid-area:3/3/4/4;background:#f2a30f;color:#1c1304">Stand-up</div><div class="ev" style="grid-area:4/4/6/5;background:#2c7a68;color:#fff">Open studio</div><div class="ev" style="grid-area:5/3/6/4;background:#99486f;color:#fff">Photos</div></div>` },
  design: { title: 'Design', hue: '#d9563f', body: `<div class="ap ap-draw"><svg viewBox="0 0 240 160" preserveAspectRatio="xMidYMid meet"><rect x="10" y="6" width="104" height="148" rx="6" fill="#d9563f"/><path d="${VASE}" transform="translate(16 38) scale(1.55)" fill="#f6d9b8"/><rect x="126" y="6" width="104" height="70" rx="6" fill="#2c7a68"/><path d="${BOWL}" transform="translate(148 8) scale(1)" fill="#cfe8d6"/><rect x="126" y="84" width="104" height="70" rx="6" fill="#f2a30f"/><path d="${MUG}" transform="translate(150 88) scale(1)" fill="#5a3208"/><rect x="126" y="6" width="104" height="70" fill="none" stroke="#4b62e3" stroke-width="1.6"/><g fill="#fff" stroke="#4b62e3" stroke-width="1.4"><rect x="123.500" y="3.500" width="5" height="5"/><rect x="227.500" y="3.500" width="5" height="5"/><rect x="123.500" y="73.500" width="5" height="5"/><rect x="227.500" y="73.500" width="5" height="5"/></g></svg></div>` },
  music: { title: 'Music', hue: '#a9761a', body: `<div class="ap ap-music"><div class="cover"><svg viewBox="0 0 60 60"><circle cx="42" cy="18" r="22" fill="#d9563f"/><path d="M0 42q15-14 30 0t30 0v18H0z" fill="#3d2a5c"/></svg></div><div><b>Slow Wheel</b><br><span style="opacity:.65">The Potters</span><div class="tr"></div></div></div>` },
  notes: { title: 'Notes', hue: '#c59a1b', body: `<div class="ap ap-notes"><h4>Before Friday</h4><ul><li class="d">Mix the celadon</li><li class="d">Photograph mugs</li><li>Price the vases</li><li>Write the shop page</li><li>Book the kiln</li></ul></div>` },
};

// Nimble's own windows and the bar's panels: screenshots taken by ../../capture.
const SHOTS = import.meta.glob('../shots/*.webp', { eager: true, query: '?url', import: 'default' });
const shotUrl = (n) => SHOTS[`../shots/${n}.webp`];
const pic = (n, cls = '') => `<div class="shot ${cls}" style="--l:url('${shotUrl(`${n}-light`)}');--d:url('${shotUrl(`${n}-dark`)}')"></div>`;
const page = (n, tall) => ({ title: 'Nimble', hue: '#16181c', body: pic(n, tall ? 'wide' : '') + (tall ? pic(tall, 'tall') : '') });
const panel = (n, cls = '') => `<div class="shot ${cls}" style="--l:url('${shotUrl(`panel-${n}`)}');--d:var(--l)"></div>`;
const frames = `<div class="runs">${[0, 1, 2].map((b) => [0, 1, 2, 3].map((r) => pic(`benches-${b}-${r}`, `run r${b}${r}`)).join('')).join('')}</div>`;
Object.assign(APPS, {
  benches: page('benches', 'benches-tall'), leaders: page('leader-cuts', 'leader-cuts-tall'), workspaces: page('workspaces'), layouts: page('layouts'), focus: { ...page('focus'), body: pic('focus', 'end') },
  run: { title: 'Nimble', hue: '#16181c', body: frames }, clock: { title: 'Nimble', cap: true, body: panel('clock-small') },
});
// The bar's panels in one window, so only the panel changes.
export const PANELS = ['cpu', 'memory', 'battery', 'sound', 'clock', 'ai', 'github'];
APPS.panels = { title: 'Nimble', cap: true, body: PANELS.map((n) => panel(n, `pn-${n}`)).join('') };
export const showPanel = (el, name) => $$('.shot', el).forEach((s) => s.classList.toggle('on', s.classList.contains(`pn-${name}`)));
// Every shipped theme's bar above its leader menu, in one window, so only the theme changes. `all` stacks every bar.
export const THEMES = ['monolith', 'ember', 'halo', 'capsule', 'overdrive', 'orchid', 'folio', 'transit', 'tide'];
APPS.themes = { title: 'Nimble', cap: true, body: `<div class="ap th" style="--n:${THEMES.length}">${THEMES.map((t, i) => `<div class="th-bar" data-t="${t}" style="--i:${i}">${pic(`bar-${t}`)}</div>`).join('')}${THEMES.map((t) => `<div class="th-menu" data-t="${t}">${pic(`menu-${t}`)}</div>`).join('')}</div>` };
export const showTheme = (el, theme) => {
  $('.th', el).classList.toggle('all', theme === 'all');
  $$('[data-t]', el).forEach((t) => t.classList.toggle('on', t.dataset.t === theme || (theme === 'all' && t.classList.contains('th-bar'))));
};
// Show one frame of a Bench run in the `run` window.
export const showRun = (el, bench, step) => $$('.run', el).forEach((r) => r.classList.toggle('on', r.classList.contains(`r${bench}${step}`)));

// Nimble's leader menu, at its real size. Pairs in each bar theme. Each key sits over its place in the screenshot: [key x, y, w, h, row x, y, w, h].
const MENU = {
  monolith: {"b":[45,52,30,24,36,44,168.5,40],"c":[45,92,30,24,36,84,168.5,40],"m":[45,132,30,24,36,124,168.5,40],"f":[45,172,30,24,36,164,168.5,40],"a":[228.5,52,30,24,219.5,44,168.5,40],"t":[228.5,92,30,24,219.5,84,168.5,40],"s":[228.5,132,30,24,219.5,124,168.5,40],"w":[228.5,172,30,24,219.5,164,168.5,40]},
  ember: {"b":[44,52,40,24,35,44,169.5,40],"c":[44,92,40,24,35,84,169.5,40],"m":[44,132,40,24,35,124,169.5,40],"f":[44,172,40,24,35,164,169.5,40],"a":[228.5,52,40,24,219.5,44,169.5,40],"t":[228.5,92,40,24,219.5,84,169.5,40],"s":[228.5,132,40,24,219.5,124,169.5,40],"w":[228.5,172,40,24,219.5,164,169.5,40]},
  halo: {"b":[45,52,34,24,36,44,168.5,40],"c":[45,92,34,24,36,84,168.5,40],"m":[45,132,34,24,36,124,168.5,40],"f":[45,172,34,24,36,164,168.5,40],"a":[228.5,52,34,24,219.5,44,168.5,40],"t":[228.5,92,34,24,219.5,84,168.5,40],"s":[228.5,132,34,24,219.5,124,168.5,40],"w":[228.5,172,34,24,219.5,164,168.5,40]},
  capsule: {"b":[45,52,28,24,36,44,168.5,40],"c":[45,92,28,24,36,84,168.5,40],"m":[45,132,28,24,36,124,168.5,40],"f":[45,172,28,24,36,164,168.5,40],"a":[228.5,52,28,24,219.5,44,168.5,40],"t":[228.5,92,28,24,219.5,84,168.5,40],"s":[228.5,132,28,24,219.5,124,168.5,40],"w":[228.5,172,28,24,219.5,164,168.5,40]},
  overdrive: {"b":[43,52,40,24,34,44,170.5,40],"c":[43,92,40,24,34,84,170.5,40],"m":[43,132,40,24,34,124,170.5,40],"f":[43,172,40,24,34,164,170.5,40],"a":[228.5,52,40,24,219.5,44,170.5,40],"t":[228.5,92,40,24,219.5,84,170.5,40],"s":[228.5,132,40,24,219.5,124,170.5,40],"w":[228.5,172,40,24,219.5,164,170.5,40]},
  orchid: {"b":[43,52,30,24,34,44,164.5,40],"c":[43,92,30,24,34,84,164.5,40],"m":[43,132,30,24,34,124,164.5,40],"f":[43,172,30,24,34,164,164.5,40],"a":[234.5,52,30,24,225.5,44,164.5,40],"t":[234.5,92,30,24,225.5,84,164.5,40],"s":[234.5,132,30,24,225.5,124,164.5,40],"w":[234.5,172,30,24,225.5,164,164.5,40]},
  folio: {"b":[44,53.5,26,24,38,46.5,160,38],"c":[44,92.5,26,24,38,85.5,160,38],"m":[44,131.5,26,24,38,124.5,160,38],"f":[44,170.5,26,24,38,163.5,160,38],"a":[232,53.5,26,24,226,46.5,160,38],"t":[232,92.5,26,24,226,85.5,160,38],"s":[232,131.5,26,24,226,124.5,160,38],"w":[232,170.5,26,24,226,163.5,160,38]},
  transit: {"b":[45,50,28,28,36,44,168.5,40],"c":[45,90,28,28,36,84,168.5,40],"m":[45,130,28,28,36,124,168.5,40],"f":[45,170,28,28,36,164,168.5,40],"a":[228.5,50,28,28,219.5,44,168.5,40],"t":[228.5,90,28,28,219.5,84,168.5,40],"s":[228.5,130,28,28,219.5,124,168.5,40],"w":[228.5,170,28,28,219.5,164,168.5,40]},
  tide: {"b":[44,52,28,24,35,44,169.5,40],"c":[44,92,28,24,35,84,169.5,40],"m":[44,132,28,24,35,124,169.5,40],"f":[44,172,28,24,35,164,169.5,40],"a":[228.5,52,28,24,219.5,44,169.5,40],"t":[228.5,92,28,24,219.5,84,169.5,40],"s":[228.5,132,28,24,219.5,124,169.5,40],"w":[228.5,172,28,24,219.5,164,169.5,40]},
};
export const MENU_SIZE = [424, 248];
export function leaderMenu(theme, onKey) {
  const el = document.createElement('div'), [w, h] = MENU_SIZE;
  el.className = 'lm'; el.dataset.theme = theme; el.style.cssText = `width:${w}px;height:${h}px`;
  el.innerHTML = pic(`menu-${theme}`) + Object.entries(MENU[theme]).map(([k, [x, y, kw, kh, rx, ry, rw, rh]]) => `<button type="button" data-k="${k.toUpperCase()}" aria-label="${k.toUpperCase()}" tabindex="-1" style="left:${rx}px;top:${ry}px;width:${rw}px;height:${rh}px"><i style="left:${x - rx}px;top:${y - ry}px;width:${kw}px;height:${kh}px"></i></button>`).join('');
  $$('button', el).forEach((b) => (b.onclick = () => onKey?.(b.dataset.k)));
  return el;
}

export function appWindow(id) {
  const a = APPS[id], el = document.createElement('div');
  el.className = `w${a.dark ? ' dark' : ''}${a.cap ? ' cap-w' : ''}`;
  el.dataset.id = id;
  el.setAttribute('aria-hidden', 'true');
  el.innerHTML = `<div class="w-bar"><i></i><i></i><i></i><span>${a.title}</span></div><div class="w-body" style="container-type:inline-size">${a.body}</div>`;
  return el;
}

// Layouts: each returns one { x, y, w, h, z } per window.
export function tiles(a, n, gap = 12, split = .56) {
  if (n === 1) return [{ ...a, z: 1 }];
  const w1 = (a.w - gap) * split, x2 = a.x + w1 + gap, w2 = a.w - w1 - gap, h = (a.h - gap * (n - 2)) / (n - 1);
  return [{ x: a.x, y: a.y, w: w1, h: a.h, z: 1 }, ...Array.from({ length: n - 1 }, (_, i) => ({ x: x2, y: a.y + i * (h + gap), w: w2, h, z: 1 }))];
}
export function accordion(a, n, front = 0, off = 46) {
  return Array.from({ length: n }, (_, i) => ({ x: a.x + i * off, y: a.y, w: a.w - (n - 1) * off, h: a.h, z: n - Math.abs(i - front) }));
}
export function scrolling(a, n, front = 0, gap = 12, show = .12) {
  const w = a.w * (1 - show * 2) - gap * 2, mid = a.x + a.w * show + gap;
  return Array.from({ length: n }, (_, i) => ({ x: i === front - 1 ? a.x : i === front + 1 ? mid + w + gap : mid, y: a.y, w, h: a.h, z: n - Math.abs(i - front) }));
}
export function zones(a, n, gap = 12) {
  const side = (a.w - gap * 2) * .27, mid = a.w - gap * 2 - side * 2, half = (a.h - gap) / 2;
  const all = [{ x: a.x + side + gap, y: a.y, w: mid, h: a.h }, { x: a.x, y: a.y, w: side, h: a.h }, { x: a.x + side + mid + gap * 2, y: a.y, w: side, h: half }, { x: a.x + side + mid + gap * 2, y: a.y + half + gap, w: side, h: half }];
  return all.slice(0, n).map((r) => ({ ...r, z: 1 }));
}

// A bundle of springs that share one clock.
export class Spring {
  constructor(v, k = 190, c = 23) { this.v = { ...v }; this.t = { ...v }; this.d = Object.fromEntries(Object.keys(v).map((n) => [n, 0])); this.k = k; this.c = c; }
  to(t) { Object.assign(this.t, t); if (reduced) this.jump(t); }
  jump(t) { Object.assign(this.v, t); Object.assign(this.t, t); for (const n in t) this.d[n] = 0; }
  step(dt) {
    let moving = false;
    for (let s = 0, n = Math.max(1, Math.ceil(dt / .008)), h = dt / n; s < n; s++)
      for (const p in this.v) { this.d[p] += ((this.t[p] - this.v[p]) * this.k - this.d[p] * this.c) * h; this.v[p] += this.d[p] * h; }
    for (const p in this.v) if (Math.abs(this.t[p] - this.v[p]) > .002 || Math.abs(this.d[p]) > .02) moving = true;
    return moving;
  }
}
export function loop(fn) {
  let last = performance.now();
  // Stops when fn returns false.
  const tick = (now) => { const more = fn(Math.min(.05, Math.max(0, now - last) / 1000), now); last = now; if (more !== false) requestAnimationFrame(tick); };
  requestAnimationFrame(tick);
}
