// The page: which arrangement each stretch of it wants, and what keys, clicks and drags do to it.
import { APPS, makeWindow, wireApps } from './apps.js';
import { Bar, THEMES, barSwatch, menuHTML } from './bar.js';
import { CUTS, KEYS, makeBoard } from './board.js';
import { RELEASE_PAGE, linkFiles } from './release.js';
import { makeScroll } from './scroll.js';
import { World } from './world.js';
import { makeZones } from './zones.js';

const W = World,
  $ = (s, r = document) => r.querySelector(s),
  $$ = (s, r = document) => [...r.querySelectorAll(s)],
  root = document.documentElement;
const mq = matchMedia('(prefers-reduced-motion: reduce)');
W.reduced = mq.matches;
mq.onchange = () => {
  W.reduced = mq.matches;
  arrange();
};
const IDS = Object.keys(APPS),
  CH = ['home', 'leader-cuts', 'hyper', 'benches', 'layouts', 'zones', 'workspaces', 'bar', 'themes', 'install'];
const div = (cls, html = '') => {
  const d = document.createElement('div');
  d.className = cls;
  d.innerHTML = html;
  return d;
};

/* ---------- What hangs in the space ---------- */
const els = {},
  O = {};
for (const id of IDS) {
  els[id] = makeWindow(id);
  O[id] = new W.Obj(els[id], { id, sized: true, light: true, w: APPS[id].size[0], h: APPS[id].size[1], tint: APPS[id].tint });
}
wireApps(els);
const panes = ['Built-in display', 'Studio Display'].map((n) => new W.Obj(div('obj pane', `<span>${n}</span>`), { sized: true }));
const zones = [1, 2, 3, 4].map((n) => new W.Obj(div('obj zone', n), { sized: true }));
const bar = new Bar(div('obj'), { onWs: (n) => goSpace(n), onPanel: (k) => reads(k) }),
  bar2 = new Bar(div('obj'), { onWs: (n) => goSpace(n), short: true });
bar.el.addEventListener('click', () => clearTimeout(enter.t), true); // a choice ends the section's own play
const barO = new W.Obj(bar.el, { sized: true, h: 34, k: { o: 260 } }),
  bar2O = new W.Obj(bar2.el, { sized: true, h: 34 });
const menuEl = div('obj menu', menuHTML(CUTS.main)),
  menuO = new W.Obj(menuEl, { w: 408, h: 236, k: { o: 1400, z: 300, y: 300 } });
menuEl.setAttribute('role', 'group');
menuEl.setAttribute('aria-label', 'Leader menu');

/* ---------- State ---------- */
const st = {
  ch: '',
  loose: true,
  focus: 'code',
  theme: 'monolith',
  menu: false,
  seed: 0,
  home: ['code', 'browser', 'term', 'cal', 'design', 'chat', 'music'],
  called: [],
  hyp: [],
  node: 'main',
  bench: '',
  benchOrder: null,
  mode: 'tiles',
  lay: ['code', 'browser', 'chat', 'music', 'notes'],
  front: 0,
  zoneOf: { code: 1, browser: 0, chat: 2, music: 0 },
  space: 1,
  spaces: [
    ['code', 'browser', 'term'],
    ['design', 'photos'],
    ['cal', 'notes', 'music'],
    ['chat', 'nimble'],
  ],
  look: 'frame',
  themed: ['browser', 'code', 'music'],
  home3: false,
};
const BENCH = {
  shop: { name: 'Online shop', big: ['browser', 'code'], lap: ['term'], spec: ['h', [0.5, 0], [0.5, 1]] },
  photo: { name: 'Photo edit', big: ['design', 'notes'], lap: ['music'], spec: ['h', [0.68, 0], [0.32, 1]] },
  week: { name: 'Week ahead', big: ['cal', 'notes'], lap: ['music'], spec: ['h', [0.64, 0], [0.36, 1]] },
};
const SAY = {
  tiles: 'Every window in view. Drag one onto another and they trade places.',
  accordion: 'One window in front, with the edges of the others showing. Click an edge to bring it forward.',
  scrolling: 'One window in the centre, with its neighbours at each side. Click one, or press ← and →.',
  zones: 'Places you draw yourself. Drag a window from one to another, or stack two in the same zone.',
};

/* ---------- Measuring ---------- */
let sets = {},
  slots = {},
  words = {},
  K = 1,
  small = false,
  GAP = 10,
  zones2 = null,
  board = null,
  scroller = null;
const env = {
  get small() {
    return small;
  },
  get gap() {
    return GAP;
  },
};
const measure = () => {
  small = innerWidth < 761;
  fitMenu();
  K = small ? 0.62 : innerWidth < 1200 ? 0.8 : W.clamp(innerWidth / 1440, 0.92, 1.22);
  GAP = small ? 7 : 10;
  root.style.setProperty('--zoom', K);
  for (const id of CH) {
    const r = $(`#${id} .set`).getBoundingClientRect();
    sets[id] = { x: r.left, y: r.top + scrollY, w: r.width, h: r.height };
    const s = $(`#${id}`);
    sets[id].mid = s.offsetTop + s.offsetHeight * (id === 'home' ? 0.45 : 0.5);
    sets[id].eye = s.offsetTop + s.offsetHeight * 0.46;
    const l = $(`#${id} .slot`)?.getBoundingClientRect();
    if (l) slots[id] = { x: l.left, y: l.top + scrollY, w: l.width, h: l.height };
    words[id] = $$('h1, h2, p, button, .cmd, .dl', s).flatMap((n) => {
      const g = document.createRange();
      g.selectNodeContents(n);
      const q = (n.matches('h1, h2, p:not(.note)') ? g : n).getBoundingClientRect(),
        side = q.bottom <= r.top + 1 ? 'above' : q.top >= r.bottom - 1 ? 'below' : q.right <= r.left + 1 ? 'left' : 'right';
      return q.width && q.height ? { side, l: q.left, r: q.right, t: q.top + scrollY, b: q.bottom + scrollY } : [];
    });
  }
};
// Keeps a target off the section's words: it moves back toward the windows' own space, and shrinks when that is too small.
const AIR = 14; // windows drift about this far
const clear = (t) => {
  if (!t.z && !t.rx && !t.ry && !t.rz) return t; // flat ones are laid out inside that space already
  const lim = { l: -1e9, t: -1e9, r: 1e9, b: 1e9 };
  for (let pass = 0; pass < 6; pass++) {
    const b = W.box(t),
      hit = words[st.ch].filter((q) => b.r > q.l - AIR + 1 && b.l < q.r + AIR - 1 && b.b > q.t - AIR + 1 && b.t < q.b + AIR - 1);
    if (!hit.length) break;
    for (const q of hit) {
      if (q.side === 'above') lim.t = Math.max(lim.t, q.b + AIR);
      else if (q.side === 'below') lim.b = Math.min(lim.b, q.t - AIR);
      else if (q.side === 'left') lim.l = Math.max(lim.l, q.r + AIR);
      else lim.r = Math.min(lim.r, q.l - AIR);
    }
    const f = W.clamp(Math.min((lim.b - lim.t) / (b.b - b.t), (lim.r - lim.l) / (b.r - b.l)), 0.1, 1),
      k = W.P / (W.P - t.z);
    if (f < 1) t = { ...t, w: t.w * f, h: t.h * f };
    else
      t = {
        ...t,
        x: t.x + (Math.max(0, lim.l - b.l) + Math.min(0, lim.r - b.r)) / k,
        y: t.y + (Math.max(0, lim.t - b.t) + Math.min(0, lim.b - b.b)) / k,
      };
  }
  return t;
};
const fitMenu = () => {
  menuO.v.w = menuO.t.w = menuEl.offsetWidth;
  menuO.v.h = menuO.t.h = menuEl.offsetHeight;
};
const inset = (r, l, t = l, rr = l, b = t) => ({ x: r.x + l, y: r.y + t, w: r.w - l - rr, h: r.h - t - b }),
  under = (r, d = 42) => ({ x: r.x, y: r.y + d, w: r.w, h: r.h - d });
const nat = (id, f = 1) => ({ w: Math.round(APPS[id].size[0] * K * f), h: Math.round(APPS[id].size[1] * K * f) });
const rnd = (i, s = st.seed) => {
  const x = Math.sin(i * 127.1 + s * 311.7) * 43758.5453;
  return (x - Math.floor(x)) * 2 - 1;
};

// Windows with nothing to do wait far back, dimmed by distance.
const waiting = (S, id, i) => ({
  x: S.x + S.w / 2 + ((i % 5) - 2) * S.w * 0.36,
  y: S.y + S.h * (0.2 + (i % 2) * 0.42),
  z: -1900,
  rx: 0,
  ry: -((i % 5) - 2) * 7,
  rz: 0,
  ...nat(id),
  e: 40,
  o: 0,
  s: 0.2,
  d: 0,
  n: 5,
});
const barAt = (S, o = {}) => ({ x: S.x + S.w / 2, y: S.y + 17, z: 0, rx: 0, ry: 0, rz: 0, w: S.w, h: 34, e: 8, o: 1, s: 0, d: 0, n: 400, ...o });

