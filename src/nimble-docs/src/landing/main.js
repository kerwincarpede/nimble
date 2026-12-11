import { $, $$, APPS, appWindow, showRun, showPanel, PANELS, leaderMenu, MENU_SIZE, tiles, accordion, scrolling, Spring, loop, reduced, wait, clamp } from './kit.js';
import { play } from './intro.js';
import { linkFiles, RELEASE_PAGE } from './release.js';

const desk = $('.desk'), bar = $('.bar'), pill = new Spring({ i: 0 }, 260, 24), ring = new Spring({ x: 0, y: 0, w: 100, h: 100, o: 0 }, 300, 30);
const wins = {};
const add = (id, el) => { wins[id] = { id, el, s: new Spring({ x: innerWidth / 2, y: innerHeight * 1.4, w: 420, h: 300, r: 0 }, 150 + Math.random() * 50, 19), on: false, z: 1 }; };
$$('.copy').forEach((el) => add(el.dataset.id, el));
Object.keys(APPS).forEach((id) => { const el = appWindow(id); desk.append(el); add(id, el); });

// One scene per Workspace: its windows in order, and the first tile's share of the width.
const BENCH = { shop: ['browser', 'editor', 'terminal'], photo: ['design', 'notes', 'music'], week: ['calendar', 'notes', 'music'] };
const scenes = [
  { ids: ['home', 'benches', 'clock', 'leaders'], split: .48, layout: 'tiles' },
  { ids: ['leader', 'browser'], split: .4, layout: 'tiles', steps: 6 },
  { ids: ['bench', 'run', ...BENCH.shop], split: .38, layout: 'tiles', steps: 3 },
  { ids: ['spaces', 'workspaces', 'editor', 'chat'], split: .36, layout: 'tiles', steps: 5 },
  { ids: ['bar', 'panels'], split: .4, layout: 'tiles', steps: 6 },
  { ids: ['glow', 'focus', 'editor', 'notes'], split: .4, layout: 'tiles', steps: 4 },
  { ids: ['get', 'leaders', 'calendar'], split: .6, layout: 'tiles' },
];
// Every stop on the page, in scroll order: [scene, step]
const STOPS = scenes.flatMap((s, i) => Array.from({ length: s.steps ?? 1 }, (_, n) => [i, n]));
let stop = -1, at = 0, landed = false;
let ws = -1, focus = 0, drag = null, messy = false, token = 0;
const narrow = () => innerWidth <= 820;
const area = () => ({ x: 12, y: 54, w: innerWidth - 24, h: innerHeight - 54 - (narrow() ? 58 : 60) });

function rects(sc) {
  const a = area(), n = sc.ids.length, centre = focus ? focus - 1 : Math.min(1, n - 2);
  if (narrow()) {
    const top = Math.round(a.h * (ws === 0 ? .66 : ws === 4 ? .5 : ws === 6 ? .74 : .56)), rest = { x: a.x, y: a.y + top + 10, w: a.w, h: a.h - top - 10 };
    const low = ws === 3 && sc.layout === 'tiles' ? tiles(rest, n - 1, 8, .56) : sc.layout === 'zones' ? tiles(rest, Math.min(2, n - 1), 8, .5) : sc.layout === 'scrolling' ? scrolling(rest, n - 1, centre, 8) : accordion(rest, n - 1, Math.max(0, focus - 1), 22);
    return [{ ...a, h: top, z: 9 }, ...Array.from({ length: n - 1 }, (_, i) => low[i] ?? { ...low[low.length - 1], z: 0 })];
  }
  const r = tiles(a, n, 12, sc.split);
  if (n > 2 && sc.layout !== 'tiles') { // the words keep their place; the layout changes beside them
    const rest = { x: r[1].x, y: a.y, w: r[1].w, h: a.h };
    if (sc.layout === 'accordion') return [r[0], ...accordion(rest, n - 1, Math.max(0, focus - 1))];
    if (sc.layout === 'scrolling') return [r[0], ...scrolling(rest, n - 1, centre)];
    const side = (rest.w - 24) * .25, mid = rest.w - 24 - side * 2, half = (rest.h - 12) / 2, right = rest.x + side + mid + 24;
    return [r[0], { ...rest, x: rest.x + side + 12, w: mid, z: 1 }, { ...rest, w: side, z: 1 }, { ...rest, x: right, w: side, h: n > 4 ? half : rest.h, z: 1 }, { ...rest, x: right, y: rest.y + half + 12, w: side, h: half, z: 1 }].slice(0, n);
  }
  if (n > 3) { // one big window over a row
    const top = (a.h - 12) * (ws === 2 ? .66 : .6), c = n - 2, w = (r[1].w - 12 * (c - 1)) / c, y = a.y + top + 12, h = a.h - top - 12;
    return [r[0], { ...r[1], h: top }, ...Array.from({ length: c }, (_, i) => ({ ...r[1], x: r[1].x + i * (w + 12), y, w, h }))];
  }
  return r;
}

