const DATA = window.ORCHID;
const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];
const el = (markup) => { const t = document.createElement('template'); t.innerHTML = markup.trim(); return t.content.firstElementChild; };
const still = matchMedia('(prefers-reduced-motion: reduce)');

const ORIGINAL = {
  dark: { surface: 'rgb(31 26 46 / 90%)', segment: 'rgb(201 167 249 / 14%)', segmentHigh: 'rgb(201 167 249 / 24%)', panel: '#211b32', ink: '#ede6f8', inkMuted: '#b0a3c9', accent: '#c9a7f9', accent2: '#f7a8cb', accent3: '#fdba8c', onAccent: '#1a1426', ok: '#8fe6b4', warn: '#f0b21b', bad: '#ff6f6b', line: 'rgb(237 230 248 / 11%)', track: 'rgb(237 230 248 / 13%)', fill: 'rgb(201 167 249 / 9%)', pace: '#ede6f8' },
  light: { surface: 'rgb(251 246 253 / 94%)', segment: 'rgb(124 79 224 / 10%)', segmentHigh: 'rgb(124 79 224 / 18%)', panel: '#fdfaff', ink: '#3a2d52', inkMuted: '#685a82', accent: '#7c4fe0', accent2: '#cb3b88', accent3: '#b85618', onAccent: '#ffffff', ok: '#146d71', warn: '#8a5a00', bad: '#86112a', line: 'rgb(58 45 82 / 12%)', track: 'rgb(58 45 82 / 12%)', fill: 'rgb(124 79 224 / 7%)', pace: '#3a2d52' },
};
const PALETTES = { Original: ORIGINAL, ...DATA.palettes };
const NOTES = {
  Original: 'Mauve, rose and peach over aubergine. The colours of the orchid the theme is named after.',
  Sakura: 'Blossom pink against a spring sky, with warm apricot, on plum bark.',
  Hydrangea: 'Periwinkle, petal pink and a cool sea blue, like a hedge after rain.',
  Eucalyptus: 'Grey-green leaves with lavender and straw.',
  Marigold: 'Honey on dark soil, with duck-egg blue and fig by night, and cornflower and leaf green by day.',
  Anemone: 'Nearly black and white, with a violet centre and a dusty rose.',
};
const KEYS = { surface: 'surface', segment: 'segment', segmentHigh: 'segment-high', ink: 'ink', inkMuted: 'ink-muted', accent: 'accent', accent2: 'accent-2', accent3: 'accent-3', onAccent: 'on-accent', ok: 'ok', warn: 'warn', bad: 'bad', panel: 'panel', line: 'line', track: 'track', fill: 'fill', pace: 'pace' };
const page = { palette: 'Original', mode: 'dark' };
const live = { display: 'mac', side: 'top', wall: 'auto', current: 2 };

const rgb = (hex) => hex.startsWith('#') ? [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) : hex.match(/\d+/g).slice(0, 3).map(Number);
const mix = (a, b, t) => { const x = rgb(a), y = rgb(b); return '#' + x.map((v, i) => Math.round(v + (y[i] - v) * t).toString(16).padStart(2, '0')).join(''); };

