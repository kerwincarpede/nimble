/* Bench run renderer and simulator. States and copy follow benchProgress.ts
   (benchCopy, benchTone, dwellMs, isFastCleanRun); timings are its
   constants, kept. */
(function () {
  'use strict';
  const { BENCH, BENCHES } = window.LM;
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  const h = (html) => { const t = document.createElement('template'); t.innerHTML = html.trim(); return t.content.firstElementChild; };

  const GLYPHS = {
    ring: '<circle cx="8" cy="8" r="4.6"/>', square: '<rect x="3.6" y="3.6" width="8.8" height="8.8" rx="1.6"/>', tri: '<path d="M8 3.2l5 8.8H3z"/>',
    diamond: '<path d="M8 2.8l5.2 5.2L8 13.2 2.8 8z"/>', bars: '<path d="M4.5 4v8M8 4v8M11.5 4v8"/>', cross: '<path d="M8 3.5v9M3.5 8h9"/>',
  };
  const glyph = (g) => `<svg viewBox="0 0 16 16" aria-hidden="true">${GLYPHS[g] || GLYPHS.ring}</svg>`;

  /* NotchBenchProgress.tsx kindGlyph() and outcomeGlyph(). */
  const KIND_TILES = {
    command: '<rect width="28" height="28" rx="7" fill="#321e1b"/><path d="M7.6 10l4.4 4-4.4 4" fill="none" stroke="#e48c7c" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"/><line x1="13.8" y1="18" x2="20.2" y2="18" stroke="#f6b032" stroke-width="2.2" stroke-linecap="round"/>',
    url: '<rect width="28" height="28" rx="7" fill="#152c28"/><circle cx="14" cy="14" r="7.5" fill="none" stroke="#6cc4ad" stroke-width="1.9"/><ellipse cx="14" cy="14" rx="3.5" ry="7.5" fill="none" stroke="#6cc4ad" stroke-width="1.5"/><line x1="6.8" y1="14" x2="21.2" y2="14" stroke="#6cc4ad" stroke-width="1.5"/>',
    folder: '<rect width="28" height="28" rx="7" fill="#342917"/><path d="M6.5 9.5a2 2 0 0 1 2-2h3.4l1.7 2H19.5a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-11a2 2 0 0 1-2-2z" fill="none" stroke="#e0b25c" stroke-width="1.9" stroke-linejoin="round"/>',
    app: '<rect width="28" height="28" rx="7" fill="#1b2234"/><rect x="7" y="7" width="14" height="14" rx="3.5" fill="none" stroke="#7fb0d0" stroke-width="2"/><circle cx="11" cy="11.2" r="1.2" fill="#7fb0d0"/><circle cx="14.6" cy="11.2" r="1.2" fill="#7fb0d0"/>',
  };
  const OUTCOME = {
    ok: '<rect width="28" height="28" rx="7" fill="color-mix(in oklab, var(--p-ok) 18%, transparent)"/><path d="M8 14.5l4.2 4.2 8.2-8.6" fill="none" stroke="var(--p-ok)" stroke-width="2.7" stroke-linecap="round" stroke-linejoin="round"/>',
    warn: '<rect width="28" height="28" rx="7" fill="color-mix(in oklab, var(--p-warn) 18%, transparent)"/><path d="M14 6.2L22 20.8H6L14 6.2z" fill="none" stroke="var(--p-warn)" stroke-width="2.1" stroke-linejoin="round"/><path d="M14 11.8v3.8M14 18.2h.01" stroke="var(--p-warn)" stroke-width="2.2" stroke-linecap="round"/>',
    bad: '<rect width="28" height="28" rx="7" fill="color-mix(in oklab, var(--p-bad) 18%, transparent)"/><path d="M9.5 9.5l9 9M18.5 9.5l-9 9" fill="none" stroke="var(--p-bad)" stroke-width="2.6" stroke-linecap="round"/>',
  };

  const VERB = { app: 'Opening app…', command: 'Running command…', url: 'Opening URL…', folder: 'Opening folder…' };
  function copy(b) {
    const modeLabel = b.mode === 'switch' ? 'Switch' : b.mode === 'restore' ? 'Rearrange' : 'Launch';
    const ratio = `${b.settled} / ${b.total}`;
    const settled = `${b.settled} of ${b.total} settled`;
    if (b.state === 'running') return { modeLabel, ratio, title: b.currentLabel || b.name, sub: b.mode === 'restore' ? 'Placing window…' : VERB[b.currentKind] || 'Working…', dot: b.currentKind };
    if (b.state === 'cancelling') return { modeLabel, ratio, title: b.currentLabel || b.name, sub: 'Finishing current step…', dot: 'warn' };
    if (b.state === 'cancelled') return { modeLabel, ratio, title: 'Cancelled', sub: settled, dot: 'warn' };
    if (b.failed) return { modeLabel, ratio, title: `${b.failed} problem${b.failed === 1 ? '' : 's'}`, sub: b.detail || settled, dot: 'bad' };
    if (b.unavailable) return { modeLabel, ratio, title: `${b.unavailable} unavailable`, sub: b.detail || settled, dot: 'warn' };
    if (b.unplaced) return { modeLabel, ratio, title: `${b.unplaced} window${b.unplaced === 1 ? '' : 's'} unplaced`, sub: b.detail || settled, dot: 'warn' };
    if (b.layoutIssue) return { modeLabel, ratio, title: 'Layout incomplete', sub: b.detail || settled, dot: 'warn' };
    const title = b.mode === 'switch' ? `Switched to ${b.name}` : b.mode === 'restore' ? `${b.name} arranged` : `${b.name} is ready`;
    return { modeLabel, ratio, title, sub: b.detail || `${settled} · Workspace ${b.desk}`, dot: 'ok' };
  }
  const problem = (b) => b.failed > 0 || b.unplaced > 0 || b.unavailable > 0 || b.layoutIssue;
  function tone(b) {
    if (b.state === 'running' || b.state === 'cancelling') return b.mode === 'switch' ? 'switch' : 'running';
    if (b.state === 'cancelled') return 'warn';
    if (b.failed) return 'bad';
    if (problem(b)) return 'warn';
    return 'ok';
  }
  const DOT = { app: 'var(--p-accent)', command: '#e48c7c', url: '#6cc4ad', folder: '#e0b25c', ok: 'var(--p-ok)', warn: 'var(--p-warn)', bad: 'var(--p-bad)' };

  function build(b, o) {
    const c = copy(b);
    const t = tone(b);
    const pct = Math.round(Math.min(100, (b.settled / Math.max(b.total, 1)) * 100));
    const terminal = b.state === 'finished' || b.state === 'cancelled';
    const prob = terminal && problem(b);
    const active = b.state === 'running';
    const clean = b.state === 'finished' && !problem(b);
    const pose = active ? 'active' : clean ? 'settled' : 'error';
    const tile = terminal ? OUTCOME[t === 'ok' ? 'ok' : t === 'bad' ? 'bad' : 'warn'] : KIND_TILES[b.currentKind] || KIND_TILES.app;
    const cells = Array.from({ length: 8 }, (_, i) => `<i class="${i < Math.round(pct / 12.5) ? 'on' : ''}"></i>`).join('');
    let right;
    if (prob) right = '<button type="button" class="bn-details">Details <span aria-hidden="true">↗</span></button>';
    else if (o.theme === 'ember') right = `<span class="bn-pct">${clean ? 'DONE' : `${pct}%`}</span>`;
    else if (o.theme === 'capsule') right = `<span class="bn-pct">${clean ? '' : `${pct}%`}</span><span class="bn-well"><i></i></span>`;
    else if (o.theme === 'overdrive') right = `<span class="bn-cells">${cells}</span><span class="bn-pct">${clean ? 'OK' : `${pct}%`}</span>`;
    else right = `<div class="bn-ring"><svg viewBox="0 0 36 36"><circle class="tr" cx="18" cy="18" r="15"/><circle class="arc" cx="18" cy="18" r="15" pathLength="100"/></svg><b>${clean ? '<svg viewBox="0 0 14 14"><path d="M2.5 7.3l3.1 3.1 6-6.3"/></svg>' : `${pct}%`}</b></div>`;
    const gid = `bng${(build.n = (build.n || 0) + 1)}`;
    const stops = o.theme === 'orchid' ? '<stop offset="0" style="stop-color:var(--p-accent)"/><stop offset=".55" style="stop-color:var(--p-accent2)"/><stop offset="1" style="stop-color:var(--p-accent3)"/>' : '<stop offset="0" style="stop-color:var(--p-accent)"/><stop offset="1" style="stop-color:var(--p-accent2)"/>';
    const el = h(`<div class="bn" role="status" aria-live="polite" aria-label="${esc(b.name)}: ${esc(c.title)}, ${b.settled} of ${b.total}">
      <div class="bn-surface"></div>
      <svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs><linearGradient id="${gid}" x1="0" y1="0" x2="1" y2="1">${stops}</linearGradient></defs></svg>
      ${o.theme === 'halo' ? '<svg class="bn-rim" preserveAspectRatio="none" aria-hidden="true"><path class="tr" pathLength="100"/><path class="pg" pathLength="100"/></svg>' : ''}
      <div class="bn-content">
        <div class="bn-ears">
          <div class="bn-ear-l"><span class="bn-plate c${b.colour}" aria-hidden="true">${glyph(b.glyph)}</span><span class="bn-name">${esc(b.name)}</span><span class="bn-mode${b.mode === 'switch' ? ' is-switch' : ''}">${b.mode === 'switch' ? '→ ' : ''}${c.modeLabel}</span></div>
          <div class="bn-cam"></div>
          <div class="bn-ear-r"><span class="bn-ratio"><b>${esc(c.ratio)}</b></span></div>
        </div>
        <div class="bn-chin">
          <span class="bn-slot" data-pose="${pose}"><span class="bn-tile${active && o.swap ? ' swap-in' : ''}"><svg viewBox="0 0 28 28" aria-hidden="true">${tile}</svg></span></span>
          <div class="bn-copy"><div class="bn-title" title="${esc(c.title)}">${esc(c.title)}</div><div class="bn-sub"><i class="bn-dot" style="--dot:${DOT[c.dot] || DOT.app}"></i><span title="${esc(c.sub)}">${esc(c.sub)}</span></div></div>
          <div class="bn-right">${right}</div>
        </div>
        <div class="bn-meter" aria-hidden="true"><i></i></div>
      </div>
    </div>`);
    Object.assign(el.dataset, { theme: o.theme, scheme: o.scheme, display: o.display, tone: t, motion: o.motion });
    if (prob) el.dataset.problem = '';
    el.style.setProperty('--pct', String(pct));
    el.style.setProperty('--grad', `url(#${gid})`);
    for (const [k, v] of Object.entries(o.vars)) el.style.setProperty(k, v);
    el.style.setProperty('--bn-grow', `${Math.round(BENCH.grow * o.slow * (o.motion === 'off' ? 0 : 1))}ms`);
    if (o.theme === 'overdrive' && o.display !== 'float') {
      el.style.setProperty('--p-on', '#201509');
    }
    return el;
  }
  function sizeRim(el) {
    const rim = el.querySelector('.bn-rim');
    if (!rim) return;
    const w = el.offsetWidth; const hgt = el.offsetHeight; const r = el.dataset.display === 'float' ? 17 : 22;
    const top = el.dataset.display === 'float' ? `M ${w / 2} .5 H ${w - r} Q ${w - .5} .5 ${w - .5} ${r} V ${hgt - r} Q ${w - .5} ${hgt - .5} ${w - r} ${hgt - .5} H ${r} Q .5 ${hgt - .5} .5 ${hgt - r} V ${r} Q .5 .5 ${r} .5 Z`
      : `M ${w - .5} 0 V ${hgt - r} Q ${w - .5} ${hgt - .5} ${w - r} ${hgt - .5} H ${r} Q .5 ${hgt - .5} .5 ${hgt - r} V 0`;
    rim.setAttribute('viewBox', `0 0 ${w} ${hgt}`);
    rim.querySelectorAll('path').forEach((p) => p.setAttribute('d', top));
  }

  /* ---------- Simulator ---------- */
  const OUTCOMES = {
    clean: { mode: 'activate' },
    fast: { mode: 'activate', fast: true },
    switch: { mode: 'switch', bench: 'Focus' },
    rearrange: { mode: 'restore' },
    cancel: { mode: 'activate', cancelAt: 2 },
    unplaced: { mode: 'activate', unplaced: 1, detail: 'Zed opened, but its window did not appear in time.' },
    unavailable: { mode: 'activate', unavailable: 1, detail: 'Figma is not installed on this computer.' },
    layout: { mode: 'restore', layoutIssue: true, detail: 'Workspace 2 has room for 3 windows; 4 were placed.' },
    fail: { mode: 'activate', failed: 1, detail: 'npm run dev exited with code 1.' },
  };

  class BenchRun {
    constructor(stage, get, hooks = {}) { this.stage = stage; this.get = get; this.hooks = hooks; this.timers = []; this.el = null; this.b = null; this.hover = false; }
    clear() { this.timers.forEach(clearTimeout); this.timers = []; }
    later(fn, ms) { const id = setTimeout(fn, ms); this.timers.push(id); return id; }
    opts() { return this.get(); }
    render(swap) {
      const o = this.opts();
      const el = build(this.b, { ...o, swap });
      if (this.el && this.el.isConnected) {
        if (this.el.dataset.open !== undefined) el.dataset.open = '';
        if (this.el.dataset.hand) el.dataset.hand = this.el.dataset.hand;
        this.el.replaceWith(el);
      } else this.stage.append(el);
      this.el = el;
      sizeRim(el);
      el.addEventListener('pointerenter', () => { this.hover = true; this.clearDwell(); });
      el.addEventListener('pointerleave', () => { this.hover = false; if (this.done) this.dwellId = this.later(() => this.fold(), BENCH.HOVER_LEAVE_CLOSE_MS * o.slow); });
      el.querySelector('.bn-details')?.addEventListener('click', () => this.hooks.details?.(this.b));
      return el;
    }
    clearDwell() { if (this.dwellId) clearTimeout(this.dwellId); this.dwellId = null; }
    run(kind, handoff) {
      this.clear(); this.stage.querySelectorAll('.bn, .bn-flash, .bn-token').forEach((n) => n.remove()); this.el = null; this.done = false;
      const o = this.opts();
      const spec = OUTCOMES[kind];
      const name = handoff?.bench || spec.bench || 'Writing';
      const def = BENCHES[name];
      const slow = o.slow; const off = o.motion === 'off';
      const reduced = o.motion !== 'lively';
      this.b = { name, colour: def.colour, glyph: def.glyph, desk: def.desk, mode: spec.mode, total: def.steps.length, settled: 0, state: 'running', currentKind: def.steps[0][0], currentLabel: def.steps[0][1], failed: 0, unplaced: 0, unavailable: 0, layoutIssue: false, detail: null };
      this.hooks.onState?.('running');
      if (spec.fast) {
        this.later(() => {
          const f = h(`<div class="bn-flash" data-display="${o.display}"></div>`);
          f.style.setProperty('--bn-flash', `${BENCH.FAST_FLASH_MS * slow}ms`);
          for (const [k, v] of Object.entries(o.vars)) f.style.setProperty(k, v);
          if (!off) { this.stage.append(f); this.later(() => f.remove(), BENCH.FAST_FLASH_MS * slow + 40); }
          this.hooks.onState?.('fast');
        }, 180 * slow);
        return;
      }
      const step = 560 * slow;
      // The card only shows once a run outlasts FAST_RUN_MS.
      const openAt = handoff ? 140 * slow : BENCH.FAST_RUN_MS * slow;
      this.later(() => {
        const el = this.render(true);
        if (handoff && !off) el.dataset.hand = 'flying';
        void el.offsetWidth;
        // Where the plate will rest: measured on the closed card, whose text sits 6 pt up.
        const rest = el.querySelector('.bn-plate').getBoundingClientRect();
        el.dataset.open = '';
        if (handoff && !off) this.fly(handoff, el, o, rest);
      }, openAt);
      let i = 0;
      const tick = () => {
        i += 1;
        if (spec.cancelAt && i === spec.cancelAt) {
          this.b.state = 'cancelling'; this.b.settled = i; this.render(false);
          this.later(() => { this.b.state = 'cancelled'; this.finish(reduced); }, 420 * slow);
          return;
        }
        this.b.settled = i;
        if (i >= this.b.total) {
          this.b.state = 'finished';
          Object.assign(this.b, { failed: spec.failed || 0, unplaced: spec.unplaced || 0, unavailable: spec.unavailable || 0, layoutIssue: Boolean(spec.layoutIssue), detail: spec.detail || null });
          if (spec.failed || spec.unavailable) this.b.settled = this.b.total - 1;
          this.finish(reduced);
          return;
        }
        [this.b.currentKind, this.b.currentLabel] = def.steps[i];
        this.render(true);
        if (spec.mode === 'switch' && i === 1 && this.el) this.kick('switch');
        this.later(tick, step);
      };
      this.later(tick, openAt + step);
    }
    kick(kind) { const el = this.el; delete el.dataset.kick; void el.offsetWidth; el.dataset.kick = kind; }
    finish(reduced) {
      this.render(false);
      if (problem(this.b) || this.b.state === 'cancelled') this.kick('problem');
      this.done = true;
      const o = this.opts();
      const dwell = problem(this.b) ? (reduced ? BENCH.REDUCED_ERROR_DWELL_MS : BENCH.ERROR_DWELL_MS) : (reduced ? BENCH.REDUCED_SUCCESS_DWELL_MS : BENCH.SUCCESS_DWELL_MS);
      this.hooks.onState?.(tone(this.b));
      if (!this.hover) this.dwellId = this.later(() => this.fold(), dwell * o.slow);
    }
    fold() {
      if (!this.el) return;
      const o = this.opts();
      delete this.el.dataset.open;
      const el = this.el;
      this.later(() => { el.remove(); this.hooks.onState?.('folded'); }, BENCH.FOLD_OUT_MS * o.slow + 30);
    }
    fly(handoff, el, o, rest) {
      const stage = this.stage.getBoundingClientRect();
      const plate = { left: rest.left, top: rest.top + 6, width: rest.width, height: rest.height };
      const from = handoff.rect;
      const token = h(`<span class="bn-token c${this.b.colour}" data-theme="${o.theme}">${glyph(this.b.glyph)}</span>`);
      const sx = from.left + from.width / 2 - stage.left; const sy = from.top + from.height / 2 - stage.top;
      const ex = plate.left + plate.width / 2 - stage.left; const ey = plate.top + plate.height / 2 - stage.top;
      const sc = handoff.scale || 1;
      token.style.left = `${sx / sc}px`; token.style.top = `${sy / sc}px`;
      this.stage.append(token);
      const dx = (ex - sx) / sc; const dy = (ey - sy) / sc;
      const base = o.theme === 'ember' ? ' skewX(-14deg)' : '';
      const dur = 300 * o.slow;
      const anim = token.animate([
        { transform: `translate(0,0) scale(1.35)${base}`, opacity: 0 },
        { transform: `translate(${dx * 0.45}px, ${dy * 0.45 - 26}px) scale(1.15)${base}`, opacity: 1, offset: 0.45 },
        { transform: `translate(${dx}px, ${dy}px) scale(.86)${base}`, opacity: 1 },
      ], { duration: dur, easing: 'cubic-bezier(.45,0,.2,1)', fill: 'forwards' });
      anim.onfinish = () => { token.remove(); if (this.el) this.el.dataset.hand = 'landed'; };
    }
    stop() { this.clear(); this.stage.querySelectorAll('.bn, .bn-flash, .bn-token').forEach((n) => n.remove()); this.el = null; }
  }

  /* Frozen states for the state strip. */
  function frozen(kind, o) {
    const def = BENCHES.Writing;
    const base = { name: 'Writing', colour: def.colour, glyph: def.glyph, desk: def.desk, mode: 'activate', total: 5, settled: 2, state: 'running', currentKind: 'app', currentLabel: 'Zed', failed: 0, unplaced: 0, unavailable: 0, layoutIssue: false, detail: null };
    const S = {
      app: {}, command: { settled: 4, currentKind: 'command', currentLabel: 'npm run dev' }, url: { settled: 2, currentKind: 'url', currentLabel: 'docs.nimble.dev' }, folder: { settled: 3, currentKind: 'folder', currentLabel: '~/notes' },
      switch: { name: 'Focus', colour: 1, glyph: 'ring', mode: 'switch', total: 4, settled: 1, currentKind: 'app', currentLabel: 'Obsidian' },
      restore: { mode: 'restore', settled: 3, currentLabel: 'Ghostty' },
      cancelling: { state: 'cancelling', settled: 2 }, cancelled: { state: 'cancelled', settled: 2 },
      ok: { state: 'finished', settled: 5 }, unplaced: { state: 'finished', settled: 5, unplaced: 1, detail: 'Zed opened, but its window did not appear in time.' },
      unavailable: { state: 'finished', settled: 4, unavailable: 1, detail: 'Figma is not installed on this computer.' },
      layout: { state: 'finished', mode: 'restore', settled: 5, layoutIssue: true, detail: 'Workspace 2 has room for 3 windows; 4 were placed.' },
      bad: { state: 'finished', settled: 4, failed: 1, detail: 'npm run dev exited with code 1.' },
    };
    const el = build({ ...base, ...S[kind] }, { ...o, motion: 'off' });
    el.dataset.open = '';
    return el;
  }

  window.LMBench = { BenchRun, frozen, sizeRim, OUTCOMES };
})();