const homeRects = () => { const was = ws; ws = 0; const r = rects(scenes[0]); ws = was; return r; };

function place(from = 1) {
  const sc = scenes[ws], rs = rects(sc);
  for (const w of Object.values(wins)) {
    const i = sc.ids.indexOf(w.id);
    if (i < 0) {
      if (w.on) w.s.to({ x: w.s.v.x, y: from > 0 ? -innerHeight * 1.1 : innerHeight * 1.2, r: from * -14 });
      w.on = false; continue;
    }
    const t = rs[i];
    if (!w.on) w.s.jump({ x: t.x + (i % 2 ? 60 : -60), y: from > 0 ? innerHeight * 1.15 + i * 90 : -t.h - 100 - i * 90, w: t.w, h: t.h, r: (i % 2 ? 1 : -1) * 13 });
    w.on = true; w.z = t.z + 2;
    if (drag?.w !== w) w.s.to({ ...pick(t), r: 0 });
  }
  markFocus();
}
const pick = ({ x, y, w, h }) => ({ x, y, w, h });
function markFocus() {
  const sc = scenes[ws], id = sc.ids[focus];
  const app = APPS[id];
  $('.front').classList.toggle('off', !app);
  $('.front b').textContent = app ? app.title : 'Nimble';
  $('.front').style.setProperty('--c', app ? app.hue : '#8297ff');
}

// Scrolling moves from stop to stop. A new scene changes Workspace; a new step changes what's on it.
function go(n) {
  if (n === stop) return;
  const [i, step] = STOPS[n], dir = n > stop ? 1 : -1; stop = n; at = step; token++;
  $('.cue').classList.toggle('off', n > 0);
  if (i !== ws) {
    ws = i; focus = 0; messy = false;
    pill.to({ i }); notice(null); $('[data-mess] span').textContent = 'Mess it up';
    $$('.notch a').forEach((a, n) => (n === i ? a.setAttribute('aria-current', 'true') : a.removeAttribute('aria-current')));
    $$('.copy').forEach((c, n) => { c.inert = n !== i; });
  }
  if (i === STOPS.at(-1)[0]) void linkFiles();
  menu(false); desk.classList.remove('spot'); $('.focus').dataset.mark = 'frame';
  $$('.steps li', $$('.copy')[i]).forEach((li, n) => { li.classList.toggle('on', n === step); li.classList.toggle('done', n < step); });
  (SHOW[i] ?? (() => place(dir)))(step, token, dir);
}
const SHOW = {
  async 1(step, t, dir) {
    const open = ['browser', 'browser', 'editor', 'design', 'browser', 'calendar'][step], key = [null, 'C', 'T'][step];
    menuEl.dataset.style = ['list', 'list', 'list', 'grid', 'dock', 'ring'][step];
    scenes[1].ids = ['leader', open]; focus = 1; place(dir);
    if (step === 0 && !reduced) { await wait(260); if (t !== token) return; keys(['Right ⌘']); await wait(620); if (t !== token) return; }
    menu(true);
    if (key) { await wait(reduced ? 0 : 620); if (t === token) fire(key); }
  },
  2: (step, t) => launch(['shop', 'photo', 'week'][step], t),
  3(step, t, dir) {
    scenes[3].ids = step < 4 ? ['spaces', 'workspaces', 'editor', 'chat'] : ['spaces', 'design', 'notes', 'music'];
    const m = ['tiles', 'accordion', 'scrolling', 'zones', 'tiles'][step]; scenes[3].layout = m; focus = m === 'scrolling' ? 2 : 1; place(dir);
    notice(step < 4 ? m[0].toUpperCase() + m.slice(1) : 'Workspace 2', m);
  },
  4(step, t, dir) { showPanel(wins.panels.el, PANELS[step]); focus = 1; place(dir); },
  5(step, t, dir) {
    focus = [1, 2, 3, 1][step]; place(dir); $('.focus').dataset.mark = ['frame', 'aura', 'spotlight', 'corners'][step];
    desk.classList.toggle('spot', step === 2); Object.values(wins).forEach((w) => w.el.classList.toggle('lit', w.id === scenes[5].ids[focus] || w.id === 'glow'));
  },
};