function blossom(x, y, size, turn, c) {
  const sepal = (angle) => `<path d="M0 4C-17-14-17-46 0-66 17-46 17-14 0 4z" transform="rotate(${angle})" fill="${c.back}"/>`;
  const wing = (angle) => `<g transform="rotate(${angle})"><path d="M0 4C-24-4-43-30-35-50-28-64-13-58 0-63 13-58 28-64 35-50 43-30 24-4 0 4z" fill="${c.front}"/><path d="M0-6V-46M-5-8C-12-20-18-32-19-42M5-8C12-20 18-32 19-42" fill="none" stroke="${c.back}" stroke-width="1.6" stroke-linecap="round"/></g>`;
  return `<g transform="translate(${x} ${y}) rotate(${turn}) scale(${size})">${sepal(0)}${sepal(134)}${sepal(-134)}${wing(74)}${wing(-74)}<path d="M0-7c8 1 11 8 9 15 8-1 13 4 10 11-3 5-9 5-12 2 0 6-3 11-7 15-4-4-7-9-7-15-3 3-9 3-12-2-3-7 2-12 10-11-2-7 1-14 9-15z" fill="${c.lip}"/><circle r="4.5" cy="3" fill="${c.eye}"/></g>`;
}
function moonrise(p) {
  const moon = p.moon ?? p.accent3;
  const base = mix(p.panel, '#000000', .28);
  let seed = 7; const rand = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const stars = Array.from({ length: 70 }, () => `<circle cx="${(rand() * 1600).toFixed(0)}" cy="${(rand() * 520).toFixed(0)}" r="${(.5 + rand() * 1.1).toFixed(1)}" opacity="${(.15 + rand() * .55).toFixed(2)}"/>`).join('');
  const c = { back: mix(p.panel, p.accent2, .5), front: mix(p.panel, p.accent2, .66), lip: mix(p.panel, p.accent, .85), eye: p.accent3 };
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 1000" preserveAspectRatio="xMidYMid slice"><defs><linearGradient id="s" x2="0" y2="1"><stop stop-color="${base}"/><stop offset=".42" stop-color="${mix(p.panel, p.accent, .16)}"/><stop offset=".68" stop-color="${mix(p.panel, p.accent2, .36)}"/><stop offset=".8" stop-color="${mix(p.panel, moon, .5)}"/></linearGradient><radialGradient id="g"><stop stop-color="${moon}" stop-opacity=".5"/><stop offset=".4" stop-color="${p.accent2}" stop-opacity=".16"/><stop offset="1" stop-color="${p.accent2}" stop-opacity="0"/></radialGradient><linearGradient id="h1" x2="0" y2="1"><stop stop-color="${mix(p.panel, p.accent, .34)}"/><stop offset="1" stop-color="${mix(p.panel, p.accent2, .2)}"/></linearGradient><linearGradient id="h2" x2="0" y2="1"><stop stop-color="${mix(p.panel, p.accent, .2)}"/><stop offset="1" stop-color="${mix(p.panel, p.accent, .06)}"/></linearGradient></defs><rect width="1600" height="1000" fill="url(#s)"/><g fill="${p.ink}">${stars}</g><circle cx="1230" cy="660" r="430" fill="url(#g)"/><circle cx="1230" cy="660" r="78" fill="${mix(moon, '#ffffff', .42)}"/><path d="M0 742c150-58 300-70 450-30s290 66 450 14 300-40 420-4 200 20 280-8v286H0z" fill="url(#h1)"/><path d="M0 846c190-86 360-64 520-22s330 46 520-14 380-50 560 12v178H0z" fill="url(#h2)"/><path d="M0 930c240-58 460-40 700-6s560 16 900-36v112H0z" fill="${base}"/><g opacity=".94"><path d="M-20 1010C60 800 180 660 400 600c70-18 120-14 170 6" fill="none" stroke="${mix(p.panel, p.ok, .34)}" stroke-width="7" stroke-linecap="round"/>${blossom(118, 792, 1.55, -22, c)}${blossom(232, 690, 1.4, 12, c)}${blossom(356, 630, 1.2, -8, c)}${blossom(470, 606, .95, 18, c)}${[[560, 602, 13], [598, 614, 9]].map(([x, y, r]) => `<ellipse cx="${x}" cy="${y}" rx="${r}" ry="${r * 1.35}" transform="rotate(70 ${x} ${y})" fill="${c.back}"/>`).join('')}</g></svg>`;
}
function petal(p) {
  const tint = (c, t) => mix('#ffffff', c, t);
  const shape = (angle, scale, from, to, id) => `<g transform="translate(1180 1010) rotate(${angle}) scale(${scale})"><path d="M0 0C-250-150-330-560-150-840c50-76 110-100 150-100s100 24 150 100C330-560 250-150 0 0z" fill="url(#${id})"/><path d="M0-40C-30-330-20-640 0-880M0-60C-110-300-130-560-90-790M0-60C110-300 130-560 90-790" fill="none" stroke="${from}" stroke-opacity=".16" stroke-width="3" stroke-linecap="round"/></g>`;
  const gradient = (id, from, to) => `<linearGradient id="${id}" x1=".5" y1="1" x2=".5" y2="0"><stop stop-color="${from}" stop-opacity=".95"/><stop offset=".55" stop-color="${mix(from, to, .6)}" stop-opacity=".82"/><stop offset="1" stop-color="${to}" stop-opacity=".7"/></linearGradient>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 1000" preserveAspectRatio="xMidYMid slice"><defs><linearGradient id="s" x2="1" y2="1"><stop stop-color="${tint(p.accent, .06)}"/><stop offset=".5" stop-color="${tint(p.accent2, .07)}"/><stop offset="1" stop-color="${tint(p.accent3, .2)}"/></linearGradient><radialGradient id="g"><stop stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>${gradient('a', tint(p.accent, .42), tint(p.accent, .12))}${gradient('b', tint(p.accent2, .42), tint(p.accent2, .12))}${gradient('c', tint(p.accent3, .42), tint(p.accent3, .14))}</defs><rect width="1600" height="1000" fill="url(#s)"/><circle cx="380" cy="250" r="520" fill="url(#g)" opacity=".7"/>${shape(-96, 1.16, p.accent, 0, 'a')}${shape(64, .9, p.accent3, 0, 'c')}${shape(-64, 1.06, p.accent2, 0, 'b')}${shape(34, 1, p.accent2, 0, 'b')}${shape(-32, 1.04, p.accent3, 0, 'c')}${shape(2, 1, p.accent, 0, 'a')}</svg>`;
}
const wallCache = new Map();
function wall(palette, name) {
  const key = palette + name;
  if (!wallCache.has(key)) wallCache.set(key, `url("data:image/svg+xml,${encodeURIComponent(name === 'moonrise' ? moonrise({ ...PALETTES[palette].dark, moon: palette === 'Marigold' ? PALETTES.Marigold.dark.accent : undefined }) : petal(PALETTES[palette].light)).replace(/'/g, '%27')}")`);
  return wallCache.get(key);
}

let serial = 0;
function unique(markup) {
  const n = ++serial;
  return markup.replaceAll('APPICON', DATA.icon)
    .replace(/(\s(?:id|for|aria-labelledby|aria-describedby|aria-controls))="([^"]+)"/g, (_, name, ids) => `${name}="${ids.split(/\s+/).map((id) => `${id}-${n}`).join(' ')}"`)
    .replace(/url\(&quot;#([^&]+)&quot;\)|url\(#([^)]+)\)/g, (_, a, b) => `url(#${a ?? b}-${n})`);
}
function dress(node, { palette = page.palette, mode = page.mode, wallName } = {}) {
  node.dataset.palette = palette;
  node.classList.toggle('oc-light', mode === 'light');
  const p = PALETTES[palette][mode];
  const set = { '--d-ink': p.ink, '--d-dim': p.inkMuted, '--d-accent': p.accent, '--d-rose': p.accent2, '--d-peach': p.accent3, '--d-win': p.panel, '--d-line': p.line, '--wall': wall(palette, wallName ?? (mode === 'dark' ? 'moonrise' : 'petal')) };
  for (const [name, value] of Object.entries(set)) node.style.setProperty(name, value);
  for (const bar of $$('.workspace-bar', node)) paint(bar, palette);
}
function paint(bar, palette) {
  for (const mode of ['dark', 'light']) {
    const p = PALETTES[palette][mode];
    for (const [key, name] of Object.entries(KEYS)) bar.style.setProperty(`--theme-${mode}-${name}`, p[key]);
    bar.style.setProperty(`--theme-${mode}-chart`, p.accent);
    bar.style.setProperty(`--theme-${mode}-meter`, p.accent);
  }
}
const follows = [];
function follow(node, options = {}) { follows.push([node, options]); dress(node, options); return node; }

const shell = () => { const bar = el(unique(DATA.bars['ext-top'])); bar.replaceChildren(); return bar; };
function holder(content) {
  const oc = el('<div class="oc"></div>');
  const bar = shell();
  bar.append(content);
  oc.append(bar);
  return oc;
}

const WINDOWS = {
  1: ['terminal', 'page'], 2: ['terminal', 'page', 'files'], 3: ['page'], 4: [], 5: ['files', 'page'],
};
const APPS = { 1: 'Ghostty', 2: 'Ghostty', 3: 'Figma', 4: '', 5: 'Slack' };
const BODY = {
  terminal: '<pre><i>~/dev/nimble</i> <em>on</em> <u>feature/orchid-bar-theme</u>\n<s>❯</s> ./build.sh check\n\n<em>rustfmt</em>      <i>ok</i>\n<em>clippy</em>       <i>ok</i>\n<em>tests</em>        <i>1,284 passed</i>\n<em>frontend</em>     <i>912 passed</i>\n\n<s>❯</s> git log --oneline -4\n<u>08e6b66</u> Speed up Workspace switching\n<u>ade07ff</u> Show each Bluetooth device once\n<u>c930c0c</u> Add a Microsoft Teams widget\n<u>216df79</u> Add a Bluetooth widget\n\n<s>❯</s> <em>▌</em></pre>',
  page: '<div class="page"><div class="url">gardens.example/orchids</div><div class="article"><div class="pic"></div><b>Growing orchids indoors</b><span>Bright shade, a little warmth and one good soak a week. Most orchids grow on trees, not in soil, so give the roots air.</span></div></div>',
  files: '<ul><li>Bench recipes <em>12</em></li><li>Wallpapers <em>6</em></li><li>Screenshots <em>48</em></li><li>Notes <em>9</em></li><li>Archive <em>31</em></li></ul>',
};
const GAP = 10;
function area(scene) {
  const { W, H, side, notched } = scene;
  const a = { x: GAP, y: GAP, r: W - GAP, b: H - GAP };
  if (scene.display === 'mac' && side !== 'top') a.y = 32 + GAP;
  if (side === 'top') a.y = notched ? 34 + GAP : 44 + GAP;
  if (side === 'bottom') a.b = H - 44 - GAP;
  if (side === 'left') a.x = 56 + GAP;
  if (side === 'right') a.r = W - 56 - GAP;
  return a;
}
function arrange(scene, kinds) {
  const a = area(scene), w = a.r - a.x, h = a.b - a.y;
  if (kinds.length === 1) return [[a.x, a.y, w, h]];
  if (kinds.length === 2) return [[a.x, a.y, (w - GAP) / 2, h], [a.x + (w + GAP) / 2, a.y, (w - GAP) / 2, h]];
  const main = Math.round(w * .6);
  return [[a.x, a.y, main, h], [a.x + main + GAP, a.y, w - main - GAP, (h - GAP) * .58], [a.x + main + GAP, a.y + (h - GAP) * .58 + GAP, w - main - GAP, (h - GAP) * .42]];
}
function windows(scene, workspace) {
  const kinds = WINDOWS[workspace] ?? [];
  const old = new Map($$('.win', scene.desk).map((win) => [win.dataset.kind, win]));
  for (const [kind, win] of old) if (!kinds.includes(kind)) win.remove();
  const boxes = arrange(scene, kinds);
  kinds.forEach((kind, i) => {
    const [x, y, w, h] = boxes[i];
    const win = old.get(kind) ?? el(`<div class="win" data-kind="${kind}">${BODY[kind]}</div>`);
    win.toggleAttribute('data-focus', i === 0);
    for (const [name, value] of Object.entries({ left: x, top: y, width: w, height: h })) win.style[name] = `${value}px`;
    if (old.has(kind)) return;
    scene.desk.insertBefore(win, scene.oc);
    if (old.size && !still.matches) win.animate([{ opacity: 0, transform: 'scale(.97)' }, { opacity: 1, transform: 'none' }], { duration: 240, easing: 'cubic-bezier(.2,.8,.2,1)' });
  });
}

function makeScene({ display, side, W, H, workspace = 2 }) {
  const notched = display === 'mac' && side === 'top';
  const desk = el(`<div class="desk" style="width:${W}px;height:${H}px"></div>`);
  const oc = el('<div class="oc"></div>');
  if (side === 'left' || side === 'right') oc.dataset.rail = side;
  if (display === 'mac' && side !== 'top') oc.toggleAttribute('data-under', side === 'left' || side === 'right');
  oc.append(el(unique(DATA.bars[`${display}-${side}`])));
  desk.append(oc);
  if (display === 'mac') desk.append(el('<div class="cam"></div>'));
  const scene = { display, side, W, H, desk, oc, notched, bar: oc.firstElementChild };
  if (display === 'mac' && side !== 'top') desk.prepend(el('<div class="menubar"><span><b>Ghostty</b><span>File</span><span>Edit</span><span>View</span><span>Window</span></span><span>Mon 14 Dec 10:42</span></div>'));
  windows(scene, workspace);
  return scene;
}

const TRIGGERS = { overview: '.bar-workspace[aria-current], .bar-overflow', cpu: '.bar-system-cpu', memory: '.bar-system-memory', aiUsage: '.bar-ai-reading', battery: '.bar-device-battery', volume: '.bar-device-volume', clock: '.bar-device-clock' };
const panelOf = (button) => Object.keys(TRIGGERS).find((id) => button.matches(TRIGGERS[id]));
const PANEL_GAP = 6;
function placePanel(scene, panel, trigger, scale = 1) {
  const bar = scene.bar.getBoundingClientRect(), box = trigger.getBoundingClientRect();
  const rail = scene.side === 'left' || scene.side === 'right';
  const width = panel.offsetWidth, height = panel.offsetHeight;
  const space = rail ? scene.oc.clientHeight : scene.W;
  const size = rail ? height : width;
  const middle = rail ? (box.top - bar.top) / scale : (box.left + box.width / 2 - bar.left) / scale - width / 2;
  const edge = rail ? 0 : GAP;
  const start = Math.max(edge, Math.min(middle, space - size - edge));
  panel.style.setProperty('--panel-start', `${start}px`);
  panel.style.setProperty('--panel-pivot', `${rail ? (box.top - bar.top) / scale - start + box.height / 2 / scale : (box.left + box.width / 2 - bar.left) / scale - start}px`);
}
function mountPanel(scene, id, scale = 1, focus = false) {
  closePanel(scene);
  const trigger = $(TRIGGERS[id], scene.bar);
  if (!trigger) return null;
  const panel = el(unique(DATA.panels[id]));
  panel.style.setProperty('--panel-gap', `${PANEL_GAP}px`);
  const roomy = scene.side === 'left' || scene.side === 'right' ? scene.oc.clientHeight : scene.H - 44 - PANEL_GAP - GAP;
  panel.style.maxHeight = `${roomy}px`;
  scene.bar.append(panel);
  trigger.setAttribute('aria-expanded', 'true');
  placePanel(scene, panel, trigger, scale);
  bindPanel(panel, scene);
  scene.open = { id, panel, trigger };
  if (focus) focusPanel(scene.open);
  return panel;
}
function focusPanel({ id, panel }) {
  const target = id === 'volume' ? $('input[type=range]', panel) : $('.bar-panel-title', panel) ?? $('[aria-current], button', panel);
  target?.focus({ preventScroll: true });
}
function closePanel(scene, focus) {
  if (!scene?.open) return;
  scene.open.panel.remove();
  scene.open.trigger.setAttribute('aria-expanded', 'false');
  if (focus) scene.open.trigger.focus();
  scene.open = null;
}

const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const TODAY = new Date(Date.UTC(2026, 11, 14));
const isoWeek = (date) => { const d = new Date(date); d.setUTCDate(d.getUTCDate() + 4 - (d.getUTCDay() || 7)); return Math.ceil(((d - Date.UTC(d.getUTCFullYear(), 0, 1)) / 864e5 + 1) / 7); };
function calendar(panel) {
  const grid = $('.bar-device-month-grid', panel), title = $('.bar-device-month-header h3', panel);
  if (!grid) return;
  const [today, back, next] = $$('.bar-device-month-header button', panel);
  const rows = $$('tbody tr', grid);
  let month = new Date(Date.UTC(2026, 11, 1));
  const sample = $$('td', rows[0])[0];
  const draw = () => {
    title.textContent = `${MONTHS[month.getUTCMonth()]} ${month.getUTCFullYear()}`;
    const isNow = month.getTime() === Date.UTC(2026, 11, 1);
    today.toggleAttribute('disabled', false);
    today.setAttribute('aria-disabled', String(isNow));
    const day = new Date(month);
    day.setUTCDate(1 - ((day.getUTCDay() + 6) % 7));
    rows.forEach((row) => {
      const head = $('th', row);
      if (head) (head.firstElementChild ?? head).textContent = isoWeek(day);
      $$('td', row).forEach((cell) => {
        const inside = day.getUTCMonth() === month.getUTCMonth();
        cell.toggleAttribute('data-outside', !inside);
        if (inside) cell.removeAttribute('data-outside'); else cell.setAttribute('data-outside', 'true');
        if (day.getTime() === TODAY.getTime()) { cell.setAttribute('aria-current', 'date'); cell.setAttribute('data-today', 'true'); } else { cell.removeAttribute('aria-current'); cell.removeAttribute('data-today'); }
        (cell.firstElementChild ?? cell).textContent = day.getUTCDate();
        if (cell.hasAttribute('aria-label')) cell.setAttribute('aria-label', `${day.getUTCDate()} ${MONTHS[day.getUTCMonth()]} ${day.getUTCFullYear()}`);
        day.setUTCDate(day.getUTCDate() + 1);
      });
    });
  };
  if (!sample) return;
  const step = (n) => { month = new Date(Date.UTC(month.getUTCFullYear(), month.getUTCMonth() + n, 1)); draw(); };
  back.onclick = () => step(-1);
  next.onclick = () => step(1);
  today.onclick = () => { month = new Date(Date.UTC(2026, 11, 1)); draw(); };
}
const speakerOf = (markup) => $('.bar-device-mute svg', el(markup)).innerHTML;
const SPEAKERS = { true: speakerOf(DATA.panelStates.soundOne), false: speakerOf(DATA.panels.volume) };
function chart(panel) {
  for (const frame of $$('.bar-system-chart-frame:not([aria-disabled])', panel)) {
    const line = $('polyline', frame), readout = $('.bar-system-readout', frame.parentElement), now = frame.getAttribute('aria-valuetext');
    if (!line) continue;
    const points = line.getAttribute('points').trim().split(/\s+/).map((pair) => pair.split(',').map(Number));
    const memory = frame.parentElement.dataset.variant === 'memory', last = points.length - 1;
    const pick = document.createElementNS('http://www.w3.org/2000/svg', 'line');
    for (const [name, value] of Object.entries({ class: 'bar-system-pick', y1: 0, y2: 100, 'vector-effect': 'non-scaling-stroke', visibility: 'hidden' })) pick.setAttribute(name, value);
    line.parentElement.append(pick);
    let at = null;
    const show = (index) => {
      at = index;
      pick.setAttribute('visibility', index === null ? 'hidden' : 'visible');
      if (index !== null) for (const side of ['x1', 'x2']) pick.setAttribute(side, points[index][0]);
      const value = index === null ? 0 : Math.round((98 - points[index][1]) / .96);
      readout.textContent = index === null ? '' : `${index === last ? 'now' : `${(last - index) * 2} s ago`}: ${memory ? `${(value * .36).toFixed(1)} GB` : `${value}%`}`;
      frame.setAttribute('aria-valuetext', readout.textContent || now);
      frame.setAttribute('aria-valuenow', index ?? last);
    };
    frame.onfocus = () => { if (at === null) show(last); };
    frame.onblur = frame.onpointerleave = () => show(null);
    frame.onpointermove = (event) => {
      const box = frame.getBoundingClientRect(), x = 120 * (event.clientX - box.left) / box.width;
      show(points.reduce((best, [px], i) => Math.abs(px - x) < Math.abs(points[best][0] - x) ? i : best, 0));
    };
    frame.onkeydown = (event) => {
      const from = at ?? last, to = { ArrowLeft: from - 1, ArrowDown: from - 1, ArrowRight: from + 1, ArrowUp: from + 1, Home: 0, End: last }[event.key];
      if (to === undefined) return;
      event.preventDefault();
      show(Math.max(0, Math.min(last, to)));
    };
  }
}
function overviewKeys(panel) {
  panel.addEventListener('keydown', (event) => {
    const target = event.target.closest('.bar-overview-layout-options button, .bar-overview-card');
    if (!target || !/^(Arrow|Home|End)/.test(event.key)) return;
    event.preventDefault();
    const all = $$(target.matches('.bar-overview-card') ? '.bar-overview-card' : '.bar-overview-layout-options button', panel), at = all.indexOf(target);
    if (/Up|Down/.test(event.key)) {
      const down = event.key === 'ArrowDown', from = target.getBoundingClientRect();
      const rows = all.filter((one) => { const box = one.getBoundingClientRect(); return down ? box.top > from.top + 4 : box.top < from.top - 4; });
      const away = (one) => { const box = one.getBoundingClientRect(); return Math.abs(box.top - from.top) * 10 + Math.abs(box.left - from.left); };
      rows.sort((a, b) => away(a) - away(b))[0]?.focus({ preventScroll: true });
      return;
    }
    const to = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: all.length - 1 }[event.key];
    all[to]?.focus({ preventScroll: true });
  });
}
function bindPanel(panel, scene) {
  calendar(panel);
  chart(panel);
  if (panel.dataset.panel === 'overview') overviewKeys(panel);
  const range = $('input[type=range]', panel), mute = $('.bar-device-mute', panel);
  if (range) {
    const show = () => { range.style.setProperty('--p', `${range.value}%`); range.closest('.bar-device-volume-row').style.setProperty('--p', `${range.value}%`); $('.bar-device-volume-row strong', panel).textContent = `${range.value}%`; const unit = scene && $('.bar-device-volume .bar-device-unit', scene.bar); if (unit) unit.previousSibling.textContent = range.value; };
    range.oninput = show;
  }
  if (mute) mute.onclick = () => { const on = mute.getAttribute('aria-pressed') !== 'true'; mute.setAttribute('aria-pressed', String(on)); for (const name of ['title', 'aria-label']) if (mute.hasAttribute(name)) mute.setAttribute(name, on ? 'Unmute' : 'Mute'); range?.toggleAttribute('data-muted', on); if (range) range.style.opacity = on ? '.55' : ''; for (const icon of [$('svg', mute), scene && $('.bar-device-volume svg', scene.bar)]) if (icon) icon.innerHTML = SPEAKERS[on]; };
  $$('.bar-device-output', panel).forEach((button, _, all) => { button.onclick = () => {
    const tick = $('.bar-device-output-check', panel);
    all.forEach((other) => other.setAttribute('aria-pressed', String(other === button)));
    if (tick) button.append(tick);
    const sub = $('.bar-panel-subtitle', panel); if (sub) sub.textContent = button.textContent.trim();
  }; });
  $$('.bar-overview-layout-options button', panel).forEach((button, _, all) => { button.onclick = () => all.forEach((other) => other.setAttribute('aria-pressed', String(other === button))); });
  $$('.bar-overview-card', panel).forEach((card, i) => { card.addEventListener('click', () => { if (scene?.switchTo && i < 5) { closePanel(scene); pinned = false; scene.switchTo(i + 1); } }); });
  const refresh = $('.bar-ai-refresh, .bar-panel-header .bar-btn', panel);
  if (refresh && panel.dataset.panel === 'aiUsage') refresh.onclick = () => { const was = refresh.innerHTML; refresh.lastChild.textContent = 'Checking…'; refresh.disabled = true; setTimeout(() => { refresh.innerHTML = was; refresh.disabled = false; }, 1400); };
}

let scene, hoverTimer, pinned = false;
function drawLive() {
  const fit = $('#live-fit');
  const W = live.display === 'mac' ? 1512 : 1440, H = live.display === 'mac' ? 982 : 900;
  scene = makeScene({ display: live.display, side: live.side, W, H, workspace: live.current });
  scene.switchTo = switchTo;
  const scaled = el('<div style="overflow:hidden"></div>');
  scaled.append(scene.desk);
  fit.replaceChildren(scaled);
  dressLive();
  fitLive();
  if (live.current !== 2) mark(live.current);
}
function dressLive() {
  const wallName = live.wall === 'auto' ? undefined : live.wall;
  dress(scene.desk, { mode: wallName === 'moonrise' ? 'dark' : wallName === 'petal' ? 'light' : page.mode, wallName });
}
function liveScale() { return $('#live-fit').clientWidth < 700 ? Math.max(.5, $('#live-fit').clientWidth / scene.W) : $('#live-fit').clientWidth / scene.W; }
function fitLive() {
  if (!scene) return;
  const scale = liveScale();
  scene.scale = scale;
  scene.desk.style.transform = `scale(${scale})`;
  scene.desk.parentElement.style.width = `${scene.W * scale}px`;
  scene.desk.parentElement.style.height = `${scene.H * scale}px`;
  $('#live-fit').style.height = `${scene.H * scale}px`;
  $('#live-fit').style.overflowX = scene.W * scale > $('#live-fit').clientWidth + 1 ? 'auto' : 'hidden';
}
function mark(number) {
  const slots = $$('.bar-workspace', scene.bar);
  const rail = scene.side === 'left' || scene.side === 'right';
  const before = slots.find((slot) => slot.hasAttribute('aria-current'))?.getBoundingClientRect();
  slots.forEach((slot, i) => { if (i + 1 === number) slot.setAttribute('aria-current', 'true'); else slot.removeAttribute('aria-current'); });
  const next = slots[number - 1], now = next.getBoundingClientRect();
  const moved = before && scene.scale ? (rail ? before.top - now.top : before.left - now.left) / scene.scale : 0;
  if (moved && !still.matches) next.animate([{ transform: `translate${rail ? 'Y' : 'X'}(${moved}px)` }, { transform: 'none' }], { duration: 280, easing: 'cubic-bezier(.34, 1.45, .64, 1)' });
  const app = $('.bar-front-app', scene.bar);
  if (app) { app.style.visibility = APPS[number] ? '' : 'hidden'; const name = $('span', app); if (name) name.textContent = APPS[number]; }
}
function switchTo(number) {
  live.current = number;
  mark(number);
  windows(scene, number);
}
const livePane = $('#live-fit');
livePane.addEventListener('click', (event) => {
  clearTimeout(hoverTimer);
  if (!event.target.isConnected) return;
  if (scene.open?.panel.contains(event.target)) { pinned = true; return; }
  const slot = event.target.closest('.bar-workspace');
  if (slot && !slot.hasAttribute('aria-current')) { closePanel(scene); switchTo($$('.bar-workspace', scene.bar).indexOf(slot) + 1); return; }
  const button = event.target.closest('button');
  const id = button && scene.bar.contains(button) && panelOf(button);
  if (!id) { closePanel(scene); pinned = false; return; }
  if (scene.open?.id === id && pinned) { closePanel(scene); pinned = false; return; }
  pinned = true;
  if (scene.open?.id === id) focusPanel(scene.open);
  else mountPanel(scene, id, scene.scale, true);
});
document.addEventListener('click', (event) => {
  if (!pinned || !event.target.isConnected || event.target.closest('#live-fit, #live-controls, #global')) return;
  closePanel(scene);
  pinned = false;
});
livePane.addEventListener('pointerover', (event) => {
  if (event.pointerType !== 'mouse') return;
  clearTimeout(hoverTimer);
  if (event.target.closest('.bar-panel')) return;
  const button = event.target.closest('.oc button');
  const id = button && panelOf(button);
  if (!id || id === 'overview' || pinned) { if (scene.open && !pinned) hoverTimer = setTimeout(() => closePanel(scene), 280); return; }
  if (scene.open?.id === id) return;
  hoverTimer = setTimeout(() => mountPanel(scene, id, scene.scale), scene.open ? 60 : 140);
});
livePane.addEventListener('pointerleave', () => { clearTimeout(hoverTimer); if (scene.open && !pinned) hoverTimer = setTimeout(() => closePanel(scene), 280); });
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') { closePanel(scene, true); pinned = false; }
  const slot = event.target.closest?.('#live-fit .bar-workspace');
  if (!slot || !['ArrowRight', 'ArrowLeft', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(event.key)) return;
  const slots = $$('.bar-workspace', scene.bar), at = slots.indexOf(slot);
  const to = event.key === 'Home' ? 0 : event.key === 'End' ? slots.length - 1 : at + (/Right|Down/.test(event.key) ? 1 : -1);
  slots[(to + slots.length) % slots.length].focus();
  event.preventDefault();
});

