// The Workspace bar in each theme, the panels its readings open, and the leader menu. Sample readings, a real clock.
import { ICONS } from './apps.js';

const s = (d, x = '') => `<svg class="bi ${x}" viewBox="0 0 18 18" aria-hidden="true">${d}</svg>`,
  p = (d) => `<path d="${d}"/>`;
const IC = {
  cpu: s(
    p(
      'M4.500 4.500h9v9h-9zM7.200 7.200h3.600v3.600H7.200zM6.500 4.500v-2M9 4.500v-2M11.500 4.500v-2M6.500 15.500v-2M9 15.500v-2M11.500 15.500v-2M4.500 6.500h-2M4.500 9h-2M4.500 11.500h-2M15.500 6.500h-2M15.500 9h-2M15.500 11.500h-2',
    ),
  ),
  memory: s(
    p(
      'M1.800 5h14.400v6.500H1.800zM4.300 7.200v2.200M7.400 7.200v2.200M10.500 7.200v2.200M13.600 7.200v2.200M4 11.500v2M7.300 11.500v2M10.600 11.500v2M13.900 11.500v2',
    ),
  ),
  battery: s(
    '<rect x="1" y="5" width="14" height="8" rx="2.200"/><rect class="fl" x="2.800" y="6.800" width="8.600" height="4.400" rx=".9"/><path d="M17 7.800v2.400"/>',
  ),
  sound: s(p('M2 7v4h2.600L8.500 14V4L4.600 7zM11 6.700a3.300 3.300 0 0 1 0 4.600M13.200 4.600a6.200 6.200 0 0 1 0 8.800')),
  github: s(
    '<path class="fl" transform="translate(1.200 1.200) scale(.975)" d="M8 0C3.580 0 0 3.580 0 8c0 3.540 2.290 6.530 5.470 7.590.4.070.55-.17.55-.38 0-.19-.01-.82-.01-1.490-2.010.37-2.530-.49-2.690-.94-.09-.23-.48-.94-.82-1.130-.28-.15-.68-.52-.01-.53.63-.01 1.080.58 1.230.82.72 1.210 1.870.87 2.330.66.07-.52.28-.87.51-1.070-1.780-.2-3.640-.89-3.640-3.950 0-.87.31-1.590.82-2.150-.08-.2-.36-1.020.08-2.120 0 0 .67-.21 2.200.82.64-.18 1.320-.27 2-.27s1.360.09 2 .27c1.530-1.040 2.200-.82 2.200-.82.44 1.100.16 1.920.08 2.120.51.56.82 1.270.82 2.150 0 3.070-1.870 3.750-3.650 3.950.29.25.54.73.54 1.480 0 1.070-.01 1.930-.01 2.200 0 .21.15.46.55.38A8.010 8.010 0 0 0 16 8c0-4.420-3.580-8-8-8"/>',
  ),
  ai: s('<circle cx="9" cy="9" r="6.200" class="tk"/><path d="M9 2.800a6.200 6.200 0 1 1-3 11.600"/>'),
  clock: s('<circle cx="9" cy="9" r="6.200"/><path d="M9 5.500V9l2.300 1.400"/>'),
  app: '<span class="ap" data-ap>C</span>',
};
const LABEL = { cpu: 'CPU', memory: 'Memory', battery: 'Battery', sound: 'Sound', clock: 'Clock', ai: 'AI usage', github: 'GitHub' };
const meter = (n, of = 8) => `<span class="mt">${Array.from({ length: of }, (_, i) => `<i class="${i < n ? 'on' : ''}"></i>`).join('')}</span>`;
const rd = (k, v, m = '') =>
  `<button type="button" class="rd" data-p="${k}" aria-label="${LABEL[k]}: ${v.replace(/<[^>]+>/g, '')}" aria-expanded="false">${IC[k]}${m}<span class="v">${v}</span></button>`;