// The notch: layout changes and Bench progress
let noticeTimer;
const MINI = { tiles: [[0, 0, 22, 26], [24, 0, 16, 12], [24, 14, 16, 12]], accordion: [[0, 0, 32, 26], [4, 0, 32, 26], [8, 0, 32, 26]], scrolling: [[0, 0, 26, 26], [35, 0, 5, 26], [7, 0, 26, 26]], zones: [[11, 0, 18, 26], [0, 0, 9, 26], [31, 0, 9, 26]], run: [[0, 0, 19, 26], [21, 0, 19, 12], [21, 14, 19, 12]] };
function notice(text, shape = 'run', stay = 1700) {
  clearTimeout(noticeTimer);
  $('.drop').classList.toggle('on', !!text);
  if (!text) return;
  $('.drop span').textContent = text;
  $$('.mini i').forEach((el, i) => { const [l, t, w, h] = MINI[shape][i]; Object.assign(el.style, { left: `${l}px`, top: `${t}px`, width: `${w}px`, height: `${h}px` }); });
  noticeTimer = setTimeout(() => $('.drop').classList.remove('on'), stay);
}

const cycle = () => { const s = scenes[ws]; s.layout = { tiles: 'accordion', accordion: 'scrolling', scrolling: 'zones', zones: 'tiles' }[s.layout]; notice(s.layout[0].toUpperCase() + s.layout.slice(1), s.layout); place(); };

// Home: a mess, then one key
function scatter() {
  messy = true; const a = area(), sc = scenes[0];
  sc.ids.forEach((id, i) => {
    const w = wins[id], n = narrow(), W = n ? a.w * .8 : [a.w * .5, 430, 470, 330][i], H = n ? (i === 3 ? 124 : a.h * .46) : [a.h * .66, 330, 320, 130][i];
    const spot = [[.06, .22], [.5, .02], [.42, .5], [.68, .42]][i];
    w.on = true; w.z = [3, 4, 5, 6][i];
    w.s.to({ x: a.x + a.w * spot[0] * (n ? .3 : 1), y: a.y + a.h * spot[1], w: W, h: H, r: [-5, 7, -9, 12][i] });
  });
  $('[data-mess] span').textContent = 'Tidy up';
}
async function keys(list) {
  const hud = $('.hud');
  hud.innerHTML = list.map((k, i) => `<kbd class="kc ${i ? '' : 'lead'}">${k}</kbd>`).join('');
  hud.classList.add('on'); await wait(420);
  for (const k of hud.children) { k.classList.add('press'); await wait(210); }
  setTimeout(() => hud.classList.remove('on'), 420);
}
async function tidy() { const t = token; await keys(['Right ⌘', 'S']); if (t !== token) return; messy = false; $('[data-mess] span').textContent = 'Mess it up'; place(); }
$('[data-mess]').onclick = () => { if (messy) tidy(); else { scatter(); } };

