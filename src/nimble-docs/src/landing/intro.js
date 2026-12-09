// The opening plays by itself. Eight pieces start as the icon, act out four verbs, spell the punchline, and become the desktop.
import { $, $$, appWindow, loop, clamp, lerp } from './kit.js';

// [frame, starts at, takes] in milliseconds. `say` changes the words at that moment.
const CUES = [
  [0, 0, 1],
  [1, 1500, 620, 'tiles'], [2, 2150, 460], [3, 2560, 520],
  [4, 3450, 480, 'snaps'], [5, 3880, 460], [6, 4400, 420],
  [7, 5200, 460, 'launches'], [8, 5720, 520], [9, 6520, 480],
  [10, 7250, 440, 'hyper'], [11, 7850, 480],
  [12, 8750, 480, 'its'],
  [13, 9900, 460, 'nimble'],
  [14, 11200, 800, 'home'],
];
const END = 12050, LAST = CUES.length - 1;

const smooth = (t) => t * t * (3 - 2 * t), out = (t) => 1 - (1 - t) ** 4, back = (t) => 1 + 2.4 * (t - 1) ** 3 + 1.4 * (t - 1) ** 2;
const WHITE = [255, 255, 255], GREY = [124, 127, 132], BLUE = [130, 151, 255], AMBER = [246, 176, 50], DARK = [23, 24, 27], CAPS = [226, 228, 233];
const APP = [127, 176, 208], FOLDER = [224, 178, 92], SITE = [108, 196, 173], CMD = [228, 140, 124], BENCH = [170, 194, 112];
const WINDOWS = ['design', 'benches', 'browser', 'editor', 'notes', 'music', 'calendar', 'terminal'];
const CUTS = [['M', 'Music', APP], ['B', 'Browser', APP], null, ['C', 'Code', APP], ['F', 'Photos', FOLDER], ['S', 'Online shop', BENCH], ['A', 'Agenda', SITE], ['T', 'Server', CMD]];
const SEAT = [6, 0, null, 1, 2, 3, 4, 5], MODS = [['⌃', 'control'], ['⌥', 'option'], ['⇧', 'shift'], ['⌘', 'command']];
const FACE = ['fw', 'cut', 'lead', 'caps', 'mod'], GAP = 12, n = (v) => v ?? 0;

const root = $('.intro'), pcs = $$('.pc', root), zn = $$('.zn', root), hand = $('.hand', root), burst = $('.burst', root), slot = $('.slot0', root), word = $('.wordmark', root);
pcs.forEach((el, i) => {
  const f = document.createElement('div'); f.className = 'fw'; f.append(appWindow(WINDOWS[i])); el.append(f);
  const label = (cls, a, b) => el.insertAdjacentHTML('beforeend', `<div class="fk ${cls}"><b>${a}</b><span>${b}</span></div>`);
  if (CUTS[i]) label('cut', CUTS[i][0], CUTS[i][1]);
  if (i === 2) label('lead', '⌘', 'command');
  if (i === 0) label('caps', '⇪', 'caps lock');
  if (MODS[i]) label('mod', ...MODS[i]);
});
const faces = pcs.map((el) => Object.fromEntries(FACE.map((c) => [c, $(`.${c}`, el)])));

// One turn of the icon's shuffle (src/nimble/src/app/nimbleMark.css), on its 120 grid: [x, y, w, h] for main, side and stray.
const A = [[14, 16, 42, 88], [64, 64, 42, 40], [64, 16, 42, 40]], B = [[14, 16, 92, 40], [64, 64, 42, 40], [14, 64, 42, 40]], C = [[64, 16, 42, 88], [14, 64, 42, 40], [14, 16, 42, 40]];
const TURN = [[0, A], [.1, A], [.36, B], [.42, B], [.68, C], [.74, C], [1, A]], TURN_AT = 480, TURN_FOR = 1000;
function icon(T) {
  const u = clamp((T - TURN_AT) / TURN_FOR); let k = 0; while (k < TURN.length - 2 && u >= TURN[k + 1][0]) k++;
  const t = smooth(clamp((u - TURN[k][0]) / (TURN[k + 1][0] - TURN[k][0])));
  return { rect: TURN[k][1].map((r, i) => r.map((v, j) => lerp(v, TURN[k + 1][1][i][j], t))), tilt: 1 - smooth(clamp(u / .1)) };
}