const pc = (n) => `${n}<small>%</small>`;
const R = {
  app: '<span class="app">' + IC.app + '<b data-front>Code</b></span>',
  ai: rd('ai', `<span class="nm">Codex</span> 58%<small class="more"> 5 h · 4h 10m</small>`),
  aiM: rd('ai', `<span class="nm">Codex</span> 58%`, meter(5)),
  cpu: rd('cpu', pc(23)),
  cpuM: rd('cpu', pc(23), meter(2)),
  memory: rd('memory', pc(59)),
  memM: rd('memory', pc(59), meter(5)),
  battery: rd('battery', pc(84)),
  sound: rd('sound', `<span data-vol>46</span><small>%</small>`),
  github: rd('github', '3'),
  clock: rd('clock', '<small class="dt" data-date></small> <b data-time></b>'),
  ws: `<span class="ws" role="group" aria-label="Workspaces">${[1, 2, 3, 4].map((n) => `<button type="button" data-ws="${n}" aria-label="Workspace ${n}"><span>${n}</span></button>`).join('')}</span>`,
};
R.named = ['Code', 'Design', 'Plan', 'Chat'].reduce((ws, name, i) => ws.replace(`aria-label="Workspace ${i + 1}"><span>${i + 1}</span>`, `aria-label="Workspace ${i + 1}, ${name}"><span>${i + 1}</span><b>${name}</b>`), R.ws);
const STOPS = {
  1: 'M6.500 5.500 3 9l3.500 3.500M11.500 5.500 15 9l-3.500 3.500',
  2: 'M3.500 4h7.500v7.500H3.500zM12.500 7.200a3.700 3.700 0 1 1-5.300 5.200',
  3: 'M3.500 14.500 4.300 11 12 3.300l2.700 2.700L7 13.700zM10.300 5l2.700 2.700',
  4: 'M3 4.500h12v7.500H8.500L5.500 14.500V12H3z',
};
const stations = R.ws.replace(/<span>(\d)<\/span>/g, (_, n) => `${s(p(STOPS[n]))}<span>${n}</span>`);
const g = (cls, ...x) => `<div class="g ${cls}">${x.join('')}</div>`;
const BUILD = {
  monolith: () =>
    `<div class="l">${g('cap', R.app)}${g('cap', R.ai)}</div><div class="m">${g('cap tab-ws', R.ws)}</div><div class="e">${g('cap gh', R.github)}${g('cap', R.cpu, R.memory)}${g('cap', R.battery, R.sound)}${g('cap', R.clock)}</div>`,
  halo: () => `<div class="m one">${R.app}${R.ai}${R.ws}${R.github}${R.cpu}${R.memory}${R.battery}${R.sound}${R.clock}</div>`,
  capsule: () => `<div class="m one">${R.ws}${R.app}${R.ai}${R.github}${R.cpu}${R.memory}${R.battery}${R.sound}${R.clock}</div>`,
  overdrive: () =>
    `<div class="l">${R.ws}${R.aiM}</div><div class="m">${R.app}</div><div class="e">${R.github}${R.cpuM}${R.memM}${R.battery}${R.sound}${R.clock}</div>`,
  orchid: () =>
    `<div class="l">${g('cap', R.ws, R.app, R.ai)}</div><div class="m">${g('cap', IC.clock.replace('bi', 'bi ck'), R.clock)}</div><div class="e">${g('cap', R.github, R.cpu, R.memory, R.battery, R.sound)}</div>`,
  folio: () =>
    `<div class="l">${R.app}${R.ai}</div><div class="m">${R.named}</div><div class="e">${R.github}${R.cpu}${R.memory}${R.battery}${R.sound}${R.clock}</div>`,
  transit: () =>
    `<div class="l">${R.app}${R.ai}</div><div class="m">${stations}</div><div class="e">${R.github}${R.cpu}${R.memory}${R.battery}${R.sound}${R.clock}</div>`,
};
BUILD.ember = BUILD.monolith;

