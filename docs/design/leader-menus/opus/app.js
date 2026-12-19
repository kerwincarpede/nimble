/* Page assembly: navigation, the layout matrix, the motion section and one
   section per theme with its live desktop, state sheet, Bench run and spec. */
(function () {
  'use strict';
  const { THEMES, LAYOUTS, MOTION, CALM, BENCH, MENUS, KIND_NAMES, keyText } = window.LM;
  const { build, LiveMenu, geometry, paletteVars } = window.LMB;
  const { BenchRun, frozen, sizeRim } = window.LMBench;
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const h = (html) => { const t = document.createElement('template'); t.innerHTML = html.trim(); return t.content.firstElementChild; };
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  const LAYOUT_LABEL = Object.fromEntries(LAYOUTS.map((l) => [l.id, l.label]));

  /* ---------- Global settings ---------- */
  const G = { motion: 'lively', slow: 1, platform: /Win|Linux/.test(navigator.platform) ? 'pc' : 'mac' };
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const eff = () => (G.motion === 'lively' && reduced.matches ? 'calm' : G.motion);
  const listeners = new Set();
  const onGlobal = (fn) => listeners.add(fn);
  const emit = () => listeners.forEach((fn) => fn());

  const ICON = {
    app: '<svg viewBox="0 0 16 16"><rect x="2" y="3" width="12" height="10" rx="2"/><path d="M2 6h12"/></svg>',
    cpu: '<svg viewBox="0 0 16 16"><rect x="4.5" y="4.5" width="7" height="7" rx="1.5"/><path d="M6.5 2.5v2M9.5 2.5v2M6.5 11.5v2M9.5 11.5v2M2.5 6.5h2M2.5 9.5h2M11.5 6.5h2M11.5 9.5h2"/></svg>',
    mem: '<svg viewBox="0 0 16 16"><rect x="2" y="5" width="12" height="6" rx="1.5"/><path d="M5 7v2M8 7v2M11 7v2"/></svg>',
    bat: '<svg viewBox="0 0 16 16"><rect x="2" y="5" width="10.5" height="6" rx="1.8"/><path d="M14 7v2M4 7v2M6.2 7v2M8.4 7v2"/></svg>',
    vol: '<svg viewBox="0 0 16 16"><path d="M3 6.5h2L8 4v8L5 9.5H3z"/><path d="M10.5 6a2.8 2.8 0 0 1 0 4"/></svg>',
    replay: '<svg viewBox="0 0 16 16"><path d="M3 8a5 5 0 1 0 1.5-3.5M3 2.5v2.8h2.8"/></svg>',
    cursor: '<svg viewBox="0 0 14 20"><path d="M1 1v15.5l4-3.8 2.7 6 2.6-1.2-2.7-5.8H13z" fill="#fff" stroke="#000" stroke-width="1.2" stroke-linejoin="round"/></svg>',
  };

  /* ---------- Bar ---------- */
  function barHtml(display) {
    const ws = (keys) => `<span class="ws">${keys.map((k) => `<b class="${k === 2 ? 'cur' : k === 1 || k === 4 ? 'occ' : ''}"><span>${k}</span></b>`).join('')}</span>`;
    const centre = display === 'notch'
      ? `<div class="bar-centre"><span class="bar-cap">${ws([1, 2, 3])}</span><span class="cam"></span><span class="bar-cap">${ws([4, 5])}</span></div>`
      : `<div class="bar-centre"><span class="bar-cap">${ws([1, 2, 3, 4, 5])}</span></div>`;
    return `<div class="bar" aria-hidden="true">
      <div class="bar-zone"><span class="bar-cap app"><span class="bi">${ICON.app}<span class="v">Ghostty</span></span></span><span class="bar-cap opt"><span class="bi i-cpu">${ICON.cpu}<span class="v">23%</span></span><span class="bi i-mem opt2">${ICON.mem}<span class="v">68%</span></span></span></div>
      ${centre}
      <div class="bar-zone"><span class="bar-cap opt"><span class="bi i-bat">${ICON.bat}<span class="v">86%</span></span><span class="bi i-vol opt2">${ICON.vol}<span class="v">45%</span></span></span><span class="bar-cap hi"><span class="bi clock"><span class="v"><span class="u date opt">Mon 14 Dec&nbsp;</span>10:42</span></span></span></div>
    </div>`;
  }
  function deskVars(el, theme, st) {
    const t = THEMES.find((x) => x.id === theme);
    const vars = { ...paletteVars(theme, st.palette, st.scheme), '--lm-font': t.font, '--lm-mono': t.mono, '--lm-blur': `${t.blur}px` };
    for (const [k, v] of Object.entries(vars)) el.style.setProperty(k, v);
    return vars;
  }

  /* ---------- Fit: zoom a menu to its box ---------- */
  function fit(stage, el, pad = 28, maxZ = 1) {
    const g = el._g; const w = stage.clientWidth - pad;
    const z = Math.min(maxZ, w / g.W);
    el.style.zoom = String(Math.max(0.2, z));
    return z;
  }
  const fitters = new Set();
  const ro = new ResizeObserver(() => fitters.forEach((f) => f()));
  ro.observe(document.documentElement);

  /* ---------- Lightbox ---------- */
  const lb = h(`<dialog class="lb" aria-label="Menu at full size"><button class="btn lb-close" type="button">Close</button><div class="lb-in"><div class="lb-stage"></div></div><div class="lb-cap"></div></dialog>`);
  document.body.append(lb);
  $('.lb-close', lb).addEventListener('click', () => lb.close());
  lb.addEventListener('click', (e) => { if (e.target === lb || e.target.classList.contains('lb-in')) lb.close(); });
  function openLightbox(opts, caption, wall) {
    const stage = $('.lb-stage', lb); stage.innerHTML = ''; stage.style.background = wall;
    const el = build({ ...opts, static: true, motion: 'off' });
    stage.append(el);
    $('.lb-cap', lb).textContent = caption;
    lb.showModal();
    const z = Math.min(1, (innerWidth - 100) / el._g.W, (innerHeight - 120) / el._g.H);
    el.style.zoom = String(z);
  }

  /* ---------- Wallpaper as a background string for cards ---------- */
  const wallCache = new Map();
  function wallFor(theme, scheme, palette) {
    const key = `${theme}|${scheme}|${palette}`;
    if (wallCache.has(key)) return wallCache.get(key);
    const probe = h(`<div class="desk" data-theme="${theme}" data-scheme="${scheme}" style="position:absolute;left:-9999px;width:400px;height:300px"><div class="desk-wall"></div></div>`);
    for (const [k, v] of Object.entries(paletteVars(theme, palette, scheme))) probe.style.setProperty(k, v);
    document.body.append(probe);
    const bg = getComputedStyle($('.desk-wall', probe)).backgroundImage;
    const col = getComputedStyle($('.desk-wall', probe)).backgroundColor;
    probe.remove();
    const v = `${bg !== 'none' ? bg : ''}${bg !== 'none' && col ? ', ' : ''}${col}`;
    wallCache.set(key, v);
    return v;
  }

  /* ---------- Cards ---------- */
  function card(opts, title, note, cls = '') {
    const fig = h(`<figure class="card ${cls}"><div class="card-stage wall"></div><figcaption><b>${title}</b>${note ? esc(note) : ''}</figcaption></figure>`);
    const stage = $('.card-stage', fig);
    const scheme = opts.scheme || 'dark';
    let el = null;
    const draw = () => {
      stage.style.setProperty('--card-wall', wallFor(opts.theme, scheme, opts.palette || 'Original'));
      const room = stage.clientWidth - 28;
      /* On a phone a Strip shows at full size in a well that scrolls sideways. */
      stage.classList.toggle('well', opts.layout === 'strip' && room > 0 && room < 560);
      el = build({ platform: G.platform, last: opts.theme === 'capsule' ? 't' : undefined, ...opts, static: true, motion: 'off' });
      stage.innerHTML = ''; stage.append(el);
      refit();
    };
    const refit = () => {
      if (!el || !stage.clientWidth) return;
      let z = 1;
      if (stage.classList.contains('well')) el.style.zoom = '1'; else z = fit(stage, el);
      const vis = parseFloat(el.style.getPropertyValue('--lm-vis')) || el._g.H;
      stage.style.minHeight = `${Math.ceil(vis * z) + 28}px`;
      el.style.marginBottom = `${-Math.max(0, el._g.H - vis)}px`;
    };
    fig._draw = draw;
    fig.addEventListener('click', () => openLightbox({ platform: G.platform, ...opts }, `${title}${note ? ` · ${note}` : ''}`, wallFor(opts.theme, scheme, opts.palette || 'Original')));
    lazy(fig, () => { draw(); fitters.add(refit); });
    return fig;
  }
  const io = new IntersectionObserver((entries) => entries.forEach((e) => { if (e.isIntersecting) { io.unobserve(e.target); e.target._lazy?.(); } }), { rootMargin: '600px 0px' });
  function lazy(node, fn) { node._lazy = fn; io.observe(node); }
  onGlobal(() => $$('.card').forEach((c) => { if (c._draw && c.querySelector('.lm')) c._draw(); }));

  /* ---------- Top bar ---------- */
  function seg(options, value, onPick, label) {
    const el = h(`<div class="seg" role="group" aria-label="${esc(label)}"></div>`);
    for (const [v, text] of options) {
      const b = h(`<button type="button" aria-pressed="${v === value}">${esc(text)}</button>`);
      b.addEventListener('click', () => { $$('button', el).forEach((x) => x.setAttribute('aria-pressed', 'false')); b.setAttribute('aria-pressed', 'true'); onPick(v); });
      el.append(b);
    }
    el.set = (v) => $$('button', el).forEach((x, i) => x.setAttribute('aria-pressed', String(options[i][0] === v)));
    return el;
  }
  function topBar() {
    const top = $('.top-in');
    const nav = $('.nav', top);
    for (const t of THEMES) {
      const p = window.PALETTES[t.id].Original.dark;
      nav.append(h(`<a href="#opus-${t.id}"><span class="sw" style="background:${p.accent}"></span>${esc(t.name)}</a>`));
    }
    nav.append(h('<a href="#opus-coverage">Coverage</a>'));
    const globals = $('.globals', top);
    globals.append(seg([['lively', 'Lively'], ['calm', 'Calm'], ['off', 'Off']], G.motion, (v) => { G.motion = v; emit(); }, 'Motion'));
    const slow = h('<button type="button" class="btn small" aria-pressed="false" title="Play every animation four times slower">0.25×</button>');
    slow.addEventListener('click', () => { G.slow = G.slow === 1 ? 4 : 1; slow.setAttribute('aria-pressed', String(G.slow === 4)); emit(); });
    globals.append(slow);
    globals.append(seg([['mac', 'macOS'], ['pc', 'Win/Linux']], G.platform, (v) => { G.platform = v; emit(); }, 'Key text'));
    const links = $$('a', nav);
    const spy = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) links.forEach((a) => a.setAttribute('aria-current', String(a.getAttribute('href') === `#${e.target.id}`))); }), { rootMargin: '-40% 0px -55% 0px' });
    $$('section[id], .theme[id]').forEach((s) => spy.observe(s));
  }

  /* ---------- Matrix ---------- */
  function matrix() {
    const m = $('#matrix');
    m.append(h('<div class="mh"></div>'));
    for (const l of LAYOUTS) m.append(h(`<div class="mh">${l.label}</div>`));
    for (const t of THEMES) {
      m.append(h(`<div class="mt"><b>${esc(t.name)}</b><span>${esc(t.material)}</span></div>`));
      for (const l of LAYOUTS) {
        const c = card({ theme: t.id, layout: l.id, items: MENUS.typical, help: 'on' }, `${t.name} · ${l.label}${t.signature === l.id ? '<span class="sig">THEME’S OWN</span>' : ''}`, '', t.signature === l.id ? 'is-sig' : '');
        c.querySelector('figcaption').style.display = 'none';
        c.setAttribute('aria-label', `${t.name}, ${l.label}`);
        m.append(c);
      }
    }
  }

  /* ---------- Motion timelines ---------- */
  function timelines() {
    const box = $('#tl-themes');
    const scale = 400;
    const pct = (v) => `${(v / scale) * 100}%`;
    for (const t of THEMES) {
      const m = MOTION[t.id];
      const last = m.staggerMax + m.keyIn;
      const rows = [
        ['Open', 0, m.open, ''],
        ['Keys arrive', 0, Math.max(last, 1), 'alt', m.stagger ? `${m.stagger} ms apart, last by ${last} ms` : 'with the wipe'],
        ['Submenu', 0, m.level, ''],
        ['Press + flash', 0, m.press + m.flash, 'alt'],
        ['Close', m.press + m.flash, m.press + m.flash + m.close, 'ink'],
      ];
      const wrap = h(`<div class="panel"><h3>${esc(t.name)}</h3><p class="small muted" style="margin-bottom:12px">${esc(m.from)}.</p><div class="tl"></div></div>`);
      const tl = $('.tl', wrap);
      for (const [label, a, b, cls, title] of rows) {
        tl.append(h(`<div class="tl-row"><span>${label}</span><div class="tl-track" title="${esc(title || `${b - a} ms`)}"><i class="tl-bar ${cls}" style="left:${pct(a)};width:${pct(b - a)}"></i></div></div>`));
      }
      tl.append(h(`<div class="tl-scale"><span></span><div><span>0</span><span>100</span><span>200</span><span>300</span><span>400 ms</span></div></div>`));
      box.append(wrap);
    }
    const hand = $('#tl-hand');
    const rows = [['Key sinks', 0, 60, ''], ['Fire flash', 60, 140, 'alt'], ['Run sent', 0, 6, 'ink'], ['Menu leaves to the bar', 140, 245, 'ink'], ['Card grows from the notch', 140, 500, ''], ['Plate flies to the notch', 140, 440, 'alt'], ['Card text fades in', 270, 500, '']];
    for (const [label, a, b, cls] of rows) hand.append(h(`<div class="tl-row"><span>${label}</span><div class="tl-track"><i class="tl-bar ${cls}" style="left:${(a / 500) * 100}%;width:${Math.max(1, ((b - a) / 500) * 100)}%"></i></div></div>`));
    hand.append(h(`<div class="tl-scale"><span></span><div><span>0</span><span>125</span><span>250</span><span>375</span><span>500 ms</span></div></div>`));
  }

  /* ---------- Theme sections ---------- */
  function themeSection(t) {
    const P = window.PALETTES[t.id];
    const st = { layout: 'theme', place: 'top', see: t.see, round: t.round, scheme: 'dark', palette: 'Original', helpMode: 'delayed', size: 'typical', display: 'notch', pointer: { x: 0.62, y: 0.5 } };
    const pal = P.Original.dark;
    const sec = h(`<section class="theme" id="opus-${t.id}" aria-labelledby="h-${t.id}">
      <div class="wrap">
        <div class="theme-head">
          <div>
            <p class="eyebrow">${esc(t.material)}</p>
            <h2 id="h-${t.id}">${esc(t.name)}</h2>
            <p class="line">${esc(t.line)}</p>
            <div class="theme-tags"><span class="tag">Theme’s own layout <b>${LAYOUT_LABEL[t.signature]}</b></span><span class="tag">Roundness <b>${t.round}</b></span><span class="tag">See-through <b>${t.see}</b></span><span class="tag">Blur <b>${t.blur} px</b></span></div>
          </div>
          <div class="swatches" aria-label="Palette">${['panel', 'segment', 'ink', 'accent', 'accent2', 'warn'].map((k) => `<i title="${k}" style="background:${pal[k] || pal.accent}"></i>`).join('')}</div>
        </div>
        <nav class="subnav" aria-label="${esc(t.name)} sections"><a href="#opus-${t.id}-live">Live desktop</a><a href="#opus-${t.id}-states">State sheet</a><a href="#opus-${t.id}-bench">Bench run</a><a href="#opus-${t.id}-spec">Spec</a></nav>

        <div class="block live" id="opus-${t.id}-live">
          <div class="block-head"><h3>Live desktop</h3><p>Click the desktop, then press <kbd class="k">Space</kbd> as the leader. Type item keys, <kbd class="k">?</kbd>, <kbd class="k">⌫</kbd> and <kbd class="k">Esc</kbd>; <kbd class="k">W</kbd> launches a Bench and hands off to the notch, <kbd class="k">D</kbd> <kbd class="k">X</kbd> fails. On a phone, tap the keys below.</p></div>
          <div class="desk" tabindex="0" aria-label="${esc(t.name)} desktop. Press Space to open the leader menu."></div>
          <div class="live-ctl">
            <div class="keys-row" data-keys></div>
            <div class="replays" data-replays><span class="ctl-label" style="width:100%;margin:0">Replay</span></div>
            <p class="status-line" data-status aria-live="polite"></p>
            <div class="ctl-row" data-ctl></div>
          </div>
        </div>

        <div class="block" id="opus-${t.id}-states">
          <div class="block-head"><h3>State sheet</h3><p>Every state, in the theme’s own layout unless named. Tap any card to see it at full size.</p></div>
          <div class="sheet" data-sheet></div>
          <div class="sheet" data-sizes style="margin-top:12px"></div>
          <div class="sheet" data-settings style="margin-top:12px"></div>
        </div>

        <div class="block" id="opus-${t.id}-bench">
          <div class="block-head"><h3>Bench run</h3><p>Run each outcome. Point at the card to keep it open; a problem shows <b>Details</b>. Timings are benchProgress.ts’s, kept.</p></div>
          <div class="desk bench-stage" data-bstage></div>
          <div class="live-ctl" style="margin-top:12px"><div class="bench-ctl" data-bctl></div><p class="status-line" data-bstatus aria-live="polite"></p></div>
          <div class="bench-strip" data-bstrip></div>
        </div>

        <div class="block" id="opus-${t.id}-spec">
          <div class="block-head"><h3>Spec</h3><p>Every token and timing on this page comes from these tables, so the spec is what the prototype does.</p></div>
          <div class="spec" data-spec></div>
        </div>
      </div>
    </section>`);
    $('#themes').append(sec);

    /* ---- Live desktop ---- */
    const desk = $('.desk', sec);
    /* Below 560 pt a Strip can't hold its labels, so Match theme falls back to the List. */
    const narrow = () => desk.clientWidth < 560;
    const layout = () => (st.layout === 'theme' ? (narrow() ? 'list' : t.signature) : st.layout);
    const items = () => MENUS[st.size];
    const menuOpts = () => ({ theme: t.id, layout: layout(), items: items(), scheme: st.scheme, palette: st.palette, see: st.see, round: st.round, helpMode: st.helpMode, helpDelay: 2000, platform: G.platform, motion: eff(), slow: G.slow, last: 't', ...(narrow() ? { maxW: desk.clientWidth - 24 } : {}) });
    function drawDesk() {
      desk.innerHTML = `<div class="desk-wall"></div><div class="desk-win w1"><i></i><i></i><i></i><i></i><i></i><i></i></div><div class="desk-win w2"><i></i><i></i><i></i><i></i></div>${barHtml(st.display)}<div class="desk-layer desk-menu-layer"></div><div class="desk-layer desk-bench-layer"></div><div class="desk-pointer">${ICON.cursor}</div><p class="desk-hint">Click here, then press <kbd>Space</kbd></p>`;
      Object.assign(desk.dataset, { theme: t.id, scheme: st.scheme, display: st.display, place: st.place });
      deskVars(desk, t.id, st);
      movePointer();
    }
    function movePointer() { const p = $('.desk-pointer', desk); if (p) { p.style.left = `${st.pointer.x * 100}%`; p.style.top = `${st.pointer.y * 100}%`; } }
    drawDesk();
    const status = $('[data-status]', sec);
    const say = (text) => { status.innerHTML = text; };
    const place = (el) => {
      const g = el._g; const dw = desk.clientWidth; const dh = desk.clientHeight;
      const barH = 30; const top0 = barH + 10;
      const availW = dw - 24; const availH = dh - top0 - 12;
      const z = Math.min(1, availW / g.W, availH / g.H);
      el.style.zoom = String(z);
      const w = g.W * z; const hh = g.H * z;
      const p = st.place;
      let x; let y; let dx = 0; let dy = 0; let ox = '50%'; let oy = '50%';
      if (p === 'pointer') {
        const px = st.pointer.x * dw; const py = st.pointer.y * dh;
        x = Math.min(Math.max(12, px - w / 2), dw - 12 - w); y = Math.min(Math.max(top0, py - Math.min(hh / 2, 60)), dh - 12 - hh);
        ox = `${(px - x) / z}px`; oy = `${(py - y) / z}px`;
      } else {
        const col = /Left|left/.test(p) ? 'l' : /Right|right/.test(p) ? 'r' : 'c';
        const row = /^top/.test(p) ? 't' : /^bottom/.test(p) ? 'b' : 'm';
        x = col === 'l' ? 12 : col === 'r' ? dw - 12 - w : (dw - w) / 2;
        y = row === 't' ? top0 : row === 'b' ? dh - 12 - hh : top0 + (availH - hh) / 2;
        dy = row === 't' ? -1 : row === 'b' ? 1 : 0; dx = row === 'm' ? (col === 'l' ? -1 : col === 'r' ? 1 : 0) : 0;
        if (row === 'm' && col === 'c') dy = -0.5;
        ox = col === 'l' ? '0%' : col === 'r' ? '100%' : '50%';
        el.dataset.anchor = col === 'l' ? 'start' : col === 'r' ? 'end' : 'centre'; oy = row === 't' ? '0%' : row === 'b' ? '100%' : '50%';
      }
      el.style.position = 'absolute'; el.style.left = `${x / z}px`; el.style.top = `${y / z}px`;
      el.style.setProperty('--dx', String(dx)); el.style.setProperty('--dy', String(dy)); el.style.setProperty('--origin', `${ox} ${oy}`);
    };
    /* Under a notch the card is the camera's black, so it takes the dark palette in both appearances. */
    const benchOpts = (display = st.display) => {
      const scheme = display === 'notch' ? 'dark' : st.scheme;
      return { theme: t.id, scheme, display: display === 'notch' ? 'notch' : 'float', motion: eff(), slow: G.slow, vars: { ...paletteVars(t.id, st.palette, scheme), '--lm-font': t.font, '--lm-mono': t.mono, '--lm-blur': `${t.blur}px`, '--bar-h': '30px' } };
    };
    const deskBench = new BenchRun(null, benchOpts, { onState: (s) => { if (['ok', 'warn', 'bad'].includes(s)) say(`Bench run: <b>${s === 'ok' ? 'ready' : s === 'bad' ? 'failed' : 'warning'}</b>, folds back after its dwell.`); } });
    const live = new LiveMenu($('.desk-menu-layer', desk), () => ({ ...menuOpts(), items: items() }), {
      place,
      onState: (s) => {
        if (s === 'open') desk.dataset.menu = '';
        if (s === 'closed' || s === 'ran') delete desk.dataset.menu;
        const text = { open: st.helpMode === 'delayed' ? 'Waiting: help shows after 2 s, or press <b>?</b>.' : 'Menu open.', help: 'Help showing.', enter: 'Submenu: <b>⌫</b> goes back.', back: 'Back: the key you came from glows once.', nothing: 'No key there: a quiet nudge, the note in the foot.', report: 'Report: the failure stays until <b>Esc</b>.', fire: 'Fired: the key sinks, flashes, and the menu closes as it runs.', closed: 'Closed.', ran: 'Ran.' }[s];
        if (text) say(text);
      },
      onRun: (item, rect) => {
        if (['launch', 'switch', 'back', 'rearrange', 'reapply'].includes(item.kind) && rect) {
          deskBench.stage = $('.desk-bench-layer', desk);
          const kind = item.kind === 'launch' ? 'clean' : item.kind === 'switch' || item.kind === 'back' ? 'switch' : 'rearrange';
          deskBench.run(kind, { rect, bench: item.kind === 'launch' ? 'Writing' : item.kind === 'switch' ? 'Focus' : 'Writing' });
          say('Hand-off: the Bench’s plate leaves the key for the notch as the card grows to meet it.');
        }
      },
    });
    function rebuildLive() { if (live.isOpen) live.rerender(); }
    desk.addEventListener('keydown', (e) => {
      if (e.metaKey || e.ctrlKey) return;
      let key = e.key;
      if (/^Numpad/.test(e.code) && e.code !== 'NumpadEnter') key = e.code;
      if (key === ' ') key = 'Space';
      if (!live.isOpen) {
        if (key === 'Space' || e.code === 'AltRight') { e.preventDefault(); live.open(); }
        return;
      }
      if (['Shift', 'Alt', 'Control', 'Meta', 'CapsLock'].includes(key)) return;
      e.preventDefault();
      live.press(key);
    });
    desk.addEventListener('pointerdown', (e) => {
      if (e.target.closest('.lm, .bn')) return;
      const r = desk.getBoundingClientRect();
      st.pointer = { x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height };
      movePointer();
      if (live.isOpen) live.close('cancel');
      else if (st.place === 'pointer' && e.pointerType !== 'mouse') live.open();
    });

    /* Keys pad: on a phone there is no keyboard. */
    const pad = $('[data-keys]', sec);
    const leaderBtn = h('<button type="button" class="btn primary">Leader <kbd class="k" style="background:transparent;color:inherit;border-color:currentColor">Space</kbd></button>');
    leaderBtn.addEventListener('click', () => { if (live.isOpen) live.press('Escape'); else live.open(); desk.focus({ preventScroll: true }); });
    pad.append(leaderBtn);
    for (const [k, label] of [['?', '?'], ['Backspace', '⌫'], ['Escape', 'Esc'], ['d', 'D'], ['w', 'W'], ['t', 'T'], ['q', 'Q']]) {
      const b = h(`<button type="button" class="btn small" title="${k === 'q' ? 'A key with nothing on it' : ''}"><kbd class="k">${esc(label)}</kbd></button>`);
      b.addEventListener('click', () => { if (!live.isOpen) live.open(); else live.press(k); desk.focus({ preventScroll: true }); });
      pad.append(b);
    }

    /* Replays: each animation, on demand. */
    const replays = $('[data-replays]', sec);
    const step = (ms) => new Promise((r) => setTimeout(r, ms * (G.slow === 4 ? 2.5 : 1)));
    const fresh = async (help = true) => { if (live.isOpen) live.close('replay'); await step(40); live.open(); if (help) { await step(Math.max(260, MOTION[t.id].open * G.slow + 60)); live.reveal(); } };
    const scripts = [
      ['Open', async () => { if (live.isOpen) live.close('replay'); await step(40); live.open(); }],
      ['Help reveal', async () => { await fresh(false); await step(600); live.reveal(); }],
      ['Submenu in', async () => { await fresh(); await step(500); live.press('d'); }],
      ['Back out', async () => { await fresh(); await step(450); live.press('d'); await step(700); live.press('Backspace'); }],
      ['Press and close', async () => { await fresh(); await step(500); live.press('t'); }],
      ['No key', async () => { await fresh(); await step(450); live.press('q'); }],
      ['Report', async () => { await fresh(); await step(450); live.press('d'); await step(600); live.press('x'); }],
      ['Hand-off to Bench', async () => { await fresh(); await step(500); live.press('w'); }],
    ];
    for (const [label, fn] of scripts) {
      const b = h(`<button type="button" class="btn small">${ICON.replay}${label}</button>`);
      b.addEventListener('click', () => { fn(); });
      replays.append(b);
    }

    /* Controls */
    const ctl = $('[data-ctl]', sec);
    const field = (label, node) => { const w = h(`<div class="ctl"><span class="ctl-label">${label}</span></div>`); w.append(node); ctl.append(w); return node; };
    field('Style', seg([['theme', `Match theme (${LAYOUT_LABEL[t.signature]})`], ...LAYOUTS.map((l) => [l.id, l.label])], 'theme', (v) => { st.layout = v; if (live.isOpen) { live.close('replay'); live.open(); } }, 'Style'));
    field('Menu', seg([['typical', '10 keys'], ['short', '3'], ['overflow', '34'], ['empty', 'Empty']], st.size, (v) => { st.size = v; if (live.isOpen) { live.close('replay'); live.open(); } }, 'Menu size'));
    field('Help', seg([['delayed', 'After 2 s'], ['always', 'Always'], ['never', 'Never']], st.helpMode, (v) => { st.helpMode = v; if (live.isOpen) { live.close('replay'); live.open(); } }, 'Help'));
    const places = h('<div class="place-wrap"><div class="places" role="group" aria-label="Place"></div></div>');
    const spots = [['topLeft', 'Top left'], ['top', 'Top'], ['topRight', 'Top right'], ['left', 'Left'], ['center', 'Centre'], ['right', 'Right'], ['bottomLeft', 'Bottom left'], ['bottom', 'Bottom'], ['bottomRight', 'Bottom right']];
    const pointerBtn = h('<button type="button" class="btn small" aria-pressed="false">Pointer</button>');
    const setPlace = (p) => { st.place = p; desk.dataset.place = p; $$('.places button', places).forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.p === p))); pointerBtn.setAttribute('aria-pressed', String(p === 'pointer')); if (live.isOpen) { live.close('replay'); live.open(); } };
    for (const [p, label] of spots) { const b = h(`<button type="button" data-p="${p}" aria-label="${label}" title="${label}" aria-pressed="${p === st.place}"></button>`); b.addEventListener('click', () => setPlace(p)); $('.places', places).append(b); }
    pointerBtn.addEventListener('click', () => setPlace('pointer'));
    places.append(pointerBtn);
    field('Place', places);
    const slider = (label, min, max, val, on) => { const w = h(`<label class="slider"><input type="range" min="${min}" max="${max}" value="${val}" aria-label="${label}"><output>${val}</output></label>`); const i = $('input', w); i.addEventListener('input', () => { $('output', w).textContent = i.value; on(Number(i.value)); }); return w; };
    field('See-through', slider('See-through', 0, 80, st.see, (v) => { st.see = v; rebuildLive(); }));
    field('Roundness', slider('Roundness', 0, 28, st.round, (v) => { st.round = v; rebuildLive(); }));
    field('Appearance', seg([['dark', 'Dark'], ['light', 'Light']], st.scheme, (v) => { st.scheme = v; drawDeskKeep(); }, 'Appearance'));
    const palSel = h('<select class="sel" aria-label="Palette"></select>');
    Object.keys(P).forEach((n) => palSel.append(h(`<option>${n}</option>`)));
    palSel.addEventListener('change', () => { st.palette = palSel.value; drawDeskKeep(); });
    field('Palette', palSel);
    field('Display', seg([['notch', 'MacBook'], ['float', 'External']], st.display, (v) => { st.display = v; drawDeskKeep(); }, 'Display'));
    field('Screen', (() => { const s = h('<select class="sel" aria-label="Screen"><option value="pointer">With the pointer</option><option value="main">Main display</option></select>'); s.addEventListener('change', () => say(s.value === 'main' ? 'Screen: the menu opens on the main display. This desktop is the only one, so it stays here.' : 'Screen: the menu opens on the display with the pointer.')); return s; })());
    function drawDeskKeep() {
      const wasOpen = live.isOpen;
      if (wasOpen) live.close('replay');
      drawDesk();
      live.host = $('.desk-menu-layer', desk);
      drawBench();
      if (wasOpen) live.open();
    }
    onGlobal(() => { if (live.isOpen) live.rerender(); });
    fitters.add(() => { if (live.isOpen && live.el) place(live.el); });

    /* ---- State sheet ---- */
    const sig = t.signature;
    const base = { theme: t.id, layout: sig, items: MENUS.typical, scheme: 'dark' };
    const sheet = $('[data-sheet]', sec);
    sheet.append(h(`<p class="sheet-label">States · ${LAYOUT_LABEL[sig]}</p>`));
    const S = [
      [{ help: 'off' }, 'Waiting for a key', 'The path and one line, until help shows.'],
      [{}, 'Help showing', 'A key and a label; Dev carries the submenu chevron.'],
      [{ platform: 'pc' }, 'Help, Windows and Linux', 'Key text follows the platform: Esc, not esc.'],
      [{ path: ['d', 'r'] }, 'Submenu', 'Leader › Dev › Repos, with ⌫ back.'],
      [{ firing: 'w' }, 'Firing', 'The pressed key, sunk and lit, as the menu hands off.'],
      [{ feedback: { text: 'Nothing on Q' } }, 'No key', 'A short note beside the path.'],
      [{ help: 'off', feedback: { text: 'Nothing on Q' } }, 'No key, before help', 'The note takes the waiting line’s place.'],
      [{ report: 'Couldn’t run Deploy docs: ./deploy.sh exited with code 126 (permission denied).', path: ['d'] }, 'Report', 'A failed action stays until Esc.'],
      [{ items: MENUS.empty }, 'Empty menu', 'Nothing in this menu yet.'],
    ];
    for (const [o, title, note] of S) sheet.append(card({ ...base, ...o }, title, note, sig === 'strip' ? 'wide' : ''));
    const other = sig === 'list' ? 'strip' : 'list';
    sheet.append(h(`<p class="sheet-label">The same states · ${LAYOUT_LABEL[other]}</p>`));
    for (const [o, title, note] of S.filter(([, title]) => title !== 'Help, Windows and Linux')) sheet.append(card({ ...base, layout: other, ...o }, title, note, other === 'strip' ? 'wide' : ''));

    const sizes = $('[data-sizes]', sec);
    sizes.append(h('<p class="sheet-label">Every layout at every size</p>'));
    const tierNote = { list: ['One column', 'One column', 'Flows into three columns of 12; no scrolling'], strip: ['One row', 'Two balanced rows', 'Balanced rows up to 920 pt wide'] };
    for (const l of LAYOUTS) {
      const notes = tierNote[l.id];
      const wide = l.id === 'strip' ? 'wide' : '';
      sizes.append(card({ ...base, layout: l.id, items: MENUS.empty }, `${l.label} · empty`, 'Nothing in this menu yet.', wide));
      sizes.append(card({ ...base, layout: l.id, items: MENUS.short }, `${l.label} · 3 keys`, notes[0], wide));
      sizes.append(card({ ...base, layout: l.id, items: MENUS.typical }, `${l.label} · 10 keys${sig === l.id ? '<span class="sig">THEME’S OWN</span>' : ''}`, notes[1], wide));
      sizes.append(card({ ...base, layout: l.id, items: MENUS.overflow }, `${l.label} · 34 keys`, notes[2], 'wide'));
    }

    const settings = $('[data-settings]', sec);
    settings.append(h('<p class="sheet-label">Appearance and settings</p>'));
    const variant = Object.keys(P)[1];
    const SS = [
      [{ scheme: 'light' }, 'Light', `${t.wallpapers.light} wallpaper`],
      [{ scheme: 'dark' }, 'Dark', `${t.wallpapers.dark} wallpaper`],
      [{ palette: variant }, `Palette: ${variant}`, 'A palettes.json variant recolours the menu'],
      [{ palette: variant, scheme: 'light' }, `Palette: ${variant}, light`, ''],
      [{ see: 0 }, 'See-through 0', 'Fully opaque'],
      [{ see: 80 }, 'See-through 80', 'Blur rises with it so keys stay legible'],
      [{ round: 0 }, 'Roundness 0', ''],
      [{ round: 28 }, 'Roundness 28', ''],
    ];
    for (const [o, title, note] of SS) settings.append(card({ ...base, ...o }, title, note, sig === 'strip' ? 'wide' : ''));

    /* ---- Bench run ---- */
    const bstage = $('[data-bstage]', sec);
    const bstatus = $('[data-bstatus]', sec);
    let benchDisplay = 'notch';
    function drawBench() {
      bstage.innerHTML = `<div class="desk-wall"></div>${barHtml(benchDisplay)}<div class="desk-layer desk-bench-layer"></div>`;
      Object.assign(bstage.dataset, { theme: t.id, scheme: st.scheme, display: benchDisplay });
      deskVars(bstage, t.id, st);
      runner.stage = $('.desk-bench-layer', bstage);
      drawStrip();
    }
    const bopts = () => benchOpts(benchDisplay);
    const runner = new BenchRun(null, bopts, {
      onState: (s) => { bstatus.innerHTML = { running: 'Running…', fast: 'Under 300 ms: no card, the notch flashes once.', ok: `Done: dwells ${BENCH.SUCCESS_DWELL_MS} ms, then folds back.`, warn: `Warning: dwells ${BENCH.ERROR_DWELL_MS} ms; point at it to keep it.`, bad: `Failed: dwells ${BENCH.ERROR_DWELL_MS} ms with Details.`, folded: 'Folded back into the notch.' }[s] || bstatus.innerHTML; },
      details: () => { const n = h('<div class="toast">Details open this run in Nimble’s Bench view.</div>'); bstage.append(n); setTimeout(() => n.remove(), 2700); },
    });
    const bctl = $('[data-bctl]', sec);
    bctl.append(seg([['notch', 'MacBook'], ['float', 'External']], benchDisplay, (v) => { benchDisplay = v; runner.stop(); drawBench(); }, 'Display'));
    for (const [k, label] of [['clean', 'Clean run'], ['fast', 'Fast (<300 ms)'], ['switch', 'Switch'], ['rearrange', 'Rearrange'], ['cancel', 'Cancelled'], ['unplaced', 'Unplaced'], ['unavailable', 'Unavailable'], ['layout', 'Layout incomplete'], ['fail', 'Failure']]) {
      const b = h(`<button type="button" class="btn small">${ICON.replay}${label}</button>`);
      b.addEventListener('click', () => runner.run(k));
      bctl.append(b);
    }
    const strip = $('[data-bstrip]', sec);
    function drawStrip() {
      strip.innerHTML = '';
      const F = [['app', 'Running an app'], ['command', 'Running a command'], ['url', 'Opening a URL'], ['folder', 'Opening a folder'], ['switch', 'Switching'], ['restore', 'Rearranging'], ['cancelling', 'Cancelling'], ['cancelled', 'Cancelled'], ['ok', 'Ready'], ['unplaced', 'Warning: unplaced'], ['unavailable', 'Warning: unavailable'], ['layout', 'Warning: layout'], ['bad', 'Failure with detail']];
      for (const disp of ['notch', 'float']) {
        for (const [k, label] of F) {
          if (disp === 'float' && !['app', 'switch', 'ok', 'unplaced', 'bad'].includes(k)) continue;
          const fig = h(`<figure class="bench-card"><div class="bs desk" data-theme="${t.id}" data-scheme="${st.scheme}" data-display="${disp}"><div class="desk-wall"></div>${barHtml(disp)}</div><figcaption><b>${label}</b> · ${disp === 'notch' ? 'MacBook' : 'External'}</figcaption></figure>`);
          const bs = $('.bs', fig);
          bs.style.height = disp === 'notch' ? '104px' : '128px';
          deskVars(bs, t.id, st);
          strip.append(fig);
          lazy(fig, () => { const el = frozen(k, benchOpts(disp)); bs.append(el); sizeRim(el); });
        }
      }
    }
    drawBench();
    onGlobal(() => drawStrip());
    lazy(bstage, () => setTimeout(() => runner.run('clean'), 400));

    /* ---- Spec ---- */
    spec($('[data-spec]', sec), t);
  }

  /* ---------- Spec ---------- */
  function spec(box, t) {
    const P = window.PALETTES[t.id].Original;
    const m = MOTION[t.id];
    const rows = [['panel', 'Menu surface (rgb at see-through alpha)'], ['ink', 'Labels'], ['inkMuted', 'Hints'], ['accent', 'Fire, mark, timer'], ['accent2', 'Second accent'], ['onAccent', 'Text on the fire'], ['segment', 'Keycap / segment'], ['line', 'Hairlines'], ['warn', 'Feedback and report'], ['bad', 'Failed Bench'], ['ok', 'Ready Bench']];
    const chip = (c) => `<span class="chip" style="background:${c}"></span><code>${esc(c)}</code>`;
    box.append(h(`<div class="tbl-wrap"><table><caption class="visually-hidden">Palette</caption><thead><tr><th>Token</th><th>Use</th><th>Dark</th><th>Light</th></tr></thead><tbody>${rows.map(([k, use]) => `<tr><td><code>--theme-*-${k.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}</code></td><td>${use}</td><td>${chip(P.dark[k] || P.dark.accent)}</td><td>${chip(P.light[k] || P.light.accent)}</td></tr>`).join('')}</tbody></table></div>`));
    const mrows = [
      ['Open', `${m.open} ms`, `<code>${m.openEase}</code>`, esc(m.from), `${CALM.open} ms fade`],
      ['Keys arrive', m.keyIn ? `${m.keyIn} ms, ${m.stagger} ms apart, last starts by ${m.staggerMax} ms` : 'With the wipe', `<code>${m.keyEase}</code>`, t.id === 'capsule' ? 'Discs pop from .7' : t.id === 'orchid' ? 'In the strip, islands spread from the middle of each row' : t.id === 'overdrive' ? 'No stagger: the wipe reveals them in order' : 'Rows rise 3 pt; in the strip keys slide 6 pt along the row', 'With the surface'],
      ['Help reveal', `${m.reveal} ms`, `<code>${m.revealEase}</code>`, 'The surface unrolls from the head; the head never moves', `${CALM.reveal} ms fade`],
      ['Submenu in / back', `${m.level} ms`, `<code>${m.levelEase}</code>`, `The old level fades inside the new outline in ${Math.round(m.level * 0.3)} ms; then the new one ${t.id === 'overdrive' ? 'wipes in on the slant (from the right on Back)' : 'slides 10 pt in the way you went'} over ${Math.round(m.level * 0.7)} ms. On Back the key you left glows once.`, `${CALM.level} ms: out, then in`],
      ['Breadcrumb', `${m.crumb} ms`, '<code>ease-out</code>', 'The new crumb slides in 8 pt', `${CALM.crumb} ms fade`],
      ['Key press', `${m.press} ms`, '<code>ease-out</code>', 'The cap travels its lip (2 pt, Overdrive 2 of 3 pt) and the lip closes', 'Colour only'],
      ['Fire flash', `${m.flash} ms`, '—', t.id === 'monolith' ? 'Cap inverts to ink' : t.id === 'ember' ? 'Segment glows amber' : t.id === 'halo' ? 'Gradient pill' : t.id === 'capsule' ? 'Glowing disc' : t.id === 'overdrive' ? 'The wedge fills' : 'The key fills; in the strip, its whole island', 'None'],
      ['Close', `${m.close} ms`, `<code>${m.closeEase}</code>`, t.id === 'capsule' ? 'Pours back toward its origin' : t.id === 'overdrive' ? 'Wipes off to the right' : t.id === 'orchid' ? 'Islands gather to the middle of each row' : 'Fades 3 pt toward its origin', `${CALM.close} ms fade`],
      ['No key', `${m.shake} ms, ±${m.shakeAmp} pt`, '<code>cubic-bezier(.36,.07,.19,.97)</code>', 'Nudge, three swings, decaying; the note slides in beside the path', 'Note only'],
      ['Report', `${m.reveal} ms`, `<code>${m.revealEase}</code>`, 'The surface glides to the report’s height; a warn dot, no shake', `${CALM.reveal} ms fade`],
    ];
    if (m.rim) mrows.splice(1, 0, ['Rim light', `${m.rim} ms`, '<code>cubic-bezier(.3,.6,.2,1)</code>', 'A bright arc swings 240° round the rim and rests at the top left (@property --rim-angle, 60° → 300°)', 'Still']);
    if (m.wedge) mrows.splice(1, 0, ['Wedge', `${m.wedge} ms`, '<code>cubic-bezier(.5,0,.1,1)</code>', 'Slides to the row under the pointer and to the fired row', 'Jumps']);
    box.append(h(`<div class="tbl-wrap"><table><thead><tr><th>Motion</th><th>Lively</th><th>Curve</th><th>What moves</th><th>Calm</th></tr></thead><tbody>${mrows.map((r) => `<tr>${r.map((c) => `<td>${c}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`));
    const css = cssFor(t);
    box.append(h(`<details class="code" open><summary>overlay.css and OverlayStyles.tsx</summary><pre>${css}</pre></details>`));
    box.append(h(`<details class="code"><summary>themes.ts and bench.css</summary><pre>${tsFor(t)}</pre></details>`));
  }
  const c = (s) => `<span class="c">${esc(s)}</span>`;
  function cssFor(t) {
    const m = MOTION[t.id];
    const shapes = {
      monolith: ['--ov-cap: #000;  --ov-cap-ink: #ecedef;  --ov-cap-r: min(5px, calc(var(--ov-radius) * .5));', '--ov-fire: #ecedef;  --ov-fire-ink: #0b0c10;   /* light: --theme-accent, #fff */', '--ov-edge: inset 0 0 0 1px color-mix(in oklab, var(--theme-ink) 17%, transparent);'],
      ember: ['--ov-skew: -14deg;                   /* keys are segments */', '--ov-cap: var(--theme-segment);  --ov-cap-r: 3px;', '--ov-edge: inset 0 -1px 0 color-mix(in oklab, var(--theme-accent) 28%, transparent);', '--ov-fire-glow: 0 0 12px color-mix(in oklab, var(--theme-accent) 55%, transparent);'],
      halo: ['--ov-cap-r: 999px;', '--ov-rim: conic-gradient(from var(--rim-angle), var(--theme-accent), …, var(--theme-accent-2), …);', '--ov-fire: linear-gradient(90deg, var(--theme-accent), var(--theme-accent-2));'],
      capsule: ['--ov-cap-r: 999px;  --ov-cap: color-mix(in oklab, #000 28%, transparent);', '--ov-edge: inset 0 1px 0 rgb(255 255 255 / 14%), inset 0 -1px 0 color-mix(in oklab, var(--theme-accent-2) 24%, transparent);', '--ov-fire: linear-gradient(180deg, var(--theme-accent), color-mix(in oklab, var(--theme-accent) 86%, #000));'],
      overdrive: ['--ov-cap-r: 0;  --ov-cap: var(--theme-segment);', '--ov-chip: polygon(6px 0, 100% 0, calc(100% - 6px) 100%, 0 100%);', '--ov-wedge: polygon(0 0, 100% 0, calc(100% - 9px) 100%, 0 100%);'],
      orchid: ['--ov-cap-r: 999px;  --ov-cap: color-mix(in oklab, var(--theme-accent) 20%, transparent);', '--ov-island-rim: inset 0 0 0 1px rgb(255 255 255 / 8%), inset 0 1px 0 rgb(255 255 255 / 7%);', '--ov-strip-surface: none;            /* the strip is islands only */'],
    }[t.id];
    return [
      c(`/* ${t.name}: the overlay window gets data-theme="${t.id}" and the theme's tokens (themeTokens()). */`),
      `<span class="k">.ov[data-theme="${t.id}"]</span> {`,
      `  --ov-font: ${esc(t.font)};`,
      `  --ov-radius: ${t.round}px;              ${c('/* when Roundness follows the theme */')}`,
      `  --ov-alpha: calc((100 - var(--see-through, ${t.see})) / 100);`,
      `  --ov-blur: max(${t.blur}px, calc(var(--see-through) * .3px));`,
      ...shapes.map((s) => `  ${esc(s)}`),
      `  --ov-open: ${m.open}ms;  --ov-open-ease: ${m.openEase};`,
      `  --ov-key: ${m.keyIn}ms;  --ov-stagger: ${m.stagger}ms;  --ov-stagger-max: ${m.staggerMax}ms;`,
      `  --ov-reveal: ${m.reveal}ms;  --ov-level: ${m.level}ms;  --ov-crumb: ${m.crumb}ms;`,
      `  --ov-press: ${m.press}ms;  --ov-flash: ${m.flash}ms;  --ov-close: ${m.close}ms;`,
      `  --ov-shake: ${m.shake}ms;  --ov-shake-amp: ${m.shakeAmp}px;${m.rim ? `  --ov-rim: ${m.rim}ms;` : ''}${m.wedge ? `  --ov-wedge: ${m.wedge}ms;` : ''}`,
      '}',
      `<span class="k">.ov.m-lively .ov-key</span> { animation: <span class="s">ov-${t.id}-key</span> var(--ov-key) both; animation-delay: min(calc(var(--i) * var(--ov-stagger)), var(--ov-stagger-max)); }`,
      `<span class="k">.ov.m-calm</span> { animation: ovFade ${CALM.open}ms ease-out; } ${c('/* fades only; keys arrive with the surface */')}`,
      `<span class="k">.ov.m-off, .ov.m-off *</span> { animation: none; transition: none; }`,
      '',
      c('// OverlayStyles.tsx: MenuBody takes the theme; the four layouts keep their markup.'),
      c(`// <MenuBody style={settings.style === "theme" ? THEMES.${t.id}.leader.style : settings.style} … />`),
      c('// List and Strip replace GlassList, KeyGrid, Dock and Ring; the overlay drops KIND_ICONS and ty-*.'),
      c('// Overlay.tsx: send the run on the key’s frame (drop the FLASH_MS wait);'),
      c('// the flash and close play while the action starts.'),
    ].join('\n');
  }
  function tsFor(t) {
    const m = MOTION[t.id];
    return [
      c('// themes.ts: ThemeDefinition gains `leader`.'),
      `${t.id}: {`,
      '  …,',
      '  leader: {',
      `    style: <span class="s">"${t.signature}"</span>,`,
      `    roundness: ${t.round}, seeThrough: ${t.see},`,
      `    keys: <span class="s">"${{ monolith: 'obsidian', ember: 'segment', halo: 'round', capsule: 'disc', overdrive: 'chip', orchid: 'round' }[t.id]}"</span>,`,
      `    motion: { open: ${m.open}, keyIn: ${m.keyIn}, stagger: ${m.stagger}, staggerMax: ${m.staggerMax}, reveal: ${m.reveal}, level: ${m.level}, close: ${m.close} },`,
      '  },',
      '},',
      '',
      c(`/* bench.css: ${t.name} */`),
      `<span class="k">.bar-preset[data-skin="${t.id}"]</span> {`,
      `  --bench-progress: <span class="s">"${{ monolith: 'ring (ink)', ember: 'fuse: hatched -14° bar + percent', halo: 'rim: the card’s edge traced in accent → accent-2', capsule: 'well: glowing disc rides a 70 pt track', overdrive: 'cells: 8 slanted segments', orchid: 'ring: accent → accent-2 → accent-3' }[t.id]}"</span>;`,
      `  --bench-card-r: ${{ monolith: 14, ember: 6, halo: 17, capsule: 20, overdrive: 0, orchid: 18 }[t.id]}px;`,
      `  ${c(`/* grow ${BENCH.grow}ms, text after ${BENCH.contentDelay}ms; dwell ${BENCH.SUCCESS_DWELL_MS}/${BENCH.ERROR_DWELL_MS}ms (reduced ${BENCH.REDUCED_SUCCESS_DWELL_MS}/${BENCH.REDUCED_ERROR_DWELL_MS}); fold ${BENCH.FOLD_OUT_MS}ms; fast flash ${BENCH.FAST_FLASH_MS}ms */`)}`,
      '}',
    ].join('\n');
  }

  /* ---------- Coverage ---------- */
  function coverage() {
    const rows = [
      ['Waiting: “Press a key, or ? for options.”', 'State sheet · Waiting for a key; live, Help: After 2 s'],
      ['Help showing: key cap, label and the submenu mark (kinds left out on purpose)', 'State sheet · Help showing; matrix'],
      ['Key text on macOS and Windows/Linux', 'Top bar · macOS / Win/Linux; State sheet · Help, Windows and Linux'],
      ['All ten kinds: app, folder, URL, command, launch, switch, previous, rearrange, reapply, submenu', 'The 10-key menu has one of each; only the submenu is marked'],
      ['Submenu with breadcrumbs and Back (⌫)', 'State sheet · Submenu; live D then R; Replay · Submenu in, Back out'],
      ['Firing: the press and the hand-off as it closes', 'State sheet · Firing; Replay · Press and close, Hand-off to Bench'],
      ['Feedback: no key', 'State sheet · No key (and before help); live Q; Replay · No key'],
      ['Report: a failed action, Esc to close', 'State sheet · Report; live D then X; Replay · Report'],
      ['Empty, 3, 10 and 34 keys in both layouts', 'State sheet · Every layout at every size; live Menu control'],
      ['Overflow: List flows into three columns, Strip wraps into rows', 'Every layout at every size · 34 keys'],
      ['Light and dark; a palette variant', 'State sheet · Appearance and settings; live Appearance and Palette'],
      ['See-through 0 and 80; Roundness 0 and 28', 'State sheet · Appearance and settings; live sliders'],
      ['Style: Match theme, List, Strip (replacing Glass list, Key grid, Dock, Ring)', 'Live Style; matrix'],
      ['Place: nine spots and Pointer', 'Live Place (click the desktop to move the pointer)'],
      ['Screen: with the pointer or main display', 'Live Screen (kept as is; one display here)'],
      ['Motion: Lively, Calm, Off, reduced motion', 'Top bar Motion; reduced motion plays Lively as Calm'],
      ['Bench: appear from the notch, or under the bar when notchless', 'Bench run · MacBook / External'],
      ['Bench: each item kind’s progress', 'Bench strip · app, command, URL, folder; Clean run'],
      ['Bench: success fold-back; fast clean run flash', 'Bench run · Clean run, Fast'],
      ['Bench: cancelled, warning (unplaced, unavailable, layout), failure with detail', 'Bench run buttons and strip'],
      ['Bench: hover keeps it open, Details', 'Point at a finished card; Details on a problem'],
      ['Leader → Bench hand-off', 'Live W; Replay · Hand-off to Bench; Motion · hand-off timeline'],
    ];
    $('#coverage').append(h(`<div class="tbl-wrap"><table><thead><tr><th>State or setting</th><th>Where, in every theme section</th></tr></thead><tbody>${rows.map(([a, b]) => `<tr><td>${esc(a)}</td><td>${esc(b)}</td></tr>`).join('')}</tbody></table></div>`));
  }

  /* ---------- Boot ---------- */
  topBar();
  matrix();
  timelines();
  THEMES.forEach(themeSection);
  coverage();
  reduced.addEventListener?.('change', emit);
  const FONTS = ['500 13px "Geist"', '600 13px "Geist"', '500 12px "Geist Mono"', '600 12px "Geist Mono"', '700 12px "Geist Mono"', '600 12px "Space Grotesk"', '500 15px "Instrument Sans"'];
  if (document.fonts) Promise.all(FONTS.map((f) => document.fonts.load(f).catch(() => {}))).then(() => { window.LMB.resetMeasures(); emit(); });
  if (location.hash) setTimeout(() => document.getElementById(location.hash.slice(1))?.scrollIntoView(), 60);
})();