/* ---------- Arrangements. Each returns { id: target } plus bar, panes, zones and plates. ---------- */
// Home's opening disorder, placed by hand: x and y from the middle of the set in widths and heights, then depth and angles.
const MESS = [
  {
    browser: [-0.115, 0.02, 40, -5, 16, -3],
    code: [-0.405, 0.2, 170, 3, 27, 4],
    design: [0.17, -0.13, -260, 7, -17, 2.5],
    term: [0.105, 0.4, 210, 13, -11, -5],
    cal: [0.405, -0.06, -90, -5, -27, 4],
    music: [0.37, 0.36, 130, 4, -22, -7],
    chat: [-0.3, -0.27, -430, 6, 20, -4],
    photos: [0.03, -0.38, -900, 4, 6, 3],
    notes: [0.45, -0.36, -700, 0, -22, -3],
    nimble: [-0.47, -0.34, -980, 0, 24, 2],
  },
  {
    design: [-0.2, 0.06, 60, -7, 21, 4],
    browser: [0.21, 0.16, 150, 6, -21, -4],
    cal: [-0.42, -0.1, -160, 6, 28, -4],
    code: [0.4, -0.14, -140, -6, -27, 3],
    music: [-0.03, 0.37, 220, 12, 7, 7],
    term: [-0.38, 0.39, 170, 10, 19, -4],
    chat: [0.06, -0.28, -330, 7, -10, -3],
    nimble: [-0.13, -0.4, -900, 5, 10, -2],
    photos: [0.45, 0.42, -420, 0, -22, 6],
    notes: [0.25, -0.44, -860, 0, -12, 4],
  },
  {
    term: [-0.19, 0.32, 200, 12, 14, 5],
    music: [0.13, 0.02, 110, -4, -12, -6],
    code: [-0.1, -0.11, -120, 7, 12, -3],
    browser: [-0.41, 0.06, 90, -4, 29, 3],
    chat: [0.42, 0.24, 180, 5, -27, 5],
    cal: [0.19, 0.38, 60, 14, -7, -3],
    design: [0.38, -0.18, -240, 5, -25, -4],
    photos: [-0.36, -0.36, -760, 4, 20, 4],
    nimble: [0.12, -0.42, -1000, 4, -7, 2],
    notes: [-0.46, 0.46, -160, 0, 24, -7],
  },
];
const mess = (S) => {
  const m = MESS[st.seed % MESS.length],
    out = {};
  IDS.forEach((id, i) => {
    if (!m[id]) return;
    const [x, y, z, rx, ry, rz] = m[id],
      j = st.seed >= MESS.length ? 1 : 0,
      f = small ? W.clamp(S.h / 440, 0.66, 0.92) : W.clamp(S.h / 560, 0.8, 1);
    out[id] = {
      x: S.x + S.w * (0.5 + x * (small ? 0.94 : 1) + rnd(i) * 0.03 * j),
      y: S.y + S.h * (0.5 + y) + rnd(i + 9) * 20 * j,
      z: small ? z * 0.6 : z,
      rx,
      ry: ry * (small ? 0.8 : 1),
      rz: rz + rnd(i + 20) * 3 * j,
      ...nat(id, f),
      e: 90 + Math.max(0, z) * 0.5,
      o: 1,
      s: 0,
      d: 1,
      n: 100 + Math.round(z / 10),
    };
  });
  return out;
};
// Anywhere else, N shakes loose whatever is there.
const shake = (S, t) => {
  let i = 0;
  for (const id of IDS) {
    const a = t[id];
    if (!a || a.o < 0.5 || a.z < -500) continue;
    i++;
    const n = nat(id),
      z = 60 + rnd(i, st.seed + 3) * (st.ch === 'zones' ? 90 : 230);
    t[id] = {
      ...a,
      x: W.clamp(a.x + rnd(i + 5) * S.w * 0.11, S.x + 60, S.x + S.w - 60),
      y: a.y + rnd(i + 11) * S.h * 0.12,
      z,
      rx: rnd(i + 2) * 12,
      ry: (a.x < S.x + S.w / 2 ? 1 : -1) * (10 + Math.abs(rnd(i + 7)) * 18),
      rz: rnd(i + 13) * 8,
      w: (a.w + n.w) / 2,
      h: Math.min((a.h + n.h) / 2, S.h * 0.8),
      e: 120,
      s: 0,
      d: 1,
      n: 120 + Math.round(z / 10),
    };
    const q = t[id],
      half = (q.h / 2) * (1 + Math.max(0, z) / 1500) + 14;
    if (half * 2 < S.h) q.y = W.clamp(q.y, S.y + half, S.y + S.h - half);
  }
}; // never over the words
const place = (out, ids, rects, o) =>
  ids.forEach((id, i) => {
    if (rects[i]) out[id] = W.flat(rects[i], o);
  });

// Windows waiting at the back, and the ones a key has brought forward. Hyper leans them in while it is held.
const keysOut = (S, up, slot, armed) => {
  const out = {},
    n = up.length;
  let i = 0;
  const oy = S.eye,
    column = small && S.w < 560, // an unfolded phone has room for them side by side
    back = (Y, z) => oy + ((Y - oy) * (1500 - z)) / 1500; // where to hang it, to be seen at Y
  for (const id of IDS) {
    if (up.includes(id) || id === 'files') continue;
    const q = i++,
      r = q % 10 < 5 ? 0 : 1,
      c = (q % 5) - 2;
    out[id] = {
      x: S.x + S.w / 2 + (c + (r ? 0.16 : -0.12)) * Math.min(S.w * (small ? 0.62 : 0.33), 560),
      y: back(S.y + S.h * (r ? 0.7 : 0.27), -1000),
      z: (armed ? -760 : -1000) + Math.abs(c) * 70 - r * 60,
      rx: r ? 5 : -4,
      ry: -c * 9,
      rz: rnd(q, 4) * 2,
      ...nat(id, small ? W.clamp(S.h / 300, 0.55, 0.8) : 1),
      e: 60,
      o: 1,
      s: (n ? 0.34 : 0.04) - (armed ? 0.16 : 0),
      d: n ? 0 : 0.8,
      n: 20 + q,
    };
  }
  const w = Math.min(S.w, 1240 * Math.max(1, K)),
    R = { x: S.x + (S.w - w) / 2, y: S.y, w, h: S.h };
  const spec = [
    ,
    ['h', [1, 0]],
    column ? ['v', [0.5, 0], [0.5, 1]] : ['h', [0.54, 0], [0.46, 1]],
    column ? ['v', [0.54, 0], [0.46, ['h', [0.5, 1], [0.5, 2]]]] : ['h', [0.42, 0], [0.32, 1], [0.26, 2]],
    column ? ['v', [0.5, ['h', [0.5, 0], [0.5, 1]]], [0.5, ['h', [0.5, 2], [0.5, 3]]]] : ['h', [0.33, 0], [0.25, 1], [0.21, 2], [0.21, 3]],
  ][n];
  if (n) place(out, up, W.split(R, spec, GAP));
  if (n === 1 && !small) {
    const t = out[up[0]];
    t.w = Math.min(t.w, 780 * K);
  }
  out.board = W.flat(slot, { n: 420, e: 30 });
  out.bar = barAt(S, { o: 0, y: S.y - 40, z: 200 });
  return out;
};