// Frames: where every piece rests at each moment
const hid = (x, y, s = 60) => ({ x, y, w: s, h: s, r: 0, rad: 10, c: DARK, o: 0 });
const tile = (x, y, w, h, more) => ({ x, y, w, h, r: 0, rad: 14, c: DARK, o: 1, fw: 1, ...more });
const key = (cx, cy, s, c, more) => ({ x: cx - s / 2, y: cy - s / 2, w: s, h: s, r: 0, rad: s * .2, c, o: 1, edge: s * .075, z: 3, ...more });
const grid = (a, cols, rows) => Array.from({ length: cols * rows }, (_, i) => { const w = (a.w - GAP * (cols - 1)) / cols, h = (a.h - GAP * (rows - 1)) / rows; return [a.x + (i % cols) * (w + GAP), a.y + Math.floor(i / cols) * (h + GAP), w, h]; });
const at = (el) => { const b = el.getBoundingClientRect(); return { x: b.left, y: b.top, w: b.width, h: b.height }; };
let zoneRects = [];

const FRAMES = [
  (S, T) => { // the icon, alone
    const ic = icon(T), s = Math.min(150, innerHeight * .19) / 92, ox = innerWidth / 2 - 60 * s, oy = innerHeight / 2 - 60 * s, come = (d) => out(clamp((T - d) / 380));
    return { slot: { x: ox + 65.5 * s, y: oy + 17.5 * s, w: 39 * s, h: 37 * s, o: come(200) * ic.tilt }, p: pcs.map((_, i) => {
      if (i > 2) return hid(S.x + S.w * (i % 2 ? .3 : .7), S.y + S.h * .5);
      const [x, y, w, h] = ic.rect[i], stray = i === 2, on = come([0, 70, 140][i]);
      return { x: ox + (x + (stray ? ic.tilt * 6 : 0)) * s, y: oy + (y + (stray ? ic.tilt * -7 - (1 - on) * 50 : (1 - on) * 14)) * s, w: w * s, h: h * s, r: stray ? ic.tilt * -13 - (1 - on) * 50 : 0, rad: 11 * s, c: [WHITE, GREY, BLUE][i], o: on, z: stray ? 4 : 1 };
    }) };
  },
  // It tiles: three, five, eight
  (S) => { const w = (S.w - GAP) * .5, r = grid({ ...S, x: S.x + w + GAP, w }, 1, 2), all = [[S.x, S.y, w, S.h], r[1], r[0]]; return { p: pcs.map((_, i) => (i < 3 ? tile(...all[i]) : hid(S.x + S.w, S.y + S.h * (i % 2)))) }; },
  (S) => { const w = (S.w - GAP) * .4, r = grid({ ...S, x: S.x + w + GAP, w: S.w - w - GAP }, 2, 2), all = [[S.x, S.y, w, S.h], r[2], r[0], r[1], r[3]]; return { p: pcs.map((_, i) => (i < 5 ? tile(...all[i]) : hid(S.x + S.w, S.y + S.h * (i % 2)))) }; },
  (S) => { const g = S.phone ? grid(S, 2, 4) : grid(S, 4, 2), o = S.phone ? [0, 2, 1, 3, 4, 5, 6, 7] : [0, 5, 1, 2, 6, 3, 7, 4]; return { p: pcs.map((_, i) => tile(...g[o[i]])) }; },
  // It snaps: a window is carried over a zone, and fills it
  (S) => snap(S, 0), (S) => snap(S, 1), (S) => snap(S, 2),
  // It launches: one key, the menu, one more key
  (S) => ({ p: pcs.map((_, i) => (i === 2 ? key(S.cx, S.cy, S.h * (S.phone ? .42 : .62), AMBER, { lead: 1, z: 6 }) : behind(S, i))) }),
  (S) => { const ry = S.phone ? Math.min(S.w * .38, S.h * .36) : S.h * .355, rx = S.phone ? ry : Math.min(S.w * .36, ry * 2.1), s = S.phone ? ry * .56 : S.h * .25;
    return { p: pcs.map((_, i) => { if (i === 2) return key(S.cx, S.cy, s * 1.16, AMBER, { lead: 1, z: 6, edge: 2 }); const q = SEAT[i] / 7 * Math.PI * 2 - Math.PI / 2; return key(S.cx + Math.cos(q) * rx, S.cy + Math.sin(q) * ry, s, CUTS[i][2], { cut: 1 }); }) }; },
  (S) => ({ p: pcs.map((_, i) => (i === 6 ? tile(S.x, S.y, S.w, S.h, { z: 8 }) : behind(S, i))) }),
  // It goes hyper: Caps Lock, and the four keys inside it
  (S) => { const h = S.h * (S.phone ? .34 : .6), w = Math.min(h * 1.75, S.w * .9); return { p: pcs.map((_, i) => (i === 0 ? { ...key(S.cx, S.cy, h, CAPS, { caps: 1, z: 6 }), x: S.cx - w / 2, w } : i < 4 ? key(S.cx + (i - 1.5) * w * .2, S.cy, Math.min(h * .7, w * .3), BLUE, { z: 2 }) : behind(S, i))) }; },
  (S) => { const s = S.phone ? Math.min(S.w * .44, S.h * .4) : Math.min(S.w * .225, S.h * .62), g = s * .1; return { p: pcs.map((_, i) => { if (i > 3) return behind(S, i); const c = S.phone ? [S.cx + (i % 2 ? .5 : -.5) * (s + g), S.cy + (i > 1 ? .5 : -.5) * (s + g)] : [S.cx + (i - 1.5) * (s + g), S.cy]; return key(...c, s, BLUE, { mod: 1, z: 6 }); }) }; },
  // It's... : three of the keys shrink into the dots
  () => { const d = $$('.its i', root).map(at); return { p: pcs.map((_, i) => { const q = d[Math.min(i, 2)]; return { ...q, r: 0, rad: q.w * .22, c: BLUE, o: i < 3 ? 1 : 0, z: 6 }; }) }; },
  // nimble: the dots become the dot on the i
  () => { const q = at($('.tittle', word)); return { p: pcs.map((_, i) => ({ ...q, r: -14, rad: q.w * .22, c: BLUE, o: i < 3 ? 1 : 0, z: 6 })) }; },
  // The desktop's four windows
  (S, T, home) => ({ p: pcs.map((_, i) => (i < 4 ? { ...home[i], r: 0, rad: 12, c: document.documentElement.dataset.theme === 'light' ? WHITE : DARK, o: 1 } : hid(S.cx, S.cy))) }),
];
const behind = (S, i) => ({ ...key(S.cx, S.cy, S.h * .2, CUTS[i]?.[2] ?? AMBER), o: 0, z: 1 });
function snap(S, step) {
  const w = S.phone ? S.w : (S.w - GAP * 2) * .25, h = (S.h - GAP * 2) / 4;
  zoneRects = S.phone ? [[S.x, S.y, S.w, h * 2 + GAP], ...grid({ ...S, y: S.y + h * 2 + GAP * 2, h: h * 2 }, 2, 1)] : [[S.x + w + GAP, S.y, w * 2, S.h], [S.x, S.y, w, S.h], [S.x + w * 3 + GAP * 2, S.y, w, S.h]];
  const [x, y, zw, zh] = zoneRects[0], size = [zw * .66, zh * .62];
  const held = step === 0 ? tile(S.x + S.w * .6, S.y + S.h * .34, ...size, { r: 9, z: 9 }) : tile(x + zw * .2, y + zh * .22, ...size, { r: -6, z: 9 });
  const gone = (i) => tile(S.x + S.w * (.1 + i * .1), innerHeight * 1.1, S.w * .2, S.h * .4, { r: i % 2 ? 24 : -24 });
  return { zo: 1, lit: step === 1 ? 1 : 0, co: step < 2 ? 1 : 0, cx: step < 2 ? held.x + held.w * .5 : x + zw * .5, cy: step < 2 ? held.y + 18 : y + 18, p: pcs.map((_, i) => (i === 2 ? (step < 2 ? held : tile(x, y, zw, zh, { z: 9 })) : step === 2 && (i === 3 || i === 5) ? tile(...zoneRects[i === 3 ? 1 : 2]) : gone(i))) };
}