// Leader Cuts
const ITEMS = { B: 'browser', C: 'editor', M: 'music', F: 'design', A: 'calendar', T: 'terminal', S: 'run', W: 'run' };
const menuEl = $('.menu');
const STYLE = { list: 'glassList', grid: 'keyGrid', dock: 'dock', ring: 'ring' };
function menu(on) {
  if (on) {
    const style = STYLE[menuEl.dataset.style], [w, h] = MENU_SIZE[style], r = rects(scenes[1])[1], phone = narrow();
    menuEl.replaceChildren(leaderMenu(style, (k) => fire(k, true)));
    const zoom = Math.min(1, (phone ? innerWidth - 24 : r.w - 40) / w, phone ? innerHeight * .36 / h : 1);
    menuEl.style.zoom = zoom;
    menuEl.style.left = `${(r.x + r.w / 2) / zoom}px`;
    menuEl.style.top = `${(phone ? Math.min(r.y + r.h / 2, innerHeight - 64 - h * zoom / 2) : r.y + r.h / 2) / zoom}px`;
  }
  menuEl.classList.toggle('on', on);
}
async function fire(k, mine) {
  const t = mine ? ++token : token, id = ITEMS[k];
  if (ws !== 1 || !id) return;
  $(`[data-k="${k}"]`, menuEl)?.classList.add('fire'); await wait(230); if (t !== token) return;
  if (id === 'run') showRun(wins.run.el, k === 'S' ? 0 : 2, 3);
  menu(false); scenes[1].ids = ['leader', id]; focus = 1; place();
}

// Benches
async function launch(name, t = ++token) {
  const ids = BENCH[name], nth = ['shop', 'photo', 'week'].indexOf(name), runEl = wins.run.el, label = ['Online shop', 'Photo edit', 'Week ahead'][nth];
  showRun(runEl, nth, 0); focus = 0;
  const full = ['bench', 'run', ...ids];
  scenes[2].ids = full; const rs = rects(scenes[2]);
  Object.values(wins).forEach((w) => { if (w.on && !full.includes(w.id)) { w.on = false; w.s.to({ y: innerHeight * 1.2, r: 16 }); } });
  wins.bench.on || place();
  if (t !== token) return;
  ids.forEach((id) => { const w = wins[id]; if (!w.on || w.s.v.y > innerHeight) { w.on = false; w.s.jump({ x: innerWidth * .7, y: innerHeight * 1.3, r: 18 }); } });
  wins.bench.s.to({ ...pick(rs[0]), r: 0 });
  if (!wins.run.on) wins.run.s.jump({ x: rs[1].x + 60, y: innerHeight * 1.1, w: rs[1].w, h: rs[1].h, r: 9 });
  wins.run.on = true; wins.run.z = rs[1].z + 2; wins.run.s.to({ ...pick(rs[1]), r: 0 });
  for (let i = 0; i < ids.length; i++) {
    notice(`${label}  ${i + 1} of ${ids.length}`, 'run', 1500);
    await wait(reduced ? 0 : i ? 430 : 650); if (t !== token) return;
    const w = wins[ids[i]], r = rs[i + 2]; showRun(runEl, nth, i + 1);
    if (!w.on) w.s.jump({ x: r.x + 80, y: innerHeight * 1.12, w: r.w, h: r.h, r: i % 2 ? -15 : 15 });
    w.on = true; w.z = r.z + 2; w.s.to({ ...pick(r), r: 0 }); focus = i + 2; markFocus();
  }
  if (narrow()) { focus = 1; place(); }
  notice(`${label} is ready`, 'run', 1800);
}