// Tide draws a Workspace as its picture and a reading as a ring around its icon.
const PICTURES = [
  '<path d="M6.500 5.500 3 9l3.500 3.500M11.500 5.500 15 9l-3.500 3.500"/>',
  '<circle cx="7" cy="7" r="3.800"/><path d="M12.200 8h2.300v6.500H8v-2.300"/>',
  '<path d="m3.500 14.500.9-3.600 7.500-7.500a1.800 1.800 0 0 1 2.700 2.700l-7.500 7.500z"/>',
  '<path d="M3 4h12v8.500H9l-3 2.800v-2.800H3z"/>',
];
const ringed = (html, value) =>
  html.replace(/<svg class="bi[^]*?<\/svg>/, (icon) => `<span class="ring" style="--v:${value}"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="10.500"/><circle class="arc" cx="12" cy="12" r="10.500" pathLength="100"/></svg>${icon}</span>`);
const tideSpaces = R.ws.replace(/<span>(\d)<\/span>/g, (_, n) => `<span>${s(PICTURES[n - 1])}</span>`);
const tide = {
  cpu: ringed(R.cpu, 23),
  memory: ringed(R.memory, 59),
  battery: ringed(R.battery, 84),
  sound: ringed(R.sound, 'var(--vol, 46)'),
  ai: ringed(R.ai, 58),
};
BUILD.tide = () =>
  `<div class="l">${R.app}${tide.ai}</div><div class="m">${tideSpaces}</div><div class="e">${R.github}${tide.cpu}${tide.memory}${tide.battery}${tide.sound}<i class="rule"></i>${R.clock}</div>`;

/* ---------- Panels ---------- */
const head = (t, sub, x = '') => `<header><div><h3>${t}</h3><span>${sub}</span></div>${x}</header>`;
const pill = (t, c = '') => `<em class="pill ${c}"><i></i>${t}</em>`;
const APPS5 = [
    ['Code', 9.2],
    ['Browser', 6.4],
    ['Design', 3.8],
    ['Music', 2.1],
    ['Terminal', 1.2],
  ],
  MEM5 = [
    ['Browser', 3.4],
    ['Design', 2.1],
    ['Code', 1.6],
    ['Chat', 0.8],
    ['Music', 0.5],
  ];
const top = (rows, unit, max) =>
  `<ol>${rows.map(([n, v]) => `<li><b>${n}</b><span class="br"><i style="width:${(v / max) * 100}%"></i></span><span>${v}${unit}</span></li>`).join('')}</ol>`;
const wave = (seed, base, amp) => {
  let d = '';
  for (let i = 0; i <= 30; i++) {
    const y = 60 - (base + amp * (Math.sin(i * 0.62 + seed) * 0.6 + Math.sin(i * 0.27 + seed * 2) * 0.7));
    d += `${i ? 'L' : 'M'}${i * 10} ${y.toFixed(1)}`;
  }
  return `<svg class="ch" viewBox="0 0 300 62" preserveAspectRatio="none" aria-hidden="true"><path class="ar" d="${d}V62H0Z"/><path class="li" d="${d}"/></svg>`;
};
const cores = (a, c) => a.map((v) => `<span class="co ${c}"><i style="height:${v}%"></i></span>`).join('');
const lim = (n, l, v, pace, r, c) =>
  `<div class="lm"><span>${n}${l ? ` <small>${l}</small>` : ''}</span><span class="br ${c}"><i style="width:${v}%"></i><u style="left:${pace}%"></u></span><b>${v}%</b><small>${r}</small></div>`;
const run = (x) => `<span class="rn">${[...x].map((c) => `<i class="${c === 'x' ? 'bad' : c === 'r' ? 'run' : ''}"></i>`).join('')}</span>`;
const month = (off) => {
  const n = new Date(),
    f = new Date(n.getFullYear(), n.getMonth() + off, 1),
    st = new Date(f);
  st.setDate(1 - ((f.getDay() + 6) % 7));
  const wk = (d) => {
    const t = new Date(d);
    t.setDate(t.getDate() + 3);
    const j = new Date(t.getFullYear(), 0, 4);
    return 1 + Math.round(((t - j) / 864e5 - 3 + ((j.getDay() + 6) % 7)) / 7);
  };
  let h = `<div class="mo"><b>${f.toLocaleDateString('en-GB', { month: 'long', year: 'numeric' })}</b><button type="button" data-mo="-1" aria-label="Previous month">${ICONS.back}</button><button type="button" data-mo="1" aria-label="Next month">${ICONS.fwd}</button></div><div class="cg"><small></small>${['Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa', 'Su'].map((d) => `<small>${d}</small>`).join('')}`;
  for (let r = 0; r < 6; r++) {
    h += `<small>${wk(st)}</small>`;
    for (let c = 0; c < 7; c++) {
      h += `<span class="${st.getMonth() !== f.getMonth() ? 'o' : ''} ${st.toDateString() === n.toDateString() ? 'on' : ''}">${st.getDate()}</span>`;
      st.setDate(st.getDate() + 1);
    }
  }
  return h + '</div>';
};
const PANEL = {
  cpu: () =>
    head('CPU', 'Last minute, every 2 s', pill('Normal load')) +
    `<div class="big"><strong>23<small>%</small></strong><span>10 cores<br>4 performance · 6 efficiency</span></div>${wave(1.2, 20, 9)}<div class="cs">${cores([38, 29, 12, 7], 'a')}<b></b>${cores([44, 26, 15, 6, 20, 13], 'b')}</div><h4>Top by CPU</h4>${top(APPS5, '%', 9.2)}`,
  memory: () =>
    head('Memory', 'Used out of installed', pill('Normal pressure')) +
    `<div class="big"><strong>14.2<small>GB</small></strong><span>of 24 GB<br>Swap 0.0 of 1 GB</span></div><div class="st"><i style="flex:9.1"></i><i style="flex:2.9"></i><i style="flex:2.2"></i><i style="flex:6.4"></i></div><dl><dt>Apps</dt><dd>9.1 GB</dd><dt>Wired</dt><dd>2.9 GB</dd><dt>Compressed</dt><dd>2.2 GB</dd><dt>Cached files</dt><dd>6.4 GB</dd></dl><h4>Top by memory</h4>${top(MEM5, ' GB', 3.4)}`,
  battery: () =>
    head('Battery', 'About 6 h 42 min left', pill('On battery', 'plain')) +
    `<div class="big"><strong>84<small>%</small></strong></div><div class="bt"><i style="width:84%"></i></div><h4>Last 12 hours</h4><div class="hi">${[52, 48, 44, 39, 35, 42, 55, 68, 80, 91, 97, 100, 100, 98, 96, 95, 93, 91, 90, 88, 87, 86, 85, 84].map((v, i) => `<i class="${i > 4 && i < 12 ? 'chg' : ''}" style="height:${v}%"></i>`).join('')}</div><dl><dt>Maximum capacity</dt><dd>98%</dd><dt>Cycle count</dt><dd>48</dd><dt>Condition</dt><dd>Normal</dd><dt>Temperature</dt><dd>29 °C</dd></dl>`,
  sound: () =>
    head('Sound', 'Studio Display') +
    `<label class="sl">${IC.sound}<input type="range" min="0" max="100" value="46" aria-label="Volume"><b data-vol>46</b></label><h4>Output</h4><div class="out" role="radiogroup" aria-label="Output">${['Studio Display', 'Built-in speakers', 'Headphones'].map((n, i) => `<button type="button" role="radio" aria-checked="${!i}">${n}</button>`).join('')}</div>`,
  clock: () =>
    `<header><div><strong class="hour" data-time></strong></div><span class="rt" data-long></span></header><div class="cal" data-off="0">${month(0)}</div>`,
  ai: () =>
    head('AI usage', 'Checked 1 min ago') +
    `<div class="lm h"><small>Limit</small><small></small><small>Left</small><small>Resets in</small></div><h5>Claude</h5>${lim('Session', '5 h', 88, 63, '3 h 10 min', 'cl')}${lim('Weekly', '', 72, 52, '3 d 14 h', 'cl')}<h5>Codex</h5>${lim('Session', '5 h', 94, 83, '4 h 10 min', 'cx')}${lim('Weekly', '', 58, 46, '3 d 4 h', 'cx')}<h5>Copilot</h5>${lim('Monthly', '', 81, 55, '17 d', 'cp')}`,
  github: () =>
    head('GitHub', 'Checked 1 min ago', pill('Needs you · 3', 'plain')) +
    `<div class="repo"><h5><small>foldlight /</small> shop</h5><div class="gr"><span>main</span>${run('ooooooooxx')}<b class="bad">Broken for 2 h</b></div><dl><dt>Pull requests</dt><dd>6</dd><dt>Issues</dt><dd>23</dd><dt>Review requested</dt><dd>2</dd><dt>Assigned to you</dt><dd>2</dd></dl></div><div class="repo"><h5><small>foldlight /</small> paper</h5><div class="gr"><span>main</span>${run('oxooooooor')}<b class="run">Running</b></div><dl><dt>Pull requests</dt><dd>2</dd><dt>Issues</dt><dd>4</dd></dl></div>`,
};

const clock = (root) => {
  const n = new Date(),
    set = (q, v) =>
      root.querySelectorAll(q).forEach((e) => {
        if (e.textContent !== v) e.textContent = v;
      });
  set('[data-time]', n.toTimeString().slice(0, 5));
  set('[data-date]', n.toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short' }).replace(',', ''));
  set('[data-long]', n.toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long' }));
};

export const THEMES = [
  ['monolith', 'Monolith', 'Smoked glass capsules, with your Workspaces in a tab that hangs from the top.'],
  ['ember', 'Ember', 'A warm strip of slanted segments. The Workspace you’re on glows amber.'],
  ['halo', 'Halo', 'A centred island of icons whose shape shows their state.'],
  ['capsule', 'Dynamic Capsule', 'One crystal pill in the middle, with a glowing disc for the Workspace you’re on.'],
  ['overdrive', 'Overdrive', 'A full-width band of slanted meters, for watching load at a glance.'],
  ['orchid', 'Orchid', 'Plump pastel islands, with the clock in the middle.'],
  ['folio', 'Folio', 'Ink on warm paper, with every Workspace called by its name.'],
  ['transit', 'Transit', 'A metro line of stations. The one you’re on lights up, and every reading is a dial.'],
  ['tide', 'Tide', 'A floating deep-sea card with a gradient rim, a picture for each Workspace and a ring around each reading.'],
];

class Bar {
  constructor(el, { onWs, onPanel, short } = {}) {
    Object.assign(this, { el, onWs, onPanel, ws: 1, theme: '', open: null, vol: 46, front: 'Code', tint: '92 112 190' });
    el.classList.add('nb');
    if (short) el.classList.add('short');
    el.addEventListener('click', (e) => {
      const w = e.target.closest('[data-ws]'),
        r = e.target.closest('[data-p]');
      if (w) this.onWs?.(+w.dataset.ws);
      else if (r) this.toggle(r.dataset.p, true);
    });
    el.addEventListener('pointerover', (e) => {
      const r = e.target.closest('[data-p]');
      if (r && this.open && e.pointerType === 'mouse' && this.open !== r.dataset.p) this.toggle(r.dataset.p);
    });
  }
  set(theme) {
    if (theme === this.theme) return;
    this.theme = theme;
    const was = this.open;
    this.close(true);
    this.el.dataset.theme = theme;
    this.el.innerHTML = `<div class="row">${BUILD[theme]()}</div><div class="nt" role="status"></div>`;
    this.sync();
    if (was) this.toggle(was);
  }
  sync() {
    clock(this.el);
    this.el.querySelectorAll('[data-ws]').forEach((b) => {
      const on = +b.dataset.ws === this.ws;
      b.classList.toggle('on', on);
      b.setAttribute('aria-pressed', on);
    });
    this.el.style.setProperty('--vol', this.vol);
    this.el.querySelectorAll('[data-vol]').forEach((v) => {
      v.textContent = this.vol;
    });
    this.el.querySelectorAll('[data-front]').forEach((v) => {
      v.textContent = this.front;
    });
    this.el.querySelectorAll('[data-ap]').forEach((v) => {
      v.textContent = this.front[0];
      v.style.setProperty('--at', this.tint);
    });
  }
  // A short message in place of the Workspaces: a Bench's progress, or the new layout's name.
  notice(html, ms = 1400) {
    const n = this.el.querySelector('.nt');
    if (!n) return;
    clearTimeout(this.nt);
    n.innerHTML = html;
    this.el.classList.add('says');
    this.nt = setTimeout(() => this.el.classList.remove('says'), ms);
  }
  toggle(k, user) {
    if (this.open === k) {
      if (user) this.close();
      return;
    }
    this.close(true);
    const r = [...this.el.querySelectorAll(`[data-p="${k}"]`)].find((x) => x.offsetWidth); // no room for it on a narrow bar: its panel opens in the middle
    const d = document.createElement('div');
    d.className = `pn pn-${k}`;
    d.setAttribute('role', 'group');
    d.setAttribute('aria-label', `${LABEL[k]} panel`);
    d.innerHTML = PANEL[k]();
    this.el.append(d);
    const W = this.el.offsetWidth,
      w = d.offsetWidth,
      c = r ? this.left(r) + r.offsetWidth / 2 : W / 2,
      x = Math.max(0, Math.min(W - w, c - w / 2));
    d.style.left = `${x}px`;
    d.style.setProperty('--ox', `${c - x}px`);
    r?.setAttribute('aria-expanded', 'true');
    r?.classList.add('open');
    this.open = k;
    this.pn = d;
    this.sync();
    this.wire(d);
    this.onPanel?.(k);
  }
  left(n) {
    let x = 0;
    while (n && n !== this.el) {
      x += n.offsetLeft;
      n = n.offsetParent;
    }
    return x;
  }
  wire(d) {
    d.addEventListener('input', (e) => {
      this.vol = +e.target.value;
      e.target.style.setProperty('--v', `${this.vol}%`);
      this.sync();
    });
    d.querySelector('input')?.style.setProperty('--v', `${this.vol}%`);
    if (d.querySelector('input')) d.querySelector('input').value = this.vol;
    d.addEventListener('click', (e) => {
      const o = e.target.closest('[role=radio]');
      if (o) o.parentNode.querySelectorAll('[role=radio]').forEach((x) => x.setAttribute('aria-checked', x === o));
      const m = e.target.closest('[data-mo]');
      if (m) {
        const c = d.querySelector('.cal');
        c.dataset.off = +c.dataset.off + +m.dataset.mo;
        c.innerHTML = month(+c.dataset.off);
      }
    });
  }
  close(now) {
    if (!this.open) return;
    const d = this.pn;
    this.el.querySelectorAll('.rd.open').forEach((r) => {
      r.classList.remove('open');
      r.setAttribute('aria-expanded', 'false');
    });
    this.open = this.pn = null;
    if (now) d.remove();
    else {
      d.classList.add('bye');
      setTimeout(() => d.remove(), 170);
    }
  }
}
export { Bar };
// A short length of a theme's bar, for choosing one.
export const barSwatch = (t) =>
  `<span class="nb sw" data-theme="${t}" aria-hidden="true"><span class="row">${({ folio: R.named, transit: stations, tide: tideSpaces }[t] ?? R.ws).replace(/<(\/?)button/g, '<$1span').replace('data-ws="1"', 'class="on"')}${t === 'overdrive' ? `<span class="rd">${IC.cpu}${meter(3, 6)}</span>` : `<span class="rd">${t === 'tide' ? ringed(IC.cpu, 23) : IC.cpu}${t === 'halo' ? '' : `<span class="v">${pc(23)}</span>`}</span>`}</span></span>`;

/* ---------- Leader menu ---------- */
export const menuHTML = (node, trail) => {
  const all = Object.entries(node.keys),
    two = all.length > 5,
    half = Math.ceil(all.length / 2),
    row = ([k, c]) => `<button type="button" data-k="${k}"><kbd>${k}</kbd><span>${c.n}</span>${c.t === 'menu' ? '<i>›</i>' : ''}</button>`;
  return `${trail ? `<div class="mt0"><button type="button" data-back aria-label="Back to Main">${ICONS.back}</button>Main <i>›</i> <b>${node.name}</b></div>` : ''}<div class="mr">${(two ? [all.slice(0, half), all.slice(half)] : [all]).map((c) => `<div class="mc">${c.map(row).join('')}</div>`).join('')}</div><p class="mn" role="status" hidden></p>`;
};