const A = {
  home(S) {
    if (st.loose) return { ...mess(S), bar: barAt(S, { y: S.y - 60, z: 260, rx: -30, o: 0 }) };
    const out = {},
      R = under(S),
      spec = small
        ? ['v', [0.46, 1], [0.54, ['h', [0.52, 0], [0.48, ['v', [0.5, 3], [0.5, 6]]]]]]
        : ['h', [0.27, 0], [0.33, ['v', [0.6, 1], [0.4, 2]]], [0.22, ['v', [0.5, 4], [0.5, 5]]], [0.18, ['v', [0.5, 3], [0.5, 6]]]];
    place(out, st.home, W.split(R, spec, GAP));
    out.bar = barAt(S);
    return out;
  },
  'leader-cuts'(S) {
    return keysOut(S, st.called, slots['leader-cuts'], false);
  },
  hyper(S) {
    return keysOut(S, st.hyp, slots.hyper, st.armed);
  },
  zones(S) {
    return zones2.arr(S);
  },
  benches(S) {
    const out = {},
      b = BENCH[st.bench],
      big = small ? { x: S.x, y: S.y + S.h * 0.425, w: S.w, h: S.h * 0.515 } : { x: S.x + S.w * 0.345, y: S.y, w: S.w * 0.655, h: S.h - 34 },
      lh = small ? S.h * 0.33 : Math.min(S.h * 0.62, S.w * 0.31 * 0.72),
      lap = small ? { x: S.x + S.w * 0.16, y: S.y, w: S.w * 0.68, h: lh } : { x: S.x, y: S.y + S.h - 34 - lh, w: S.w * 0.31, h: lh };
    out.panes = [W.flat(lap, { n: 30 }), W.flat(big, { n: 30 })];
    const p = small ? 7 : 12;
    out.bar = barAt({ x: big.x + p, y: big.y + p, w: big.w - p * 2 });
    out.bar2 = barAt({ x: lap.x + p, y: lap.y + p, w: lap.w - p * 2 });
    IDS.forEach((id, i) => {
      out[id] = waiting(S, id, i);
    });
    if (b) {
      const bb = under(inset(big, p), 42),
        bl = under(inset(lap, p), 42),
        o = st.benchOrder;
      place(out, o, W.split(bb, b.spec, GAP));
      out[b.lap[0]] = W.flat(bl);
    }
    return out;
  },
  layouts(S) {
    const out = {},
      R = under(S),
      o = st.lay,
      n = o.length,
      f = st.front;
    out.bar = barAt(S);
    if (st.mode === 'tiles')
      place(
        out,
        o,
        W.split(
          R,
          small
            ? ['v', [0.42, 0], [0.33, ['h', [0.5, 1], [0.5, 2]]], [0.25, ['h', [0.5, 3], [0.5, 4]]]]
            : ['h', [0.36, 0], [0.38, ['v', [0.6, 1], [0.4, 2]]], [0.26, ['v', [0.5, 3], [0.5, 4]]]],
          GAP,
        ),
      );
    if (st.mode === 'accordion') {
      const off = small ? 26 : 62,
        w = R.w - (n - 1) * off;
      o.forEach((id, i) => {
        const k = Math.abs(i - f);
        out[id] = W.flat(
          { x: R.x + i * off, y: R.y, w, h: R.h },
          { z: -k * 60, n: 120 - k, s: k * 0.1, x: R.x + i * off + w / 2 + Math.sign(i - f) * k * (small ? 3 : 10) },
        );
      });
    }
    if (st.mode === 'scrolling') {
      const w = R.w * (small ? 0.74 : 0.5);
      o.forEach((id, i) => {
        const k = i - f,
          a = Math.abs(k);
        out[id] = W.flat(
          { x: R.x + (R.w - w) / 2 + k * (w * 0.86), y: R.y, w, h: R.h },
          { z: -a * 330, ry: -Math.sign(k) * Math.min(34, a * 26), n: 120 - a, s: Math.min(0.3, a * 0.08), o: a > 2 ? 0 : 1, e: 12 + a * 40 },
        );
      });
    }
    if (st.mode === 'zones') {
      const Z = zoneRects(R);
      out.zones = Z.map((r) => W.flat(r, { n: 40, z: 0 }));
      const count = {};
      for (const id of [...o].reverse()) {
        const z = st.zoneOf[id];
        if (z === undefined) {
          out[id] = { ...waiting(S, id, 2) };
          continue;
        }
        const c = (count[z] = (count[z] || 0) + 1),
          up = c - 1;
        out[id] = W.flat({ ...Z[z], y: Z[z].y + (small ? 18 : 30), h: Z[z].h - (small ? 18 : 30) }, { n: 130 - c, z: 0 });
        out[id].k = [z, up];
      }
      for (const id of o) {
        const t = out[id];
        if (!t.k) continue;
        const [z, up] = t.k,
          many = count[z] > 1,
          r = Z[z],
          lip = small ? 18 : 30;
        Object.assign(
          t,
          many
            ? { y: r.y + r.h / 2 + (up ? (-up * lip) / 2 : lip / 2) - (up ? 0 : 0), h: r.h - lip, z: -up * 36, s: up * 0.14, x: r.x + r.w / 2 }
            : { y: r.y + r.h / 2, h: r.h },
        );
        delete t.k;
      }
    }
    return out;
  },
  workspaces(S) {
    const out = {},
      a = small ? { x: S.x, y: S.y + S.h * 0.31, w: S.w, h: S.h * 0.69 } : { x: S.x, y: S.y + S.h * 0.27, w: S.w, h: S.h * 0.73 };
    out.bar = barAt(a);
    st.spaces.forEach((ids, i) => {
      const k = (i + 1 - st.space + 4) % 4,
        R = under(a),
        n = ids.length,
        sp =
          n > 3
            ? ['h', ...ids.map((_, j) => [1, j])]
            : n === 3
              ? ['h', [0.56, 0], [0.44, ['v', [0.6, 1], [0.4, 2]]]]
              : n === 2
                ? ['h', [i === 3 ? 0.36 : 0.6, 0], [i === 3 ? 0.64 : 0.4, 1]]
                : ['h', [1, 0]];
      const sh = (t) =>
        k
          ? {
              ...t,
              x: t.x - k * a.w * (small ? 0.1 : innerWidth < 1101 ? 0.16 : 0.3),
              y: t.y - k * a.h * (small ? 0.22 : 0.47),
              z: -k * 640,
              s: k * 0.05,
              n: 100 - k * 10,
              e: 60,
            }
          : t;
      W.split(R, sp, GAP).forEach((r, j) => {
        out[ids[j]] = sh(W.flat(r));
      });
    });
    return out;
  },
  bar(S) {
    // The desktop lies back like a table, and the bar comes forward.
    const out = {},
      w = S.w * 0.94,
      h = small ? Math.min(w * 1.15, S.h * 0.86) : w * Math.min(0.5, (S.h / w) * 0.92),
      R = { x: S.x + (S.w - w) / 2, y: S.y + S.h * 0.3, w, h };
    W.split(
      R,
      small ? ['v', [0.5, 0], [0.5, ['h', [0.5, 1], [0.5, 2]]]] : ['h', [0.3, 0], [0.4, ['v', [0.6, 1], [0.4, 2]]], [0.3, ['v', [0.5, 3], [0.5, 4]]]],
      14,
    ).forEach((r, i) => {
      out[['code', 'browser', 'term', 'design', 'chat'][i]] = {
        ...W.tip(W.flat(r), S.x + S.w / 2, R.y + h / 2, 62, 0, -330),
        s: 0.26,
        e: 70,
        n: 40 + i,
      };
    });
    out.bar = barAt(S, { z: 0 });
    return out;
  },
  themes(S) {
    const out = {};
    place(
      out,
      st.themed,
      W.split(under(S), small ? ['v', [0.55, 0], [0.45, ['h', [0.55, 1], [0.45, 2]]]] : ['h', [0.6, 0], [0.4, ['v', [0.56, 1], [0.44, 2]]]], GAP),
    );
    out.bar = barAt(S);
    out.menu = { x: S.x + S.w * (small ? 0.5 : 0.46), y: S.y + S.h * (small ? 0.62 : 0.76), z: small ? 0 : 70, rx: 0, ry: 0, rz: 0, o: 1, n: 380 };
    return out;
  },
  install(S) {
    // Three windows of a layout. Two have landed; the third is almost in place.
    const out = {},
      s = Math.min(S.w * 0.96, S.h * (small ? 1 : 1.12)),
      u = s / 104,
      x0 = S.x + (S.w - 100 * u) / 2,
      y0 = S.y + (S.h - 88 * u) / 2 + (small ? 12 : 0),
      a = { x: x0, y: y0, w: 42 * u, h: 88 * u },
      b = { x: x0 + 50 * u, y: y0 + 48 * u, w: 42 * u, h: 40 * u },
      c = { x: x0 + 50 * u, y: y0, w: 42 * u, h: 40 * u },
      r = { n: 100 };
    out.code = W.flat(a, r);
    out.term = W.flat(b, { ...r, s: 0.3 });
    out.nimble = W.flat(c, st.home3 ? { n: 140 } : { x: c.x + c.w / 2 + 6 * u, y: c.y + c.h / 2 - 9 * u, z: 80, rz: -13, e: 90, n: 140 });
    out.zones = [W.flat(c, { n: 60, o: 1 })];
    return out;
  },
};
const zoneRects = (R) =>
  W.split(
    R,
    small ? ['v', [0.46, 0], [0.27, 1], [0.27, ['h', [0.5, 2], [0.5, 3]]]] : ['h', [0.27, 1], [0.44, 0], [0.29, ['v', [0.5, 2], [0.5, 3]]]],
    GAP,
  );

/* ---------- Send everything to its place ---------- */
let now = {}; // the arrangement as it stands, for drags
function arrange({ stagger = 0, hold } = {}) {
  const S = sets[st.ch],
    t = A[st.ch](S);
  if (st.loose && st.ch !== 'home') {
    shake(S, t);
    if (t.bar) t.bar = { ...t.bar, y: t.bar.y - 70, z: 200, rx: -24, o: 0 };
  }
  for (const id of IDS) if (t[id]?.o > 0.1) t[id] = clear(t[id]);
  now = t;
  let i = 0;
  if (t.bar) {
    const w = t.bar.w;
    bar.el.classList.toggle('tiny', w < 820);
    bar.el.classList.toggle('snug', w < 1080 && w >= 820);
    bar.el.classList.toggle('tight', w < 1240);
  }
  if (t.bar2) bar2.el.classList.toggle('mini', t.bar2.w < 340);
  const dir = st.loose ? 1 : 0,
    order = IDS.filter((id) => t[id]).sort((a, b) => (dir ? t[b].z - t[a].z : t[a].x + t[a].y - t[b].x - t[b].y));
  for (const id of order) {
    if (id !== hold) O[id].to(t[id], stagger * i++);
  }
  IDS.forEach((id, k) => {
    if (!t[id]) O[id].to(waiting(S, id, k));
    els[id].inert = !t[id] || t[id].z < -500 || t[id].o < 0.5;
  });
  const X = (o, v, d) => o.to(v || { o: 0, n: o.zi < 0 ? 1 : o.zi }, v ? d : 0);
  X(barO, t.bar, Math.min(stagger * i, 260));
  X(bar2O, t.bar2, Math.min(stagger * i, 320));
  bar.el.inert = !t.bar || !t.bar.o;
  bar2.el.inert = !t.bar2;
  for (const k in zones2.objs) {
    X(zones2.objs[k], t[k]);
    zones2.objs[k].el.inert = !t[k] || st.loose;
  }
  X(board.O, t.board);
  board.el.inert = !t.board;
  panes.forEach((p, k) => X(p, t.panes?.[k]));
  zones.forEach((z, k) => {
    z.el.classList.toggle('quiet', st.ch === 'install' || (!st.loose && Object.values(st.zoneOf).includes(k)));
    X(z, t.zones?.[k], 60 * k);
  });
  menuEl.inert = !(st.menu || t.menu);
  if (!st.menu) menuO.to(t.menu || { o: 0, z: -160 });
  marks();
}
const marks = () => {
  const show =
    (!st.loose && !['leader-cuts', 'hyper', 'install', 'bar'].includes(st.ch)) || (isKeys() && list().length && !st.loose) || st.ch === 'install';
  IDS.forEach((id) => els[id].classList.toggle('focused', !!show && id === st.focus));
  const n = APPS[st.focus].title;
  if (bar.front !== n) {
    bar.front = bar2.front = n;
    bar.tint = bar2.tint = APPS[st.focus].tint;
    bar.sync();
    bar2.sync();
  }
};
const focusOn = (id, type) => {
  st.focus = id;
  marks();
  if (type && st.ch === 'themes') els[id].querySelector('[data-type]')?.focus({ preventScroll: true });
};