function play(node, parent, ms = 2400) {
  closePanel(scene); pinned = false;
  $$('.bar-notice, .bar-bench-floating', scene.bar).forEach((old) => old.remove());
  parent.append(node);
  const open = $$('[data-open]', node).concat(node.matches('[data-open]') ? [node] : []);
  open.forEach((part) => part.removeAttribute('data-open'));
  void node.offsetWidth;
  requestAnimationFrame(() => open.forEach((part) => part.setAttribute('data-open', 'true')));
  setTimeout(() => open.forEach((part) => part.removeAttribute('data-open')), ms);
  setTimeout(() => node.remove(), ms + 500);
}
function noticeFor(style, where) {
  const node = el(unique(DATA.notices[`notice${style}-${where.notched ? 'mac' : 'ext'}`]));
  if (where.side === 'bottom') node.dataset.edge = 'bottom';
  if (where.notched) node.style.setProperty('--notice-x', `${where.W / 2}px`);
  return node;
}
const benchNode = (name) => el(unique(DATA.bench[name]));

function picker(label, options, value, choose) {
  const set = el(`<fieldset class="pick"><legend>${label}</legend></fieldset>`);
  const buttons = options.map(([id, text, extra = '']) => { const button = el(`<button type="button" aria-pressed="${id === value}">${extra}${text}</button>`); button.onclick = () => { buttons.forEach((b) => b.setAttribute('aria-pressed', String(b === button))); choose(id); }; return button; });
  set.append(...buttons);
  return set;
}
const dots = (palette, mode) => { const p = PALETTES[palette][mode]; return `<span class="dots">${[p.accent, p.accent2, p.accent3].map((c) => `<i style="background:${c}"></i>`).join('')}</span>`; };
function drawGlobal() {
  const set = $('#global');
  set.replaceChildren(
    picker('Palette', Object.keys(PALETTES).map((name) => [name, name, dots(name, page.mode)]), page.palette, (id) => { page.palette = id; repaint(); }),
    picker('Appearance', [['dark', 'Dark'], ['light', 'Light']], page.mode, (id) => { page.mode = id; drawGlobal(); repaint(); }),
  );
}
function drawLiveControls() {
  const noBar = () => { $('#live-actions')?.querySelectorAll('button').forEach((b) => { b.disabled = live.side === 'left' || live.side === 'right'; b.style.opacity = b.disabled ? .45 : ''; }); };
  const box = $('#live-controls');
  box.replaceChildren(
    picker('Display', [['mac', 'MacBook'], ['ext', 'External']], live.display, (id) => { live.display = id; drawLive(); }),
    picker('Edge', [['top', 'Top'], ['bottom', 'Bottom'], ['left', 'Left'], ['right', 'Right']], live.side, (id) => { live.side = id; drawLive(); noBar(); }),
    picker('Wallpaper', [['auto', 'Match'], ['moonrise', 'Moonrise'], ['petal', 'Petal']], live.wall, (id) => { live.wall = id; dressLive(); }),
  );
  const actions = el('<span id="live-actions" class="controls"></span>');
  const add = (text, run) => { const b = el(`<button type="button" class="btn">${text}</button>`); b.onclick = run; actions.append(b); };
  add('Run a Bench', () => { play(benchNode('bench'), scene.bar, 1900); setTimeout(() => play(benchNode('benchOk'), scene.bar, 1550), 1500); });
  add('Change layout', () => { const style = ['Drop', 'Bar', 'All'][(live.notice = ((live.notice ?? -1) + 1) % 3)]; play(noticeFor(style, scene), scene.bar, 1500); });
  box.append(actions);
}

