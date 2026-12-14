/* Workspace bar themes, Claude Opus: draws every theme from data.js.
   A theme section holds one controller (its state) and several views: the
   live desktop, scaled to fit, and four real-size close-ups. Panels are drawn
   by the same functions everywhere: in the desktops, the panel sheet, the
   states sheet and the AI section. */
(() => {
  const { I, mark, layoutGlyph, benchGlyph, NOW, WS, APPS, WIN, CPU, MEM, BAT, OUTPUTS, AI, tone, WALL, THEMES } = window.T;
  const RM = matchMedia('(prefers-reduced-motion: reduce)');
  const reduced = () => RM.matches;
  const esc = (x) => String(x).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  const $ = (sel, el = document) => el.querySelector(sel);
  const $$ = (sel, el = document) => [...el.querySelectorAll(sel)];
  const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
  const pad2 = (n) => String(n).padStart(2, '0');

  const DISPLAYS = {
    mbp: { W: 1512, H: 982, notch: { w: 180, h: 32 }, name: 'Built-in Retina Display', label: 'Notched MacBook', size: '1512 × 982' },
    ext: { W: 1440, H: 900, notch: null, name: 'External display', label: 'External', size: '1440 × 900' },
  };
  const PANEL_W = { ov: 720, cpu: 380, mem: 380, ai: 400, bat: 340, snd: 320, clk: 312 };
  const PANEL_NAME = { ov: 'overview', cpu: 'cpu', mem: 'memory', ai: 'ai', bat: 'battery', snd: 'sound', clk: 'clock' };
  const PANEL_LABEL = { ov: 'Workspaces overview', cpu: 'CPU', mem: 'Memory', ai: 'AI usage', bat: 'Battery', snd: 'Sound', clk: 'Clock' };
  const LAYOUTS = [['tiles', 'Tiles'], ['accordion', 'Accordion'], ['scrolling', 'Scrolling'], ['zones', 'Zones']];
  const DEFAULT_LAYOUT = 'scrolling';
  const MONITOR = 'Activity Monitor';

  /* ================================================================ helpers */
  const ring = (v, opts = {}) => {
    const r = 7.5;
    let dash = `${v} 100`;
    if (opts.stale) {
      const parts = [];
      for (let x = 0; x < v; x += 6) parts.push(Math.min(3.6, v - x).toFixed(1), x + 6 < v ? '2.4' : '100');
      dash = parts.join(' ') || '0 100';
    }
    return `<svg class="ring${opts.stale ? ' is-stale' : ''}" viewBox="0 0 20 20" aria-hidden="true"><circle class="rt" cx="10" cy="10" r="${r}"/>${v > 0 ? `<circle class="ra" cx="10" cy="10" r="${r}" pathLength="100" stroke-dasharray="${dash}" transform="rotate(-90 10 10)"/>` : ''}</svg>`;
  };
  const batGlyph = (pct, state) => {
    const w = Math.max(1.2, 13.4 * pct / 100);
    return `<svg class="i bat-g" viewBox="0 0 24 24" aria-hidden="true"><rect x="2.5" y="7.5" width="17" height="9" rx="2.6" fill="none" stroke="currentColor" stroke-width="1.5"/><rect x="20.6" y="10.4" width="1.7" height="3.2" rx=".8" fill="currentColor" opacity=".55"/><rect class="bat-fill" x="4.3" y="9.3" width="${w.toFixed(2)}" height="5.4" rx="1.3" fill="currentColor"/>${state === 'charging' ? '<path class="bolt" d="M12.4 7.2l-3.6 5.3h2.9l-1 4.3 3.9-5.6h-3z" fill="currentColor"/>' : ''}</svg>`;
  };
  const initials = (name) => { const w = name.replace(/[^A-Za-z ]/g, '').split(/(?=[A-Z])| /).filter(Boolean); return w.length > 1 ? (w[0][0] + w[1][0]).toUpperCase() : name.slice(0, 2).replace(/^./, (c) => c.toUpperCase()); };
  const appTone = (name) => (APPS[name] || { tone: (name.length % 6) + 1 }).tone;
  const shortLimit = (acct) => {
    const zero = acct.limits.find((l) => l.left === 0);
    return zero || acct.limits.find((l) => l.short) || acct.limits[0];
  };
  const limitLabel = (l) => (l.win ? `${l.name} ${l.win}` : l.name);
  const providerName = (p) => ({ claude: 'Claude', codex: 'Codex', copilot: 'Copilot', antigravity: 'Antigravity' }[p] || p);

  /* ISO week for the calendar. */
  const isoWeek = (d) => {
    const t = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()));
    const day = t.getUTCDay() || 7;
    t.setUTCDate(t.getUTCDate() + 4 - day);
    const y0 = new Date(Date.UTC(t.getUTCFullYear(), 0, 1));
    return Math.ceil(((t - y0) / 86400000 + 1) / 7);
  };
  const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
  const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];

  /* ================================================================ state */
  const freshState = (t) => ({
    display: 'mbp', edge: 'top', wall: 0, aiMode: 'provider',
    ws: 1, showing: 6, cpu: CPU.pct, cup: true,
    vol: 40, muted: false, output: 0,
    month: [NOW.date.getFullYear(), NOW.date.getMonth()],
    layouts: { 1: 'tiles' }, refreshing: false,
    theme: t,
  });
  const wsState = (st, n) => (n === st.ws ? 'cur' : n === st.showing ? 'shw' : WIN[n].length ? 'occ' : 'emp');
  const wsTip = (st, w) => {
    const s = wsState(st, w.n);
    const where = s === 'cur' ? ' · Current on this display.' : s === 'shw' ? ' · Showing on another display.' : '';
    const n = WIN[w.n].length;
    return `Workspace ${w.name}${where} ${n} ${n === 1 ? 'window' : 'windows'}`;
  };
  const layoutOf = (st, n) => st.layouts[n] || DEFAULT_LAYOUT;

  /* ================================================================ capsules
     c = { t, st, o: 'h' | 'v', narrow, mode } */
  const slotInner = (t, w) => {
    if (t.key === 'tide') return `<span class="gl">${I[w.glyph]}</span><span class="fig">${w.n}</span>`;
    if (t.key === 'ember') return `<span class="fig">${w.n}</span>`;
    return `<span class="dot"></span><span class="fig">${w.n}</span>`;
  };
  const slotsHTML = (c, list) => list.map((w) => `<button type="button" class="slot" data-n="${w.n}" data-s="${w.s || wsState(c.st, w.n)}" aria-label="Workspace ${esc(w.name)}" title="${esc(w.tip || wsTip(c.st, w))}">${slotInner(c.t, w)}</button>`).join('');
  const wsGroup = (c, list, extra = '', more = 0) => `<div class="g g-ws${extra}" role="group" aria-label="Workspaces" data-k="ws"><span class="mk" aria-hidden="true"></span>${slotsHTML(c, list)}${more ? `<button type="button" class="slot more" data-more="1" aria-label="${more} more Workspaces" title="${more} more Workspaces"><span class="fig">+${more}</span></button>` : ''}</div>`;
  const wsOff = () => `<div class="g g-ws is-off" data-k="ws"><span class="cap c-off" role="img" aria-label="Window management is off" title="Window management is off. Turn it on from Workspaces in Nimble.">${I.tilesOff}</span></div>`;

  const frontApp = (st) => {
    const wins = WIN[st.ws];
    return wins.length ? wins[0].app : null;
  };
  const capApp = (c, name) => {
    const app = name === undefined ? (frontApp(c.st) || c.st.lastApp || 'Ghostty') : name;
    const showName = c.o === 'h' && !c.narrow;
    const ic = APPS[app] ? I[APPS[app].ic] : I.app;
    return `<span class="cap c-app" data-tone="${appTone(app)}" title="${esc(app)}" aria-label="Front app: ${esc(app)}"><span class="app-ic">${ic}</span>${showName ? `<span class="app-nm">${esc(app)}</span>` : ''}</span>`;
  };
  const valueHTML = (v, live) => (v == null ? '<b class="v">—</b>' : `<b class="v"${live ? ` data-live="${live}"` : ''}>${v}%</b>`);
  const reading = (c, k, icon, v, label, opts = {}) => {
    const tide = c.t.key === 'tide';
    const ic = tide && v != null && opts.ring !== false ? `<span class="rg">${ring(opts.ringV ?? v)}<span class="rg-ic">${icon}</span></span>` : `<span class="ic">${icon}</span>`;
    const val = opts.hideValue ? '' : valueHTML(v, opts.live);
    return `<button type="button" class="cap rd c-${k}" data-p="${opts.p || k}" ${opts.attrs || ''} aria-label="${esc(label)}" title="${esc(opts.tip || label)}">${ic}${val}</button>`;
  };
  const capCpu = (c, v = c.st.cpu) => reading(c, 'cpu', I.cpu, v, v == null ? 'CPU unavailable' : `CPU: ${v}%`, { live: 'cpu' });
  const capMem = (c, v = MEM.pct) => reading(c, 'mem', I.mem, v, v == null ? 'Memory unavailable' : `Memory: ${v}% used, ${MEM.used} of ${MEM.total} GB`, { hideValue: c.narrow && c.o === 'h' });
  const BAT_STATE = {
    charging: ['Charging', 'is-ok'], full: ['Fully charged', 'is-ok'], low: ['Low battery', 'is-bad'], bat: ['On battery', ''],
  };
  const capBat = (c, pct = BAT.pct, state = 'charging') => {
    const tide = c.t.key === 'tide';
    const g = batGlyph(pct, state);
    const label = `Battery: ${pct}%, ${BAT_STATE[state][0].toLowerCase()}`;
    const ic = tide ? `<span class="rg">${ring(pct)}<span class="rg-ic">${g}</span></span>` : `<span class="ic">${g}</span>`;
    return `<button type="button" class="cap rd c-bat ${BAT_STATE[state][1]}" data-p="bat" data-bat="${state}" aria-label="${label}" title="${label}">${ic}<b class="v">${pct}%</b></button>`;
  };
  const capVol = (c, v = c.st.vol, muted = c.st.muted) => {
    const tide = c.t.key === 'tide';
    const icon = muted ? I.volOff : I.volOn;
    const label = v == null ? 'Volume unavailable' : `Volume: ${v}%${muted ? ', muted' : ''}`;
    const ic = tide && v != null ? `<span class="rg">${ring(muted ? 0 : v)}<span class="rg-ic">${icon}</span></span>` : `<span class="ic">${icon}</span>`;
    return `<button type="button" class="cap rd c-vol${muted ? ' is-muted' : ''}" data-p="snd" aria-label="${label}" title="${label}">${ic}${valueHTML(v)}</button>`;
  };
  const capCup = () => '<button type="button" class="cap c-cup" data-cup="1" aria-label="Let the display sleep" title="Display is kept awake. Click to let it sleep."><span class="ic">' + I.cup + '</span></button>';
  const capClock = (c) => {
    const t = `${pad2(NOW.h)}:${pad2(NOW.m)}`;
    if (c.o === 'v') return `<button type="button" class="cap c-clk is-v" data-p="clk" aria-label="Mon 14 Dec, ${t}" title="Monday 14 December, ${t}"><b class="ck-h">${pad2(NOW.h)}</b><b class="ck-m">${pad2(NOW.m)}</b></button>`;
    const date = !c.narrow && c.t.shape !== 'pill';
    return `<button type="button" class="cap c-clk" data-p="clk" aria-label="Mon 14 Dec, ${t}" title="Monday 14 December, ${t}">${date ? '<span class="ck-d">Mon 14 Dec</span>' : ''}<b class="ck-t">${t}</b></button>`;
  };
  /* AI capsule: By provider shows every account and names the one nearest
     its limit; Lowest balance shows a ring with that account's mark in it. */
  const aiItems = (accts) => accts.map((a) => {
    if (a.signedOut) return { a, v: null, tone: 'none', out: true };
    const l = shortLimit(a);
    return { a, l, v: l.unlimited ? 100 : l.left, tone: tone(l.left), stale: a.stale, wait: a.wait };
  });
  const capAi = (c, accts = AI, mode = c.st.aiMode, opts = {}) => {
    const items = aiItems(accts);
    const live = items.filter((x) => x.v != null);
    const low = live.length ? live.reduce((m, x) => (x.v < m.v ? x : m)) : null;
    const v = c.o === 'v';
    const age = low ? `${low.a.age < 1 ? 'just now' : `${low.a.age} min old`}` : '';
    if (mode === 'lowest' || opts.none) {
      if (!low || opts.none) return `<button type="button" class="cap c-ai m-low is-none" data-p="ai" aria-label="AI usage: no reading" title="AI usage: no reading"><span class="ai-ring">${ring(0)}</span><b class="v">${v ? '—' : 'AI —'}</b></button>`;
      const label = `AI usage: ${low.v}% left (${providerName(low.a.p)} ${low.l.win ? low.l.win.replace(' h', '-hour') : low.l.name}), ${age}`;
      const showReset = !v && !c.narrow && c.t.shape !== 'pill' && !opts.compact;
      return `<button type="button" class="cap c-ai m-low" data-p="ai" data-tone="${low.tone}"${low.stale ? ' data-stale="1"' : ''} aria-label="${label}" title="${esc(`${low.a.name}: ${low.v}% left of ${limitLabel(low.l)}, resets in ${low.l.reset}${low.l.behind ? `. ${low.l.behind}% behind pace` : ''}`)}"><span class="ai-ring">${ring(low.v, { stale: low.stale })}<span class="ai-ring-m">${mark(low.a.p)}</span></span><b class="v">${low.v}%</b>${showReset ? `<span class="ai-rs">${I.refresh}${low.l.reset}</span>` : ''}</button>`;
    }
    const parts = items.map((x) => {
      const hot = low && x === low && live.length > 1;
      const st = x.out ? ' data-out="1"' : x.wait ? ' data-wait="1"' : x.stale ? ' data-stale="1"' : '';
      const val = x.out ? '—' : `${x.v}%`;
      const tip = x.out ? `${x.a.name}: needs sign-in` : `${x.a.name}: ${x.v}% left of ${limitLabel(x.l)}${x.stale ? `, checked ${x.a.age} min ago` : ''}${x.wait ? ', waiting to check' : ''}`;
      return `<span class="ai-it${hot ? ' is-hot' : ''}" data-tone="${x.tone}"${st} title="${esc(tip)}"><span class="ai-m">${mark(x.a.p)}${x.wait ? `<i class="ai-badge">${I.refresh}</i>` : ''}${x.out ? `<i class="ai-badge is-out">${I.x}</i>` : ''}</span><b class="v">${val}</b>${hot && x.l.behind ? '<i class="pace-dot" aria-hidden="true"></i>' : ''}</span>`;
    }).join('');
    const label = low ? `AI usage: ${items.map((x) => (x.out ? `${providerName(x.a.p)} needs sign-in` : `${providerName(x.a.p)} ${x.v}% left`)).join(', ')}. Lowest: ${providerName(low.a.p)} ${low.l.win ? low.l.win.replace(' h', '-hour') : low.l.name}, ${age}` : 'AI usage: no reading';
    return `<button type="button" class="cap c-ai m-prov" data-p="ai" aria-label="${esc(label)}">${parts}</button>`;
  };
  const capError = (c, text = 'Window management is off.') => `<span class="cap c-err" role="status" title="${esc(text)}"><span class="ic">${I.warn}</span>${c.o === 'h' ? `<span class="err-t">${esc(text)}</span>` : ''}</span>`;

  /* Groups by kind. Workspaces always stand alone. */
  const groupsFor = (c, opts = {}) => {
    const st = c.st;
    const hideApp = !frontApp(st) && !st.lastApp;
    const start = [];
    start.push(`<div class="g g-app" data-k="app"${hideApp ? ' hidden' : ''}>${capApp(c)}</div>`);
    start.push(`<div class="g g-ai" data-k="ai">${capAi(c)}</div>`);
    const end = [
      `<div class="g g-sys" data-k="sys">${capCpu(c)}${capMem(c)}</div>`,
      `<div class="g g-dev" data-k="dev">${st.cup ? capCup() : ''}${capBat(c)}${capVol(c)}</div>`,
      `<div class="g g-clk" data-k="clk">${capClock(c)}</div>`,
    ];
    return { start, end };
  };

  /* ================================================================ the bar */
  function barHTML(t, st, dispKey, edge) {
    const D = DISPLAYS[dispKey];
    const o = edge === 'top' || edge === 'bottom' ? 'h' : 'v';
    const c = { t, st, o, narrow: D.W < 1500 };
    const notch = D.notch && edge === 'top';
    const { start, end } = groupsFor(c);
    const list = WS.map((w) => ({ ...w }));
    const attrs = `class="bar" data-shape="${t.shape}" data-o="${o}" data-edge="${edge}"${notch ? ' data-notch="1"' : ''}${c.narrow ? ' data-narrow="1"' : ''}`;
    const sep = '<i class="sep" aria-hidden="true"></i>';
    if (notch) {
      const half = Math.ceil(list.length / 2);
      const wl = wsGroup(c, list.slice(0, half), ' ws-l');
      const wr = wsGroup(c, list.slice(half), ' ws-r');
      if (t.shape === 'pill') {
        return `<div ${attrs}><div class="pill sf sleeve"><div class="ear ear-l">${start.join(sep)}${sep}${wl}</div><span class="cam" aria-hidden="true"></span><div class="ear ear-r">${wr}${sep}${end.join(sep)}</div></div></div>`;
      }
      const sf = t.shape === 'card' ? ' sf' : '';
      return `<div ${attrs}${t.shape === 'strip' ? '' : ''}>${t.shape === 'strip' ? '<span class="strip-sf sf" aria-hidden="true"></span>' : ''}<div class="half half-l${sf}">${start.join('')}<span class="fill"></span>${wl}</div><div class="half half-r${sf}">${wr}<span class="fill"></span>${end.join('')}</div></div>`;
    }
    const ws = wsGroup(c, list);
    if (t.shape === 'pill') {
      return `<div ${attrs}><div class="pill sf">${start.join(sep)}${sep}${ws}${sep}${end.join(sep)}</div></div>`;
    }
    const sf = t.shape === 'islands' ? '' : ' sf';
    return `<div ${attrs}><div class="bar-in${sf}"><div class="z z-start">${start.join('')}</div><div class="z z-centre">${ws}</div><div class="z z-end">${end.join('')}</div></div></div>`;
  }

  /* Where the bar sits and what it leaves for windows. */
  function geometry(t, dispKey, edge) {
    const D = DISPLAYS[dispKey];
    const g = t.geo;
    const menu = D.notch && edge !== 'top' ? 32 : 0;
    const outer = t.key === 'bead' ? 10 : 8;
    let bar; const area = { x: outer, y: outer + menu, w: D.W - outer * 2, h: D.H - outer * 2 - menu };
    if (edge === 'top') {
      const notch = !!D.notch;
      const h = notch ? (t.shape === 'islands' || t.shape === 'card' ? 28 : 32) : g.h;
      const top = notch ? (t.shape === 'islands' || t.shape === 'card' ? 2 : 0) : g.m;
      const side = t.shape === 'strip' || t.shape === 'pill' ? 0 : g.m;
      bar = { left: side, right: side, top, height: h };
      const used = notch ? 32 : g.m + g.h;
      area.y = used + g.gap; area.h = D.H - area.y - outer;
    } else if (edge === 'bottom') {
      const side = t.shape === 'strip' || t.shape === 'pill' ? 0 : g.m;
      bar = { left: side, right: side, bottom: g.m, height: g.h };
      area.h = D.H - area.y - (g.m + g.h + g.gap);
    } else {
      const top = menu + g.m;
      bar = { [edge]: g.m, top, bottom: g.m, width: g.v };
      const used = g.m + g.v + g.gap;
      area.w = D.W - used - outer;
      if (edge === 'left') area.x = used;
    }
    return { bar, area, menu };
  }
  const px = (o) => Object.entries(o).map(([k, v]) => `${k}:${v}px`).join(';');

  /* ================================================================ windows */
  function winRects(n, a, gap) {
    if (n === 1) return [{ x: a.x, y: a.y, w: a.w, h: a.h }];
    if (n === 2) { const w1 = Math.round((a.w - gap) * 0.56); return [{ x: a.x, y: a.y, w: w1, h: a.h }, { x: a.x + w1 + gap, y: a.y, w: a.w - w1 - gap, h: a.h }]; }
    if (n === 3) {
      const w1 = Math.round((a.w - gap) / 2); const h1 = Math.round((a.h - gap) / 2);
      return [{ x: a.x, y: a.y, w: w1, h: a.h }, { x: a.x + w1 + gap, y: a.y, w: a.w - w1 - gap, h: h1 }, { x: a.x + w1 + gap, y: a.y + h1 + gap, w: a.w - w1 - gap, h: a.h - h1 - gap }];
    }
    return [];
  }
  const LINES = {
    term: ['<span class="tk-c">~/dev/nimble</span> on <span class="tk-k">main</span> took 3s', '<span class="tk-a">❯</span> cargo test --workspace', '<span class="tk-d">   Compiling nimble v0.42.0 (src-tauri)</span>', '<span class="tk-d">    Finished test profile in 8.41s</span>', '     Running 214 tests', 'test bar::preset::clamps_values ... <span class="tk-g">ok</span>', 'test bar::motion::marker_glides ... <span class="tk-g">ok</span>', 'test tiling::split_even ... <span class="tk-g">ok</span>', 'test workspace::switch_keeps_focus ... <span class="tk-g">ok</span>', '', 'test result: <span class="tk-g">ok</span>. 214 passed; 0 failed', '', '<span class="tk-c">~/dev/nimble</span> on <span class="tk-k">main</span>', '<span class="tk-a">❯</span> <span class="cursor"></span>'],
    code: ['<span class="tk-k">export const</span> <span class="tk-f">THEME</span> = {', '  name: <span class="tk-s">"%NAME%"</span>,', '  shape: <span class="tk-s">"%SHAPE%"</span>, edge: <span class="tk-s">"%EDGE%"</span>,', '  blur: <span class="tk-n">20</span>, tint: <span class="tk-n">0.78</span>,', '  marker: <span class="tk-s">"dot-bar"</span>,', '  panels: { radius: <span class="tk-n">18</span> },', '};', '', '<span class="tk-d">// The bar keeps the camera clear.</span>', '<span class="tk-k">export function</span> <span class="tk-f">splitAround</span>(notch) {', '  <span class="tk-k">const</span> half = Math.ceil(n / <span class="tk-n">2</span>);', '  <span class="tk-k">return</span> [left, right];', '}'],
  };
  function winContent(k, sub = {}) {
    if (k === 'term' || k === 'code') return `<div class="wc-mono">${LINES[k].map((l) => l.replace('%NAME%', sub.name).replace('%SHAPE%', sub.shape).replace('%EDGE%', sub.edge)).map((l, i) => `<div class="ln">${k === 'code' ? `<i>${i + 1}</i>` : ''}${l || '&nbsp;'}</div>`).join('')}</div>`;
    if (k === 'doc') return '<div class="wc-doc"><b class="ph-h">Bar themes</b><span class="ph-l" style="width:92%"></span><span class="ph-l" style="width:86%"></span><span class="ph-l" style="width:64%"></span><b class="ph-h2"></b><span class="ph-l" style="width:90%"></span><span class="ph-l" style="width:78%"></span><span class="ph-l" style="width:84%"></span><span class="ph-l" style="width:40%"></span></div>';
    if (k === 'notes') return '<div class="wc-doc">' + [70, 54, 62, 48, 58, 40].map((w) => `<span class="ph-li"><i></i><span class="ph-l" style="width:${w}%"></span></span>`).join('') + '</div>';
    if (k === 'web') return '<div class="wc-web"><span class="ph-url"></span><div class="ph-hero"></div><div class="ph-cards"><i></i><i></i><i></i></div><span class="ph-l" style="width:70%"></span><span class="ph-l" style="width:52%"></span></div>';
    if (k === 'chat') return '<div class="wc-chat">' + [[0, 62], [1, 44], [0, 70], [0, 36], [1, 58]].map(([me, w]) => `<span class="ph-msg${me ? ' me' : ''}" style="width:${w}%"></span>`).join('') + '</div>';
    if (k === 'mail') return '<div class="wc-doc">' + [1, 1, 1, 0, 0, 0].map((u) => `<span class="ph-row${u ? ' unread' : ''}"><i></i><span class="ph-l" style="width:60%"></span></span>`).join('') + '</div>';
    if (k === 'cal') return '<div class="wc-cal">' + Array.from({ length: 28 }, (_, i) => `<i${i === 14 ? ' class="today"' : ''}></i>`).join('') + '</div>';
    return '';
  }
  function winsHTML(t, st, dispKey, edge, n = st.ws) {
    const { area } = geometry(t, dispKey, edge);
    const list = WIN[n];
    if (!list.length) return `<div class="wins" data-ws="${n}"><div class="empty-ws" style="${px({ left: area.x, top: area.y, width: area.w, height: area.h })}"><span>Workspace ${n} · ${WS[n - 1].name}</span><small>No windows</small></div></div>`;
    const rects = winRects(list.length, area, t.geo.gap);
    return `<div class="wins" data-ws="${n}">${list.map((w, i) => {
      const r = rects[i];
      return `<div class="win${i === 0 ? ' focus' : ''}" style="${px({ left: r.x, top: r.y, width: r.w, height: r.h })}"><div class="wb"><span class="tl"><i></i><i></i><i></i></span><span class="wt">${esc(w.title)}</span></div><div class="wc">${winContent(w.k, { name: t.key, shape: t.shape, edge })}</div></div>`;
    }).join('')}</div>`;
  }

  /* ================================================================ panels */
  const ph = (title, sub, right = '', opts = {}) => `<header class="ph"><div class="ph-t"><h3 tabindex="-1"${opts.hidden ? ' class="vh"' : ''}>${title}</h3>${sub ? `<p class="ph-s">${sub}</p>` : ''}</div>${right}</header>`;
  const chip = (text, tn = '') => `<span class="chip"${tn ? ` data-tone="${tn}"` : ''}>${text}</span>`;
  const monitorBtn = () => `<footer class="pf"><button type="button" class="pbtn" data-act="monitor">Open ${MONITOR} <span class="ext">↗</span></button><span class="pf-err" hidden role="alert">Couldn’t open ${MONITOR}.</span></footer>`;
  const appRows = (apps, unit, max) => `<ol class="apps">${apps.map(([n, v], i) => `<li><span class="rk">${i + 1}</span><span class="at" data-tone="${appTone(n)}">${initials(n)}</span><span class="an">${esc(n)}</span><span class="ab"><i style="width:${(v / max * 100).toFixed(1)}%"></i></span><span class="av">${unit === '%' ? `${v.toFixed(1)}%` : `${v.toFixed(1)} GB`}</span></li>`).join('')}</ol>`;

  function chartSVG(vals, opts) {
    const W = 348; const H = opts.h || 84; const max = opts.max;
    const xs = (i) => (i / (vals.length - 1)) * W;
    const ys = (v) => H - (v / max) * (H - 4) - 1;
    const pts = vals.map((v, i) => `${xs(i).toFixed(1)},${ys(v).toFixed(1)}`);
    const line = `M${pts.join(' L')}`;
    const area = `${line} L${W},${H} L0,${H}Z`;
    const pk = vals.indexOf(Math.max(...vals));
    const gid = `cg${Math.random().toString(36).slice(2, 8)}`;
    const avg = opts.avg != null ? `<line class="avg" x1="0" x2="${W}" y1="${ys(opts.avg).toFixed(1)}" y2="${ys(opts.avg).toFixed(1)}"/>` : '';
    const grid = opts.grid.map((g) => `<line class="grid" x1="0" x2="${W}" y1="${ys(g).toFixed(1)}" y2="${ys(g).toFixed(1)}"/>`).join('');
    const nowDot = opts.nowDot ? `<circle class="now" cx="${W}" cy="${ys(vals[vals.length - 1]).toFixed(1)}" r="3"/>` : '';
    return `<svg class="chart-svg" viewBox="0 -14 ${W} ${H + 14}" preserveAspectRatio="none" aria-hidden="true"><defs><linearGradient id="${gid}" x1="0" x2="0" y1="0" y2="1"><stop offset="0" class="cf0"/><stop offset="1" class="cf1"/></linearGradient></defs>${grid}<path class="area" d="${area}" fill="url(#${gid})"/>${avg}<path class="line" d="${line}"/>${nowDot}<circle class="pk" cx="${xs(pk).toFixed(1)}" cy="${ys(vals[pk]).toFixed(1)}" r="2.5"/><g class="cur" style="display:none"><line x1="0" x2="0" y1="-14" y2="${H}"/><circle r="3.5"/></g></svg><span class="pk-l" style="left:${(xs(pk) / W * 100).toFixed(1)}%;top:${((ys(vals[pk]) + 14) / (H + 14) * 100).toFixed(1)}%">${opts.peak}</span>${opts.gridLabel ? `<span class="grid-l">${opts.gridLabel}</span>` : ''}`;
  }
  const chart = (kind, vals, opts) => `<div class="chart" data-chart="${kind}" tabindex="0" role="slider" aria-label="${opts.label}" aria-valuemin="0" aria-valuemax="${vals.length - 1}" aria-valuenow="${vals.length - 1}" aria-valuetext="now: ${opts.fmt(vals[vals.length - 1])}" data-vals="${vals.join(',')}" data-unit="${opts.unit}" data-max="${opts.max}">${chartSVG(vals, opts)}</div>`;

  function pCpu(t, st, o = {}) {
    if (o.measuring) {
      return ph('CPU', 'Last minute, every 2 s') + `<div class="hero"><b class="big">—</b><div class="hero-s"><span>10 cores</span><span>6 performance · 4 efficiency</span></div></div><div class="chart is-empty"><span>No samples yet</span></div><h4 class="caps">Top apps by CPU</h4><p class="p-empty">Measuring app CPU use…</p>` + monitorBtn();
    }
    const avg = Math.round(CPU.hist.reduce((a, b) => a + b, 0) / CPU.hist.length);
    const peak = Math.max(...CPU.hist);
    const v = st.cpu;
    const load = v >= 90 ? ['Very high load', 'bad'] : v >= 70 ? ['High load', 'warn'] : ['Normal load', 'ok'];
    const core = (x, i) => `<span class="core${x > 60 ? ' is-hot' : ''}" title="Core ${i + 1}: ${x}%" aria-label="Core ${i + 1}: ${x}%"><i style="height:${x}%"></i></span>`;
    return ph('CPU', 'Last minute, every 2 s', chip(load[0], load[1])) +
      `<div class="hero">${t.key === 'tide' ? `<span class="hero-ring">${ring(v)}<span>${I.cpu}</span></span>` : ''}<b class="big" data-live="cpu">${v}%</b><div class="hero-s"><span>10 cores</span><span>6 performance · 4 efficiency</span></div></div>` +
      chart('cpu', CPU.hist, { label: 'CPU history, last minute', max: 100, grid: [100, 50], avg, peak: `peak ${peak}%`, unit: '%', fmt: (x) => `${x}%` }) +
      `<div class="axis"><span>1 min ago</span><span>now · average ${avg}%</span></div><p class="readout" aria-live="polite">Point at the chart or use the arrow keys</p>` +
      `<div class="cores"><div class="cg"><span class="caps">Performance</span><div class="cb">${CPU.cores.p.map(core).join('')}</div></div><div class="cg"><span class="caps">Efficiency</span><div class="cb">${CPU.cores.e.map((x, i) => core(x, i + 6)).join('')}</div></div></div>` +
      `<h4 class="caps">Top apps by CPU</h4>${appRows(CPU.apps, '%', CPU.apps[0][1])}` + monitorBtn();
  }
  function pMem(t, st, o = {}) {
    const peak = Math.max(...MEM.hist);
    const track = MEM.parts.map(([n, v, k]) => `<i class="mt-${k}" style="width:${(v / MEM.total * 100).toFixed(2)}%" title="${n}: ${v} GB"></i>`).join('');
    if (o.windows) return ph('Memory', 'Used out of installed') + `<div class="hero"><b class="big">${MEM.used} GB</b><div class="hero-s"><span>of ${MEM.total} GB</span><span>Page file 0.8 of 4 GB</span></div></div><div class="mtrack" role="img" aria-label="${MEM.used} of ${MEM.total} GB used"><i class="mt-a" style="width:${MEM.pct}%"></i></div>` + `<h4 class="caps">Top apps by memory</h4>${appRows(MEM.apps.slice(0, 3), 'GB', MEM.apps[0][1])}` + monitorBtn().replace(/Activity Monitor/g, 'Task Manager');
    return ph('Memory', 'Used out of installed', chip('Normal pressure', 'ok')) +
      `<div class="hero">${t.key === 'tide' ? `<span class="hero-ring">${ring(MEM.pct)}<span>${I.mem}</span></span>` : ''}<b class="big">${MEM.used} GB</b><div class="hero-s"><span>of ${MEM.total} GB</span><span>Swap ${MEM.swap[0]} of ${MEM.swap[1]} GB</span></div></div>` +
      `<div class="mtrack" role="img" aria-label="Apps 6.1, Wired 2.2, Compressed 1.5, Cached files 4.3 GB of 16 GB">${track}</div>` +
      `<ul class="mlist">${MEM.parts.map(([n, v, k]) => `<li><i class="sw mt-${k}"></i><span>${n}</span><b>${v.toFixed(1)} GB</b></li>`).join('')}</ul>` +
      chart('mem', MEM.hist, { label: 'Memory history, last minute', max: 16, grid: [16], peak: `peak ${peak} GB`, unit: ' GB', nowDot: true, gridLabel: '16 GB', fmt: (x) => `${x} GB` }) +
      `<div class="axis"><span>1 min ago</span><span>now</span></div><p class="readout" aria-live="polite">Point at the chart or use the arrow keys</p>` +
      `<h4 class="caps">Top apps by memory</h4>${o.measuring ? '<p class="p-empty">Measuring app memory…</p>' : appRows(MEM.apps, 'GB', MEM.apps[0][1])}` + monitorBtn();
  }
  function pBat(t, st, o = {}) {
    if (o.none) {
      return ph('Battery', 'Power adapter', chip('On power', 'ok')) + '<div class="bcard is-none"><span class="ic">' + batGlyph(0, 'none') + '</span><b>No battery</b><span class="muted">This Mac runs from its power adapter.</span></div>';
    }
    if (o.low) return ph('Battery', 'Battery', chip('Low battery', 'bad')) + `<div class="bcard is-low"><div><b class="big">14%</b><span class="bstat">On battery · about 40 min left</span></div><span class="gauge"><i style="width:14%"></i></span></div>`;
    const bars = BAT.hist.map((b) => `<i class="hb hb-${b.k}" style="height:${b.k === 'n' ? 3 : Math.max(6, b.v)}%" title="${b.k === 'n' ? 'No data' : `${b.v}%${b.k === 'c' ? ', charging' : b.k === 'l' ? ', low' : ''}`}"></i>`).join('');
    const health = BAT.health.map(([n, v, bar]) => `<li><span>${n}</span>${bar ? `<span class="hbar"><i style="width:${bar}%"></i></span>` : ''}<b>${v}</b></li>`).join('');
    const awake = st.cup ? `<div class="awake"><span class="ic">${I.cup}</span><div><b>Keeping the display awake for 1 h 30 min</b><span>⌥⇧A stops</span></div></div>` : '';
    return ph('Battery', 'Battery', chip('Charging', 'chg')) +
      `<div class="bcard">${t.key === 'tide' ? `<span class="hero-ring">${ring(BAT.pct)}<span>${batGlyph(BAT.pct, 'charging')}</span></span>` : ''}<div><b class="big">${BAT.pct}%</b><span class="bstat">Charging · about 1 h 20 min until full</span></div><span class="gauge"><i style="width:${BAT.pct}%"></i></span></div>` +
      `<h4 class="caps">Last 12 hours</h4><div class="hist">${bars}</div><div class="axis"><span>12 h ago</span><span>6 h</span><span>Now</span></div><div class="key"><span><i class="hb-c"></i>Charging</span><span><i class="hb-b"></i>On battery</span><span><i class="hb-l"></i>Low</span></div>` +
      `<h4 class="caps">Health</h4><ul class="health">${health}</ul>` + awake;
  }
  function pSnd(t, st, o = {}) {
    if (o.none) return ph('Sound', 'No sound output') + `<div class="srow is-off"><button type="button" class="mute" disabled aria-label="Mute">${I.volOff}</button><input type="range" min="0" max="100" value="0" disabled aria-label="Volume"><b class="v">—</b></div><p class="alert" role="alert">${I.warn}There is no default sound output.</p>`;
    const out = o.single ? OUTPUTS[0] : OUTPUTS[st.output];
    const muted = st.muted;
    const row = `<div class="srow${muted ? ' is-muted' : ''}"><button type="button" class="mute" data-act="mute" aria-pressed="${muted}" aria-label="${muted ? 'Unmute' : 'Mute'}" title="${muted ? 'Unmute' : 'Mute'}">${muted ? I.volOff : I.volOn}</button><input type="range" class="vol" min="0" max="100" value="${st.vol}" style="--v:${st.vol}%" aria-label="Volume" data-act="vol"><b class="v">${st.vol}%</b></div>`;
    const err = o.error ? `<p class="alert" role="alert">${I.warn}Could not change volume for this output.</p>` : '';
    const picker = o.single ? '' : `<h4 class="caps">Output</h4><div class="outs" role="radiogroup" aria-label="Output">${OUTPUTS.map((x, i) => `<button type="button" class="out" role="radio" aria-checked="${i === st.output}" data-out="${i}"><span class="ic">${I[x.g]}</span><span class="on">${x.name}${x.g === 'speaker' ? '<small>Volume is set on the device</small>' : ''}</span>${i === st.output ? `<span class="ck">${I.check}</span>` : ''}</button>`).join('')}</div>`;
    return ph('Sound', esc(out.name)) + row + err + picker;
  }
  function pClk(t, st, o = {}) {
    if (o.none) return ph('Clock', '', '', { hidden: true }) + '<p class="p-empty">Clock unavailable</p>';
    const [y, m] = st.month;
    const cur = y === NOW.date.getFullYear() && m === NOW.date.getMonth();
    const first = new Date(y, m, 1);
    const lead = (first.getDay() + 6) % 7;
    const start = new Date(y, m, 1 - lead);
    let rows = '';
    for (let r = 0; r < 6; r++) {
      const d0 = new Date(start.getFullYear(), start.getMonth(), start.getDate() + r * 7);
      rows += `<span class="wk">${isoWeek(d0)}</span>`;
      for (let d = 0; d < 7; d++) {
        const day = new Date(start.getFullYear(), start.getMonth(), start.getDate() + r * 7 + d);
        const out = day.getMonth() !== m;
        const today = day.toDateString() === NOW.date.toDateString();
        rows += `<span class="dd${out ? ' out' : ''}${today ? ' today' : ''}"${today ? ' aria-current="date"' : ''}>${day.getDate()}</span>`;
      }
    }
    return ph('Clock', '', '', { hidden: true }) +
      `<div class="tdy"><b class="big">${pad2(NOW.h)}:${pad2(NOW.m)}</b><div><span>${DAYS[NOW.date.getDay()]} ${NOW.date.getDate()} ${MONTHS[NOW.date.getMonth()]}</span><span class="muted">Week ${isoWeek(NOW.date)}</span></div></div>` +
      `<div class="mhead"><b>${MONTHS[m]} ${y}</b><button type="button" class="pbtn sm" data-act="today"${cur ? ' disabled' : ''}>Today</button><button type="button" class="ib" data-act="prev" aria-label="Previous month">${I.left}</button><button type="button" class="ib" data-act="next" aria-label="Next month">${I.right}</button></div>` +
      `<div class="cal"><span class="wd">Wk</span>${['Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa', 'Su'].map((d) => `<span class="wd">${d}</span>`).join('')}${rows}</div>`;
  }
  /* Overview thumbnails draw each window at its real place. */
  function thumb(n, dispKey) {
    const D = DISPLAYS[dispKey];
    const list = WIN[n];
    if (!list.length) return '<div class="th is-empty"></div>';
    const a = { x: 8, y: 40, w: D.W - 16, h: D.H - 48 };
    const rects = winRects(list.length, a, 8);
    const big = rects.reduce((m, r, i) => (r.w * r.h > rects[m].w * rects[m].h ? i : m), 0);
    return `<div class="th">${list.map((w, i) => { const r = rects[i]; return `<i data-tone="${appTone(w.app)}" title="${w.app}" style="left:${(r.x / D.W * 100).toFixed(2)}%;top:${(r.y / D.H * 100).toFixed(2)}%;width:${(r.w / D.W * 100).toFixed(2)}%;height:${(r.h / D.H * 100).toFixed(2)}%">${i === big ? initials(w.app) : ''}</i>`; }).join('')}</div>`;
  }
  function pOv(t, st, o = {}) {
    const head = ph('Workspaces overview', '', '<span class="kbd" title="Choose Workspace layout">⌥⇧T</span>');
    if (o.loading) return head + '<p class="p-empty"><span class="spin"></span>Loading Workspaces…</p>';
    if (o.empty) return head + '<p class="p-empty">No Workspaces</p>';
    const cur = WS[st.ws - 1];
    const lay = layoutOf(st, st.ws);
    const override = !!st.layouts[st.ws];
    const status = lay === 'zones' ? 'Zones · Three columns' : LAYOUTS.find((x) => x[0] === lay)[1];
    const picker = `<div class="lp" role="group" aria-label="Layout for ${esc(cur.name)}"><span class="caps">Layout for ${esc(cur.name)}</span><div class="lp-b">${LAYOUTS.map(([k, n]) => `<button type="button" class="lb" data-lay="${k}" aria-pressed="${k === lay}">${layoutGlyph(k)}<span>${n}</span></button>`).join('')}</div><p class="lp-s"><span>Now: <b>${status}</b>${override ? '' : ' (default)'}</span>${override ? '<button type="button" class="pbtn sm" data-act="deflay">Use default layout</button>' : ''}</p></div>`;
    const here = st.display;
    const other = here === 'mbp' ? 'ext' : 'mbp';
    const card = (w, dk) => {
      const s = wsState(st, w.n);
      const n = WIN[w.n].length;
      const badge = s === 'cur' ? '<span class="bdg is-cur">Current</span>' : s === 'shw' ? '<span class="bdg is-shw">Showing</span>' : '';
      return `<button type="button" class="card" data-go="${w.n}" data-s="${s}" aria-label="Workspace ${w.name}, ${n} windows">${thumb(w.n, dk)}<span class="cn"><b>${w.name}</b><span class="kb">⌥${w.n}</span></span><span class="cm"><span>${n ? `${n} ${n === 1 ? 'window' : 'windows'}` : 'No windows'}</span>${badge}${n ? '' : '<span class="bdg is-emp">Empty</span>'}</span></button>`;
    };
    const mine = WS.filter((w) => w.n !== st.showing);
    const theirs = WS.filter((w) => w.n === st.showing);
    const sec = (dk, list) => `<section class="ovs"><h4 class="caps">${DISPLAYS[dk].name}</h4><div class="cards">${list.map((w) => card(w, dk)).join('')}</div></section>`;
    return head + picker + sec(here, mine) + (theirs.length ? sec(other, theirs) : '');
  }

  /* AI usage: the closest account first, then accounts grouped by provider. */
  function aiRow(l) {
    if (l.unlimited) return `<li class="lim is-unl"><span class="ln">${esc(l.name.replace(' · Unlimited', ''))}<em>Unlimited</em></span><span class="meter is-unl" role="img" aria-label="${esc(l.name)}: unlimited"><i style="width:100%"></i></span><b class="lv">—</b><span class="lr">—</span></li>`;
    const tn = tone(l.left);
    const behind = l.behind ? Math.min(l.pace, 100) - l.left : 0;
    const aria = `${limitLabel(l)}: ${l.left}% left${l.behind ? `, ${l.behind}% behind pace` : ''}`;
    return `<li class="lim" data-tone="${tn}"><span class="ln" title="${esc(limitLabel(l))}">${esc(l.name)}${l.win ? `<em>${l.win}</em>` : ''}</span><span class="meter" role="img" aria-label="${esc(aria)}"><i style="width:${l.left}%"></i>${behind > 0 ? `<s style="left:${l.left}%;width:${behind}%"></s>` : ''}${l.pace != null ? `<u style="left:${l.pace}%" title="Pace: ${l.pace}% left would be even use"></u>` : ''}</span><b class="lv">${l.left}%</b><span class="lr">${l.reset}</span></li>`;
  }
  function aiAccount(a, o = {}) {
    let rows = '';
    let lastGroup = null;
    a.limits.forEach((l) => {
      if (l.group && l.group !== lastGroup) { rows += `<li class="grp">${esc(l.group)}</li>`; lastGroup = l.group; }
      rows += aiRow(l);
    });
    const stale = a.stale ? `<span class="bdg is-stale" title="Checked ${a.age} min ago">Stale</span>` : '';
    const resets = a.resets != null ? `<span class="bdg is-res" title="Limit resets you can use now">${I.refresh}${a.resets > 0 ? `${a.resets} resets available` : 'No resets'}</span>` : '';
    const age = !a.stale && a.age != null && !o.noAge ? `<span class="acct-age">${a.age < 1 ? 'now' : `${a.age} min ago`}</span>` : '';
    const body = a.noReading ? `<p class="p-empty">No reading. ${esc(a.noReading)}</p>` : `<ul class="lims">${rows}</ul>`;
    const note = a.note ? `<p class="note">${esc(a.note)}${a.retry ? ` ${esc(a.retry)}` : ''}</p>` : '';
    return `<section class="acct" data-p="${a.p}"${a.stale ? ' data-stale="1"' : ''}${a.wait ? ' data-wait="1"' : ''}><header class="ah"><span class="am">${mark(a.p)}</span><h4>${esc(a.name)}</h4>${a.plan ? `<span class="plan">${esc(a.plan)}</span>` : ''}${stale}${resets}${age}</header>${body}${note}</section>`;
  }
  function aiHot(accts) {
    const items = aiItems(accts).filter((x) => x.v != null && !x.l.unlimited);
    if (!items.length) return '';
    const low = items.reduce((m, x) => (x.v < m.v ? x : m));
    const l = low.l;
    const warn = l.behind ? `<p class="hot-w">${I.warn}<span><b>${limitLabel(l)} is ${l.behind}% behind pace.</b> At this rate it runs out at ${l.runsOut}, 11 min before it resets.</span></p>` : '';
    return `<div class="hot" data-tone="${tone(l.left)}${l.behind ? ' warn-pace' : ''}"><span class="caps">Closest to its limit</span><div class="hot-r"><span class="am">${mark(low.a.p)}</span><div class="hot-n"><b>${esc(low.a.name)}</b><span>${limitLabel(l)} · resets in ${l.reset}</span></div><b class="big">${l.left}%<small>left</small></b></div><span class="meter mlg" role="img" aria-label="${limitLabel(l)}: ${l.left}% left${l.behind ? `, ${l.behind}% behind pace` : ''}"><i style="width:${l.left}%"></i>${l.behind ? `<s style="left:${l.left}%;width:${l.pace - l.left}%"></s>` : ''}<u style="left:${l.pace}%"></u></span>${warn}</div>`;
  }
  function pAi(t, st, o = {}) {
    const running = o.checking || st.refreshing;
    const btn = o.notConfigured ? '' : `<button type="button" class="pbtn sm" data-act="refresh"${running ? ' aria-disabled="true"' : ''}><span class="${running ? 'spin-i' : ''}">${I.refresh}</span>${running ? 'Checking…' : 'Refresh'}</button>`;
    const sub = o.notConfigured ? '' : o.unknown ? 'Checked at an unknown time' : running ? 'Checked 2 min ago' : 'Checked 2 min ago';
    if (o.notConfigured) {
      return ph('AI usage', '', '') + `<div class="ai-none"><span class="ai-none-m">${mark('claude')}${mark('codex')}${mark('copilot')}${mark('antigravity')}</span><p>Add accounts to check on the <button type="button" class="link" data-act="page">Workspace bar page</button>.${o.linux ? ' Nimble uses your sign-ins on this computer.' : ''}</p></div>`;
    }
    const accts = o.accts || AI;
    const cols = '<div class="cols caps" aria-hidden="true"><span>Limit</span><span></span><span>Left</span><span>Resets in</span></div>';
    const body = accts.map((a) => aiAccount(a)).join('');
    const err = o.error ? `<p class="alert" role="alert">${I.warn}${esc(o.error)}</p>` : '';
    const key = o.noKey ? '' : '<p class="ai-key"><span class="k"><u></u>Pace: what would be left now with even use until the reset</span><span class="k"><s></s>Behind pace</span></p>';
    return ph('AI usage', sub, btn) + (o.noHot ? '' : aiHot(accts)) + err + cols + `<div class="accts${running ? ' is-checking' : ''}">${body}</div>` + key;
  }

  const PANELS = { ov: pOv, cpu: pCpu, mem: pMem, ai: pAi, bat: pBat, snd: pSnd, clk: pClk };
  const panelHTML = (kind, t, st, o = {}, id = '') => `<div class="pnl" data-p="${kind}"${id ? ` id="${id}"` : ''} role="dialog" aria-label="${PANEL_LABEL[kind]}" style="--pw:${o.w || PANEL_W[kind]}px">${PANELS[kind](t, st, o)}</div>`;

  /* ================================================================ Bench and the layout notice */
  function benchHTML(state, opts = {}) {
    const c = 2;
    const steps = { running: { tile: I.pen, title: 'Opening app…', sub: 'Obsidian', set: '3 / 5', pct: 60 }, cancelling: { tile: I.pen, title: 'Finishing current step…', sub: 'Obsidian', set: '3 / 5', pct: 60 }, cancelled: { tile: I.x, title: 'Cancelled', sub: '3 of 5 settled', set: '3 / 5', end: 'x' }, problems: { tile: I.warn, title: '2 problems', sub: '1 unavailable · 1 window unplaced', set: '3 / 5', end: 'details' }, success: { tile: I.check, title: 'Switched to Writing', sub: '5 settled · Workspace 2', set: '5 / 5', end: 'check' } }[state];
    const right = steps.end === 'details' ? '<button type="button" class="pbtn sm">Details <span class="ext">↗</span></button>' : steps.end === 'check' ? `<span class="b-ring is-done">${ring(100)}<span>${I.check}</span></span>` : steps.end === 'x' ? '' : `<span class="b-ring">${ring(steps.pct)}<b>${steps.pct}%</b></span>`;
    return `<div class="bench${opts.hang ? ' is-hang' : ''}" data-state="${state}" role="status" aria-label="Bench Writing: ${steps.title}"><div class="b-ears"><span class="b-plate" data-c="${c}">${benchGlyph('diamond')}</span><b>Writing</b><span class="b-mode">→ Switch</span><span class="b-set">${steps.set}</span></div><div class="b-chin"><span class="b-tile${state === 'problems' ? ' is-warn' : state === 'success' ? ' is-ok' : ''}">${steps.tile}</span><div class="b-txt"><b>${steps.title}</b><span>${steps.sub}</span></div>${right}</div></div>`;
  }
  function noticeHTML(style, from = 'tiles', to = 'accordion', name = 'Accordion') {
    if (style === 'all') return `<div class="notice n-all" role="status" aria-label="Layout: ${name}"><div class="n-row">${LAYOUTS.map(([k]) => `<span class="n-l${k === to ? ' on' : ''}" data-l="${k}">${layoutGlyph(k)}</span>`).join('')}<span class="n-mk" style="--i:${LAYOUTS.findIndex((x) => x[0] === to)};--f:${LAYOUTS.findIndex((x) => x[0] === from)}"></span></div><b>${name}</b></div>`;
    const glyph = `<svg class="lg n-morph" viewBox="-1 -1 26 22" aria-hidden="true">${[0, 1, 2].map((i) => { const a = LAYOUTS_R[from][i]; const b = LAYOUTS_R[to][i]; return `<rect x="${b[0]}" y="${b[1]}" width="${b[2]}" height="${b[3]}" rx="2" style="--x0:${a[0] - b[0]}px;--w0:${a[2] / b[2]};--y0:${a[1] - b[1]}px;--h0:${a[3] / b[3]}"/>`; }).join('')}</svg>`;
    if (style === 'bar') return `<div class="notice n-bar" role="status" aria-label="Layout: ${name}">${glyph}<b>${name}</b></div>`;
    return `<div class="notice n-drop" role="status" aria-label="Layout: ${name}">${glyph}<b>${name}</b></div>`;
  }
  const LAYOUTS_R = { tiles: [[0, 0, 11, 20], [13, 0, 11, 9], [13, 11, 11, 9]], accordion: [[0, 0, 15, 20], [17, 0, 3, 20], [21, 0, 3, 20]], scrolling: [[-4, 0, 10, 20], [8, 0, 10, 20], [20, 0, 10, 20]], zones: [[0, 0, 7, 20], [9, 0, 6, 20], [17, 0, 7, 20]] };

  /* ================================================================ views */
  class View {
    constructor(ctrl, host, opts) {
      this.ctrl = ctrl; this.host = host; this.opts = opts;
      this.panel = null; this.pinned = false; this.capEl = null;
      host.addEventListener('click', (e) => this.onClick(e));
      host.addEventListener('keydown', (e) => this.onKey(e));
      host.addEventListener('pointerover', (e) => this.onOver(e));
      host.addEventListener('pointerout', (e) => this.onOut(e));
    }
    get edge() { return this.opts.edge || this.ctrl.st.edge; }
    render() {
      const { t, st } = this.ctrl;
      const dk = st.display; const D = DISPLAYS[dk]; const edge = this.edge;
      const geo = geometry(t, dk, edge);
      const wall = WALL[t.walls[st.wall]];
      const notch = D.notch ? '<span class="notch" aria-hidden="true"><i class="lens"></i></span>' : '';
      const menu = geo.menu ? `<div class="menubar" aria-hidden="true"><span class="mb-l"><b class="mb-app">${esc(frontApp(st) || st.lastApp || 'Ghostty')}</b><span>File</span><span>Edit</span><span>View</span><span>Window</span><span>Help</span></span><span class="mb-r">${batGlyph(84, 'charging')}<span>Mon 14 Dec  ${pad2(NOW.h)}:${pad2(NOW.m)}</span></span></div>` : '';
      this.host.innerHTML = `<div class="disp" data-disp="${dk}" data-edge="${edge}" style="width:${D.W}px;height:${D.H}px;--wall:${wall.css}">${'<div class="wall"></div>'}${menu}<div class="winlayer">${winsHTML(t, st, dk, edge)}</div><div class="barwrap" style="${px(geo.bar)}">${barHTML(t, st, dk, edge)}</div>${notch}<div class="newslayer"></div><div class="pnllayer"></div></div>`;
      this.disp = $('.disp', this.host);
      this.panel = null;
      this.fit();
      this.settle();
    }
    /* Measure-dependent layout: equal ears round the camera and the markers. */
    settle(animate = false) {
      const bar = $('.bar', this.disp);
      if (!bar) return;
      const ears = $$('.ear', bar);
      if (ears.length === 2) {
        ears.forEach((e) => { e.style.minWidth = ''; });
        const w = Math.max(...ears.map((e) => e.offsetWidth));
        ears.forEach((e) => { e.style.minWidth = `${w}px`; });
      }
      this.placeMarks(animate);
    }
    placeMarks(animate, dir = 1) {
      const o = this.edge === 'top' || this.edge === 'bottom' ? 'h' : 'v';
      $$('.g-ws', this.disp).forEach((g) => {
        const mk = $('.mk', g);
        if (!mk) return;
        const cur = $('.slot[data-s="cur"]', g);
        const liquid = this.ctrl.t.key === 'pebbles';
        const dur = this.ctrl.t.motion.ws;
        const ease = this.ctrl.t.motion.ease;
        if (!animate || reduced()) mk.style.transition = 'none';
        else if (liquid) {
          const lead = `${Math.round(dur * 0.6)}ms`; const trail = `${dur}ms`;
          const [a, b] = o === 'h' ? ['left', 'right'] : ['top', 'bottom'];
          mk.style.transition = `${dir > 0 ? b : a} ${lead} ${ease}, ${dir > 0 ? a : b} ${trail} ${ease}, opacity 150ms`;
        } else mk.style.transition = `left ${dur}ms ${ease}, right ${dur}ms ${ease}, top ${dur}ms ${ease}, bottom ${dur}ms ${ease}, opacity 150ms`;
        if (!cur) { mk.style.opacity = '0'; return; }
        mk.style.opacity = '1';
        if (o === 'h') { mk.style.left = `${cur.offsetLeft}px`; mk.style.right = `${g.clientWidth - cur.offsetLeft - cur.offsetWidth}px`; mk.style.top = '0'; mk.style.bottom = '0'; }
        else { mk.style.top = `${cur.offsetTop}px`; mk.style.bottom = `${g.clientHeight - cur.offsetTop - cur.offsetHeight}px`; mk.style.left = '0'; mk.style.right = '0'; }
        if (!animate || reduced()) { void mk.offsetWidth; mk.style.transition = ''; }
      });
    }
    fit() {
      const D = DISPLAYS[this.ctrl.st.display];
      if (this.opts.crop) { this.fitCrop(); return; }
      const w = this.host.clientWidth || D.W;
      this.scale = w / D.W;
      this.disp.style.transform = `scale(${this.scale})`;
      this.host.style.height = `${Math.round(D.H * this.scale)}px`;
    }
    fitCrop(need = 0) {
      const D = DISPLAYS[this.ctrl.st.display];
      const t = this.ctrl.t; const edge = this.edge;
      this.scale = 1;
      if (edge === 'top' || edge === 'bottom') {
        const base = (D.notch && edge === 'top' ? 32 : t.geo.m + t.geo.h) + 86;
        const h = Math.max(base, need);
        this.host.style.height = `${h}px`;
        this.disp.style.marginTop = edge === 'bottom' ? `${h - D.H}px` : '0';
        if (!this.scrolled) { this.host.scrollLeft = (D.W - this.host.clientWidth) / 2; this.scrolled = true; }
      } else {
        this.host.style.height = `${D.H}px`;
        if (!this.scrolled) { this.host.scrollLeft = edge === 'right' ? D.W : 0; this.scrolled = true; }
      }
    }
    /* ---- interaction */
    onClick(e) {
      const slot = e.target.closest('.slot');
      if (slot && this.disp.contains(slot)) {
        if (slot.dataset.more || slot.dataset.s === 'cur') { this.toggle('ov', slot, true); return; }
        this.ctrl.switchWs(+slot.dataset.n);
        return;
      }
      const cup = e.target.closest('[data-cup]');
      if (cup) { this.ctrl.stopCup(); return; }
      const cap = e.target.closest('.cap[data-p]');
      if (cap && this.disp.contains(cap) && !cap.closest('.pnl')) { this.toggle(cap.dataset.p, cap, true); return; }
      const go = e.target.closest('.card[data-go]');
      if (go) { this.closePanel(); this.ctrl.switchWs(+go.dataset.go); }
    }
    onKey(e) {
      if (e.key === 'Escape' && this.panel) { e.stopPropagation(); const cap = this.capEl; this.closePanel(); cap?.focus(); return; }
      const slot = e.target.closest('.slot');
      if (!slot) return;
      const all = $$('.slot', this.disp);
      const i = all.indexOf(slot);
      const v = this.edge === 'left' || this.edge === 'right';
      const next = { [v ? 'ArrowDown' : 'ArrowRight']: i + 1, [v ? 'ArrowUp' : 'ArrowLeft']: i - 1, Home: 0, End: all.length - 1 }[e.key];
      if (next != null) { e.preventDefault(); all[clamp(next, 0, all.length - 1)].focus(); }
    }
    onOver(e) {
      if (!matchMedia('(hover: hover)').matches) return;
      const cap = e.target.closest('.cap[data-p]');
      const inPanel = e.target.closest('.pnl');
      if (inPanel && this.panel && inPanel === this.panel) { clearTimeout(this.closeT); return; }
      if (!cap || !this.disp.contains(cap) || cap.closest('.pnl')) return;
      clearTimeout(this.closeT);
      if (this.pinned) return;
      clearTimeout(this.openT);
      const wait = this.panel ? 60 : 140;
      this.openT = setTimeout(() => this.open(cap.dataset.p, cap, false), wait);
    }
    onOut(e) {
      const to = e.relatedTarget;
      const cap = e.target.closest('.cap[data-p]');
      if (cap && !(to && cap.contains(to))) clearTimeout(this.openT);
      if (!this.panel || this.pinned) return;
      if (to && (this.panel.contains(to) || (to.closest && to.closest('.cap[data-p]') && this.disp.contains(to)))) return;
      clearTimeout(this.closeT);
      this.closeT = setTimeout(() => { if (!this.pinned) this.closePanel(); }, 280);
    }
    toggle(kind, cap, pin) {
      if (this.panel && this.panel.dataset.p === kind && this.capEl === cap && this.pinned) { this.closePanel(); return; }
      this.open(kind, cap, pin);
    }
    open(kind, cap, pin) {
      const { t, st } = this.ctrl;
      if (this.panel && this.panel.dataset.p === kind && this.capEl === cap) { this.pinned = this.pinned || pin; return; }
      this.closePanel(true);
      this.ctrl.closeOthers(this);
      const layer = $('.pnllayer', this.disp);
      layer.innerHTML = panelHTML(kind, t, st);
      const p = layer.firstElementChild;
      this.panel = p; this.capEl = cap; this.pinned = pin;
      cap.setAttribute('aria-expanded', 'true');
      this.place();
      p.classList.add('enter');
      requestAnimationFrame(() => requestAnimationFrame(() => p.classList.remove('enter')));
      if (pin) {
        const f = kind === 'snd' ? $('.vol', p) : (kind === 'cpu' || kind === 'mem' || kind === 'ai') ? $('h3', p) : kind === 'ov' ? $('.lb[aria-pressed="true"]', p) : null;
        f?.focus({ preventScroll: true });
      }
    }
    place() {
      const p = this.panel; const cap = this.capEl;
      if (!p || !cap || !cap.isConnected) return;
      const D = DISPLAYS[this.ctrl.st.display]; const edge = this.edge;
      const dr = this.disp.getBoundingClientRect();
      const s = dr.width / D.W;
      const rel = (r) => ({ l: (r.left - dr.left) / s, t: (r.top - dr.top) / s, r: (r.right - dr.left) / s, b: (r.bottom - dr.top) / s });
      const c = rel(cap.getBoundingClientRect());
      const sfEl = cap.closest('.sf') || cap.closest('.g') || cap;
      const sf = rel(sfEl.getBoundingClientRect());
      const geo = geometry(this.ctrl.t, this.ctrl.st.display, edge);
      const pw = Math.min(p.offsetWidth, D.W - 20);
      const top0 = geo.menu + 10;
      p.style.maxHeight = `${D.H - 20 - (edge === 'top' ? sf.b + 6 - 10 : edge === 'bottom' ? D.H - sf.t + 6 - 10 : geo.menu)}px`;
      const ph0 = p.offsetHeight;
      let x; let y; let ox; let oy;
      if (edge === 'top' || edge === 'bottom') {
        x = clamp((c.l + c.r) / 2 - pw / 2, 10, D.W - pw - 10);
        y = edge === 'top' ? sf.b + 6 : sf.t - 6 - ph0;
        ox = (c.l + c.r) / 2 - x; oy = edge === 'top' ? 0 : ph0;
      } else {
        y = clamp(c.t, top0, D.H - ph0 - 10);
        x = edge === 'left' ? sf.r + 6 : sf.l - 6 - pw;
        ox = edge === 'left' ? 0 : pw; oy = c.t - y + (c.b - c.t) / 2;
      }
      p.style.left = `${Math.round(x)}px`; p.style.top = `${Math.round(y)}px`;
      p.style.transformOrigin = `${Math.round(ox)}px ${Math.round(oy)}px`;
      p.dataset.from = edge;
      if (this.opts.crop) {
        if (edge === 'top') this.fitCrop(y + ph0 + 16);
        else if (edge === 'bottom') this.fitCrop(D.H - y + 16);
        const fw = this.host.clientWidth;
        if (edge === 'top' || edge === 'bottom') this.host.scrollTo({ left: clamp(x + pw / 2 - fw / 2, 0, D.W), behavior: reduced() ? 'auto' : 'smooth' });
        else if (edge === 'right') this.host.scrollTo({ left: clamp(x - 12, 0, D.W), behavior: reduced() ? 'auto' : 'smooth' });
        else this.host.scrollTo({ left: 0 });
      }
    }
    closePanel(quiet) {
      clearTimeout(this.closeT); clearTimeout(this.openT);
      if (!this.panel) return;
      this.capEl?.removeAttribute('aria-expanded');
      const p = this.panel;
      this.panel = null; this.pinned = false;
      if (quiet || reduced()) p.remove();
      else { p.classList.add('leave'); setTimeout(() => p.remove(), 160); }
      if (this.opts.crop && !quiet) this.fitCrop();
    }
    refreshPanel(kind) {
      if (!this.panel || (kind && this.panel.dataset.p !== kind)) return;
      const k = this.panel.dataset.p;
      const focusAct = document.activeElement && this.panel.contains(document.activeElement) ? (document.activeElement.dataset.act || document.activeElement.dataset.lay || document.activeElement.dataset.out) : null;
      this.panel.innerHTML = PANELS[k](this.ctrl.t, this.ctrl.st);
      this.place();
      if (focusAct) $(`[data-act="${focusAct}"],[data-lay="${focusAct}"],[data-out="${focusAct}"]`, this.panel)?.focus();
    }
    /* ---- switching */
    switchWs(prev, next) {
      const { t, st } = this.ctrl;
      const dir = next > prev ? 1 : -1;
      $$('.slot[data-n]', this.disp).forEach((s) => { const n = +s.dataset.n; s.dataset.s = wsState(st, n); s.title = wsTip(st, WS[n - 1]); });
      const appG = $('.g-app', this.disp);
      if (appG) {
        const c = { t, st, o: this.edge === 'top' || this.edge === 'bottom' ? 'h' : 'v', narrow: DISPLAYS[st.display].W < 1500 };
        const name = frontApp(st);
        if (name) { appG.hidden = false; appG.innerHTML = capApp(c, name); }
        else appG.innerHTML = capApp(c, st.lastApp);
        const mb = $('.mb-app', this.disp); if (mb) mb.textContent = name || st.lastApp;
      }
      this.settle(true);
      this.placeMarks(true, dir);
      const layer = $('.winlayer', this.disp);
      const old = $('.wins', layer);
      layer.insertAdjacentHTML('beforeend', winsHTML(t, st, st.display, this.edge, next));
      const fresh = layer.lastElementChild;
      if (reduced() || !old) { old?.remove(); return; }
      const v = this.edge === 'left' || this.edge === 'right';
      layer.style.setProperty('--dx', `${dir * (v ? 0 : 1)}`); layer.style.setProperty('--dy', `${dir * (v ? 1 : 0)}`);
      old.classList.add('w-out'); fresh.classList.add('w-in');
      setTimeout(() => { old.remove(); fresh.classList.remove('w-in'); }, Math.max(260, t.motion.ws + 80));
      if (this.panel && this.panel.dataset.p === 'ov') this.refreshPanel('ov');
    }
    /* ---- Bench and notices in the live desktop */
    news(html, kind) {
      const { st } = this.ctrl; const edge = this.edge; const D = DISPLAYS[st.display];
      const layer = $('.newslayer', this.disp);
      layer.innerHTML = `<div class="news n-${kind}" data-edge="${edge}">${html}</div>`;
      const n = layer.firstElementChild;
      const hang = D.notch && (edge !== 'bottom');
      const dr = this.disp.getBoundingClientRect(); const s = dr.width / D.W;
      const g = $('.g-ws', this.disp) || $('.bar', this.disp);
      const gr = g.getBoundingClientRect();
      const nw = n.offsetWidth; const nh = n.offsetHeight;
      let x; let y;
      if (hang) { x = (D.W - nw) / 2; y = 0; n.classList.add('is-hang'); }
      else if (edge === 'top' || edge === 'bottom') {
        const wsAll = $$('.g-ws', this.disp).map((e) => e.getBoundingClientRect());
        const cx = ((Math.min(...wsAll.map((r) => r.left)) + Math.max(...wsAll.map((r) => r.right))) / 2 - dr.left) / s;
        x = clamp(cx - nw / 2, 10, D.W - nw - 10);
        const sfEl = g.closest('.sf') || g; const sr = sfEl.getBoundingClientRect();
        y = edge === 'top' ? (sr.bottom - dr.top) / s + 6 : (sr.top - dr.top) / s - 6 - nh;
      } else { x = (D.W - nw) / 2; y = 10; }
      n.style.left = `${Math.round(x)}px`; n.style.top = `${Math.round(y)}px`;
      void gr;
      return n;
    }
  }

  /* ================================================================ controller per theme */
  class Ctrl {
    constructor(t, root) {
      this.t = t; this.root = root; this.st = freshState(t); this.views = [];
      this.st.lastApp = 'Ghostty';
    }
    applyMode() {
      const wall = WALL[this.t.walls[this.st.wall]];
      this.root.dataset.mode = wall.mode;
      $$('[data-wallbg]', this.root).forEach((el) => { el.style.setProperty('--wall', wall.css); });
    }
    renderAll() { this.applyMode(); this.views.forEach((v) => { v.scrolled = false; v.render(); }); this.renderSheets(); }
    renderSheets() {
      const ps = $('.psheet', this.root);
      if (ps) ps.innerHTML = panelSheetHTML(this.t, this.st);
    }
    switchWs(n) {
      const prev = this.st.ws;
      if (n === prev) return;
      if (frontApp(this.st)) this.st.lastApp = frontApp(this.st);
      if (n === this.st.showing) this.st.showing = null;
      this.st.ws = n;
      this.views.forEach((v) => v.switchWs(prev, n));
      this.refreshSheetPanel('ov');
    }
    stopCup() {
      this.st.cup = false;
      this.views.forEach((v) => { $$('.c-cup', v.disp).forEach((c) => c.remove()); v.settle(); v.refreshPanel('bat'); });
      this.refreshSheetPanel('bat');
    }
    closeOthers(keep) { this.views.forEach((v) => { if (v !== keep) v.closePanel(true); }); }
    refreshPanels(kind) { this.views.forEach((v) => v.refreshPanel(kind)); this.refreshSheetPanel(kind); }
    refreshSheetPanel(kind) {
      const el = $(`.psheet .pnl[data-p="${kind}"]`, this.root);
      if (el) el.innerHTML = PANELS[kind](this.t, this.st);
    }
    setCpu(v) {
      this.st.cpu = v;
      $$('[data-live="cpu"]', this.root).forEach((b) => { b.textContent = `${v}%`; b.classList.remove('roll'); void b.offsetWidth; b.classList.add('roll'); });
      $$('.c-cpu', this.root).forEach((c) => { c.setAttribute('aria-label', `CPU: ${v}%`); c.title = `CPU: ${v}%`; const ra = $('.ra', c); if (ra) ra.setAttribute('stroke-dasharray', `${v} 100`); });
    }
  }

  /* Panel actions shared by every panel on the page. */
  document.addEventListener('click', (e) => {
    const pnl = e.target.closest('.pnl');
    const ctrl = pnl && CTRLS.get(pnl.closest('[data-theme]'));
    if (pnl && ctrl) {
      const st = ctrl.st;
      const act = e.target.closest('[data-act]')?.dataset.act;
      const lay = e.target.closest('[data-lay]')?.dataset.lay;
      const out = e.target.closest('[data-out]')?.dataset.out;
      if (pnl.closest('.st-sheet') || pnl.closest('.ai-sec')) { if (act === 'prev' || act === 'next' || act === 'today') clockNav(pnl, act); return; }
      if (act === 'mute') { st.muted = !st.muted; ctrl.refreshPanels('snd'); ctrl.views.forEach((v) => $$('.c-vol', v.disp).forEach((c) => { c.outerHTML = capVol({ t: ctrl.t, st, o: v.edge === 'top' || v.edge === 'bottom' ? 'h' : 'v' }); })); return; }
      if (act === 'prev' || act === 'next' || act === 'today') {
        const [y, m] = st.month;
        const d = act === 'today' ? new Date(NOW.date) : new Date(y, m + (act === 'next' ? 1 : -1), 1);
        st.month = [d.getFullYear(), d.getMonth()];
        ctrl.refreshPanels('clk');
        return;
      }
      if (act === 'deflay') { delete st.layouts[st.ws]; ctrl.refreshPanels('ov'); return; }
      if (lay) { st.layouts[st.ws] = lay; ctrl.refreshPanels('ov'); return; }
      if (out != null) { st.output = +out; ctrl.refreshPanels('snd'); return; }
      if (act === 'refresh' && !st.refreshing) {
        st.refreshing = true; ctrl.refreshPanels('ai');
        setTimeout(() => { st.refreshing = false; ctrl.refreshPanels('ai'); }, 1400);
        return;
      }
      if (act === 'monitor') { const er = $('.pf-err', pnl); if (er) { er.hidden = false; setTimeout(() => { er.hidden = true; }, 2400); } }
      return;
    }
    if (pnl && (act => act)(e.target.closest('[data-act]')?.dataset.act)) {
      const act = e.target.closest('[data-act]').dataset.act;
      if (act === 'prev' || act === 'next' || act === 'today') clockNav(pnl, act);
      return;
    }
    /* Clicking outside closes panels that are open in the views. */
    CTRLS.forEach((c) => c.views.forEach((v) => { if (v.panel && !v.host.contains(e.target)) v.closePanel(); }));
  });
  /* Calendars outside a theme state (AI section, states sheet) page by themselves. */
  function clockNav(pnl, act) {
    const cur = (pnl.dataset.month || `${NOW.date.getFullYear()}-${NOW.date.getMonth()}`).split('-').map(Number);
    const d = act === 'today' ? new Date(NOW.date) : new Date(cur[0], cur[1] + (act === 'next' ? 1 : -1), 1);
    pnl.dataset.month = `${d.getFullYear()}-${d.getMonth()}`;
    pnl.innerHTML = pClk(null, { month: [d.getFullYear(), d.getMonth()] });
  }
  document.addEventListener('input', (e) => {
    const r = e.target.closest('input.vol');
    if (!r) return;
    const ctrl = CTRLS.get(r.closest('[data-theme]'));
    if (!ctrl) return;
    ctrl.st.vol = +r.value; r.style.setProperty('--v', `${r.value}%`);
    const pnl = r.closest('.pnl'); const v = $('.v', pnl); if (v) v.textContent = `${r.value}%`;
    $$('.c-vol', ctrl.root).forEach((c) => { const b = $('.v', c); if (b) b.textContent = `${r.value}%`; const ra = $('.ra', c); if (ra) ra.setAttribute('stroke-dasharray', `${r.value} 100`); });
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') CTRLS.forEach((c) => c.views.forEach((v) => { if (v.panel) { const cap = v.capEl; v.closePanel(); cap?.focus(); } }));
  });

  /* Overview: arrows move around the layout row and each display row. */
  document.addEventListener('keydown', (e) => {
    const p = e.target.closest?.('.pnl[data-p="ov"]');
    if (!p || !['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(e.key)) return;
    const rows = [$$('.lb', p), ...$$('.cards', p).map((r) => $$('.card', r))].filter((r) => r.length);
    const ri = rows.findIndex((r) => r.includes(e.target));
    if (ri < 0) return;
    const ci = rows[ri].indexOf(e.target);
    e.preventDefault();
    if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') rows[ri][clamp(ci + (e.key === 'ArrowRight' ? 1 : -1), 0, rows[ri].length - 1)].focus();
    else { const r = rows[clamp(ri + (e.key === 'ArrowDown' ? 1 : -1), 0, rows.length - 1)]; r[Math.min(ci, r.length - 1)].focus(); }
  });

  /* Chart inspection: hover and a focusable slider. */
  function inspect(ch, i) {
    const vals = ch.dataset.vals.split(',').map(Number);
    i = clamp(i, 0, vals.length - 1);
    ch.dataset.i = i;
    const W = 348; const H = 84; const max = +ch.dataset.max;
    const x = (i / (vals.length - 1)) * W; const y = H - (vals[i] / max) * (H - 4) - 1;
    const cur = $('.cur', ch);
    cur.style.display = '';
    cur.setAttribute('transform', `translate(${x.toFixed(1)} 0)`);
    $('circle', cur).setAttribute('cy', y.toFixed(1));
    const ago = (vals.length - 1 - i) * 2;
    const text = `${ago ? `${ago} s ago` : 'Now'}: ${vals[i]}${ch.dataset.unit}`;
    ch.setAttribute('aria-valuenow', i); ch.setAttribute('aria-valuetext', text);
    const ro = ch.parentElement.querySelector('.readout');
    if (ro) { ro.textContent = text; ro.classList.add('on'); }
  }
  document.addEventListener('pointermove', (e) => {
    const ch = e.target.closest?.('.chart[data-vals]');
    if (!ch) return;
    const r = ch.getBoundingClientRect();
    const n = ch.dataset.vals.split(',').length;
    inspect(ch, Math.round(((e.clientX - r.left) / r.width) * (n - 1)));
  });
  document.addEventListener('keydown', (e) => {
    const ch = e.target.closest?.('.chart[data-vals]');
    if (!ch) return;
    const n = ch.dataset.vals.split(',').length;
    const i = ch.dataset.i != null ? +ch.dataset.i : n - 1;
    const to = { ArrowLeft: i - 1, ArrowDown: i - 1, ArrowRight: i + 1, ArrowUp: i + 1, Home: 0, End: n - 1 }[e.key];
    if (to != null) { e.preventDefault(); inspect(ch, to); }
  });

  /* ================================================================ sheets */
  function panelSheetHTML(t, st) {
    const order = ['ov', 'ai', 'cpu', 'mem', 'bat', 'snd', 'clk'];
    return order.map((k) => `<figure class="ps-item ps-${k}"><figcaption>${PANEL_LABEL[k]} <span>${PANEL_W[k]} px</span></figcaption><div class="${k === 'ov' ? 'ov-scroll' : ''}">${panelHTML(k, t, st, {}, `${t.id}-${PANEL_NAME[k]}`)}</div></figure>`).join('');
  }


  /* Every message, chip and platform difference, in the theme's panel material. */
  function messagesHTML(t) {
    const card = (title, body, note = '') => `<div class="pnl msg"><h4 class="caps">${title}</h4>${body}${note ? `<p class="msg-n">${note}</p>` : ''}</div>`;
    const chips = (list) => `<div class="msg-row">${list.map(([x, tn]) => chip(x, tn)).join('')}</div>`;
    const lines = (list) => `<ul class="msg-l">${list.map((x) => `<li>${x}</li>`).join('')}</ul>`;
    const alerts = (list) => list.map((x) => `<p class="alert" role="presentation">${I.warn}${x}</p>`).join('');
    const plates = [['ring', 1, 'Launch'], ['square', 2, '→ Switch'], ['tri', 3, 'Rearrange'], ['diamond', 4, 'Launch'], ['bars', 5, '→ Switch'], ['cross', 6, 'Rearrange']];
    const kinds = [['app', 'App'], ['term', 'Command'], ['globe', 'URL'], ['folder', 'Folder']];
    return `<div class="msgs">${[
      card('CPU', chips([['Normal load', 'ok'], ['High load', 'warn'], ['Very high load', 'bad']]) + `<div class="msg-row">${['Activity Monitor', 'Task Manager', 'System Monitor', 'Mission Center', 'Resources'].map((m) => `<span class="pbtn sm">Open ${m} <span class="ext">↗</span></span>`).join('')}</div>` + lines(['10 cores · or “Per-core load” when the count is unknown', '6 performance · 4 efficiency (macOS)', 'Couldn’t open Activity Monitor.', 'A reading older than 4 s shows “—”']), 'macOS: Activity Monitor · Windows: Task Manager · Linux: System Monitor, Task Manager, Mission Center or Resources; hidden when there is none'),
      card('Memory', chips([['Normal pressure', 'ok'], ['Pressure warning', 'warn'], ['Critical pressure', 'bad'], ['Pressure unavailable', '']]) + lines(['Swap 1.2 of 2 GB', 'Page file 0.8 of 4 GB', 'Installed memory unavailable']), 'The pressure chip is macOS only. Swap always shows on macOS, elsewhere only with swap; Windows calls it Page file'),
      card('Battery', chips([['Fully charged', 'chg'], ['Plugged in', 'chg'], ['On power', 'chg'], ['Charging', 'chg'], ['Low battery', 'bad'], ['On battery', '']]) + lines(['Charging · about 1 h 20 min until full', 'Charging · estimating time', 'On battery · about 5 h 20 min left', 'On battery · estimating time', 'Fully charged', 'On power · not charging', 'Charging', 'On battery', 'Plugged in · not charging']), 'The first six are macOS; Windows and Linux without an estimate use the last three. macOS says On power where the others say Plugged in. Condition is macOS only; Temperature macOS and Linux (UPower)'),
      card('Sound', lines(['MacBook Pro Speakers', 'Output name unavailable', 'No sound output']) + alerts(['There is no default sound output.', 'The default sound output has changed.', 'This output has no volume control.', 'Could not change volume for this output.', 'The sound service refused the request.']), 'Subtitle first, then the alerts. The last alert is Linux only'),
      card('AI usage', lines(['Checked just now', 'Checked 12 min ago', 'Checked at an unknown time']) + `<div class="msg-row"><span class="bdg is-res">${I.refresh}2 resets available</span><span class="bdg is-res">${I.refresh}No resets</span><span class="bdg is-stale">Stale</span></div>` + lines(['No reading. Install Claude Code to check limits.', 'No reading. Sign in with Claude Code to check limits.', 'Claude is limiting usage checks, so Nimble is waiting. Next check at 10:52.', 'No reading. Claude returned HTTP 500.', 'No reading. The Claude check timed out.', 'No reading. Could not check Claude limits.', 'No reading. Claude returned no limits for this account.', 'No reading. Could not read the Claude usage response.', 'No reading. Codex sign-in was cancelled.', 'No reading. Reconnect Work on the Workspace bar page to check limits.']), 'Windows never draws AI usage. Linux adds “Nimble uses your sign-ins on this computer.” to the not-configured note. Opening the panel starts a check when one is due'),
      card('Bar errors', `<div class="msg-caps">${['Window management is off.', 'Turn on the AI usage widget on the Workspace bar page first.', 'The Workspace bar could not take the keyboard.', 'Open the AI usage panel to refresh it.', 'The Workspace bar can only turn display awake off.', 'This desktop has no service for keeping the display awake.'].map((x) => inert(snipBar(t, `<div class="g g-err" data-k="err">${capError({ t, o: 'h' }, x)}</div>`))).join('')}</div>`, 'Warn icon and text, the full text as a tooltip; on a side bar only the icon'),
      card('Bench', `<div class="msg-row">${plates.map(([gl, c, m]) => `<span class="b-ex"><span class="b-plate" data-c="${c}">${benchGlyph(gl)}</span>${m}</span>`).join('')}</div><div class="msg-row">${kinds.map(([ic, n]) => `<span class="b-ex"><span class="b-tile sm">${I[ic]}</span>${n}</span>`).join('')}</div>` + lines(['Opening app…', 'Running command…', 'Opening URL…', 'Opening folder…', 'Placing window…', 'Finishing current step…', 'Cancelled · 3 of 5 settled', '2 problems · 1 unavailable · 1 window unplaced · Layout incomplete', 'Switched to Writing · Writing arranged · Writing is ready — 5 settled · Workspace 2']), 'Six colours and six glyphs; Launch, → Switch or Rearrange; the chin shows the current app or its kind'),
    ].join('')}</div>`;
  }
  const inert = (html) => html.replace(/<button type="button"/g, '<span').replace(/<\/button>/g, '</span>');
  function snipBar(t, inner, o = 'h', extra = '') {
    const shapeSurface = t.shape === 'islands' ? '' : ' sf';
    return `<div class="bar is-snip${extra}" data-shape="${t.shape}" data-o="${o}"><div class="snip-in${shapeSurface}">${inner}</div></div>`;
  }
  function statesSheetHTML(t) {
    const st = { ...freshState(t), lastApp: 'Ghostty' };
    const c = { t, st, o: 'h', narrow: false };
    const cv = { t, st, o: 'v', narrow: false };
    const cell = (label, body, note = '', wide = false) => `<figure class="sc${wide ? ' wide' : ''}"><div class="sc-bg" data-wallbg>${body}</div><figcaption><b>${label}</b>${note ? `<span>${note}</span>` : ''}</figcaption></figure>`;
    const g = (k, html) => `<div class="g g-${k}" data-k="${k}">${html}</div>`;
    const wsList = WS.map((w) => ({ ...w }));
    const legend = '<span class="lgd"><i data-s="cur"></i>Current<i data-s="occ"></i>Occupied<i data-s="emp"></i>Empty<i data-s="shw"></i>Showing elsewhere</span>';
    const many = Array.from({ length: 12 }, (_, i) => ({ n: i + 1, name: `${i + 1}`, glyph: ['code', 'pen', 'globe', 'chat', 'music', 'doc'][i % 6], s: i === 0 ? 'cur' : i === 6 ? 'shw' : i < 9 ? 'occ' : 'emp', tip: `Workspace ${i + 1}` }));
    const caps = [
      cell('Workspaces', snipBar(t, wsGroup(c, wsList)), legend, true),
      ...(t.key === 'pebbles' ? [cell('Workspaces, pointed at', snipBar(t, wsGroup(c, wsList, ' is-reveal')), 'Point at or tab into the stone and the dots become numbers; occupied keeps a dot')] : []),
      cell('Overflow: 12 Workspaces', snipBar(t, wsGroup(c, many.slice(0, 9), '', 3)), 'Nine slots, current first, then <b>+3</b>, which opens the Overview'),
      cell('Window management off', snipBar(t, wsOff()), 'Tiles-off icon; the Overview is not available'),
      cell('Battery', snipBar(t, g('dev', capBat(c, 84, 'charging')) + g('dev', capBat(c, 100, 'full')) + g('dev', capBat(c, 14, 'low')) + g('dev', capBat(c, 62, 'bat'))), 'Charging · Full or plugged in · Low (≤ 20%) · On battery', true),
      cell('Volume', snipBar(t, g('dev', capVol(c, 40, false)) + g('dev', capVol(c, 40, true))), 'Muted: the speaker gets an X and the figure dims'),
      cell('No reading', snipBar(t, g('sys', capCpu(c, null) + capMem(c, null)) + g('dev', capVol(c, null, false))), 'CPU “—” after 4 s without a sample'),
      cell('Display awake', snipBar(t, g('dev', capCup() + capBat(c, 84, 'charging') + capVol(c))), 'The cup sits before Battery, in the signal colour; click lets the display sleep'),
      cell('AI · By provider', snipBar(t, g('ai', capAi(c, AI, 'provider'))), 'Nearest its limit is brightest; the dot means behind pace; Antigravity is stale', true),
      cell('AI · By provider · trouble', snipBar(t, g('ai', capAi(c, [{ ...AI[0], wait: true }, { ...AI[1], signedOut: true }, { ...AI[2], limits: [{ ...AI[2].limits[0], left: 24 }] }, { ...AI[3], stale: false, limits: [{ ...AI[3].limits[1], left: 7, short: true }] }], 'provider'))), 'Claude waiting after a 429 · Codex needs sign-in · warn 24% · bad 7%', true),
      cell('AI · Lowest balance', `<div class="sc-wrap">${[capAi(c, AI, 'lowest'), capAi(c, [{ ...AI[0], limits: [{ ...AI[0].limits[0], left: 24, behind: 0 }] }], 'lowest'), capAi(c, [{ ...AI[0], limits: [{ ...AI[0].limits[0], left: 7, behind: 0 }] }], 'lowest'), capAi(c, [{ ...AI[3] }], 'lowest'), capAi(c, [], 'lowest', { none: true })].map((x) => snipBar(t, g('ai', x))).join('')}</div>`, 'Ok 58% · warn 24% · bad 7% · stale (dashed) · no reading; the reset time shows when there is room', true),
      cell('Bar error', snipBar(t, g('err', capError(c))), 'Shown only while the Workspace that failed is still current; full text as a tooltip', true),
      cell('Narrow display (under 1500 pt)', snipBar(t, g('app', capApp({ ...c, narrow: true }, 'Ghostty')) + g('sys', capCpu({ ...c, narrow: true }) + capMem({ ...c, narrow: true })) + g('clk', capClock({ ...c, narrow: true }))), 'Front app and Memory icon only, clock without its date', true),
      cell('Front app', snipBar(t, g('app', capApp(c, 'Ghostty'))), 'Not interactive, no panel; hidden when nothing is in front; while Nimble is in front it keeps the previous app'),
      cell('Side bar', `<div class="sc-v">${snipBar(t, g('app', capApp(cv, 'Ghostty')) + g('ai', capAi(cv, AI, 'provider')) + wsGroup(cv, wsList), 'v')}${snipBar(t, g('ai', capAi(cv, AI, 'lowest')) + g('sys', capCpu(cv) + capMem(cv)) + g('dev', capCup() + capBat(cv, 84, 'charging') + capVol(cv, 40, true)) + g('err', capError(cv)) + g('clk', capClock(cv)), 'v')}</div>`, 'Icon over value, 36 px; clock stacks; the error keeps only its icon'),
    ];
    const pState = (label, kind, o, note = '') => `<figure class="sp"><figcaption><b>${label}</b>${note ? `<span>${note}</span>` : ''}</figcaption>${panelHTML(kind, t, st, o)}</figure>`;
    const claude429 = { ...AI[0], wait: true, note: 'Claude is limiting usage checks, so Nimble is waiting.', retry: 'Next check at 10:52.' };
    const signed = { ...AI[0], noReading: 'Sign in with Claude Code to check limits.', limits: [] };
    const work = { ...AI[1], noReading: 'Reconnect Work on the Workspace bar page to check limits.', limits: [], resets: undefined };
    const low = { ...AI[0], limits: [{ ...AI[0].limits[0], left: 7, behind: 0, pace: 30 }, AI[0].limits[1], AI[0].limits[2]] };
    const panels = [
      pState('AI · not configured', 'ai', { notConfigured: true, linux: true }, 'Linux adds the sign-in sentence'),
      pState('AI · waiting after a 429', 'ai', { accts: [claude429], noHot: true, noKey: true }, 'Back-off 10, 20, then 30 min'),
      pState('AI · stale', 'ai', { accts: [AI[3]], noHot: true, noKey: true }, 'Older than 15 min or the last check failed'),
      pState('AI · error', 'ai', { accts: [{ ...AI[0], noReading: 'Claude returned HTTP 500.', limits: [] }], noHot: true, noKey: true, error: 'Could not check Claude limits.', unknown: true }),
      pState('AI · Checking…', 'ai', { accts: [AI[1]], noHot: true, noKey: true, checking: true }),
      pState('AI · needs sign-in', 'ai', { accts: [signed, work], noHot: true, noKey: true }),
      pState('AI · under 10%', 'ai', { accts: [low], noKey: true }),
      pState('Sound · no output', 'snd', { none: true }),
      pState('Sound · error', 'snd', { error: true }),
      pState('Sound · one output', 'snd', { single: true }, 'No picker with a single output'),
      pState('Battery · low', 'bat', { low: true }, 'Red figure, gauge and chip at 20% or less'),
      pState('Battery · no battery', 'bat', { none: true }),
      pState('CPU · measuring', 'cpu', { measuring: true }),
      pState('Overview · loading', 'ov', { loading: true, w: 420 }),
      pState('Overview · none', 'ov', { empty: true, w: 420 }),
      pState('Memory · measuring', 'mem', { measuring: true }),
      pState('Memory · Windows', 'mem', { windows: true }, 'No pressure chip, one used bar, Page file'),
      pState('Clock · unavailable', 'clk', { none: true }),
    ];
    const bench = ['running', 'cancelling', 'problems', 'success'].map((s) => `<figure class="sb"><figcaption><b>${{ running: 'Running', cancelling: 'Cancelling', problems: 'With problems', success: 'Success' }[s]}</b></figcaption><div class="sb-bg" data-wallbg>${benchHTML(s)}</div></figure>`).join('');
    const flash = `<figure class="sb"><figcaption><b>Fast run</b><span>Under 300 ms only the Workspaces rim flashes</span></figcaption><div class="sb-bg" data-wallbg>${snipBar(t, wsGroup(c, wsList, ' flash'))}</div></figure>`;
    const notices = `<figure class="sb"><figcaption><b>Drop</b><span>Tiles → Accordion, beside the bar</span></figcaption><div class="sb-bg" data-wallbg>${noticeHTML('drop')}</div></figure><figure class="sb"><figcaption><b>In the bar</b><span>Replaces the numbers for 1.2 s</span></figcaption><div class="sb-bg" data-wallbg>${snipBar(t, `<div class="g g-ws g-notice">${noticeHTML('bar', 'accordion', 'zones', 'Zones · Three columns')}</div>`)}</div></figure><figure class="sb"><figcaption><b>All</b><span>Marker slides to the new layout</span></figcaption><div class="sb-bg" data-wallbg>${noticeHTML('all', 'tiles', 'scrolling', 'Scrolling')}</div></figure>`;
    return `<h4 class="sub">Messages and platform differences</h4><p class="blk-p">Everything the bar and its panels can say, so no message is left unthemed.</p>${messagesHTML(t)}<h4 class="sub">Capsules</h4><div class="sc-grid">${caps.join('')}</div><h4 class="sub">Panels</h4><div class="sp-grid" data-wallbg>${panels.join('')}</div><h4 class="sub">Bench progress <button type="button" class="replay" data-replay="bench">Replay</button></h4><div class="sb-grid">${bench}${flash}</div><h4 class="sub">Layout-change notice <button type="button" class="replay" data-replay="notice">Replay</button></h4><div class="sb-grid">${notices}</div>`;
  }

  /* ================================================================ page */
  const CTRLS = new Map();
  const seg = (name, label, opts, cur) => `<div class="ctl"><span class="ctl-l">${label}</span><div class="seg" role="group" aria-label="${label}">${opts.map(([v, l, extra = '']) => `<button type="button" data-ctl="${name}" data-v="${v}" aria-pressed="${String(v) === String(cur)}">${extra}${l}</button>`).join('')}</div></div>`;

  function themeSection(t) {
    const walls = t.walls.map((k, i) => [i, WALL[k].name, `<i class="sw" style="background:${WALL[k].swatch}"></i>`]);
    const specRows = [...t.spec,
      ['Notch, bar on top', t.notchTop], ['Notch, bar elsewhere', t.notchSide],
      ['Grouping', t.group === 'tray' ? 'tray: every capsule shares the one pill, kinds split by 1 × 12 px hairlines; Workspaces still stand alone between them' : t.shape === 'islands' ? 'grouped: one stone per kind (front app, AI, Workspaces, CPU and Memory, cup Battery and Volume, clock)' : 'grouped: one segment per kind on the shared surface; Workspaces stand alone in the centre'],
      ['Bench and notices', 'On a notched top bar they hang from the camera (hang, or a short stem for the notice when the Workspaces are narrow); on a notchless top bar they drop 6 px under the Workspaces (slab); a bottom bar raises them 6 px above it; the in-the-bar notice replaces the Workspace numbers (row). Side bars: a short tab from the camera on the MacBook, a floating slab at the top centre elsewhere (today Nimble hides both on rails). Held back while a panel is open. Runs under 300 ms only flash the Workspaces rim; a result stays 1.55 s, 4.2 s with errors, and hover keeps it'],
      ['External display', 'Never a fake notch. At 1440 pt (under 1500) the bar takes its narrow form: front app and Memory show only their icons, the clock drops its date, and the Workspaces stay centred'],
      ['Panel sizes', 'Max widths: Overview 720, CPU 380, Memory 380, AI 400, Battery 340, Sound 320, Clock 312; heights fit the content. 6 px from the bar, 10 px from the screen edges, 24 px left for the shadow'],
      ['Opening panels', 'Hover opens a reading after 140 ms (60 ms between readings) and closes 280 ms after the pointer leaves; a click pins it and a second click closes it. Esc closes and returns focus; clicking outside closes. A bottom bar opens upward; a side bar opens sideways, top-aligned to the capsule. The Overview opens from the current Workspace, +N or ⌥⇧T, never on hover'],
      ['Keyboard', '⌥B enters the bar; arrows move between Workspaces (up and down on a side bar); Tab reaches the readings; Enter or Space activates; Home and End jump. CPU, Memory and AI focus their title, Sound focuses its slider, the Overview focuses the layout buttons'],
      ...t.walls.map((k) => [`Wallpaper · ${WALL[k].name}`, `${WALL[k].desc} ${WALL[k].how} Export: render the same SVG at 5120 × 2880.`]),
    ];
    const fmt = (x) => esc(x).replace(/\{(#[0-9A-Fa-f]{6})\}/g, '<i class="hex" style="background:$1"></i>$1');
    return `<section class="theme" id="${t.id}" data-theme="${t.key}" data-mode="dark">
      <header class="th-head"><p class="eyebrow">${t.from} · ${t.kind}</p><h2>${t.name}</h2><p class="pitch">${t.pitch}</p><p class="who"><span>For</span>${t.who}</p>
        <nav class="local" aria-label="${t.name} sections"><a href="#${t.id}-live">Live desktop</a><a href="#${t.id}-walls">Wallpapers</a><a href="#${t.id}-edges">Edges</a><a href="#${t.id}-panels">Panels</a><a href="#${t.id}-states">States</a><a href="#${t.id}-spec">Spec</a></nav></header>
      <div class="blk" id="${t.id}-live"><h3 class="blk-h">Live desktop</h3>
        <div class="ctls">${seg('display', 'Display', [['mbp', 'Notched MacBook'], ['ext', 'External']], 'mbp')}${seg('edge', 'Edge', [['top', 'Top'], ['bottom', 'Bottom'], ['left', 'Left'], ['right', 'Right']], 'top')}${seg('wall', 'Wallpaper', walls, 0)}${seg('aiMode', 'AI capsule', [['provider', 'By provider'], ['lowest', 'Lowest balance']], 'provider')}<div class="ctl"><span class="ctl-l">Try</span><div class="seg"><button type="button" data-try="bench">Run a Bench</button><button type="button" data-try="layout">Change layout</button></div></div></div>
        <p class="cap-note" data-note></p>
        <div class="live" data-view="live"></div>
      </div>
      <div class="blk" id="${t.id}-walls"><h3 class="blk-h">Wallpapers</h3><p class="blk-p">Drawn in code for this theme, so they stay sharp at any size. Pick one to put it behind every view of ${t.name}; the bar and panels switch to light or dark ink with it.</p><div class="walls">${t.walls.map((k, i) => `<button type="button" class="wcard" data-ctl="wall" data-v="${i}" aria-pressed="${i === 0}"><span class="wimg" style="--wall:${WALL[k].css}"><span class="wbar" data-theme="${t.key}" data-mode="${WALL[k].mode}">${inert(snipBar(t, `<div class="g g-ws" data-k="ws"><span class="mk" aria-hidden="true"></span>${slotsHTML({ t, st: freshState(t) }, WS.slice(0, 5))}</div><div class="g g-clk" data-k="clk">${capClock({ t, st: freshState(t), o: 'h', narrow: true })}</div>`))}</span></span><span class="wtx"><b>${WALL[k].name}</b><span>${WALL[k].mode === 'dark' ? 'Dark' : 'Light'} · ${WALL[k].desc}</span></span></button>`).join('')}</div></div>
      <div class="blk" id="${t.id}-edges"><h3 class="blk-h">Every edge at real size</h3><p class="blk-p">One pixel here is one pixel on screen. These follow the Display, Wallpaper and AI capsule above; tap a Workspace to switch or a reading to open its panel. Wide bars scroll inside their frame.</p>
        <div class="edges"><figure class="edge e-h"><figcaption>Top</figcaption><div class="crop" data-view="top"></div></figure><figure class="edge e-h"><figcaption>Bottom <span>panels open upward</span></figcaption><div class="crop" data-view="bottom"></div></figure><div class="edge-pair"><figure class="edge e-v"><figcaption>Left <span>panels open to the right, top-aligned</span></figcaption><div class="crop" data-view="left"></div></figure><figure class="edge e-v"><figcaption>Right <span>panels open to the left</span></figcaption><div class="crop" data-view="right"></div></figure></div></div>
      </div>
      <div class="blk" id="${t.id}-panels"><h3 class="blk-h">Panel sheet</h3><p class="blk-p">All seven panels at real size with the sample data. They are live: page the calendar, inspect a chart, mute, pick an output or a layout.</p><div class="psheet" data-wallbg></div></div>
      <div class="blk st-sheet" id="${t.id}-states"><h3 class="blk-h">States sheet</h3>${statesSheetHTML(t)}</div>
      <div class="blk" id="${t.id}-spec"><h3 class="blk-h">Spec</h3><dl class="spec">${specRows.map(([k, v]) => `<div><dt>${k}</dt><dd>${fmt(v)}</dd></div>`).join('')}</dl></div>
    </section>`;
  }

  function aiSection() {
    const n = THEMES[0];
    const st = { ...freshState(n), lastApp: 'Ghostty' };
    const c = { t: { key: 'neutral', shape: 'card' }, st, o: 'h', narrow: false };
    const cv = { ...c, o: 'v' };
    const row = (label, html, note) => `<div class="ai-cap"><span class="ai-cap-l">${label}</span><div class="ai-cap-b">${html}</div>${note ? `<span class="ai-cap-n">${note}</span>` : ''}</div>`;
    const nt = c.t;
    const sn = (html, o = 'h') => snipBar(nt, `<div class="g g-ai" data-k="ai">${html}</div>`, o);
    const ok = sn(capAi(c, AI, 'provider'));
    const trouble = sn(capAi(c, [{ ...AI[0], wait: true }, { ...AI[1], signedOut: true }, { ...AI[2], limits: [{ ...AI[2].limits[0], left: 24 }] }, { ...AI[3], stale: false, limits: [{ ...AI[3].limits[1], left: 7, short: true }] }], 'provider'));
    const lows = [capAi(c, AI, 'lowest'), capAi(c, [{ ...AI[0], limits: [{ ...AI[0].limits[0], left: 24, behind: 0 }] }], 'lowest'), capAi(c, [{ ...AI[0], limits: [{ ...AI[0].limits[0], left: 7, behind: 0 }] }], 'lowest'), capAi(c, [AI[3]], 'lowest'), capAi(c, [], 'lowest', { none: true })].map((x) => sn(x)).join('');
    const claude429 = { ...AI[0], wait: true, note: 'Claude is limiting usage checks, so Nimble is waiting.', retry: 'Next check at 10:52.' };
    return `<section class="ai-sec" id="opus-ai" data-theme="neutral" data-mode="dark">
      <header class="th-head"><p class="eyebrow">Before the themes</p><h2>AI usage, rethought</h2>
      <p class="pitch">Today the capsule shows a row of equal percentages and the panel a flat list, so you have to read every figure to learn which account runs out first. Now the bar picks it for you: the account closest to its limit is the bright one, with its reset time beside it, and the panel opens on that account with the warning Nimble already computes but never showed: <i>“Session 5 h is 12% behind pace. At this rate it runs out at 16:40.”</i></p></header>
      <div class="ai-grid">
        <div class="ai-col">
          <h3 class="blk-h">The capsule</h3>
          ${row('By provider', ok, 'Every account, lowest first in brightness. Claude is nearest its limit and its dot says it is behind pace; Antigravity has faded because its reading is stale.')}
          ${row('By provider · trouble', trouble, 'A refresh badge while Claude waits after a 429, an X while Codex needs sign-in, amber below 30%, red below 10%.')}
          ${row('Lowest balance', lows, 'One ring with the mark of the account it belongs to, the figure, and when it resets. Ok, warn, bad, stale (dashed) and no reading.')}
          ${row('Side bar', sn(capAi(cv, AI, 'provider'), 'v') + sn(capAi(cv, AI, 'lowest'), 'v'), 'Mark over figure, in a 36 px column.')}
          <h3 class="blk-h">What changed and why</h3>
          <ol class="why">
            <li><b>Closest to its limit, first.</b> The panel opens with one card for the account that will run out first, so the answer to “can I keep going?” needs no scanning.</li>
            <li><b>Pace you can see.</b> The pace marker now has a key, and when you are behind it the gap between your balance and the marker is hatched, so “12% behind” is a shape, not a sum. The computed run-out time finally appears.</li>
            <li><b>Grouped by provider.</b> Accounts sort Claude, Codex, Copilot, Antigravity, and Antigravity’s model groups keep their headings.</li>
            <li><b>Every status says what it is.</b> Stale fades and dashes, waiting shows the next check time, sign-in problems say where to fix them, and a check in progress shows on the button and the rows.</li>
          </ol>
        </div>
        <div class="ai-col ai-panels">
          <figure class="sp"><figcaption><b>The panel</b><span>All four accounts from the sample</span></figcaption>${panelHTML('ai', n, st)}</figure>
          <div class="ai-states">
            <figure class="sp"><figcaption><b>Waiting after a 429</b></figcaption>${panelHTML('ai', n, st, { accts: [claude429], noHot: true, noKey: true })}</figure>
            <figure class="sp"><figcaption><b>Not configured</b><span>Linux</span></figcaption>${panelHTML('ai', n, st, { notConfigured: true, linux: true })}</figure>
            <figure class="sp"><figcaption><b>Checking…</b></figcaption>${panelHTML('ai', n, st, { accts: [AI[1]], noHot: true, noKey: true, checking: true })}</figure>
          </div>
        </div>
      </div>
    </section>`;
  }

  /* Markers in static snippets (states sheet, wallpaper cards, AI section). */
  function staticMarks(root = document) {
    $$('.g-ws', root).forEach((g) => {
      if (g.closest('.disp')) return;
      const mk = $('.mk', g); const cur = $('.slot[data-s="cur"]', g);
      if (!mk || !cur) return;
      const v = !!g.closest('[data-o="v"]');
      mk.style.transition = 'none';
      if (!v) Object.assign(mk.style, { left: `${cur.offsetLeft}px`, right: `${g.clientWidth - cur.offsetLeft - cur.offsetWidth}px`, top: '0', bottom: '0' });
      else Object.assign(mk.style, { top: `${cur.offsetTop}px`, bottom: `${g.clientHeight - cur.offsetTop - cur.offsetHeight}px`, left: '0', right: '0' });
    });
  }
  function build() {
    const main = $('#main');
    main.innerHTML = aiSection() + THEMES.map(themeSection).join('');
    THEMES.forEach((t) => {
      const root = $(`#${t.id}`);
      const ctrl = new Ctrl(t, root);
      CTRLS.set(root, ctrl);
      ctrl.views.push(new View(ctrl, $('[data-view="live"]', root), {}));
      ['top', 'bottom', 'left', 'right'].forEach((e) => ctrl.views.push(new View(ctrl, $(`[data-view="${e}"]`, root), { crop: true, edge: e })));
      root.addEventListener('click', (e) => {
        const b = e.target.closest('[data-ctl]');
        if (b) {
          const k = b.dataset.ctl; const v = b.dataset.v;
          ctrl.st[k] = k === 'wall' ? +v : v;
          $$(`[data-ctl="${k}"]`, root).forEach((x) => x.setAttribute('aria-pressed', String(x.dataset.v === v)));
          ctrl.renderAll(); note(ctrl);
          return;
        }
        const tr = e.target.closest('[data-try]');
        if (tr) { tryNews(ctrl, tr.dataset.try); return; }
        const rp = e.target.closest('[data-replay]');
        if (rp) { const sel = rp.dataset.replay === 'bench' ? '.bench, .flash' : '.notice'; $$(sel, rp.closest('.blk')).forEach((x) => { x.classList.remove('play'); void x.offsetWidth; x.classList.add('play'); }); }
      });
      ctrl.renderAll(); note(ctrl);
    });
    CTRLS.set($('#opus-ai'), { t: { key: 'neutral' }, st: freshState(THEMES[0]), views: [], refreshPanels() {}, root: $('#opus-ai') });
    const ro = new ResizeObserver(() => CTRLS.forEach((c) => c.views.forEach((v) => { if (!v.opts.crop && v.disp) { v.fit(); v.place(); } })));
    CTRLS.forEach((c) => c.views.forEach((v) => { if (!v.opts.crop) ro.observe(v.host); }));
    /* CPU readings change every few seconds, rolling their digits. */
    if (!reduced()) {
      const seq = [23, 27, 24, 31, 26, 23];
      let i = 0;
      setInterval(() => { i = (i + 1) % seq.length; CTRLS.forEach((c) => c.setCpu && c.setCpu(seq[i])); }, 4000);
    }
    staticMarks();
    document.fonts.ready.then(() => staticMarks());
    spy();
  }
  function note(ctrl) {
    const st = ctrl.st; const D = DISPLAYS[st.display];
    const side = st.edge === 'left' || st.edge === 'right';
    const bits = [`${D.label}, ${D.size}.`];
    if (D.notch && st.edge === 'top') bits.push(ctrl.t.notchTop);
    else if (D.notch) bits.push(ctrl.t.notchSide);
    else bits.push('No notch, so none is drawn.');
    if (D.W < 1500) bits.push('Under 1500 pt wide, so the bar uses its narrow form: icon-only front app and Memory, no date.');
    if (side) bits.push('Panels open sideways, top-aligned to their capsule.');
    if (st.edge === 'bottom') bits.push('Panels open upward.');
    $('[data-note]', ctrl.root).textContent = bits.join(' ');
  }
  function tryNews(ctrl, kind) {
    const v = ctrl.views[0];
    v.closePanel(true);
    const sky = ctrl.st.edge === 'bottom' ? 'up' : 'down';
    if (kind === 'bench') {
      const n = v.news(benchHTML('running', {}), 'bench');
      n.dataset.dir = sky;
      let pct = 20;
      const ringEl = () => $('.b-ring', n);
      const tick = setInterval(() => {
        pct += 20;
        if (pct >= 100) {
          clearInterval(tick);
          n.innerHTML = benchHTML('success');
          setTimeout(() => { n.classList.add('leave'); setTimeout(() => n.remove(), 220); }, 1550);
          return;
        }
        const r = ringEl(); if (r) r.innerHTML = `${ring(pct)}<b>${pct}%</b>`;
        const s = $('.b-set', n); if (s) s.textContent = `${Math.round(pct / 20)} / 5`;
        const tt = $('.b-txt b', n); if (tt) tt.textContent = pct >= 80 ? 'Placing window…' : pct >= 60 ? 'Running command…' : 'Opening app…';
      }, reduced() ? 300 : 520);
    } else {
      const st = ctrl.st;
      const from = layoutOf(st, st.ws);
      const order = LAYOUTS.map((x) => x[0]);
      const to = order[(order.indexOf(from) + 1) % 4];
      st.layouts[st.ws] = to;
      const name = to === 'zones' ? 'Zones · Three columns' : LAYOUTS.find((x) => x[0] === to)[1];
      const n = v.news(noticeHTML('drop', from, to, name), 'notice');
      n.dataset.dir = sky;
      n.querySelector('.notice').classList.add('play');
      setTimeout(() => { n.classList.add('leave'); setTimeout(() => n.remove(), 220); }, 1200);
      ctrl.refreshSheetPanel('ov');
    }
  }
  /* Highlight the section in the sticky nav. */
  function spy() {
    const links = $$('.nav-links a');
    const io = new IntersectionObserver((ents) => ents.forEach((e) => { if (e.isIntersecting) links.forEach((a) => a.classList.toggle('on', a.getAttribute('href') === `#${e.target.id}`)); }), { rootMargin: '-40% 0px -55% 0px' });
    $$('section[id]').forEach((s) => io.observe(s));
  }

  document.addEventListener('DOMContentLoaded', build);
  window.OPUS_THEMES = { CTRLS, DISPLAYS };
})();