/* ---------- Chapters follow the scroll ---------- */
// What someone chose from another section, for when that section arrives. Scrolling somewhere else drops it.
let wanted = null;
const forget = (e) => {
  if (e.type !== 'keydown' || ['ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End', ' ', 'Tab'].includes(e.key)) wanted = null;
};
['wheel', 'touchstart', 'keydown'].forEach((type) => addEventListener(type, forget, { capture: true, passive: true }));
const enter = (ch) => {
  const first = !st.ch,
    from = st.ch;
  if (from === 'zones') zones2.leave();
  if (from === 'hyper') armed(false);
  leadHeld = null;
  board.closePick();
  st.ch = ch;
  bar.close();
  clearTimeout(enter.t);
  if (!first) st.loose = false;
  root.dataset.ch = ch;
  W.look(sets[ch].eye, first);
  if (st.menu) closeMenu(true);
  st.focus = {
    home: st.home[0],
    'leader-cuts': st.called[0] || 'code',
    hyper: st.hyp[0] || 'code',
    zones: zones2.front(),
    benches: 'browser',
    layouts: st.lay[0],
    workspaces: st.spaces[st.space - 1][0],
    bar: 'code',
    themes: st.themed[0],
    install: 'nimble',
  }[ch];
  if (ch === 'layouts') st.focus = st.lay[st.mode === 'tiles' || st.mode === 'zones' ? 0 : st.front];
  bar.ws = ch === 'workspaces' ? st.space : 1;
  bar.sync();
  if (isKeys()) board.set(ch === 'hyper' ? 'hyper' : 'leader');
  if (ch === 'zones') zones2.enter();
  paint();
  arrange({ stagger: first ? 60 : 26 });
  if (ch === 'leader-cuts' && !st.called.length)
    enter.t = setTimeout(() => {
      if (st.menu) return;
      openMenu();
      st.auto = true;
    }, 520);
  if (wanted?.ch === ch) {
    const { then } = wanted;
    wanted = null;
    then();
    return;
  }
  if (ch === 'hyper' && !st.shown) enter.t = setTimeout(showHyper, 700);
  if (ch === 'benches' && !st.bench) enter.t = setTimeout(() => runBench('shop'), 700);
  if (ch === 'bar') enter.t = setTimeout(() => bar.toggle('cpu'), 620);
};
const watch = () => {
  root.classList.toggle('scrolled', scrollY > 24);
  const mid = scrollY + innerHeight * 0.5;
  let best = CH[0],
    d = 1e9;
  for (const id of CH) {
    const g = Math.abs(sets[id].mid - mid) - (id === st.ch ? innerHeight * 0.06 : 0);
    if (g < d) {
      d = g;
      best = id;
    }
  }
  // On the way to a link's section, the ones it passes stay as they are.
  if (best !== st.ch && (!scroller?.target || scroller.target === best)) enter(best);
  if (skyMove) skyMove();
  if (!W.ahead) W.run();
};
// The wall slides with the scroll by itself where the browser can do that: see .sky canvas in page.css.
const canv = $$('.sky canvas'),
  skyMove =
    !CSS.supports('animation-timeline: scroll()') &&
    (() => {
      const m = Math.max(1, root.scrollHeight - root.clientHeight),
        y = (-scrollY / m) * 29; // of its own height, which stays the same when a phone's toolbar comes and goes
      canv.forEach((c) => {
        c.style.transform = `translateY(${y.toFixed(3)}%)`;
      });
    });

/* ---------- N: put them in place, or shake them loose ---------- */
const live = (s) => {
  $('[data-live]').textContent = s;
};
function tidy() {
  if (st.menu && !isKeys()) closeMenu();
  armed(false);
  board.closePick();
  st.loose = !st.loose;
  if (st.loose) {
    st.seed++;
    bar.close();
  }
  paint();
  arrange({ stagger: st.loose ? 16 : 34 });
  live(st.loose ? 'Windows loose' : 'Windows in place');
}
function paint() {
  $$('[data-tidy]').forEach((b) => {
    b.lastElementChild.textContent = b.classList.contains('press')
      ? st.loose
        ? 'Put them in place'
        : 'Mess them up'
      : st.loose
        ? 'Tidy up'
        : 'Mess it up';
  });
  const on = (sel, key, v) =>
    $$(sel).forEach((b) => {
      const y = b.dataset[key] === String(v);
      b.classList.toggle('on', y);
      b.setAttribute('aria-pressed', y);
    });
  on('[data-bench]', 'bench', st.bench);
  on('[data-mode]', 'mode', st.mode);
  on('[data-space]', 'space', st.space);
  on('[data-zplace]', 'zplace', zones2.S.place);
  on('[data-pick]', 'pick', st.theme);
  on('[data-look]', 'look', st.look);
  $('[data-say]').textContent = SAY[st.mode];
}

/* ---------- Leader Cuts and the Hyper key ---------- */
const isKeys = () => st.ch === 'leader-cuts' || st.ch === 'hyper',
  list = () => (st.ch === 'hyper' ? st.hyp : st.called),
  setList = (v) => {
    if (st.ch === 'hyper') st.hyp = v;
    else st.called = v;
  };
const touch = W.touch;
root.classList.toggle('touch', touch);
const kb = (t) => `<kbd>${t}</kbd>`,
  HINT = () => ({
    start: touch ? 'Tap the leader key, then a letter.' : `Tap ${kb(KEYS.leadName)} or ${kb('L')}, then a key.`,
    deeper: touch ? 'The arrow goes back a menu.' : `${kb('Backspace')} goes back a menu.`,
    lights: 'A command, run in the background.',
    files: 'A folder, in its own window.',
    tabs: 'Three websites from one key, as tabs in order.',
    hyper: touch ? 'Hold Caps Lock, or tap it, then tap a letter.' : `Hold ${kb('H')} or the key on the board, then press a letter.`,
    latched: 'Held for you. Tap it again to let go.',
    armed: 'Now any letter with a colour.',
  });