const CLOSE = [
  ['mac', 'top', 'MacBook, top', 'Workspaces either side of the camera, the clock beside the readings.', 'clock'],
  ['ext', 'top', 'External display, top', 'Three islands: where you are, the time, and the readings.', 'battery'],
  ['mac', 'bottom', 'MacBook, bottom', 'The strip beside the camera stays with the menu bar.', null],
  ['ext', 'bottom', 'External display, bottom', 'Panels open upwards.', 'volume'],
];
function drawEdges() {
  for (const [display, side, title, text, panel] of CLOSE) {
    const H = panel ? (panel === 'volume' ? 370 : panel === 'clock' ? 400 : 420) : 260;
    const s = makeScene({ display, side, W: 1360, H });
    const figure = el(`<figure><div class="frame scroll" tabindex="0" role="group" aria-label="${title}"></div><figcaption class="caption"><b>${title}</b> ${text} <span class="swipe">Swipe to see it all.</span></figcaption></figure>`);
    $('.frame', figure).append(s.desk);
    $('#edge-rows').append(figure);
    follow(s.desk);
    if (panel) { requestAnimationFrame(() => mountPanel(s, panel)); }
  }
  for (const [display, side, title, text, panel] of [['ext', 'left', 'External display, left', 'Icon over value, hours over minutes. Panels open sideways.', 'volume'], ['mac', 'right', 'MacBook, right', 'The same column under the menu bar strip.', 'battery']]) {
    const s = makeScene({ display, side, W: Math.max(560, Math.floor($('#edge-rails').clientWidth / 2) - 12), H: 800, workspace: 1 });
    const figure = el(`<figure><div class="frame scroll" tabindex="0" role="group" aria-label="${title}"></div><figcaption class="caption"><b>${title}</b> ${text}</figcaption></figure>`);
    if (display === 'mac') $('.cam', s.desk)?.remove();
    $('.frame', figure).append(s.desk);
    $('#edge-rails').append(figure);
    follow(s.desk);
    requestAnimationFrame(() => { mountPanel(s, panel); if (side === 'right') $('.frame', figure).scrollLeft = 999; });
  }
}