// Drag a title bar: swap with the window under it
desk.addEventListener('pointerdown', (e) => {
  const el = e.target.closest('.w'); if (!el) return;
  const w = wins[el.dataset.id], i = scenes[ws].ids.indexOf(w.id);
  if (i >= 0 && !messy && i !== focus) { focus = i; ['accordion', 'scrolling'].includes(scenes[ws].layout) || narrow() ? place() : markFocus(); }
  if (!e.target.closest('.w-bar') || i < 0) return;
  token++; drag = { w, dx: e.clientX - w.s.v.x, dy: e.clientY - w.s.v.y, over: null, lx: e.clientX };
  el.classList.add('drag'); el.setPointerCapture(e.pointerId); menu(false);
});
desk.addEventListener('pointermove', (e) => {
  if (!drag) return;
  const tilt = clamp((e.clientX - drag.lx) * .9, -11, 11); drag.lx = e.clientX;
  drag.w.s.to({ x: e.clientX - drag.dx, y: e.clientY - drag.dy, r: tilt });
  const hit = scenes[ws].ids.map((id) => wins[id]).filter((w) => w !== drag.w).sort((a, b) => b.z - a.z).find((w) => e.clientX > w.s.t.x && e.clientX < w.s.t.x + w.s.t.w && e.clientY > w.s.t.y && e.clientY < w.s.t.y + w.s.t.h);
  if (hit !== drag.over) { drag.over?.el.classList.remove('over'); if (!messy) hit?.el.classList.add('over'); drag.over = hit; }
});
const drop = () => {
  if (!drag) return;
  const { w, over } = drag, ids = scenes[ws].ids; drag = null;
  w.el.classList.remove('drag'); over?.el.classList.remove('over');
  if (messy) { w.s.to({ r: w.s.t.r || 4 }); return; }
  if (over) { const a = ids.indexOf(w.id), b = ids.indexOf(over.id); [ids[a], ids[b]] = [ids[b], ids[a]]; focus = b; }
  place();
};
desk.addEventListener('pointerup', drop); desk.addEventListener('pointercancel', drop);

// Keys and scroll
addEventListener('keydown', (e) => {
  if (e.metaKey || e.ctrlKey || e.altKey || e.target.closest?.('input, textarea')) return;
  const k = e.key.toUpperCase(), n = scenes[ws].ids.length;
  if (!landed) return;
  if (k >= '1' && k <= '7') jump(k - 1);
  else if (ws === 1 && menuEl.classList.contains('on') && ITEMS[k]) fire(k, true);
  else if (ws === 2 && 'SPW'.includes(k) && k.length === 1) jump(2, 'SPW'.indexOf(k));
  else if (ws === 0 && messy && k === 'S') tidy();
  else if (k === 'T') { token++; menu(false); messy = false; cycle(); }
  else if (k === 'ARROWRIGHT' || k === 'ARROWLEFT') { focus = (focus + (k === 'ARROWRIGHT' ? 1 : n - 1)) % n; messy || place(); }
});
const parts = $$('.track span');
const unit = () => parts[0].offsetHeight;
const jump = (i, step = 0) => scrollTo({ top: STOPS.findIndex(([a, b]) => a === i && b === step) * unit(), behavior: 'instant' });
const onScroll = () => {
  const f = clamp(scrollY / unit(), 0, STOPS.length - 1), n = Math.round(f);
  $('.stage').style.setProperty('--ws', (f / (STOPS.length - 1) * 4).toFixed(3));
  $('.stage').style.setProperty('--p', clamp(f - n + .5).toFixed(3));
  go(n);
};
addEventListener('scroll', onScroll, { passive: true });
$$('a[href^="#"]:not(.logo)').forEach((a) => a.addEventListener('click', (e) => { e.preventDefault(); jump(parts.findIndex((s) => `#${s.id}` === a.getAttribute('href'))); history.replaceState(null, '', a.hash); }));
$$('.copy').forEach((c, i) => $$('.steps button', c).forEach((b, n) => (b.onclick = () => jump(i, n))));
addEventListener('resize', () => { if (messy) scatter(); else place(); });