const note = (h) => {
  const n = $(st.ch === 'hyper' ? '[data-hnote]' : '[data-knote]');
  n.innerHTML = HINT()[h] || h;
};
const renderMenu = () => {
  menuEl.innerHTML = menuHTML(CUTS[st.node], st.node !== 'main');
  fitMenu();
  board.render();
};
const menuY = () => {
  const S = sets[st.ch];
  if (isKeys()) return clear({ x: innerWidth / 2, y: S.y + S.h * (small ? 0.5 : 0.52), z: 40, w: menuEl.offsetWidth, h: menuEl.offsetHeight }).y;
  return st.ch === 'zones' ? S.y + S.h * 0.5 : scrollY + innerHeight * 0.56;
};
function openMenu(node = 'main') {
  if (st.ch === 'themes') {
    menuEl.animate?.([{ scale: '1' }, { scale: '1.03' }, { scale: '1' }], { duration: 260 });
    st.menu = true;
    return;
  }
  st.node = node;
  renderMenu();
  const y = menuY();
  st.menu = true;
  menuEl.inert = false;
  menuO.jump({ x: innerWidth / 2, y: y + 26, z: 40, rx: 0, ry: 0, rz: 0, o: 0, n: 600, e: 0 });
  menuO.to({ y, z: 40, o: 1 });
  live('Leader menu open');
}
function closeMenu(quick) {
  const was = st.menu;
  st.menu = st.auto = false;
  if (st.node !== 'main') {
    st.node = 'main';
    if (st.ch === 'themes') renderMenu();
    else board.render();
  }
  if (st.ch === 'themes') return;
  menuEl.inert = true;
  if (was || menuO.t.o) menuO.to({ o: 0, z: -140, y: menuO.t.y + (quick ? 0 : 6) });
}
const back = () => {
  if (st.node !== 'main') {
    st.node = 'main';
    renderMenu();
    menuO.p.x += 120;
    menuO.wake();
  } else closeMenu();
};
// The section opens the menu itself. The first leader tap after that confirms it, rather than closing it.
const lead = () => {
  if (st.menu && st.auto) {
    st.auto = false;
    menuO.p.z += 90;
    menuO.wake();
    return;
  }
  st.menu ? closeMenu() : openMenu();
};
const noKey = (k) => {
  const p = $('.mn', menuEl);
  p.hidden = false;
  p.innerHTML = `No key for ${kb(k)}`;
  fitMenu();
  if (!W.reduced) {
    menuO.p.x += 420;
    menuO.wake();
  }
  const f = isKeys() && board.find(k);
  if (f && f.classList.contains('fr')) {
    f.classList.add('ask');
    setTimeout(() => f.classList.remove('ask'), 1600);
    note(`${kb(k)} is free. Choose it on the board.`);
  }
};
const cutOf = (k, node = st.menu ? st.node : 'main') => CUTS[node].keys[k];
function cut(k) {
  const c = cutOf(k);
  if (!c) return false;
  const b = $(`[data-k="${k}"]`, menuEl);
  if (b) {
    b.classList.add('hit');
    setTimeout(() => b.classList.remove('hit'), 200);
  }
  if (isKeys()) board.down(board.find(k));
  run(c, k, 'menu');
  return true;
}
const bringUp = (id) => {
  setList([id, ...list().filter((x) => x !== id)].slice(0, st.ch === 'hyper' ? 4 : 3));
  st.focus = id;
  st.loose = false;
  arrange();
  if (!W.reduced) {
    O[id].p.z += 240;
    O[id].wake();
  }
};
// how: from the menu, with the leader held, or with Hyper. Only the first shows a menu.
function run(c, k, how) {
  const straight = how !== 'menu',
    K0 = kb(k);
  if (c.t === 'menu') {
    if (!st.menu) openMenu(c.to);
    else {
      st.auto = false;
      st.node = c.to;
      renderMenu();
      if (!W.reduced) {
        menuO.p.x -= 160;
        menuO.p.z += 120;
        menuO.wake();
      }
    }
    if (isKeys()) note('deeper');
    live(`${c.n} menu open`);
    return;
  }
  closeMenu();
  live(c.n);
  if (c.t === 'cmd') {
    const d = root.classList.toggle('dim');
    note(isKeys() ? 'lights' : '');
    live(d ? 'Lights dimmed' : 'Lights up');
    return;
  }
  if (c.t === 'launch') {
    if (isKeys()) {
      const B = BENCH[c.bench];
      setList([...B.big, ...B.lap]);
      st.loose = false;
      st.focus = list()[0];
      arrange({ stagger: 70 });
      note(`${K0} runs the whole ${c.n} Bench.`);
    } else {
      if (st.ch === 'benches') runBench(c.bench);
      else go('benches', () => runBench(c.bench));
    }
    return;
  }
  const id = c.id;
  if (id === 'browser') els.browser.classList.toggle('tabs', c.t === 'url');
  if (!isKeys()) {
    if (now[id] && now[id].o > 0.5 && now[id].z > -500) {
      O[id].p.z += 620;
      O[id].wake();
      if (st.ch === 'layouts') bringForward(id);
      else focusOn(id);
      return;
    }
    go('leader-cuts');
    st.called = [id, ...st.called.filter((x) => x !== id)].slice(0, 3);
    st.focus = id;
    st.loose = false;
    return;
  }
  const title = APPS[id].title;
  if (c.t === 'app' && !st.loose && list()[0] === id && st.focus === id) {
    setList(list().slice(1));
    st.focus = list()[0] || 'code';
    arrange();
    if (!W.reduced) {
      O[id].p.z -= 900;
      O[id].wake();
    }
    note(`${title} is put away. ${K0} again brings it back.`);
    live(`${title} hidden`);
    return;
  }
  bringUp(id);
  if (c.t === 'folder') note('files');
  else if (c.t === 'url') note('tabs');
  else if (how === 'hold') note(`Still holding: press another.`);
  else note(`${K0} again puts ${title} away.`);
}

// Leader: a tap opens the menu as the key comes up. Held, the letters go straight through.
let leadHeld = null;
const leadDown = (via) => {
  if (leadHeld) return;
  leadHeld = { via, used: false };
  if (isKeys() && st.ch !== 'hyper') board.hold(true);
};
const leadUp = (via, lost) => {
  if (!leadHeld || leadHeld.via !== via) return;
  const used = leadHeld.used;
  leadHeld = null;
  if (st.ch === 'leader-cuts') board.hold(false);
  if (!used && !lost) lead();
};
const chord = (k) => {
  leadHeld.used = true;
  const c = CUTS.main.keys[k];
  if (c) {
    board.down(board.find(k));
    if (st.menu) closeMenu(true);
    run(c, k, 'hold');
  }
};

// Hyper: armed for as long as it is held, by a key, a finger, or a tap that latches it.
let hy = null;
function armed(v, via = 'key') {
  if (!v) {
    if (!hy) return;
    hy = null;
    st.armed = false;
    root.classList.remove('armed');
    board.hold(false);
    if (st.ch === 'hyper') {
      arrange();
      note('hyper');
    }
    return;
  }
  if (hy) return;
  hy = { via, at: performance.now(), used: false };
  st.armed = true;
  st.loose = false;
  root.classList.add('armed');
  board.hold(true);
  closeMenu(true);
  arrange();
  note('armed');
  live('Hyper held');
}
const hyperKey = (k) => {
  hy.used = true;
  const c = CUTS.main.keys[k];
  if (!c) return;
  board.down(board.find(k));
  if (c.t === 'menu') {
    armed(false);
    board.set('leader');
    run(c, k, 'menu');
    board.set('hyper');
  } else run(c, k, 'hyper');
};

/* Short plays of each idea, for a click, and for someone who only scrolls. Any real input ends them. */
let play = 0;
const wait = (ms) => new Promise((r) => setTimeout(r, ms)),
  stopPlay = () => {
    if (!play) return;
    play = 0;
    if (leadHeld?.via === 'play') {
      leadHeld = null;
      board.hold(false);
    }
    if (hy?.via === 'play') armed(false);
  };
async function script(steps) {
  const me = (play = Math.random()),
    ch = st.ch;
  for (const [ms, f] of steps) {
    await wait(W.reduced ? Math.min(ms, 60) : ms);
    if (play !== me || st.ch !== ch) return;
    f();
  }
  play = 0;
}
function demo(d) {
  stopPlay();
  clearTimeout(enter.t);
  closeMenu(true);
  board.closePick();
  st.loose = false;
  const p = (k) => () => {
    board.down(board.find(k));
    run(CUTS.main.keys[k], k, 'hold');
  };
  if (d === 'hide')
    script([
      ...(st.called[0] === 'code' && st.focus === 'code' ? [] : [[60, p('C')]]),
      [1100, p('C')],
      [1300, p('C')],
      [400, () => note(`One key opens it, hides it, brings it back.`)],
    ]);
  if (d === 'menu')
    script([
      [60, () => openMenu()],
      [
        620,
        () => {
          board.down(board.find('P'));
          cut('P');
        },
      ],
    ]);
  if (d === 'hold') {
    st.called = [];
    arrange();
    script([
      [320, () => leadDown('play')],
      [420, p('C')],
      [420, p('B')],
      [420, p('M')],
      [
        500,
        () => {
          leadHeld = null;
          board.hold(false);
          note(`No menu. Try it: hold ${touch ? 'the leader' : kb('L')} and ${touch ? 'tap' : 'press'} letters.`);
        },
      ],
    ]);
  }
  if (d === 'make') script([[60, () => board.openPick(['E', 'G', 'R', 'Q', 'Y'].find((k) => !CUTS.main.keys[k]) || 'E')]]);
}
const showHyper = () => {
  if (st.shown || hy) return;
  st.shown = true;
  const p = (k) => () => {
    board.down(board.find(k));
    run(CUTS.main.keys[k], k, 'hyper');
  };
  script([
    [0, () => armed(true, 'play')],
    [620, p('C')],
    [420, p('B')],
    [420, p('M')],
    [900, () => armed(false)],
  ]);
};

board = makeBoard({
  W,
  st,
  div,
  env,
  on: {
    key: (k) => {
      stopPlay();
      if (st.ch === 'hyper') {
        if (hy) hyperKey(k);
        else {
          board.down(board.mod());
          note(CUTS.main.keys[k] ? 'hyper' : `${kb(k)} is free. Give it a job in Leader Cuts.`);
        }
        return;
      }
      if (leadHeld) return chord(k);
      const c = cutOf(k, st.node);
      if (c) {
        if (st.menu) cut(k);
        else run(c, k, 'board');
      } else if (st.menu || !CUTS[st.node].keys[k]) {
        const n = st.node;
        if (st.menu) {
          menuO.to({ o: 0, z: -140 });
          st.menu = st.auto = false;
          menuEl.inert = true;
        }
        st.node = n;
        board.openPick(k);
      }
    },
    mod: (m, v, type, lost) => {
      stopPlay();
      if (m === 'lead') {
        if (v) leadDown('ptr');
        else leadUp('ptr', lost);
        return;
      }
      if (v) {
        if (hy?.latched) {
          armed(false);
          return;
        }
        armed(true, 'ptr');
      } else if (hy?.via === 'ptr') {
        if (!lost && !hy.used && performance.now() - hy.at < 320) {
          hy.latched = true;
          note('latched');
        } else armed(false);
      }
    },
    toggle: (m) => {
      stopPlay();
      if (m === 'lead') lead();
      else if (hy) armed(false);
      else {
        armed(true, 'latch');
        hy.latched = true;
        note('latched');
      }
    },
    back: () => {
      st.node = 'main';
      if (st.menu) renderMenu();
      else board.render();
    },
    pick: (k) => note(`What should ${kb(k)} open?`),
    made: (k, c) => {
      if (st.node !== 'main') {
        note(`${kb(k)} opens ${c.n} from Projects.`);
        return;
      }
      renderMenu();
      note(`${kb(k)} is yours, all down the page. Tap ${touch ? 'the leader' : kb('L')}, then ${kb(k)}.`);
    },
  },
});
note('start');
{
  const n = $('[data-hnote]');
  n.innerHTML = HINT().hyper;
}