const PANEL_TEXT = {
  overview: ['Workspaces overview', 'The layout picker for this Workspace, then a card for each Workspace on each display.'],
  cpu: ['CPU', 'Load, the last minute, each core and the busiest apps.'],
  memory: ['Memory', 'Pressure, what uses it, the last minute and the largest apps.'],
  aiUsage: ['AI usage', 'The limit closest to running out leads. The rest follow by account.'],
  battery: ['Battery', 'Level, the last 12 hours and battery health.'],
  volume: ['Sound', 'Mute, volume and the output.'],
  clock: ['Clock', 'The time and a calendar that pages through real months.'],
  network: ['Network', 'Added to the bar after PANELS.md was written.'],
  bluetooth: ['Bluetooth', 'Added to the bar after PANELS.md was written.'],
  teams: ['Microsoft Teams', 'Added to the bar after PANELS.md was written.'],
};
function panelCard(markup, title, text, id, wide) {
  const panel = el(unique(markup));
  const figure = el(`<figure ${id ? `id="${id}"` : ''} class="${wide ? 'wide' : ''}"><figcaption class="caption"><b>${title}</b> ${text}</figcaption><div class="card ${wide ? 'scroll' : ''}" ${wide ? 'tabindex="0"' : ''}></div></figure>`);
  const card = $('.card', figure);
  card.style.setProperty('--wx', `${(serial * 37) % 100}%`);
  if (panel.dataset.panel === 'overview' && !wide) panel.style.width = '100%';
  card.append(holder(panel));
  bindPanel(panel);
  follow(card);
  return figure;
}
function drawPanels() {
  for (const [id, [title, text]] of Object.entries(PANEL_TEXT)) $('#panel-sheet').append(panelCard(DATA.panels[id], title, text, `opus-orchid-${id === 'aiUsage' ? 'ai' : id === 'volume' ? 'sound' : id}`, id === 'overview'));
}
const CAPSULES = [
  ['elsewhere', 'Workspace states', '1 occupied, 2 current, 3 showing on another display, 4 empty'],
  ['overflow', 'Overflow', 'Thirteen Workspaces: nine, then +4'],
  ['off', 'Window management off', 'The numbers give way to one icon'],
  ['aitones', 'AI usage by provider', 'Under 10%, under 30%, fine, and no reading'],
  ['lowestOk', 'AI usage, lowest balance', 'One ring for the account closest to its limit'],
  ['lowest', 'Lowest balance, under 30%', 'The ring and its figure turn to warning'],
  ['lowestBad', 'Lowest balance, under 10%', 'Both turn red and the figure gets heavier'],
  ['lowestStale', 'Lowest balance, stale', 'A faded, dashed ring. The figure stays readable'],
  ['lowestNone', 'Lowest balance, no reading', 'An empty ring and a dash'],
  ['charging', 'Charging, display kept awake', 'A bolt in the battery, and the cup'],
  ['low', 'Low battery, muted', 'Red at 20% or less. Muted crosses out the speaker'],
  ['full', 'Full battery, no readings yet', 'CPU and Memory show a dash while measuring'],
  ['error', 'Bar error', 'The message sits in its own pill, with the full text as a tooltip'],
];
const PANEL_STATES = [
  ['aiEmpty', 'AI usage, no accounts', ''], ['aiFirst', 'AI usage, first check', ''], ['aiError', 'AI usage, limited checks', 'After a 429'], ['aiRefreshError', 'AI usage, refresh failed', 'The last readings stay'], ['aiSignin', 'AI usage, signed out', 'And a Codex account with no resets'], ['aiWarn', 'AI usage, nearly out', 'And a refresh in progress'],
  ['soundNone', 'Sound, no output', ''], ['soundError', 'Sound, error', ''], ['soundOne', 'Sound, one output, muted', 'No picker for a single output'],
  ['batteryNone', 'Battery, no battery', ''], ['batteryLow', 'Battery, low', 'And no history yet'], ['batteryCharge', 'Battery, charging', 'With the display kept awake'], ['cpuFirst', 'CPU, measuring', 'No samples yet'], ['cpuHigh', 'CPU, high load', '70% or more'], ['cpuCritical', 'CPU, very high load', '90% or more'], ['memWarn', 'Memory, pressure warning', ''], ['memCritical', 'Memory, critical pressure', ''], ['clockNone', 'Clock, no time yet', ''], ['overviewEmpty', 'Overview, no Workspaces', ''], ['memError', 'Memory, Activity Monitor did not open', ''], ['overviewLoading', 'Overview, loading', ''], ['btOff', 'Bluetooth, off', ''],
];
function drawStates() {
  for (const [id, title, text] of CAPSULES) {
    const figure = el(`<figure><div class="chipcard" tabindex="0"></div><figcaption class="caption"><b>${title}</b> ${text}</figcaption></figure>`);
    const card = $('.chipcard', figure);
    card.append(holder(el(unique(DATA.states[id]))));
    $('#capsule-states').append(figure);
    follow(card);
  }
  for (const [zone, text] of [['start', 'Each AI ring shows what is left, with a bead at even pace'], ['end', 'Each icon shows its level instead']]) {
    const glyphs = el(`<figure><div class="chipcard" tabindex="0"></div><figcaption class="caption"><b>Percentages off</b> ${text}</figcaption></figure>`);
    $('.chipcard', glyphs).append(holder($(`[data-zone=${zone}]`, el(unique(DATA.states.glyphs)))));
    $('#capsule-states').append(glyphs);
    follow($('.chipcard', glyphs));
  }
  const narrow = el('<div class="desk" style="width:max(100%, 1280px);height:64px"><div class="oc"></div></div>');
  $('.oc', narrow).append(el(unique(DATA.states.narrow)));
  $('#narrow-state').append(narrow);
  follow(narrow);
  for (const [id, title, text] of PANEL_STATES) if (DATA.panelStates[id]) $('#panel-states').append(panelCard(DATA.panelStates[id], title, text, `opus-orchid-state-${id}`));
}
const settle = (node) => { node.dataset.still = ''; return node; };
function strip(display, side, content) {
  const s = makeScene({ display, side, W: 1360, H: 150, workspace: 4 });
  const node = settle(content(s));
  s.bar.append(node);
  return s;
}
function drawBench() {
  const rows = [
    ['ext', 'top', 'Running', 'The Bench, its mode, the step and how far it has got', () => benchNode('bench')],
    ['ext', 'top', 'Cancelling', 'The step under way finishes first', () => benchNode('benchStop')],
    ['ext', 'top', 'Cancelled', 'How far it got, in the warning colour', () => benchNode('benchCancelled')],
    ['mac', 'top', 'Done', 'The ring closes to a tick. It leaves after 1.55 seconds', () => benchNode('benchOk')],
    ['ext', 'bottom', 'Problems', 'Details opens the run. It stays for 4.2 seconds', () => benchNode('benchBad')],
    ['ext', 'top', 'Problem, an app is unavailable', 'The rest of the Bench still opens', () => benchNode('benchUnavailable')],
    ['ext', 'top', 'Problem, a window was not placed', 'Details says which one', () => benchNode('benchUnplaced')],
    ['ext', 'top', 'Problem, the layout is incomplete', 'A zone or a size was not applied', () => benchNode('benchLayout')],
    ['ext', 'top', 'Layout notice, drop', 'Under the Workspaces', (s) => noticeFor('Drop', s)],
    ['ext', 'top', 'Layout notice, in the bar', 'Over the Workspace numbers only. The app and AI usage stay readable', (s) => noticeFor('Bar', s)],
    ['mac', 'top', 'Layout notice, in the bar', 'One island across the camera, then the two return', (s) => noticeFor('Bar', s)],
    ['ext', 'bottom', 'Layout notice, all', 'Every layout, with the marker on the new one', (s) => noticeFor('All', s)],
  ];
  for (const [display, side, title, text, content] of rows) {
    const s = strip(display, side, content);
    if (display === 'mac' && side === 'top') s.desk.querySelector('.cam').style.zIndex = 30;
    const figure = el(`<figure><div class="frame scroll" tabindex="0"></div><figcaption class="caption"><b>${title}</b> ${text} <span class="swipe">Swipe to see it all.</span></figcaption></figure>`);
    $('.frame', figure).append(s.desk);
    $('#bench-rows').append(figure);
    follow(s.desk);
    if (/Running|Cancel|Done|Problem/.test(title) || display === 'mac') requestAnimationFrame(() => { const f = $('.frame', figure); f.scrollLeft = (1360 - f.clientWidth) / 2; });
  }
}
function drawPalettes() {
  for (const name of Object.keys(PALETTES)) {
    const block = el(`<figure id="palette-${name.toLowerCase()}"><figcaption class="caption"><b>${name}</b> ${NOTES[name]}</figcaption><div class="pair"></div></figure>`);
    for (const mode of ['dark', 'light']) {
      const card = el('<div><div class="mini"></div></div>');
      const mini = $('.mini', card);
      const s = { bar: null };
      const bar = el(unique(DATA.bars['ext-top']));
      const oc = el('<div class="oc" style="position:absolute;inset:0"></div>');
      const islands = $$('.bar-preset-island', bar);
      islands[1].remove();
      islands[0].style.maxWidth = 'none';
      oc.append(bar);
      mini.append(oc);
      const second = el('<div class="oc" style="position:absolute;inset:54px 10px auto 10px;display:flex;gap:8px;flex-wrap:wrap"></div>');
      mini.append(second);
      const bench = el(`<div style="display:contents"></div>`);
      second.append(bench);
      const clock = shell(); clock.style.cssText += ';display:contents';
      for (const piece of [islands[1], $('.bar-preset-island', holder(el(unique(DATA.states.low)))), $('.bar-preset-island', holder(el(unique(DATA.states.aitones))))]) { piece.style.cssText += ';position:relative;inset:auto;transform:none;max-width:none'; clock.append(piece); }
      const usage = clock.lastChild; usage.dataset.zone = 'end'; $$('.bar-preset-workspaces, .bar-cap:has(.bar-front-app)', usage).forEach((part) => part.remove());
      second.append(clock);
      islands[2].remove();
      const p = PALETTES[name][mode];
      const sw = el(`<div class="swatches" style="margin-top:10px">${[['accent', p.accent], ['accent2', p.accent2], ['accent3', p.accent3], ['ok', p.ok], ['warn', p.warn], ['bad', p.bad], ['ink', p.ink]].map(([k, c]) => `<span title="${k}"><i style="background:${c}"></i>${c}</span>`).join('')}</div>`);
      card.append(sw);
      $('.pair', block).append(card);
      follow(mini, { palette: name, mode });
    }
    $('#palette-list').append(block);
  }
}
function drawWalls() {
  for (const [id, title, text] of [['moonrise', 'Moonrise', 'For dark. A gradient sky, seventy seeded stars, a moon with a radial glow, three ridges and an orchid spray, all in the palette’s colours.'], ['petal', 'Petal', 'For light. Six petals around one point, each a gradient between two tints of one palette colour, over warm paper.']]) {
    const figure = el(`<figure><div class="wallpaper" role="img" aria-label="${title}"></div><figcaption class="caption"><b>${title}</b> ${text} Drawn as SVG, so it exports to a 5K PNG without loss.</figcaption></figure>`);
    $('#wall-list').append(figure);
    follow($('.wallpaper', figure), { wallName: id, mode: id === 'moonrise' ? 'dark' : 'light' });
  }
}
function drawCoverage() {
  const rows = [
    ['Capsules and groups', 'Live desktop. App, Workspaces and AI share the first island, the clock has its own, system and device readings share the last'],
    ['Display awake cup', 'Charging, display kept awake'], ['Bar error', 'Bar error. Hidden on side edges'], ['Narrow displays', 'Narrow display'],
    ['Workspaces', 'Workspace states, Overflow, Window management off, and the split round the camera on a MacBook'],
    ['Overview', 'Panels, and Overview with no Workspaces and while loading'], ['CPU', 'Panels, high load, very high load, and while measuring, with “No samples yet”. Point at a chart, or focus it and use the arrow keys, to read a sample'], ['Memory', 'Panels, pressure warning, critical pressure, and Activity Monitor did not open'],
    ['Battery', 'Panels, low with no history, charging, and no battery'], ['Volume and Sound', 'Panels, no output, error, one output'], ['Clock', 'Panels, and no time yet. The calendar pages through real months'],
    ['AI usage', 'Panels. By provider and lowest balance in every tone, stale and without a reading. No accounts, first check, limited checks, refresh failed, signed out, nearly out. Windows draws no AI usage'], ['Front app', 'Every bar. Icon only on side edges and narrow displays'],
    ['Bench progress', 'Bench and layout: running, cancelling, cancelled, done, and all four kinds of problem'], ['Layout notice', 'Bench and layout: drop, in the bar with and without a camera, all'], ['Opening panels', 'Live desktop: hover, click to pin, Esc, click outside'],
    ['Edges and the camera', 'Every edge, at real size'],
  ];
  $('#coverage-table').innerHTML = '<tr><th>PANELS.md</th><th>Where</th></tr>' + rows.map(([a, b]) => `<tr><td>${a}</td><td>${b}</td></tr>`).join('');
}
function repaint() {
  document.documentElement.dataset.mode = page.mode;
  const p = PALETTES[page.palette][page.mode];
  const root = document.documentElement.style;
  const dark = page.mode === 'dark';
  root.setProperty('--page', dark ? mix(p.panel, '#000000', .36) : mix(p.panel, p.accent, .05));
  root.setProperty('--page-2', p.panel); root.setProperty('--page-3', mix(p.panel, p.accent, dark ? .1 : .1));
  root.setProperty('--text', p.ink); root.setProperty('--text-2', p.inkMuted); root.setProperty('--tint', p.accent); root.setProperty('--on-tint', p.onAccent); root.setProperty('--rule', p.line);
  for (const [node, options] of follows) dress(node, options);
  if (scene) dressLive();
}

const query = new URLSearchParams(location.search);
for (const key of ['palette', 'mode']) if (query.get(key)) page[key] = query.get(key);
for (const key of ['display', 'side', 'wall']) if (query.get(key)) live[key] = query.get(key);
if (!query.get('mode') && matchMedia('(prefers-color-scheme: light)').matches) page.mode = 'light';
drawGlobal(); drawLiveControls(); drawLive(); drawEdges(); drawPanels(); drawStates(); drawBench(); drawPalettes(); drawWalls(); drawCoverage(); repaint();
if (query.get('open')) requestAnimationFrame(() => { mountPanel(scene, query.get('open'), scene.scale); pinned = true; });
new ResizeObserver(fitLive).observe($('#live-fit').parentElement);