loop((dt) => {
  for (const w of Object.values(wins)) {
    const lively = w.s.step(dt), v = w.s.v;
    const hide = !w.on && (v.y > innerHeight * 1.08 || v.y < -v.h - 20);
    w.el.style.visibility = hide || !landed ? 'hidden' : 'visible';
    if (hide) continue;
    w.el.style.transform = `translate(${v.x.toFixed(2)}px, ${v.y.toFixed(2)}px) rotate(${v.r.toFixed(3)}deg)`;
    w.el.style.width = `${v.w.toFixed(1)}px`; w.el.style.height = `${v.h.toFixed(1)}px`;
    w.el.style.zIndex = drag?.w === w ? 45 : w.on ? w.z : lively ? 1 : 0;
  }
  const f = wins[scenes[ws].ids[focus]];
  if (f) ring.to({ x: f.s.t.x - 4, y: f.s.t.y - 4, w: f.s.t.w + 8, h: f.s.t.h + 8, o: messy || drag ? 0 : 1 });
  ring.step(dt); const q = ring.v;
  Object.assign($('.focus').style, { transform: `translate(${q.x}px, ${q.y}px)`, width: `${q.w}px`, height: `${q.h}px`, opacity: clamp(q.o) });
  pill.step(dt); $('.pill').style.transform = `translateX(${pill.v.i * (narrow() ? 26 : 36)}px) scaleX(${1 + Math.min(.5, Math.abs(pill.d.i) * .05)})`;
});

// The theme button and the install command
{
  const root = document.documentElement, button = $('[data-theme-button]');
  const pressed = () => button.setAttribute('aria-pressed', String(root.dataset.theme === 'dark'));
  pressed();
  button.onclick = () => {
    root.dataset.theme = root.dataset.theme === 'dark' ? 'light' : 'dark';
    pressed();
    try { localStorage.setItem('starlight-theme', root.dataset.theme); } catch { /* storage blocked */ }
  };
}
$$('.cmd button').forEach((button) => (button.onclick = async () => {
  const code = $('code', button.parentElement);
  try { await navigator.clipboard.writeText(code.textContent); button.textContent = 'Copied'; } catch { getSelection().selectAllChildren(code); button.textContent = 'Selected'; }
  setTimeout(() => (button.textContent = 'Copy'), 1600);
}));

// Downloads: Windows starts the .msi; macOS and Linux open a choice first
$$('[data-choose]').forEach((a) => a.addEventListener('click', (e) => { e.preventDefault(); $(`dialog[data-for="${a.dataset.choose}"]`).showModal(); void linkFiles(); }));
$$('dialog.choose').forEach((d) => d.addEventListener('click', (e) => { if (e.target === d) d.close(); }));
$('.dl [data-file]').addEventListener('click', async (e) => {
  const a = e.currentTarget;
  if (a.href.startsWith(RELEASE_PAGE)) { e.preventDefault(); await linkFiles(); location.href = a.href; }
});

// The opening plays once per visit, unless the link goes to a section. The logo, or ?intro, plays it again.
// Its last four pieces land exactly on the home windows.
const stage = $('.stage'), html = document.documentElement, target = parts.findIndex((s) => `#${s.id}` === location.hash);
const show = (here, bar) => { landed = here; stage.inert = !here; desk.style.visibility = here ? 'visible' : 'hidden'; stage.classList.toggle('bare', !bar); };
let playing = false;
function opening() {
  playing = true; html.classList.remove('seen'); history.scrollRestoration = 'manual';
  token++; messy = false; menu(false); jump(0); onScroll();
  play(homeRects, (here, bar) => {
    show(here, bar);
    if (!here) return;
    playing = false; history.scrollRestoration = 'auto';
    try { sessionStorage.setItem('nimble-intro', 'seen'); } catch { /* storage blocked */ }
  });
}
if (location.search) history.replaceState(null, '', location.pathname + location.hash);
const skip = html.classList.contains('seen');
if (skip) { show(true, true); if (target > 0) jump(target); onScroll(); } else opening();
Object.values(wins).forEach((w) => w.on && w.s.jump({ ...w.s.t }));
$('.logo').addEventListener('click', (e) => {
  e.preventDefault(); history.replaceState(null, '', location.pathname);
  if (playing) return;
  if (reduced) jump(0); else opening();
});