/* ---------- Benches ---------- */
function runBench(k) {
  if (st.ch !== 'benches') return;
  clearTimeout(enter.t);
  const b = BENCH[k];
  st.bench = k;
  st.benchOrder = [...b.big];
  st.loose = false;
  st.focus = b.big[0];
  paint();
  arrange({ stagger: 120 });
  const all = [...b.big, ...b.lap];
  clearInterval(runBench.t);
  let i = 0;
  const say = () => {
    bar.notice(
      i < all.length ? `${b.name} <small>${i + 1} of ${all.length}</small>` : `${b.name} <small>in place</small>`,
      i < all.length ? 2000 : 1300,
    );
    if (i++ >= all.length) clearInterval(runBench.t);
  };
  say();
  runBench.t = setInterval(say, 260);
}

/* ---------- Layouts ---------- */
const LG = {
  tiles: [
    [0, 0, 12, 16],
    [14, 0, 12, 7],
    [14, 9, 12, 7],
  ],
  accordion: [
    [6, 0, 20, 16],
    [0, 1, 4, 14],
    [3, 0, 2, 16],
  ],
  scrolling: [
    [6, 0, 14, 16],
    [0, 2, 4, 12],
    [22, 2, 4, 12],
  ],
  zones: [
    [8, 0, 10, 16],
    [0, 0, 6, 16],
    [20, 0, 6, 7],
  ],
};
function setMode(m) {
  st.mode = m;
  st.loose = false;
  if (m === 'tiles' || m === 'zones') st.front = 0;
  st.focus = st.lay[st.front];
  paint();
  arrange({ stagger: 18 });
  bar.notice(
    `<span class="lg">${LG[m].map(([x, y, w, h]) => `<i style="left:${x}px;top:${y}px;width:${w}px;height:${h}px"></i>`).join('')}</span>${m[0].toUpperCase() + m.slice(1)}`,
  );
}
const bringForward = (id) => {
  const i = st.lay.indexOf(id);
  if (i < 0) return;
  if (st.mode === 'accordion' || st.mode === 'scrolling') st.front = i;
  st.focus = id;
  arrange();
};

/* ---------- Workspaces ---------- */
function goSpace(n) {
  if (st.ch !== 'workspaces') {
    go('workspaces', () => goSpace(n));
    return;
  }
  const d = (n - st.space + 4) % 4;
  if (!d && !st.loose) return;
  const old = st.space;
  st.space = n;
  st.loose = false;
  bar.ws = n;
  bar.sync();
  st.focus = st.spaces[n - 1][0];
  paint();
  arrange();
  const T = now;
  if (W.reduced) return;
  const fwd = d <= 2,
    S = sets.workspaces;
  st.spaces.forEach((ids, i) => {
    const k0 = (i + 1 - old + 4) % 4,
      k1 = (i + 1 - n + 4) % 4;
    if (!(fwd ? k0 < d : k0 === 3)) return;
    for (const id of ids) {
      const t = T[id],
        o = O[id];
      clearTimeout(o.later);
      if (fwd) {
        o.to({ ...t, x: o.v.x + S.w * 0.16, y: o.v.y + S.h * 0.3, z: 760, o: 0, s: 0, n: 160 - k0 });
        o.p.z = 0;
        o.later = setTimeout(
          () => {
            o.jump({ ...t, z: t.z - 900, x: t.x - 160, y: t.y - 120, o: 0 });
            o.to(t);
          },
          420 + k0 * 60,
        );
      } // past the camera, then round to the back
      else {
        o.jump({ ...t, x: t.x + S.w * 0.16, y: t.y + S.h * 0.3, z: 760, o: 0 });
        o.to(t);
      }
    }
  });
}

/* ---------- Bar, themes, focus ---------- */
const reads = (k) => $$('[data-read]').forEach((b) => b.classList.toggle('on', b.dataset.read === k));
function setTheme(t) {
  if (t === st.theme) return;
  st.theme = stage().dataset.theme = menuEl.dataset.theme = t;
  bar.set(t);
  bar2.set(t);
  W.sky(t);
  paint();
  if (!W.reduced && now.bar?.o) {
    barO.p.y -= 260;
    barO.p.rx += 160;
    barO.wake();
    IDS.forEach((id) => {
      if (now[id]?.o > 0.5 && now[id].z > -200) {
        O[id].p.ry += 34 * (rnd(IDS.indexOf(id), 2) > 0 ? 1 : -1);
        O[id].p.rx += 22;
        O[id].wake();
      }
    });
  }
}
$('.racks').innerHTML = THEMES.map(([t, n]) => `<button type="button" data-pick="${t}">${barSwatch(t)}<span>${n}</span></button>`).join('');
const go = (id, then) => {
  wanted = then && { ch: id, then };
  const s = $(`#${id}`);
  scroller.head(id);
  scrollTo({ top: id === 'home' ? 0 : s.offsetTop, behavior: W.reduced ? 'instant' : 'smooth' });
};
const step = (d) => {
  const next = (a, v) => a[(a.indexOf(v) + d + a.length) % a.length];
  if (st.ch === 'layouts') {
    if (st.mode === 'accordion' || st.mode === 'scrolling') {
      st.front = W.clamp(st.front + d, 0, st.lay.length - 1);
      st.focus = st.lay[st.front];
      arrange();
    } else focusOn(next(st.lay, st.focus));
  } else if (st.ch === 'themes')
    setTheme(
      next(
        THEMES.map((t) => t[0]),
        st.theme,
      ),
    );
  else if (st.ch === 'workspaces') goSpace(((st.space - 1 + d + 4) % 4) + 1);
  else if (st.ch === 'benches') runBench(next(Object.keys(BENCH), st.bench));
  else if (st.ch === 'home' && !st.loose) focusOn(next(st.home, st.focus));
  else return false;
  return true;
};

document.addEventListener('click', (e) => {
  const b = e.target.closest('button, a');
  if (!b) return;
  const d = b.dataset;
  if ('tidy' in d) tidy();
  else if ('lead' in d) lead();
  else if (d.k) cut(d.k);
  else if ('back' in d && b.closest('.menu')) back();
  else if (d.demo) demo(d.demo);
  else if (d.bench) runBench(d.bench);
  else if (d.mode) setMode(d.mode);
  else if (d.space) goSpace(+d.space);
  else if (d.pick) setTheme(d.pick);
  else if (d.look) {
    st.look = d.look;
    document.body.classList.toggle('aura', d.look === 'aura');
    paint();
  } else if (d.read) {
    if (st.ch === 'bar') {
      clearTimeout(enter.t);
      bar.toggle(d.read);
    } else go('bar', () => bar.toggle(d.read));
  } else if ('copy' in d) {
    const t = b.previousElementSibling.textContent;
    const ok = () => {
      b.textContent = 'Copied';
      live('Copied');
      st.home3 = true;
      if (st.ch === 'install') arrange();
      clearTimeout(b.t);
      b.t = setTimeout(() => {
        b.textContent = 'Copy';
        st.home3 = false;
        if (st.ch === 'install') arrange();
      }, 1700);
    };
    const old = () => {
      const x = document.createElement('textarea');
      x.value = t;
      x.style.cssText = 'position:fixed;opacity:0';
      document.body.append(x);
      x.select();
      document.execCommand('copy');
      x.remove();
      b.focus();
      ok();
    };
    navigator.clipboard?.writeText ? navigator.clipboard.writeText(t).then(ok, old) : old();
  } else if (b.matches('a[href^="#"]')) {
    e.preventDefault();
    const id = b.hash.slice(1);
    go(id);
    history.replaceState(null, '', b.hash);
    if (b.matches('.skip')) $('#install .cmd button').focus({ preventScroll: true });
  }
});

/* ---------- Downloads: links go straight to the latest installer, and Mac and Linux have more than one way in ---------- */
$$('[data-choose]').forEach((a) =>
  a.addEventListener('click', (e) => {
    e.preventDefault();
    $(`dialog[data-for="${a.dataset.choose}"]`).showModal();
    void linkFiles();
  }),
);
$$('dialog').forEach((d) =>
  d.addEventListener('click', (e) => {
    if (e.target === d) d.close();
  }),
);
// A click that beats the answer from GitHub waits for it.
$$('[data-file]').forEach((a) =>
  a.addEventListener('click', async (e) => {
    if (a.href !== RELEASE_PAGE) return;
    e.preventDefault();
    await linkFiles();
    location.href = a.href;
  }),
);