// Plays once. Scrolling, tapping or pressing a key hurries it along; Skip ends it.
export function play(getHome, onState) {
  let T = 0, rate = 1, said = '', fly = null, over = false;
  const html = document.documentElement; html.classList.add('opening');
  // Start from nothing, so it can play again
  root.classList.remove('done'); root.inert = false; root.style.removeProperty('--ground'); delete root.dataset.say;
  $$('[data-say]', root).forEach((el) => el.classList.remove('on')); Object.assign(word.style, { transform: '', opacity: '' });
  const hurry = (e) => { if (!over && !e.target.closest?.('.skip') && T > 300) rate = 5; };
  ['wheel', 'touchmove', 'pointerdown', 'keydown'].forEach((e) => addEventListener(e, hurry, { passive: true }));
  const finish = () => { if (over) return; over = true; html.classList.remove('opening'); root.classList.add('done'); root.inert = true; ['wheel', 'touchmove', 'pointerdown', 'keydown'].forEach((e) => removeEventListener(e, hurry)); onState(true, true); };
  $('.skip', root).onclick = finish;
  onState(false, false);
  loop((dt) => {
    if (over) return false;
    T += dt * 1000 * rate; if (T >= END) { finish(); return false; }
    const phone = innerWidth <= 820, pad = phone ? 12 : 16, S = { phone, x: pad, y: pad, w: innerWidth - pad * 2, h: $('.line', root).offsetTop - pad * (phone ? 2 : 1.4) }; S.cx = S.x + S.w / 2; S.cy = S.y + S.h / 2;
    let k = LAST; while (CUES[k][1] > T) k--;
    const [f, start, takes] = CUES[k], words = CUES.slice(0, k + 1).findLast((c) => c[3])?.[3] ?? 'icon';
    if (words !== said) { said = words; root.dataset.say = words; $$('[data-say]', root).forEach((el) => { el.classList.toggle('on', el.dataset.say === words); }); }
    const home = getHome(), Y = FRAMES[f](S, T, home), X = f ? FRAMES[f - 1](S, T, home) : Y, u = (T - start) / takes, e = out(clamp(u));
    pcs.forEach((el, i) => {
      const a = X.p[i], b = Y.p[i], late = f === 12 ? (i < 3 ? i * .5 : 0) : f === 14 ? 0 : i * .035, raw = clamp(u - late), t = f === 14 ? smooth(clamp(u / .72)) : f === 6 || f === 8 || f === 11 ? back(raw) : out(raw), q = clamp(t), m = (p) => lerp(n(a[p]), n(b[p]), t), o = lerp(a.o, b.o, q);
      el.style.visibility = o < .01 ? 'hidden' : 'visible'; if (o < .01) return;
      const w = Math.max(1, m('w')), h = Math.max(1, m('h')), edge = m('edge'), ct = b.c === DARK ? clamp(q * 2.2 - 1.2) : clamp(q * 1.6), c = a.c.map((v, j) => Math.round(lerp(v, b.c[j], ct))), hop = f === 13 ? Math.sin(q * Math.PI) * innerHeight * .14 : 0;
      Object.assign(el.style, { width: `${w}px`, height: `${h}px`, opacity: o * (f === 14 ? 1 - clamp((u - .74) / .28) : 1), borderRadius: `${Math.max(0, m('rad'))}px`, zIndex: q < .5 ? Math.max(n(a.z), n(b.z)) : n(b.z), background: `rgb(${c})`, transform: `translate(${m('x')}px, ${m('y') - hop}px) rotate(${m('r') + (f === 13 ? (1 - q) * 200 : 0)}deg)`, boxShadow: edge > .4 ? `0 ${edge}px 0 rgb(${c.map((v) => Math.round(v * .62))})` : 'none' });
      el.style.setProperty('--s', `${Math.min(w, h)}px`);
      for (const p of FACE) if (faces[i][p]) faces[i][p].style.opacity = n(a[p]) && n(b[p]) ? 1 : n(a[p]) ? clamp(1 - q * 2.2) : n(b[p]) ? clamp(q * 2.2 - 1.2) : 0;
    });
    const s = X.slot ?? Y.slot; if (s) Object.assign(slot.style, { left: `${s.x}px`, top: `${s.y}px`, width: `${s.w}px`, height: `${s.h}px` }); slot.style.opacity = f ? 0 : s.o;
    const mix = (p, d = 0) => lerp(X[p] ?? Y[p] ?? d, Y[p] ?? X[p] ?? d, e), vis = (p) => lerp(n(X[p]), n(Y[p]), e);
    zoneRects.forEach(([x, y, w, h], i) => { Object.assign(zn[i].style, { left: `${x}px`, top: `${y}px`, width: `${w}px`, height: `${h}px`, opacity: vis('zo') * (f === 6 ? 1 - e : 1) }); if (!i) zn[i].style.setProperty('--lit', vis('lit')); });
    Object.assign(hand.style, { opacity: vis('co'), transform: `translate(${mix('cx')}px, ${mix('cy')}px)` });
    const ring = f === 8 || f === 11 ? clamp(u) : 0; burst.style.color = f === 11 ? '#8297ff' : '#f6b032'; Object.assign(burst.style, { opacity: ring ? (1 - ring) * .9 : 0, transform: `translate(${S.cx}px, ${S.cy}px) scale(${.4 + out(ring) * 3.4})` });
    // The wordmark shrinks into the bar as the windows take their places
    if (f === 14) {
      fly ??= (() => { const a = at(word), name = at($('.cap.logo > span')), b = name.w ? { ...name, y: 23 - name.h / 2 } : { x: 16, y: 10, w: 30, h: 24 }; return { x: b.x - a.x, y: b.y + b.h / 2 - a.y - a.h / 2, k: b.w / a.w }; })();
      const g = smooth(clamp(u / .7)); word.style.transform = `translate(${fly.x * g}px, ${fly.y * g}px) scale(${lerp(1, fly.k, g)})`; word.style.opacity = 1 - clamp((u - .6) / .2);
      root.style.setProperty('--ground', 1 - clamp((u - .12) / .5)); onState(u > .73, u > .4);
    }
  });
}
