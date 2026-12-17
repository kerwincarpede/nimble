/* Leader menu renderer and live controller.
   build() draws any state of either layout in any theme, so the live
   desktop, the state sheets and the matrix show the same markup.
   LiveMenu drives it like Overlay.tsx: the leader opens it, help shows
   after the delay or on ?, item keys enter submenus or run, Backspace goes
   up, Esc closes, an unknown key says so, and a failed run reports. */
(function () {
  'use strict';
  const { THEMES, MOTION, CALM, ICONS, keyText } = window.LM;
  const THEME = Object.fromEntries(THEMES.map((t) => [t.id, t]));
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  const h = (html) => { const t = document.createElement('template'); t.innerHTML = html.trim(); return t.content.firstElementChild; };
  const CHEV = `<svg viewBox="0 0 16 16" aria-hidden="true">${ICONS.chev}</svg>`;

  /* ---------- Colour ---------- */
  function rgbTriplet(colour) {
    const c = colour.trim();
    if (c[0] === '#') {
      const hex = c.length === 4 ? c.slice(1).split('').map((x) => x + x).join('') : c.slice(1, 7);
      return [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(' ');
    }
    const m = c.match(/rgba?\(\s*([\d.]+)[\s,]+([\d.]+)[\s,]+([\d.]+)/);
    return m ? `${m[1]} ${m[2]} ${m[3]}` : '20 20 24';
  }
  function palette(theme, name, scheme) { const set = window.PALETTES[theme]; return (set[name] || set.Original)[scheme]; }
  function paletteVars(theme, name, scheme) {
    const p = palette(theme, name, scheme);
    return {
      '--p-panel-rgb': rgbTriplet(p.panel), '--p-ink': p.ink, '--p-ink2': p.inkMuted, '--p-accent': p.accent,
      '--p-accent2': p.accent2 || p.accent, '--p-accent3': p.accent3 || p.accent2 || p.accent, '--p-on': p.onAccent,
      '--p-ok': p.ok, '--p-warn': p.warn, '--p-bad': p.bad, '--p-line': p.line, '--p-seg': p.segment, '--p-seg-hi': p.segmentHigh,
      '--p-track': p.track, '--p-fill': p.fill, '--p-surface': p.surface,
    };
  }

  /* ---------- Motion tokens ---------- */
  function motionVars(theme, motion, slow) {
    const m = MOTION[theme];
    const ms = (v) => `${Math.round(v * slow)}ms`;
    if (motion === 'off') return { '--m-open': '0ms', '--m-key': '0ms', '--m-stagger': '0ms', '--m-stagger-max': '0ms', '--m-reveal': '0ms', '--m-level': '0ms', '--m-crumb': '0ms', '--m-press': '0ms', '--m-close': '0ms', '--m-shake': '0ms', '--m-rim': '0ms', '--m-wedge': '0ms', '--m-amp': '0px', '--m-open-ease': 'linear', '--m-key-ease': 'linear', '--m-reveal-ease': 'linear', '--m-level-ease': 'linear', '--m-close-ease': 'linear' };
    if (motion === 'calm') return { '--m-open': ms(CALM.open), '--m-key': ms(CALM.reveal), '--m-stagger': '0ms', '--m-stagger-max': '0ms', '--m-reveal': ms(CALM.reveal), '--m-level': ms(CALM.level), '--m-crumb': ms(CALM.crumb), '--m-press': '0ms', '--m-close': ms(CALM.close), '--m-shake': '0ms', '--m-rim': '0ms', '--m-wedge': '0ms', '--m-amp': '0px', '--m-open-ease': 'ease-out', '--m-key-ease': 'ease-out', '--m-reveal-ease': 'ease-out', '--m-level-ease': 'ease-out', '--m-close-ease': 'ease-in' };
    return {
      '--m-open': ms(m.open), '--m-open-ease': m.openEase, '--m-key': ms(m.keyIn || 1), '--m-key-ease': m.keyEase,
      '--m-stagger': ms(m.stagger), '--m-stagger-max': ms(m.staggerMax), '--m-reveal': ms(m.reveal), '--m-reveal-ease': m.revealEase,
      '--m-level': ms(m.level), '--m-level-ease': m.levelEase, '--m-crumb': ms(m.crumb), '--m-press': ms(m.press),
      '--m-close': ms(m.close), '--m-close-ease': m.closeEase, '--m-shake': ms(m.shake), '--m-amp': `${m.shakeAmp}px`,
      '--m-rim': ms(m.rim || m.open), '--m-wedge': ms(m.wedge || 165),
    };
  }

  /* ---------- Menu tree ---------- */
  function levelAt(items, path) {
    let level = items; const crumbs = [];
    for (const key of path) {
      const found = level.find((i) => i.key === key);
      if (!found || !found.items) break;
      crumbs.push(found.label); level = found.items;
    }
    return { level, crumbs };
  }
  function allLevels(items, path = [], out = []) { out.push({ items, path }); for (const i of items) if (i.items) allLevels(i.items, [...path, i.key], out); return out; }

  /* ---------- Geometry ----------
     List: one column of up to 12 keys, then up to three columns, so 34 keys
     fit without scrolling. Strip: rows of key-and-label pairs up to 720 pt.
     The box is the largest level, so a submenu never moves the menu. */
  const HEAD = 34; const ROW = 30; const PAD = 8; const COL_W = 248; const PER_COL = 12;
  function capText(key, platform) { return keyText(key, platform); }
  /* Every cap in a level is as wide as its widest key, so F1 or Num 1 never
     pushes its label out of the column. */
  function capWidth(level, platform) {
    const most = Math.max(1, ...level.map((i) => [...capText(i.key, platform)].length));
    return most > 1 ? Math.ceil(most * 7.1 + 14) : 0;
  }
  function listShape(n) { const cols = Math.min(3, Math.max(1, Math.ceil(n / PER_COL))); const rows = Math.max(1, Math.ceil(n / cols)); return { cols, rows }; }

  /* The strip is measured, not guessed: each level's head and keys are laid
     out once in a hidden copy with the theme's fonts, and cached. Rows are
     balanced: the fewest rows that fit, with the keys shared evenly between
     them (10 keys are two rows of five, never five, four and one). */
  const STRIP_MAX = 980;
  const NOTE_SAMPLE = 'Nothing on Q';
  const stripCache = new Map();
  let measurer = null;
  function measureHost() {
    if (!measurer) { measurer = document.createElement('div'); measurer.setAttribute('aria-hidden', 'true'); measurer.style.cssText = 'position:absolute;left:-99999px;top:0;visibility:hidden;pointer-events:none'; document.body.append(measurer); }
    return measurer;
  }
  function resetMeasures() { stripCache.clear(); }
  function stripMeasure(o) {
    const maxW = Math.min(STRIP_MAX, o.maxW || STRIP_MAX);
    const key = `${o.theme}|${o.platform}|${o.name}|${maxW}`;
    let per = stripCache.get(o.items);
    if (!per) { per = new Map(); stripCache.set(o.items, per); }
    if (per.has(key)) return per.get(key);
    const t = THEME[o.theme];
    const box = h(`<div class="lm" data-theme="${o.theme}" data-layout="strip" data-scheme="dark" data-help="on"></div>`);
    for (const [k, v] of Object.entries({ '--lm-font': t.font, '--lm-mono': t.mono, '--lm-r': `${o.round}px`, '--m-press': '0ms', width: 'auto', height: 'auto' })) box.style.setProperty(k, v);
    measureHost().append(box);
    const wait = h(`<div class="lm-wait" style="position:static;display:inline-flex;padding:0"><p>Press a key, or ${capHtml('?', ' xs')} for options.</p></div>`);
    box.append(wait);
    const waitText = wait.offsetWidth;
    wait.remove();
    const out = new Map();
    for (const l of allLevels(o.items)) {
      const names = [o.name, ...levelAt(o.items, l.path).crumbs];
      const head = h(headHtml(o, names, l.path.length, '', -1, o.theme === 'overdrive' && NOTE_SAMPLE.length > names[0].length ? { text: NOTE_SAMPLE } : null));
      head.style.cssText = 'position:static;display:inline-flex;width:auto;height:44px';
      head.querySelectorAll('.lm-crumbs').forEach((c) => { c.style.flex = 'none'; c.style.overflow = 'visible'; });
      box.append(head);
      const headW = Math.round(Math.max(108, head.offsetWidth + 6 + (o.theme === 'orchid' ? 16 : 0)));
      const wedgeW = head.querySelector('.lm-name')?.offsetWidth || 0;
      head.remove();
      const room = Math.max(120, maxW - headW - 12);
      const n = Math.max(1, l.items.length);
      const rowsEl = h(`<ul class="lm-rows" style="position:static;display:inline-grid;padding:0;--capw-level:${capWidth(l.items, o.platform)}px">${l.items.map((item, i) => itemHtml(item, i, o)).join('') || '<li><p class="lm-empty">Nothing in this menu yet.</p></li>'}</ul>`);
      box.append(rowsEl);
      let cols = n; let rows = 1;
      for (rows = 1; rows <= n; rows += 1) {
        cols = Math.ceil(n / rows);
        rowsEl.style.setProperty('--per', String(cols));
        if (rowsEl.offsetWidth <= room || cols === 1) break;
      }
      rowsEl.style.setProperty('--per', String(cols));
      const rowsW = Math.ceil(rowsEl.offsetWidth);
      const rowsH = rowsEl.offsetHeight;
      rowsEl.remove();
      out.set(l.path.join('\u0001'), { headW, wedgeW, rowsW, rowsH, rows, cols, waitW: headW + waitText + 18 });
    }
    box.remove();
    const all = [...out.values()];
    const res = { levels: out, W: Math.max(...all.map((v) => Math.max(v.headW + v.rowsW + 12, v.waitW))), H: Math.max(...all.map((v) => v.rowsH + 14)) };
    per.set(key, res);
    return res;
  }
  function geometry(o) {
    const levels = allLevels(o.items);
    if (o.layout === 'strip') {
      const m = stripMeasure(o);
      const cur = m.levels.get(o.path.join('\u0001')) || [...m.levels.values()][0];
      return { W: m.W, H: m.H, vis: cur.rowsH + 14, visw: Math.max(cur.headW + cur.rowsW + 12, cur.waitW), wait: 44, waitw: cur.waitW, headW: cur.headW, wedgeW: cur.wedgeW, per: cur.cols, rows: cur.rows };
    }
    const most = Math.max(...levels.map((l) => l.items.length));
    const { cols: maxCols } = listShape(most);
    const W = PAD * 2 + maxCols * COL_W + (maxCols - 1) * 4;
    const hOf = (n) => HEAD + listShape(n).rows * ROW + PAD;
    const { level } = levelAt(o.items, o.path);
    return { W, H: Math.max(...levels.map((l) => hOf(l.items.length))), vis: hOf(level.length), visw: W, wait: HEAD + 30 + 2, waitw: W, shape: listShape(level.length) };
  }
  function reportVis(o, g) {
    const per = o.layout === 'strip' ? Math.max(40, (g.W - g.headW - 30) / 7) : (g.W - 32) / 7;
    const lines = Math.ceil(o.report.length / per);
    return o.layout === 'strip' ? Math.max(g.wait, 11 + lines * 19 + 8 + 20 + 12) : HEAD + lines * 19 + 8 + 20 + 14;
  }

  /* ---------- Build ---------- */
  function capHtml(text, extra = '') { return `<kbd class="lm-cap${text.length > 1 ? ' wide' : ''}${extra}"><span>${esc(text)}</span></kbd>`; }
  /* Head: Overdrive's name rides its own wedge; everyone else's path starts
     with it. The note sits beside the path in the List and under it in the
     Strip, never clipped. */
  function headHtml(o, names, depth, say, inIndex, wedgeNote) {
    const back = depth ? '<button type="button" tabindex="-1" class="lm-back" data-key="Backspace" aria-label="Back">\u232b</button>' : '';
    const wedge = o.theme === 'overdrive';
    const path = wedge ? names.slice(1) : names;
    const crumbs = path.length ? crumbsHtml(path, wedge ? inIndex - 1 : inIndex) : '';
    const name = wedgeNote ? `<span class="lm-name is-note${wedgeNote.fresh ? ' is-new' : ''}" role="status">${esc(wedgeNote.text)}</span>` : `<span class="lm-name">${esc(names[0])}</span>`;
    return `<header class="lm-head">${wedge ? name : ''}<div class="lm-headtext"><div class="lm-path">${back}${crumbs}</div>${say}</div></header>`;
  }
  function crumbsHtml(names, inIndex) {
    return `<nav class="lm-crumbs" aria-label="Menu path">${names.map((n, i) => `${i ? '<span class="lm-sep" aria-hidden="true">›</span>' : ''}<span class="lm-crumb${i === inIndex ? ' is-in' : ''}">${esc(n)}</span>`).join('')}</nav>`;
  }
  function itemHtml(item, i, o, style = '') {
    const cap = capText(item.key, o.platform);
    return `<li class="lm-key" style="--i:${i};${style}"><button type="button" tabindex="-1" class="lm-item${o.firing === item.key ? ' is-fire' : ''}${o.last === item.key && !o.firing ? ' is-last' : ''}" data-key="${esc(item.key)}" aria-label="${esc(cap)}, ${esc(item.label)}${item.items ? ', menu' : ''}" title="${esc(item.label)}">${capHtml(cap)}<span class="lm-label">${esc(item.label)}</span>${item.items ? `<span class="lm-sub" aria-hidden="true">${CHEV}</span>` : ''}</button></li>`;
  }

  function build(opts) {
    const o = { layout: 'list', scheme: 'dark', palette: 'Original', platform: 'mac', motion: 'lively', slow: 1, path: [], help: 'on', feedback: null, report: null, firing: null, name: 'Leader', ...opts };
    const t = THEME[o.theme];
    if (o.see === undefined) o.see = t.see;
    if (o.round === undefined) o.round = t.round;
    const { level, crumbs } = levelAt(o.items, o.path);
    const names = [o.name, ...crumbs];
    const g = geometry(o);
    const depth = o.path.length;
    let vis = o.report ? reportVis(o, g) : o.help === 'on' ? g.vis : g.wait;
    /* Orchid's note sits under its path island; a one-row strip grows to hold it. */
    if (o.theme === 'orchid' && o.layout === 'strip' && o.feedback && o.help === 'on' && !o.report) vis = Math.max(vis, 62);
    const visw = o.report ? g.W : o.help === 'on' ? g.visw : g.waitw;
    const fb = o.feedback;

    const root = h(`<div class="lm" role="dialog" tabindex="-1" aria-label="${esc(o.name)} leader menu"></div>`);
    Object.assign(root.dataset, { theme: o.theme, layout: o.layout, scheme: o.scheme, motion: o.motion, help: o.help, palette: o.palette, anchor: o.anchor || 'centre' });
    if (o.report) root.dataset.report = '';
    const vars = {
      ...paletteVars(o.theme, o.palette, o.scheme), ...motionVars(o.theme, o.motion, o.slow),
      '--lm-font': t.font, '--lm-mono': t.mono, '--lm-r': `${o.round}px`,
      '--lm-alpha': String((100 - o.see) / 100), '--lm-blur': `${Math.max(t.blur, o.see * 0.3)}px`,
      '--lm-w': `${g.W}px`, '--lm-h': `${g.H}px`, '--lm-vis': `${vis}px`, '--lm-visw': `${visw}px`, '--lm-sl': `${Math.round(g.H * 0.306)}px`,
    };
    if (o.layout === 'strip') Object.assign(vars, { '--head-w': `${g.headW}px`, '--wedge-w': `${g.wedgeW || 0}px`, '--per': String(g.per) });
    if (o.theme === 'orchid' && o.layout === 'strip') vars['--lm-blur'] = '12px';
    if (o.theme === 'capsule' && o.layout === 'strip') vars['--lm-r'] = `${Math.min(o.round, 22)}px`;
    vars['--capw-level'] = `${capWidth(level, o.platform)}px`;
    /* The Capsule's spring suits a one-row pill; a taller slab settles without a wobble. */
    if (o.theme === 'capsule' && o.motion === 'lively' && (o.layout === 'list' || g.rows > 1)) vars['--m-open-ease'] = 'cubic-bezier(.3,1.2,.5,1)';
    for (const [k, v] of Object.entries(vars)) root.style.setProperty(k, v);
    root._o = o; root._g = g;

    const inner = h('<div class="lm-in"></div>');
    root.append(inner);
    inner.append(h('<div class="lm-surface"></div>'));

    const say = fb ? `<p class="lm-say${fb.fresh ? ' is-new' : ''}" role="status">${esc(fb.text)}</p>` : '';
    const inIndex = o.crumbIn ? names.length - 1 : -1;
    const sayInHead = o.help === 'on' || o.report;
    /* A note beside the path in the narrow List: the path keeps only the menu you are in. */
    const shown = o.layout === 'list' && fb && sayInHead && depth ? [names[0], ...names.slice(-1)] : names;
    const wedgeNote = o.theme === 'overdrive' && o.layout === 'strip' && fb && sayInHead ? fb : null;
    inner.append(h(headHtml(o, o.layout === 'list' && fb && sayInHead && depth && o.theme !== 'overdrive' ? names.slice(-1) : shown, depth, sayInHead && !wedgeNote ? say : '', shown === names ? inIndex : -1, wedgeNote)));

    /* Waiting: one line. A note before help shows takes its place. */
    const waitSay = fb && !sayInHead ? `<p class="lm-say${fb.fresh ? ' is-new' : ''}" role="status">${esc(fb.text)}</p>` : `<p>Press a key, or ${capHtml('?', ' xs')} for options.</p>`;
    inner.append(h(`<div class="lm-wait">${waitSay}</div>`));

    const body = h('<div class="lm-body"></div>');
    inner.append(body);
    fillBody(body, level, o, g);

    if (o.report) inner.append(h(`<div class="lm-report" role="alert"><p>${esc(o.report)}</p><small>${capHtml(keyText('Escape', o.platform), ' xs')} to close</small></div>`));

    wireHover(root);
    return root;
  }

  function fillBody(body, level, o, g) {
    body.innerHTML = '';
    if (o.layout === 'list') {
      const { cols, rows } = g.shape;
      const ul = h(`<ul class="lm-list" style="--cols:${cols};--rows:${rows}" ${level.length > 12 ? 'data-dense' : ''} aria-label="Options">${level.length ? level.map((item, i) => itemHtml(item, i, o)).join('') : '<li><p class="lm-empty">Nothing in this menu yet.</p></li>'}</ul>`);
      if (o.theme === 'overdrive') ul.prepend(h('<li class="lm-wedge" aria-hidden="true"></li>'));
      body.append(ul);
    } else {
      const per = g.per || 1; const mid = (per - 1) / 2;
      const ul = h(`<ul class="lm-rows" ${level.length > 12 ? 'data-dense' : ''} aria-label="Options">${level.length ? level.map((item, i) => itemHtml(item, i, o, `--toward:${Math.round(((mid - (i % per)) / Math.max(mid, 1)) * 16)}px`)).join('') : '<li><p class="lm-empty">Nothing in this menu yet.</p></li>'}</ul>`);
      if (o.theme === 'overdrive') ul.prepend(h('<li class="lm-wedge" aria-hidden="true"></li>'));
      body.append(ul);
    }
    if (o.theme === 'overdrive' && o.firing) requestAnimationFrame(() => moveWedge(body.closest('.lm'), body.querySelector(`[data-key="${CSS.escape(o.firing)}"]`), true));
  }

  /* Overdrive's wedge slides to the key under the pointer and the key you press. */
  function moveWedge(root, btn, fire) {
    if (!root || !btn) return;
    const wedge = root.querySelector('.lm-wedge');
    if (!wedge) return;
    const li = btn.parentElement;
    wedge.style.setProperty('--wedge-x', `${li.offsetLeft}px`);
    wedge.style.setProperty('--wedge-y', `${li.offsetTop}px`);
    wedge.style.setProperty('--wedge-w', `${btn.offsetWidth}px`);
    wedge.classList.add('is-on');
    if (fire) wedge.classList.add('is-fire');
  }
  function wireHover(root) {
    if (root._o.theme !== 'overdrive') return;
    root.addEventListener('pointerover', (e) => {
      const btn = e.target.closest('.lm-item');
      const wedge = root.querySelector('.lm-wedge');
      if (btn && wedge && !wedge.classList.contains('is-fire')) moveWedge(root, btn, false);
    });
    root.addEventListener('pointerleave', () => { const w = root.querySelector('.lm-wedge'); if (w && !w.classList.contains('is-fire')) w.classList.remove('is-on'); });
  }

  /* ---------- Live controller ---------- */
  class LiveMenu {
    constructor(host, get, hooks) { this.host = host; this.get = get; this.hooks = hooks; this.el = null; this.st = null; this.timers = []; }
    get isOpen() { return Boolean(this.st); }
    clear() { this.timers.forEach(clearTimeout); this.timers = []; }
    later(fn, ms) { const id = setTimeout(fn, ms); this.timers.push(id); return id; }
    opts(extra = {}) { const s = this.get(); return { ...s, last: this.lastKey ?? s.last, path: this.st.path, help: this.showing() ? 'on' : 'off', feedback: this.st.feedback, report: this.st.report, firing: this.st.firing, ...extra }; }
    showing() { const s = this.get(); return !this.st.report && (s.helpMode === 'always' || (s.helpMode !== 'never' && this.st.helpShown)); }
    ms(name) { const s = this.get(); if (s.motion === 'off') return 0; const v = s.motion === 'calm' ? CALM[name] : MOTION[s.theme][name]; return (v || 0) * s.slow; }
    revealMs() { const s = this.get(); const m = MOTION[s.theme]; return s.motion === 'lively' ? (m.staggerMax + m.keyIn + 40) * s.slow : 200 * s.slow; }
    pulse(el, cls, ms) { el.classList.remove(cls); void el.offsetWidth; el.classList.add(cls); this.later(() => el.classList.remove(cls), ms); }

    open() {
      if (this.st) { this.replayOpen(); return; }
      this.clear();
      this.st = { path: [], helpShown: false, feedback: null, report: null, firing: null };
      this.mount(this.opts(), ['is-opening', ...(this.showing() ? ['is-revealing'] : [])]);
      this.armHelp();
      this.hooks.onState?.('open');
    }
    replayOpen() { this.close('replay'); this.later(() => this.open(), 30); }
    armHelp() {
      const s = this.get();
      if (s.helpMode !== 'delayed' || this.st.helpShown) return;
      clearTimeout(this.helpTimer);
      this.helpTimer = setTimeout(() => this.reveal(), s.helpDelay);
      this.timers.push(this.helpTimer);
    }
    reveal() {
      if (!this.st || this.st.helpShown) return;
      this.st.helpShown = true;
      if (!this.showing()) return;
      if (this.st.feedback) { this.st.feedback = null; this.swap({ vis: `${this.el._g.vis}px`, visw: `${this.el._g.visw}px` }, ['is-revealing']); this.later(() => this.el?.classList.remove('is-revealing'), this.revealMs()); this.hooks.onState?.('help'); return; }
      const el = this.el;
      el.dataset.help = 'on';
      el.style.setProperty('--lm-vis', `${el._g.vis}px`);
      el.style.setProperty('--lm-visw', `${el._g.visw}px`);
      this.pulse(el, 'is-revealing', this.revealMs());
      this.hooks.onState?.('help');
    }
    wire(el) { el.addEventListener('click', (e) => { const b = e.target.closest('[data-key]'); if (b && el.contains(b)) { e.stopPropagation(); this.press(b.dataset.key); } }); }
    mount(o, classes = []) {
      const el = build(o);
      el.classList.add(...classes);
      this.hooks.place(el);
      this.el?.remove();
      this.host.append(el);
      this.el = el; this.wire(el);
      if (classes.includes('is-opening')) this.later(() => el.classList.remove('is-opening'), this.ms('open') + 20);
      if (classes.includes('is-revealing')) this.later(() => el.classList.remove('is-revealing'), this.revealMs());
      return el;
    }
    /* Replace the menu in place; the surface glides from its old height. */
    swap(to, classes = [], extra = {}) {
      const old = this.el;
      const el = build(this.opts(extra));
      el.classList.add(...classes);
      this.hooks.place(el);
      const built = { vis: el.style.getPropertyValue('--lm-vis'), visw: el.style.getPropertyValue('--lm-visw') };
      el.style.setProperty('--lm-vis', old.style.getPropertyValue('--lm-vis'));
      el.style.setProperty('--lm-visw', old.style.getPropertyValue('--lm-visw'));
      old.replaceWith(el);
      this.el = el; this.wire(el);
      void el.offsetWidth;
      el.style.setProperty('--lm-vis', to?.vis || built.vis);
      el.style.setProperty('--lm-visw', to?.visw || built.visw);
      return el;
    }

    press(key) {
      if (!this.st) return;
      const s = this.get();
      if (this.st.report) { if (key === 'Escape' || key === 'Backspace') this.close('cancel'); return; }
      if (this.st.firing) return;
      const { level } = levelAt(s.items, this.st.path);
      if (key === 'Escape') { this.close('cancel'); return; }
      if (key === '?') { this.reveal(); return; }
      if (key === 'Backspace') { if (!this.st.path.length) { this.close('cancel'); return; } this.go(this.st.path.slice(0, -1), -1); return; }
      const item = level.find((i) => i.key === key);
      if (!item) { this.nothing(key); return; }
      if (item.items) { this.go([...this.st.path, item.key], 1); return; }
      this.fire(item);
    }
    go(path, dir) {
      const s = this.get();
      const from = this.st.path;
      this.st.path = path; this.st.feedback = null;
      this.armHelp();
      const ghost = this.el.querySelector('.lm-body').cloneNode(true);
      const g = geometry({ name: 'Leader', ...s, path });
      const el = this.swap({ vis: `${this.showing() ? g.vis : g.wait}px`, visw: `${this.showing() ? g.visw : g.waitw}px` }, [], { crumbIn: true });
      el.dataset.dir = String(dir);
      el.style.setProperty('--dir', String(dir));
      if (s.motion !== 'off' && this.showing()) {
        ghost.classList.add('lm-level-out');
        ghost.querySelectorAll('.lm-wedge').forEach((w) => w.remove());
        el.querySelector('.lm-in').append(ghost);
        const body = el.querySelector('.lm-body');
        body.classList.add('lm-level-in');
        this.later(() => { ghost.remove(); body.classList.remove('lm-level-in'); }, this.ms('level') + 30);
      }
      if (dir < 0) {
        const back = el.querySelector(`.lm-item[data-key="${CSS.escape(from[from.length - 1])}"]`);
        if (back && s.motion !== 'off') this.later(() => back.classList.add('is-from'), this.ms('level') * 0.6);
      }
      this.hooks.onState?.(dir > 0 ? 'enter' : 'back');
    }
    nothing(key) {
      const s = this.get();
      this.st.feedback = { text: `Nothing on ${keyText(key, s.platform)}`, fresh: true };
      const keep = this.el.classList.contains('is-opening') ? ['is-opening'] : [];
      this.swap(null, keep);
      this.st.feedback.fresh = false;
      if (s.motion === 'lively') this.pulse(this.el, 'is-shaking', this.ms('shake') + 20);
      this.hooks.onState?.('nothing');
    }
    fire(item) {
      const s = this.get();
      this.st.firing = item.key;
      this.st.feedback = null;
      this.el.querySelector('.lm-say')?.remove();
      const note = this.el.querySelector('.lm-name.is-note');
      if (note) { note.classList.remove('is-note', 'is-new'); note.textContent = s.name || 'Leader'; }
      this.lastKey = item.key;
      this.handoff = ['launch', 'switch', 'back', 'rearrange', 'reapply'].includes(item.kind);
      const btn = this.el.querySelector(`.lm-item[data-key="${CSS.escape(item.key)}"]`);
      const rect = btn ? btn.getBoundingClientRect() : null;
      btn?.classList.add('is-fire');
      if (s.theme === 'overdrive') moveWedge(this.el, btn, true);
      this.hooks.onRun?.(item, rect, this.el);
      const flash = s.motion === 'lively' ? this.ms('press') + this.ms('flash') : 0;
      if (item.fails) {
        this.later(() => {
          this.st.firing = null; this.st.report = item.fails;
          const el = this.swap(null);
          el.style.setProperty('--lm-vis', `${reportVis({ ...s, report: item.fails }, el._g)}px`);
          el.style.setProperty('--lm-visw', `${el._g.W}px`);
          this.hooks.onState?.('report');
        }, flash + (s.motion === 'off' ? 0 : 160 * s.slow));
        return;
      }
      this.later(() => this.close('run'), flash);
      this.hooks.onState?.('fire');
    }
    close(reason) {
      if (!this.st) return;
      const el = this.el;
      this.clear();
      this.st = null; this.el = null;
      const ms = reason === 'replay' ? 0 : this.ms('close');
      if (!ms) el.remove();
      else {
        el.classList.remove('is-opening', 'is-revealing');
        el.classList.add('is-closing');
        if (reason === 'run' && this.handoff) el.classList.add('is-handoff');
        setTimeout(() => el.remove(), ms + 20);
      }
      this.handoff = false;
      this.hooks.onState?.(reason === 'run' ? 'ran' : 'closed');
    }
    rerender() {
      if (!this.st) return;
      const el = this.swap(null);
      el.style.setProperty('--lm-vis', `${this.st.report ? reportVis({ ...this.get(), report: this.st.report }, el._g) : this.showing() ? el._g.vis : el._g.wait}px`);
      el.style.setProperty('--lm-visw', `${this.st.report ? el._g.W : this.showing() ? el._g.visw : el._g.waitw}px`);
    }
  }

  window.LMB = { resetMeasures, build, LiveMenu, geometry, paletteVars, motionVars, rgbTriplet, levelAt, palette };
})();