/* ---------- Keys. Browser shortcuts, Tab, Space and the up and down arrows are left alone. ---------- */
let metaAlone = false;
addEventListener('keydown', (e) => {
  if ($('dialog[open]')) return;
  if (play && !e.metaKey && e.key !== 'Tab') stopPlay();
  metaAlone = e.code === KEYS.lead && !e.repeat;
  if (metaAlone && st.ch === 'leader-cuts') board.hold(true);
  else if (e.code !== KEYS.lead && (e.metaKey || e.ctrlKey) && !leadHeld && !hy) board.hold(false);
  const f = e.target.closest?.('input, textarea, [contenteditable]'),
    alt = e.altKey && !e.metaKey && !e.ctrlKey,
    k = e.key.length === 1 ? e.key.toUpperCase() : e.key;
  if (hy && (e.metaKey || e.ctrlKey)) armed(false);
  if (!f && !e.metaKey && !e.ctrlKey && !hy && !leadHeld && zones2.key(e, k)) {
    e.preventDefault();
    return;
  }
  if (alt && /^Digit[1-4]$/.test(e.code)) {
    e.preventDefault();
    goSpace(+e.code[5]);
    return;
  }
  if (alt && e.code === 'Slash') {
    e.preventDefault();
    if (st.ch !== 'layouts') go('layouts');
    cycle();
    return;
  }
  if (e.key === 'Escape') {
    if (hy) armed(false);
    else if (st.menu) closeMenu();
    else if (bar.open) bar.close();
    else f?.blur();
    return;
  }
  if (f || e.metaKey || e.ctrlKey || e.altKey || e.repeat) return;
  const letter = /^[A-Z]$/.test(k);
  if (hy && letter && k !== 'H') {
    e.preventDefault();
    hyperKey(k);
    return;
  }
  if (leadHeld && letter && k !== 'L') {
    e.preventDefault();
    chord(k);
    return;
  }
  if (st.menu && k === 'Backspace') {
    e.preventDefault();
    back();
    return;
  }
  if (st.menu && letter && k !== 'L') {
    if (cut(k)) {
      e.preventDefault();
      return;
    }
    if (!st.auto) {
      if (st.ch !== 'themes') noKey(k);
      return;
    }
  }
  if (k === 'N') {
    $$('[data-tidy]').forEach((b) => b.classList.add('down'));
    tidy();
  } else if (k === 'L') leadDown('key');
  else if (k === 'H' && st.ch === 'hyper') armed(true, 'key');
  else if (st.ch === 'layouts' && 'TASZ'.includes(k)) setMode({ T: 'tiles', A: 'accordion', S: 'scrolling', Z: 'zones' }[k]);
  else if (/^[1-4]$/.test(k)) goSpace(+k);
  else if (k === 'ArrowLeft' || k === 'ArrowRight') {
    if (step(k === 'ArrowLeft' ? -1 : 1)) e.preventDefault();
  } else return;
});
addEventListener('keyup', (e) => {
  $$('.down').forEach((b) => b.classList.remove('down'));
  const k = e.key.toUpperCase();
  if (k === 'L') leadUp('key');
  if (k === 'H' && hy?.via === 'key') armed(false);
  if (e.code === KEYS.lead) {
    if (st.ch === 'leader-cuts' && !leadHeld) board.hold(false);
    if (metaAlone && !e.target.closest?.('input, textarea')) lead();
  }
  metaAlone = false;
});
// A key let go somewhere else never reports back, so nothing stays held.
const release = () => {
  leadHeld = null;
  metaAlone = false;
  armed(false);
  board.hold(false);
};
addEventListener('blur', release);
document.addEventListener('visibilitychange', () => {
  if (document.hidden) release();
});
addEventListener('pointerdown', () => stopPlay(), true);
const cycle = () => {
  const m = Object.keys(SAY);
  setMode(m[(m.indexOf(st.mode) + 1) % 4]);
};

/* ---------- Hands: pick a window up, throw it, drop it in ---------- */
let grab = null,
  swallow = false;
const lists = () =>
  ({
    home: st.loose ? null : st.home,
    'leader-cuts': st.called,
    hyper: st.hyp,
    benches: st.benchOrder,
    layouts: st.mode === 'zones' ? null : st.lay,
    themes: st.themed,
    workspaces: st.spaces[st.space - 1],
  })[st.ch];
stage().addEventListener('pointerdown', (e) => {
  const el = e.target.closest('.win');
  if (!el || e.button || (e.target.closest('input, textarea') && e.pointerType !== 'touch')) {
    if (el) pick(el.dataset.id, true);
    return;
  }
  const o = O[el.dataset.id],
    at = W.at(e.clientX, e.clientY, o.v.z);
  grab = {
    o,
    el,
    id: e.pointerId,
    sx: e.clientX,
    sy: e.clientY,
    dx: o.v.x - at[0],
    dy: o.v.y - at[1],
    z: o.v.z,
    on: false,
    x: e.clientX,
    y: e.clientY,
    tr: [],
    at: e.target,
  };
});
function stage() {
  return $('.stage');
}
addEventListener('pointermove', (e) => {
  if (e.pointerType === 'mouse') {
    W.mx = -(e.clientX / innerWidth - 0.5) * 2;
    W.my = -(e.clientY / innerHeight - 0.5) * 2;
    W.run();
  }
  if (!grab || e.pointerId !== grab.id) return;
  const g = grab,
    o = g.o;
  if (!g.on) {
    if (Math.hypot(e.clientX - g.sx, e.clientY - g.sy) < 5) return;
    if (st.menu) closeMenu();
    g.on = true;
    o.held = true;
    root.classList.add('holding');
    clearTimeout(o.later);
    g.el.classList.add('held');
    g.el.setPointerCapture(e.pointerId);
    o.el.style.zIndex = o.zi = 700;
    st.focus = g.el.dataset.id;
    marks();
    o.to({ z: st.loose ? Math.max(120, o.v.z + 60) : 90, rx: 0, ry: 0, rz: st.loose ? o.t.rz * 0.4 : -1.2, e: 130, s: 0, d: 0, n: 700 });
    if (st.ch === 'layouts' && st.mode === 'zones')
      zones.forEach((z) => {
        z.el.style.zIndex = 500;
        z.zi = 500;
      });
    if (st.ch === 'zones') zones2.hide();
  }
  g.x = e.clientX;
  g.y = e.clientY;
  follow();
  W.run();
});
const follow = () => {
  const g = grab,
    o = g.o,
    at = W.at(g.x, g.y, o.v.z),
    nx = at[0] + g.dx,
    ny = at[1] + g.dy,
    t = performance.now();
  g.tr.push([t, nx, ny]);
  while (g.tr.length > 2 && t - g.tr[0][0] > 90) g.tr.shift();
  const a = g.tr[0],
    dt = Math.max(16, t - a[0]) / 1000;
  o.p.x = (nx - a[1]) / dt;
  o.p.y = (ny - a[2]) / dt;
  o.v.x = nx;
  o.v.y = ny;
};
// The rest make room as soon as the pointer is over another window's place.
const trade = () => {
  if (st.ch === 'zones') {
    zones2.carry(grab.x, grab.y);
    return;
  }
  const g = grab,
    o = g.o,
    t = performance.now(),
    [X, Y] = W.at(g.x, g.y, 0),
    id = o.id,
    hit = (t) => t && Math.abs(X - t.x) < t.w / 2 && Math.abs(Y - t.y) < t.h / 2;
  if (st.ch === 'layouts' && st.mode === 'zones') {
    const R = zoneRects(under(sets.layouts)),
      i = R.findIndex((r) => X > r.x && X < r.x + r.w && Y > r.y && Y < r.y + r.h);
    zones.forEach((z, k) => z.el.classList.toggle('hot', k === i));
    g.zone = i;
    return;
  }
  const L = lists();
  if (!L || !L.includes(id)) return;
  const over = L.find((x) => x !== id && hit(now[x]));
  if (!over || t - (g.sw || 0) < 160) return;
  if (st.ch === 'layouts' && st.mode !== 'tiles' && over === st.lay[st.front]) return;
  g.sw = t;
  const i = L.indexOf(id),
    j = L.indexOf(over);
  [L[i], L[j]] = [L[j], L[i]];
  if (st.ch === 'layouts' && st.mode !== 'tiles') st.front = L.indexOf(id);
  arrange({ hold: id });
};
W.after = () => {
  if (grab?.on && !st.loose) trade();
  if (grab?.on && performance.now() - grab.tr.at(-1)[0] > 70) {
    grab.o.p.x *= 0.8;
    grab.o.p.y *= 0.8;
  }
};
const drop = (e) => {
  if (!grab || e.pointerId !== grab.id) return;
  const g = grab,
    o = g.o;
  grab = null;
  if (!g.on) {
    if (e.type === 'pointerup' && st.ch === 'zones' && !st.loose) zones2.tap(e, g.at);
    else if (e.type === 'pointerup' && !e.target.closest('button')) pick(o.id, true);
    return;
  }
  swallow = true;
  setTimeout(() => {
    swallow = false;
  }, 0);
  o.held = false;
  root.classList.remove('holding');
  g.el.classList.remove('held');
  zones.forEach((z) => z.el.classList.remove('hot'));
  if (performance.now() - g.tr.at(-1)[0] > 80) o.p.x = o.p.y = 0;
  const id = o.id;
  if (st.ch === 'zones' && !st.loose) {
    zones2.land(id);
    return;
  }
  if (st.loose) {
    // Thrown: it glides, slows and stays where it stops.
    const vx = o.p.x,
      vy = o.p.y,
      r = W.clamp(vx * 0.008, -14, 14),
      S = sets[st.ch],
      m = 40,
      t = {
        ...now[id],
        x: W.clamp(o.v.x + vx * 0.3, m, innerWidth - m),
        y: W.clamp(o.v.y + vy * 0.3, scrollY + 80, scrollY + innerHeight - 40),
        z: 60,
        rx: W.clamp(-vy * 0.006, -10, 10),
        ry: W.clamp(r + rnd(S.w + vx) * 6, -18, 18),
        rz: W.clamp(r * 0.7, -9, 9),
        e: 110,
        d: 1,
        n: 160 + (drop.n = (drop.n || 0) + 1),
      };
    now[id] = t;
    o.to(t);
    return;
  }
  if (st.ch === 'layouts' && st.mode === 'zones' && g.zone >= 0) {
    st.zoneOf[id] = g.zone;
    st.lay = [id, ...st.lay.filter((x) => x !== id)];
  }
  arrange();
};
addEventListener('pointerup', drop);
addEventListener('pointercancel', drop);
addEventListener(
  'click',
  (e) => {
    if (swallow) {
      e.preventDefault();
      e.stopPropagation();
    }
  },
  true,
);
document.addEventListener('dragstart', (e) => e.preventDefault());
function pick(id, type) {
  if (isKeys() && !st.loose) {
    closeMenu();
    if (!list().includes(id)) bringUp(id);
    else {
      st.focus = id;
      marks();
    }
    return;
  }
  if (st.ch === 'workspaces' && !st.loose) {
    const i = st.spaces.findIndex((s) => s.includes(id));
    if (i + 1 !== st.space) return goSpace(i + 1);
  }
  if (st.ch === 'layouts' && !st.loose) return bringForward(id);
  if (st.ch === 'bar' || st.ch === 'install') return;
  if (st.loose) {
    O[id].to({ z: 140, n: 170 + (drop.n = (drop.n || 0) + 1) });
    return;
  }
  focusOn(id, type && !W.ahead); // a tap must not bring up a phone's keyboard
}
IDS.forEach((id) =>
  els[id].addEventListener('focusin', () => {
    if (st.focus !== id && now[id]?.o > 0.5) {
      st.focus = id;
      marks();
    }
  }),
);

/* ---------- Tab goes through a section's own windows, in the middle of its words and controls ---------- */
const TABS = 'a[href], button:not([disabled]), input, textarea, [tabindex="0"]',
  seen = (n) => n.tabIndex >= 0 && !n.closest('[inert], [hidden]') && n.getClientRects().length && getComputedStyle(n).visibility !== 'hidden';
const space = stage(),
  edge0 = div('gate'),
  edge1 = div('gate');
[edge0, edge1].forEach((g) => {
  g.tabIndex = 0;
});
space.prepend(edge0);
space.append(edge1);
const inside = () =>
  $$(TABS, space)
    .filter((n) => n !== edge0 && n !== edge1 && seen(n))
    .sort((a, b) => {
      const g = (n) => (n.closest('.zo') ? 0 : n.closest('.board') ? 1 : n.closest('.nb') ? 2 : 3);
      return g(a) - g(b);
    });
const outside = () => $$(TABS).filter((n) => !space.contains(n) && (n.matches('.gate') || seen(n))),
  gates = {};
let heading = 0;
// Focus moves first, and the page follows if the windows come to rest with the control out of sight.
const reach = (n) => {
  n.focus({ preventScroll: true });
  clearTimeout(reach.t);
  const until = performance.now() + 1200;
  let was = NaN;
  const look = () => {
    // A bar that shrinks for this section can drop the control that had the focus.
    if (document.activeElement === document.body && !seen(n)) {
      const [first] = inside();
      if (first) reach(first);
      return;
    }
    if (document.activeElement !== n) return;
    const r = n.getBoundingClientRect();
    if (Math.abs(r.top - was) > 0.5 || Number.isNaN(was)) {
      was = r.top;
      reach.t = setTimeout(look, 120);
      return;
    }
    const head = $('header').getBoundingClientRect().bottom + 8,
      low = r.bottom - innerHeight + 16,
      by = r.top < head ? r.top - head : low > 0 ? Math.min(low, r.top - head) : 0;
    if (performance.now() < until) reach.t = setTimeout(look, 200);
    if (Math.abs(by) < 1) return;
    root.classList.remove('snaps'); // the page would go straight back
    scrollBy({ top: by, behavior: W.reduced ? 'instant' : 'smooth' });
  };
  look();
};
CH.forEach((id) => {
  const g = (gates[id] = div('gate'));
  g.tabIndex = 0;
  $(`#${id} .set`).append(g);
  g.addEventListener('focus', (e) => {
    const f = e.relatedTarget,
      back = heading ? heading < 0 : f && g.compareDocumentPosition(f) & 4 && !space.contains(f);
    heading = 0;
    const top = id === 'home' ? 0 : $(`#${id}`).offsetTop;
    if (Math.abs(scrollY - top) > 1) scrollTo({ top, behavior: 'instant' });
    if (st.ch !== id) {
      if (st.ch !== id) enter(id);
      if (id === 'zones') {
        const z = zones2.objs.zo,
          t = { ...z.t };
        z.jump({ ...t, o: 0.2 });
        z.to(t);
        z.el.style.visibility = 'visible';
      }
    }
    const all = inside();
    if (all.length) reach(back ? all.at(-1) : all[0]);
    else over(back ? -1 : 1);
  });
});
const over = (d) => {
  const all = outside(),
    n = all[all.indexOf(gates[st.ch]) + d];
  heading = n?.matches('.gate') ? d : 0;
  n?.focus();
}; // on to the next words, or straight to the next section's windows
space.addEventListener('keydown', (e) => {
  if (e.key !== 'Tab' || e.altKey || e.ctrlKey || e.metaKey) return;
  const all = inside(),
    i = all.indexOf(document.activeElement);
  if (i < 0) return;
  e.preventDefault();
  const n = all[i + (e.shiftKey ? -1 : 1)];
  if (n) reach(n);
  else over(e.shiftKey ? -1 : 1);
});
[edge0, edge1].forEach((g) =>
  g.addEventListener('focus', () => {
    const h = $$('header a, header button').filter(seen);
    (g === edge0 ? $('main h1') && outside().find((n) => n.closest('main')) : h.at(-1))?.focus();
  }),
);

/* ---------- Start ---------- */
zones2 = makeZones({ W, O, els, st, div, arrange, marks, live, waiting, barAt, bar, IDS, env, paint });
KEYS.mods.forEach((m, i) => {
  $(`[data-m${i}]`).textContent = m;
});
$('[data-zmod]').textContent = KEYS.mac ? '⌘' : 'Ctrl';
menuEl.dataset.theme = 'monolith';
bar.set('monolith');
bar2.set('monolith');
bar2.el.classList.add('tiny');
W.sky('monolith');
measure();
{
  const s = slots['leader-cuts'];
  board.O.jump({ x: s.x + s.w / 2, y: s.y + s.h / 2, w: s.w, h: s.h, z: 0, o: 0 });
}
board.render(true);
paint();
$$('.win [data-type]').forEach((n) => {
  n.tabIndex = 0;
});
setInterval(() => {
  bar.sync();
  bar2.sync();
}, 5000);
st.loose = true;
const S0 = sets.home,
  M0 = mess(S0);
if (!W.reduced && scrollY < 200)
  for (const id of IDS)
    if (M0[id])
      O[id].jump({
        ...M0[id],
        x: S0.x + S0.w / 2 + (M0[id].x - S0.x - S0.w / 2) * 1.5,
        y: M0[id].y + 120,
        z: M0[id].z - 1300,
        ry: M0[id].ry * 2.2,
        rx: M0[id].rx + 14,
        o: 0,
      });
scroller = makeScroll({ sections: CH.map((id) => $(`#${id}`)), mac: KEYS.mac, reduced: () => W.reduced, still: () => !!grab?.on });
watch();
addEventListener('scroll', watch, { passive: true });
let rt,
  moving = 0, // while a swipe is moving the page
  owed = false,
  wide = innerWidth,
  placed = '',
  keyed = '';
addEventListener(
  'scroll',
  () => {
    if (!W.ahead) return;
    clearTimeout(moving);
    moving = setTimeout(() => {
      moving = 0;
      if (owed) re();
    }, 160);
  },
  { passive: true },
);
const re = () => {
  // A phone's toolbar slides as the page scrolls and resizes the display each time. Measuring waits for the page to rest.
  owed = !!moving && innerWidth === wide;
  if (owed) return;
  wide = innerWidth;
  scroller.keep();
  measure(); // before the scroll event of keep(), or watch() compares it with the old places
  cancelAnimationFrame(rt);
  rt = requestAnimationFrame(() => {
    // A phone's toolbar comes and goes as the page scrolls. It resizes the display and moves nothing on the page.
    const at = JSON.stringify([innerWidth, sets, slots], (_, v) => (typeof v === 'number' ? Math.round(v) : v)); // a fraction is only where the scroll was
    if (at === placed) return;
    placed = at;
    const { w, h } = slots['leader-cuts'],
      size = [innerWidth, w, h].join();
    if (size !== keyed) {
      keyed = size;
      board.size();
      board.O.jump({ w, h });
      board.O.size({ w, h }); // now, because the keys are placed by measuring them
      board.size();
    }
    watch();
    zones2.fit();
    W.look(sets[st.ch].eye);
    arrange();
    if (st.menu && st.ch !== 'themes') menuO.to({ x: innerWidth / 2, y: menuY() });
  });
};
addEventListener('resize', re);
document.fonts?.ready.then(re);
// Notes under a heading can take another line, which moves the windows' space.
const grown = new ResizeObserver(re);
$$('.copy, .set').forEach((n) => grown.observe(n));
setTimeout(() => $('.press').classList.add('nudge'), 1900);
