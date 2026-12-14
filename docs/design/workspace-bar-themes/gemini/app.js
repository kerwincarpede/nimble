/* ==========================================================================
   Nimble Workspace Bar Themes — Antigravity (Gemini)
   Interactive Renderer: AI Usage Rethought, 4 Distinct Themes, All 7 Panels & Complete PANELS.md States
   ========================================================================== */

(function () {
  'use strict';

  const D = window.NIMBLE_THEMES_DATA;
  const {
    ICONS,
    providerMarkSvg,
    WORKSPACES,
    SECONDARY_DISPLAY_WORKSPACES,
    CPU_DATA,
    MEMORY_DATA,
    BATTERY_DATA,
    SOUND_DATA,
    AI_DATA,
    THEMES,
    BAR_ERRORS,
    SOUND_ERRORS,
    AI_ERROR_MESSAGES,
    wallpaperSvg,
  } = D;

  const params = new URLSearchParams(location.search);
  const CAN_HOVER = window.matchMedia && window.matchMedia('(hover: hover)').matches;

  /* --- Escape helper --- */
  function esc(str) {
    return String(str == null ? '' : str)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  /* --- Real Calendar Calculation (Monday-first, always 6 rows, ISO week numbers) --- */
  const BASE_YEAR = 2026;
  const BASE_MONTH = 11; // December (0-indexed)
  const TODAY_KEY = '2026-12-14';
  const MONTH_NAMES = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
  const WEEKDAYS_2 = ['Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa', 'Su'];

  function isoWeekNumber(date) {
    const d = new Date(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()));
    const dayNum = d.getUTCDay() || 7;
    d.setUTCDate(d.getUTCDate() + 4 - dayNum);
    const yearStart = new Date(Date.UTC(d.getUTCFullYear(), 0, 1));
    return Math.ceil((((d - yearStart) / 86400000) + 1) / 7);
  }

  function buildCalendarMonth(monthOffset) {
    const first = new Date(BASE_YEAR, BASE_MONTH + monthOffset, 1);
    const year = first.getFullYear();
    const month = first.getMonth();
    const firstDayMon = (first.getDay() + 6) % 7; // 0 = Mon .. 6 = Sun
    const gridStart = new Date(year, month, 1 - firstDayMon);
    const weeks = [];
    for (let w = 0; w < 6; w++) {
      const days = [];
      const weekDate = new Date(gridStart.getFullYear(), gridStart.getMonth(), gridStart.getDate() + w * 7);
      const wk = isoWeekNumber(weekDate);
      for (let d = 0; d < 7; d++) {
        const cur = new Date(gridStart.getFullYear(), gridStart.getMonth(), gridStart.getDate() + w * 7 + d);
        const key = `${cur.getFullYear()}-${String(cur.getMonth() + 1).padStart(2, '0')}-${String(cur.getDate()).padStart(2, '0')}`;
        days.push({
          key,
          day: cur.getDate(),
          inMonth: cur.getMonth() === month,
          isToday: key === TODAY_KEY,
          label: `${MONTH_NAMES[cur.getMonth()]} ${cur.getDate()}, ${cur.getFullYear()}`,
        });
      }
      weeks.push({ wk, days });
    }
    return { title: `${MONTH_NAMES[month]} ${year}`, weeks };
  }

  /* --- AI Capsule Renderers (By Provider Wide, Compact 4-mark, Rail 2x2, Lowest Balance + All States) --- */
  function renderAiRingSvg(pct, tone, opts) {
    const o = opts || {};
    const r = 6.2;
    const c = 2 * Math.PI * r;
    const clamped = Math.max(0, Math.min(100, pct == null ? 0 : pct));
    const dashed = o.stale || o.waiting;
    const dash = pct == null ? `0 ${c}` : dashed ? '2.4 2.4' : `${(clamped / 100) * c} ${c}`;
    const color =
      o.signedOut
        ? 'var(--b-bad, #ec7a80)'
        : o.waiting
          ? 'var(--b-warn, #f0b470)'
          : tone === 'bad'
            ? 'var(--b-bad, #ec7a80)'
            : tone === 'warn'
              ? 'var(--b-warn, #f0b470)'
              : 'var(--t-acc, #8297ff)';
    return `<span class="ai-ring-wrap" aria-hidden="true">
      <svg class="ai-ring-svg" viewBox="0 0 16 16">
        <circle cx="8" cy="8" r="${r}" fill="none" stroke="currentColor" stroke-opacity="0.18" stroke-width="1.8"/>
        <circle cx="8" cy="8" r="${r}" fill="none" stroke="${color}" stroke-width="1.8" stroke-linecap="round" stroke-dasharray="${dash}"/>
      </svg>
      ${o.waiting ? `<span class="ai-cap-mark-badge">${ICONS.clockTiny(8)}</span>` : ''}
      ${o.signedOut ? `<span class="ai-cap-mark-slash">${ICONS.slash(12)}</span>` : ''}
    </span>`;
  }

  const DEFAULT_AI_CAP_ITEMS = [
    { id: 'claude', pct: 58, tone: 'ok', behindPace: true, stale: false, reset: '2h 10m', label: 'Claude 58% left · 12% behind pace · resets in 2 h 10 min' },
    { id: 'codex', pct: 100, tone: 'ok', stale: false, label: 'Codex 100% left · resets in 4 h 48 min' },
    { id: 'copilot', pct: 94, tone: 'ok', stale: false, label: 'Copilot 94% left · resets in 17 d' },
    { id: 'antigravity', pct: 90, tone: 'ok', stale: true, label: 'Antigravity 90% left · stale (22 min old)' },
  ];

  function renderAiCapsuleContent(mode, opts) {
    const o = opts || {};
    const vertical = !!o.vertical;
    const compact = !!o.compact;
    const noReading = !!o.noReading;
    const lowestPct = noReading ? null : o.lowestPct !== undefined ? o.lowestPct : AI_DATA.lowestPercent;
    // Strict threshold colouring: <10% bad, <30% warn, else ok (pace pip communicates behind-pace when >=30%)
    const lowestTone =
      o.lowestTone ||
      (lowestPct == null ? 'ok' : lowestPct < 10 ? 'bad' : lowestPct < 30 ? 'warn' : 'ok');
    const stale = !!o.stale;
    const waiting = !!o.waiting;
    const signedOut = !!o.signedOut;

    if (mode === 'lowest') {
      const showPip = !vertical && !stale && !waiting && !signedOut && lowestPct != null && lowestTone === 'ok' && o.behindPace === true;
      const valText = signedOut ? '—' : lowestPct == null ? 'AI —' : `${lowestPct}%`;
      return `<span class="ai-cap-lowest${vertical ? ' is-vertical' : ''}${stale ? ' is-stale' : ''}${waiting ? ' is-waiting' : ''}${signedOut ? ' is-signedout' : ''}${noReading ? ' is-noreading' : ''}">
        <span style="position:relative;display:inline-flex;align-items:center;gap:3px;">
          ${renderAiRingSvg(signedOut ? null : lowestPct, lowestTone, { stale, waiting, signedOut })}
          ${!vertical && !noReading && o.lowestProvider ? providerMarkSvg(o.lowestProvider, 11) : !vertical && !noReading ? providerMarkSvg('claude', 11) : ''}
        </span>
        <span class="r-val">${valText}</span>
        ${showPip ? '<span class="ai-pace-dot" title="12% behind pace · runs out at 16:40" aria-hidden="true"></span>' : ''}
      </span>`;
    }

    const items = o.items || DEFAULT_AI_CAP_ITEMS;

    // By provider on Vertical Rails: 2x2 grid of all 4 x 12px marks over 2px health bars + tightest % below
    if (vertical) {
      const validPcts = items.map((it) => it.pct).filter((v) => typeof v === 'number');
      const tightest = validPcts.length ? Math.min(...validPcts) : null;
      return `<span class="ai-cap-rail-provider" title="By provider · ${items.map((x) => x.label).join(' · ')}">
        <span class="ai-cap-rail-grid">
          ${items
            .map((it) => {
              const barTone = it.tone === 'bad' ? ' is-bad' : it.tone === 'warn' || it.behindPace ? ' is-warn' : '';
              return `<span class="ai-cap-rail-cell${barTone}${it.stale ? ' is-stale' : ''}">
                ${providerMarkSvg(it.id, 11)}
                <span class="ai-cap-rail-bar"><i style="width:${it.pct == null ? 0 : it.pct}%"></i></span>
              </span>`;
            })
            .join('')}
        </span>
        <span class="ai-cap-rail-val">${tightest == null ? '—' : tightest + '%'}</span>
      </span>`;
    }

    // Compact By provider (Notched top edge & Dynamic Capsule): ALL 4 marks over 2px bars, % on tightest only (zero dropped accounts!)
    if (compact) {
      const tightIdx = items.reduce((best, it, i) => {
        if (it.pct == null) return best;
        if (best === -1 || it.pct < items[best].pct) return i;
        return best;
      }, -1);
      return `<span class="ai-cap-by-provider is-compact">
        ${items
          .map((it, idx) => {
            const isTight = idx === tightIdx;
            const toneCls = it.tone === 'bad' ? ' is-bad' : it.tone === 'warn' || it.behindPace ? ' is-warn' : '';
            const stateCls = `${it.stale ? ' is-stale' : ''}${it.waiting ? ' is-waiting' : ''}${it.signedOut ? ' is-signedout' : ''}${it.pct == null && !it.signedOut ? ' is-noreading' : ''}`;
            return `<span class="ai-cap-item${toneCls}${stateCls}" title="${esc(it.label)}">
              <span class="ai-cap-item-top">
                <span class="ai-cap-mark-wrap">
                  ${providerMarkSvg(it.id, 12)}
                  ${it.waiting ? `<span class="ai-cap-mark-badge">${ICONS.clockTiny(8)}</span>` : ''}
                  ${it.signedOut ? `<span class="ai-cap-mark-slash">${ICONS.slash(12)}</span>` : ''}
                </span>
                ${isTight ? `<span class="ai-cap-pct">${it.pct == null ? '—' : it.pct + '%'}</span>` : ''}
              </span>
              <span class="ai-cap-microbar" aria-hidden="true"><i style="width:${it.pct == null ? 0 : it.pct}%"></i></span>
            </span>`;
          })
          .join('')}
        ${o.moreCount ? `<span class="ai-cap-more" title="${o.moreCount} more accounts · Click to open AI usage panel">+${o.moreCount}</span>` : ''}
      </span>`;
    }

    // Wide bar By provider: all accounts with mark + % + 2px health bar + reset tag on behind-pace bottleneck
    return `<span class="ai-cap-by-provider">
      ${items
        .map((it) => {
          const toneCls = it.tone === 'bad' ? ' is-bad' : it.tone === 'warn' || it.behindPace ? ' is-warn' : '';
          const stateCls = `${it.stale ? ' is-stale' : ''}${it.waiting ? ' is-waiting' : ''}${it.signedOut ? ' is-signedout' : ''}${it.pct == null && !it.signedOut ? ' is-noreading' : ''}`;
          return `<span class="ai-cap-item${toneCls}${stateCls}" title="${esc(it.label)}">
            <span class="ai-cap-item-top">
              <span class="ai-cap-mark-wrap">
                ${providerMarkSvg(it.id, 12)}
                ${it.waiting ? `<span class="ai-cap-mark-badge">${ICONS.clockTiny(8)}</span>` : ''}
                ${it.signedOut ? `<span class="ai-cap-mark-slash">${ICONS.slash(12)}</span>` : ''}
              </span>
              <span class="ai-cap-pct">${it.pct == null ? '—' : it.pct + '%'}</span>
              ${it.reset && !o.hideReset ? `<span class="ai-cap-reset-tag">${esc(it.reset)}</span>` : ''}
            </span>
            <span class="ai-cap-microbar" aria-hidden="true"><i style="width:${it.pct == null ? 0 : it.pct}%"></i></span>
          </span>`;
        })
        .join('')}
      ${o.moreCount ? `<span class="ai-cap-more" title="${o.moreCount} more accounts · Click to open AI usage panel">+${o.moreCount}</span>` : ''}
    </span>`;
  }

  /* --- Bespoke Theme-Aware History Chart SVG --- */
  let _chartUid = 0;
  function renderHistoryChartSvg(samples, maxVal, opts) {
    const o = opts || {};
    const themeShort = o.themeShort || 'monolith';
    const w = 320;
    const h = 68;
    const padY = 7;
    const plotH = h - padY * 2;
    const avg = samples.length ? Math.round(samples.reduce((a, b) => a + b, 0) / samples.length) : 0;
    const peak = samples.length ? Math.max(...samples) : 0;
    const pts = samples.map((v, i) => {
      const x = (i / Math.max(1, samples.length - 1)) * w;
      const y = padY + plotH - (Math.max(0, Math.min(maxVal, v)) / maxVal) * plotH;
      return { x, y, v, i };
    });

    // Dynamic Capsule uses smooth Bezier spline; Monolith/Vellum/Aurora use crisp polylines with theme-specific stroke & grid
    let lineD = '';
    if (themeShort === 'capsule' && pts.length > 2) {
      lineD = `M${pts[0].x.toFixed(1)},${pts[0].y.toFixed(1)}`;
      for (let i = 0; i < pts.length - 1; i++) {
        const p0 = pts[Math.max(0, i - 1)];
        const p1 = pts[i];
        const p2 = pts[i + 1];
        const p3 = pts[Math.min(pts.length - 1, i + 2)];
        const cp1x = p1.x + (p2.x - p0.x) / 6;
        const cp1y = Math.max(padY, Math.min(h - padY, p1.y + (p2.y - p0.y) / 6));
        const cp2x = p2.x - (p3.x - p1.x) / 6;
        const cp2y = Math.max(padY, Math.min(h - padY, p2.y - (p3.y - p1.y) / 6));
        lineD += ` C${cp1x.toFixed(1)},${cp1y.toFixed(1)} ${cp2x.toFixed(1)},${cp2y.toFixed(1)} ${p2.x.toFixed(1)},${p2.y.toFixed(1)}`;
      }
    } else {
      lineD = pts.map((p, i) => `${i === 0 ? 'M' : 'L'}${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ');
    }
    const areaD = `${lineD} L${w},${h} L0,${h} Z`;
    const avgY = padY + plotH - (avg / maxVal) * plotH;
    const last = pts[pts.length - 1];
    const inspectIdx = o.inspectIdx != null ? o.inspectIdx : null;
    const inspPt = inspectIdx != null && pts[inspectIdx] ? pts[inspectIdx] : null;
    const gradId = 'cg-' + (++_chartUid);

    const gridDash = themeShort === 'vellum' ? ' stroke-dasharray="2 3"' : '';
    const strokeW = themeShort === 'vellum' ? '1.3' : themeShort === 'aurora' ? '2.0' : '1.75';
    const topStopOp = themeShort === 'vellum' ? '0.12' : themeShort === 'aurora' ? '0.42' : themeShort === 'capsule' ? '0.32' : '0.24';

    const markerHtml = (pt) => {
      if (!pt) return '';
      if (themeShort === 'vellum') {
        return `<circle cx="${pt.x.toFixed(1)}" cy="${pt.y.toFixed(1)}" r="3.2" fill="var(--p-accent-ink)" stroke="var(--p-accent)" stroke-width="1.4"/>`;
      }
      if (themeShort === 'monolith') {
        return `<rect x="${(pt.x - 2.6).toFixed(1)}" y="${(pt.y - 2.6).toFixed(1)}" width="5.2" height="5.2" rx="1" fill="var(--p-accent)"/>`;
      }
      return `<circle cx="${pt.x.toFixed(1)}" cy="${pt.y.toFixed(1)}" r="3.4" fill="var(--p-accent)" stroke="var(--p-accent-ink)" stroke-width="1.3"/>`;
    };

    return {
      avg,
      peak,
      html: `<svg viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" aria-hidden="true">
        <defs>
          <linearGradient id="${gradId}" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stop-color="var(--p-accent)" stop-opacity="${topStopOp}"/>
            <stop offset="100%" stop-color="var(--p-accent)" stop-opacity="0.01"/>
          </linearGradient>
        </defs>
        <line x1="0" y1="${padY}" x2="${w}" y2="${padY}" stroke="currentColor" stroke-opacity="0.14" stroke-width="1"${gridDash}/>
        ${o.showHalfGrid ? `<line x1="0" y1="${padY + plotH / 2}" x2="${w}" y2="${padY + plotH / 2}" stroke="currentColor" stroke-opacity="0.11" stroke-width="1"${gridDash}/>` : ''}
        ${o.showAvgLine ? `<line x1="0" y1="${avgY.toFixed(1)}" x2="${w}" y2="${avgY.toFixed(1)}" stroke="currentColor" stroke-opacity="0.36" stroke-dasharray="3 3" stroke-width="1"/>` : ''}
        <path d="${areaD}" fill="url(#${gradId})"/>
        <path d="${lineD}" fill="none" stroke="var(--p-accent)" stroke-width="${strokeW}" stroke-linejoin="round" stroke-linecap="round"/>
        ${o.showNowDot && last && (!inspPt || inspectIdx === pts.length - 1) ? markerHtml(last) : ''}
        ${
          inspPt && inspectIdx !== pts.length - 1
            ? `<line x1="${inspPt.x.toFixed(1)}" y1="0" x2="${inspPt.x.toFixed(1)}" y2="${h}" stroke="var(--p-ink)" stroke-opacity="0.4" stroke-width="1"/>${markerHtml(inspPt)}`
            : ''
        }
      </svg>`,
    };
  }

  /* --- All 7 Panel Renderers (with Every State & Platform Variant from PANELS.md) --- */

  function renderOverviewPanel(themeShort, polarity, state, opts) {
    const o = opts || {};
    const panelId = o.id ? ` id="${esc(o.id)}"` : '';
    const isLight = polarity === 'light' ? ' is-light' : '';

    if (o.mode === 'override') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="overview"${panelId}>
        <div class="np-head"><div><h3 class="np-title">Workspaces overview</h3></div></div>
        <div class="ov-layout-bar">
          <div class="ov-layout-opts" role="group" aria-label="Layout for 2 Writing">
            <button type="button" class="ov-layout-btn" aria-pressed="false">Tiles</button>
            <button type="button" class="ov-layout-btn" aria-pressed="true">Accordion</button>
            <button type="button" class="ov-layout-btn" aria-pressed="false">Scrolling</button>
            <button type="button" class="ov-layout-btn" aria-pressed="false">Zones</button>
          </div>
          <div class="ov-layout-detail">
            <span role="status">Accordion</span>
            <button type="button" class="np-btn">Use default layout</button>
          </div>
        </div>
      </div>`;
    }
    if (o.mode === 'loading') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="overview"${panelId}>
        <div class="np-head"><div><h3 class="np-title">Workspaces overview</h3></div></div>
        <p class="np-empty" role="status">Loading Workspaces…</p>
      </div>`;
    }
    if (o.mode === 'empty') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="overview"${panelId}>
        <div class="np-head"><div><h3 class="np-title">Workspaces overview</h3></div></div>
        <p class="np-empty">No Workspaces</p>
      </div>`;
    }

    const activeWs = WORKSPACES.find((w) => w.id === state.activeWs) || WORKSPACES[0];
    const currentLayout = state.wsLayouts[activeWs.id] || activeWs.layout;
    const isOverride = state.wsOverrides[activeWs.id] != null ? state.wsOverrides[activeWs.id] : activeWs.layoutOverride;
    const layoutNames = { tiles: 'Tiles', accordion: 'Accordion', scrolling: 'Scrolling', zones: 'Zones' };
    const statusText = currentLayout === 'zones' ? activeWs.zoneLayoutName : layoutNames[currentLayout];

    const primaryCards = WORKSPACES.map((ws) => {
      const isCurrent = ws.id === state.activeWs;
      const isEmpty = ws.windows === 0;
      const countText = `${ws.windows} ${ws.windows === 1 ? 'window' : 'windows'}`;
      const posBadge = isCurrent ? 'Current' : ws.showingElsewhere ? 'Showing' : null;
      return `<button type="button" class="ov-card" data-action="ov-switch" data-ws="${ws.id}" data-ov-row="1" aria-label="${esc(ws.name)}"${isCurrent ? ' aria-current="true"' : ''}${isEmpty ? ' data-empty="true"' : ''}>
        <span class="ov-thumb" aria-hidden="true">
          ${ws.tiles
            .map(
              (t) =>
                `<span class="ov-tile t${t.tone}" title="${esc(t.app)}" style="left:${(t.x * 100).toFixed(1)}%;top:${(t.y * 100).toFixed(1)}%;width:${(t.width * 100).toFixed(1)}%;height:${(t.height * 100).toFixed(1)}%">${esc(t.initials)}</span>`
            )
            .join('')}
        </span>
        <span class="ov-name-row">
          <span class="ov-name" title="${esc(ws.name)}">${esc(ws.name)}</span>
          <kbd class="np-kbd">${ws.chord}</kbd>
        </span>
        <span class="ov-meta">
          <span>${countText}</span>
          ${posBadge ? `<span class="ov-badge${isCurrent ? ' is-current' : ''}">${posBadge}</span>` : ''}
          ${isEmpty ? `<span class="ov-badge">Empty</span>` : ''}
        </span>
      </button>`;
    }).join('');

    const secondaryCards = SECONDARY_DISPLAY_WORKSPACES.map((ws) => {
      const isEmpty = ws.windows === 0;
      const countText = `${ws.windows} ${ws.windows === 1 ? 'window' : 'windows'}`;
      return `<button type="button" class="ov-card" data-action="ov-switch" data-ws="${ws.id <= 5 ? ws.id : 4}" data-ov-row="2" aria-label="${esc(ws.name)}"${isEmpty ? ' data-empty="true"' : ''}>
        <span class="ov-thumb" aria-hidden="true">
          ${ws.tiles
            .map(
              (t) =>
                `<span class="ov-tile t${t.tone}" title="${esc(t.app)}" style="left:${(t.x * 100).toFixed(1)}%;top:${(t.y * 100).toFixed(1)}%;width:${(t.width * 100).toFixed(1)}%;height:${(t.height * 100).toFixed(1)}%">${esc(t.initials)}</span>`
            )
            .join('')}
        </span>
        <span class="ov-name-row">
          <span class="ov-name" title="${esc(ws.name)}">${esc(ws.name)}</span>
          <kbd class="np-kbd">${ws.chord}</kbd>
        </span>
        <span class="ov-meta">
          <span>${countText}</span>
          ${ws.showing ? `<span class="ov-badge">Showing</span>` : ''}
          ${isEmpty ? `<span class="ov-badge">Empty</span>` : ''}
        </span>
      </button>`;
    }).join('');

    return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="overview"${panelId}>
      <div class="np-head">
        <div>
          <h3 class="np-title" tabindex="-1">Workspaces overview</h3>
        </div>
        <span style="display:inline-flex;align-items:center;gap:5px;font-size:10.5px;color:var(--p-ink-m)" title="Choose Workspace layout shortcut (Alt+Shift+T on Windows/Linux)">
          Layout <kbd class="np-kbd">⌥⇧T</kbd>
        </span>
      </div>
      <div class="ov-layout-bar">
        <div class="ov-layout-opts" role="group" aria-label="Layout for ${esc(activeWs.name)}">
          ${['tiles', 'accordion', 'scrolling', 'zones']
            .map(
              (l) =>
                `<button type="button" class="ov-layout-btn" data-action="ov-layout" data-layout="${l}" data-ov-row="0" aria-pressed="${currentLayout === l}">${layoutNames[l]}</button>`
            )
            .join('')}
        </div>
        <div class="ov-layout-detail">
          <span role="status">${esc(statusText)}</span>
          ${isOverride ? `<button type="button" class="np-btn" data-action="ov-default" data-ov-row="0">Use default layout</button>` : ''}
        </div>
      </div>
      <section class="ov-display-sec" aria-label="Built-in Retina Display">
        <h4>Built-in Retina Display</h4>
        <div class="ov-row">${primaryCards}</div>
      </section>
      <section class="ov-display-sec" aria-label="Studio Display 27&quot;">
        <h4>Studio Display 27&quot;</h4>
        <div class="ov-row">${secondaryCards}</div>
      </section>
    </div>`;
  }

  function renderCpuPanel(themeShort, polarity, opts) {
    const o = opts || {};
    const panelId = o.id ? ` id="${esc(o.id)}"` : '';
    const isLight = polarity === 'light' ? ' is-light' : '';

    if (o.mode === 'measuring') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="cpu"${panelId}>
        <div class="np-head"><div><h3 class="np-title">CPU</h3><p class="np-subtitle">Last minute, every 2 s</p></div></div>
        <div class="np-hero"><strong>—</strong><span class="np-hero-meta">Per-core load</span></div>
        <p class="np-empty">No samples yet</p>
        <div><div class="np-caps">Top apps by CPU</div><p class="np-empty">Measuring app CPU use… · No active apps</p></div>
        <div class="np-footer">
          <span class="np-footer-err" role="alert">Couldn't open Activity Monitor.</span>
          <div class="np-footer-row"><button type="button" class="np-btn">Open Activity Monitor <span aria-hidden="true">↗</span></button></div>
        </div>
      </div>`;
    }

    if (o.mode === 'high') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="cpu"${panelId}>
        <div class="np-head">
          <div><h3 class="np-title">CPU</h3><p class="np-subtitle">Last minute, every 2 s</p></div>
          <span class="np-chip" data-tone="warn">High load</span>
        </div>
        <div class="np-hero"><strong>76<small>%</small></strong><span class="np-hero-meta">10 cores · 6 performance · 4 efficiency</span></div>
        <div class="np-footer">
          <div class="np-footer-row"><button type="button" class="np-btn">Open Task Manager <span aria-hidden="true">↗</span></button></div>
        </div>
      </div>`;
    }

    if (o.mode === 'very-high') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="cpu"${panelId}>
        <div class="np-head">
          <div><h3 class="np-title">CPU</h3><p class="np-subtitle">Last minute, every 2 s</p></div>
          <span class="np-chip" data-tone="bad">Very high load</span>
        </div>
        <div class="np-hero is-low"><strong>94<small>%</small></strong><span class="np-hero-meta">10 cores · 6 performance · 4 efficiency</span></div>
        <div class="np-footer">
          <div class="np-footer-row">
            <button type="button" class="np-btn">Open System Monitor ↗</button>
            <button type="button" class="np-btn">Open Mission Center ↗</button>
            <button type="button" class="np-btn">Open Resources ↗</button>
          </div>
          <span style="font-size:10.5px;color:var(--p-ink-m);align-self:flex-start">Linux monitor footer adapts to installed tool, or hides if none is installed.</span>
        </div>
      </div>`;
    }

    const inspIdx = o.inspectIdx != null ? o.inspectIdx : 29;
    const chart = renderHistoryChartSvg(CPU_DATA.samples, 100, {
      themeShort,
      showHalfGrid: true,
      showAvgLine: true,
      showNowDot: true,
      inspectIdx: inspIdx,
    });
    const secsAgo = (CPU_DATA.samples.length - 1 - inspIdx) * 2;
    const inspVal = CPU_DATA.samples[inspIdx];
    const inspLabel = secsAgo === 0 ? `now: ${inspVal}%` : `${secsAgo} s ago: ${inspVal}%`;
    const maxApp = CPU_DATA.topApps[0].val;

    return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="cpu"${panelId}>
      <div class="np-head">
        <div>
          <h3 class="np-title" tabindex="-1">CPU</h3>
          <p class="np-subtitle">Last minute, every 2 s</p>
        </div>
        <span class="np-chip" data-tone="ok">${CPU_DATA.loadLabel}</span>
      </div>
      <div class="np-hero">
        <strong>${CPU_DATA.percent}<small>%</small></strong>
        <span class="np-hero-meta">${CPU_DATA.cores} cores<br/>${CPU_DATA.performanceCores} performance · ${CPU_DATA.efficiencyCores} efficiency</span>
      </div>
      <div class="np-chart-box" data-chart="cpu" data-chart-theme="${themeShort}">
        <div class="np-chart-head">
          <span>100% · 50%</span>
          <span class="np-chart-inspect" data-chart-readout>${esc(inspLabel)}</span>
          <span>peak ${chart.peak}%</span>
        </div>
        <div class="np-chart-svg-wrap" role="slider" tabindex="0" aria-label="CPU use over the last minute" aria-valuemin="0" aria-valuemax="29" aria-valuenow="${inspIdx}" aria-valuetext="${esc(inspLabel)}" data-chart-slider="cpu">
          ${chart.html}
        </div>
        <div class="np-chart-axis">
          <span>1 min ago</span>
          <span>average ${chart.avg}%</span>
          <span>now</span>
        </div>
      </div>
      <div class="cpu-cores" role="group" aria-label="Load by core">
        <div class="cpu-core-group" style="flex:${CPU_DATA.performanceCores}">
          <div class="cpu-core-bars">
            ${CPU_DATA.coreLoads
              .slice(0, 6)
              .map(
                (v, i) =>
                  `<span class="cpu-core-bar" role="img" aria-label="Core ${i + 1}: ${v}%" title="Core ${i + 1}: ${v}%"${v > 60 ? ' data-hot="true"' : ''}><i style="height:${v}%"></i></span>`
              )
              .join('')}
          </div>
          <span class="np-caps">Performance</span>
        </div>
        <div class="cpu-core-group" style="flex:${CPU_DATA.efficiencyCores}">
          <div class="cpu-core-bars">
            ${CPU_DATA.coreLoads
              .slice(6)
              .map(
                (v, i) =>
                  `<span class="cpu-core-bar" role="img" aria-label="Core ${i + 7}: ${v}%" title="Core ${i + 7}: ${v}%"${v > 60 ? ' data-hot="true"' : ''}><i style="height:${v}%"></i></span>`
              )
              .join('')}
          </div>
          <span class="np-caps">Efficiency</span>
        </div>
      </div>
      <section aria-label="Top apps by CPU">
        <div class="np-caps">Top apps by CPU</div>
        <ol class="app-list">
          ${CPU_DATA.topApps
            .map(
              (a) => `<li>
                <span class="app-rank">${a.rank}</span>
                <span class="app-tile t${a.tone}" aria-hidden="true">${esc(a.initials)}</span>
                <span class="app-name" title="${esc(a.name)}">${esc(a.name)}</span>
                <span class="app-bar-track" aria-hidden="true"><i style="width:${((a.val / maxApp) * 100).toFixed(0)}%"></i></span>
                <span class="app-val">${a.val.toFixed(1)}%</span>
              </li>`
            )
            .join('')}
        </ol>
      </section>
      <footer class="np-footer">
        <div class="np-footer-row"><button type="button" class="np-btn">Open Activity Monitor <span aria-hidden="true">↗</span></button></div>
      </footer>
    </div>`;
  }

  function renderMemoryPanel(themeShort, polarity, opts) {
    const o = opts || {};
    const panelId = o.id ? ` id="${esc(o.id)}"` : '';
    const isLight = polarity === 'light' ? ' is-light' : '';

    if (o.mode === 'unavailable') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="memory"${panelId}>
        <div class="np-head"><div><h3 class="np-title">Memory</h3><p class="np-subtitle">Used out of installed</p></div><span class="np-chip">Pressure unavailable</span></div>
        <div class="np-hero"><strong>—</strong><span class="np-hero-meta">Installed memory unavailable<br/>Swap —</span></div>
        <div><div class="np-caps">Top apps by memory</div><p class="np-empty">Measuring app memory… · No apps using memory</p></div>
      </div>`;
    }

    if (o.mode === 'warning') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="memory"${panelId}>
        <div class="np-head">
          <div><h3 class="np-title">Memory</h3><p class="np-subtitle">Used out of installed</p></div>
          <span class="np-chip" data-tone="warn">Pressure warning</span>
        </div>
        <div class="np-hero"><strong>13.4<small>GB</small></strong><span class="np-hero-meta">of 16 GB<br/>Swap 3.1 of 4 GB</span></div>
        <div class="mem-track" aria-hidden="true">
          <span class="mem-seg-apps" style="width:48%"></span>
          <span class="mem-seg-wired" style="width:16%"></span>
          <span class="mem-seg-compressed" style="width:14%"></span>
          <span class="mem-seg-cached" style="width:6%"></span>
        </div>
      </div>`;
    }

    if (o.mode === 'critical') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="memory"${panelId}>
        <div class="np-head">
          <div><h3 class="np-title">Memory</h3><p class="np-subtitle">Used out of installed</p></div>
          <span class="np-chip" data-tone="bad">Critical pressure</span>
        </div>
        <div class="np-hero is-low"><strong>15.2<small>GB</small></strong><span class="np-hero-meta">of 16 GB<br/>Swap 3.8 of 4 GB</span></div>
        <div class="mem-track" aria-hidden="true">
          <span class="mem-seg-apps" style="width:58%"></span>
          <span class="mem-seg-wired" style="width:17%"></span>
          <span class="mem-seg-compressed" style="width:16%"></span>
          <span class="mem-seg-cached" style="width:4%"></span>
        </div>
      </div>`;
    }

    if (o.mode === 'windows-linux') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="memory"${panelId}>
        <div class="np-head">
          <div><h3 class="np-title">Memory</h3><p class="np-subtitle">Used out of installed</p></div>
        </div>
        <div class="np-hero"><strong>9.8<small>GB</small></strong><span class="np-hero-meta">of 16 GB<br/>Page file 1.4 of 4 GB</span></div>
        <div class="mem-track" aria-hidden="true">
          <span class="mem-seg-apps" style="width:61.2%"></span>
        </div>
        <span style="font-size:10.5px;color:var(--p-ink-m)">Windows &amp; Linux: single used bar, no pressure chip; Page file (Windows) / Swap (Linux) shown only when active.</span>
        <footer class="np-footer">
          <div class="np-footer-row"><button type="button" class="np-btn">Open Task Manager <span aria-hidden="true">↗</span></button></div>
        </footer>
      </div>`;
    }

    const inspIdx = o.inspectIdx != null ? o.inspectIdx : 29;
    const chart = renderHistoryChartSvg(MEMORY_DATA.samplesGb, MEMORY_DATA.totalGb, {
      themeShort,
      showHalfGrid: false,
      showAvgLine: false,
      showNowDot: true,
      inspectIdx: inspIdx,
    });
    const secsAgo = (MEMORY_DATA.samplesGb.length - 1 - inspIdx) * 2;
    const inspVal = MEMORY_DATA.samplesGb[inspIdx].toFixed(1);
    const inspLabel = secsAgo === 0 ? `now: ${inspVal} GB` : `${secsAgo} s ago: ${inspVal} GB`;
    const maxApp = MEMORY_DATA.topApps[0].val;

    return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="memory"${panelId}>
      <div class="np-head">
        <div>
          <h3 class="np-title" tabindex="-1">Memory</h3>
          <p class="np-subtitle">Used out of installed</p>
        </div>
        <span class="np-chip" data-tone="ok">${MEMORY_DATA.pressureLabel}</span>
      </div>
      <div class="np-hero">
        <strong>${MEMORY_DATA.usedGb.toFixed(1)}<small>GB</small></strong>
        <span class="np-hero-meta">of ${MEMORY_DATA.totalGb} GB<br/>Swap ${MEMORY_DATA.swapUsedGb.toFixed(1)} of ${MEMORY_DATA.swapTotalGb} GB</span>
      </div>
      <div class="mem-track" aria-hidden="true">
        ${MEMORY_DATA.breakdown.map((b) => `<span class="mem-seg-${b.key}" style="width:${b.pct}%"></span>`).join('')}
      </div>
      <dl class="mem-dl">
        ${MEMORY_DATA.breakdown
          .map(
            (b) => `<div class="mem-dl-item"><dt data-part="${b.key}">${esc(b.label)}</dt><dd>${b.gb.toFixed(1)} GB</dd></div>`
          )
          .join('')}
      </dl>
      <div class="np-chart-box" data-chart="memory" data-chart-theme="${themeShort}">
        <div class="np-chart-head">
          <span>${MEMORY_DATA.totalGb} GB</span>
          <span class="np-chart-inspect" data-chart-readout>${esc(inspLabel)}</span>
          <span>peak ${chart.peak.toFixed(1)} GB</span>
        </div>
        <div class="np-chart-svg-wrap" role="slider" tabindex="0" aria-label="Memory use over the last minute" aria-valuemin="0" aria-valuemax="29" aria-valuenow="${inspIdx}" aria-valuetext="${esc(inspLabel)}" data-chart-slider="memory">
          ${chart.html}
        </div>
        <div class="np-chart-axis">
          <span>1 min ago</span>
          <span>now</span>
        </div>
      </div>
      <section aria-label="Top apps by memory">
        <div class="np-caps">Top apps by memory</div>
        <ol class="app-list">
          ${MEMORY_DATA.topApps
            .map(
              (a) => `<li>
                <span class="app-rank">${a.rank}</span>
                <span class="app-tile t${a.tone}" aria-hidden="true">${esc(a.initials)}</span>
                <span class="app-name" title="${esc(a.name)}">${esc(a.name)}</span>
                <span class="app-bar-track" aria-hidden="true"><i style="width:${((a.val / maxApp) * 100).toFixed(0)}%"></i></span>
                <span class="app-val">${a.val.toFixed(1)} GB</span>
              </li>`
            )
            .join('')}
        </ol>
      </section>
      <footer class="np-footer">
        <div class="np-footer-row"><button type="button" class="np-btn">Open Activity Monitor <span aria-hidden="true">↗</span></button></div>
      </footer>
    </div>`;
  }

  function renderBatteryPanel(themeShort, polarity, opts) {
    const o = opts || {};
    const panelId = o.id ? ` id="${esc(o.id)}"` : '';
    const isLight = polarity === 'light' ? ' is-light' : '';

    if (o.mode === 'nobattery') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="battery"${panelId}>
        <div class="np-head"><div><h3 class="np-title">Battery</h3></div></div>
        <p class="np-empty">No battery</p>
      </div>`;
    }
    if (o.mode === 'low') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="battery"${panelId}>
        <div class="np-head">
          <div><h3 class="np-title">Battery</h3><p class="np-subtitle">Battery</p></div>
          <span class="np-chip" data-tone="bad">Low battery</span>
        </div>
        <div class="np-card">
          <div class="np-hero is-low"><strong>16<small>%</small></strong><span class="np-hero-meta">On battery · about 55 min left</span></div>
          <div class="bat-gauge is-low"><i style="width:16%"></i></div>
        </div>
        <dl class="bat-facts">
          <div class="bat-facts-row"><dt>Condition</dt><dd style="color:var(--p-warn)">Service recommended</dd></div>
        </dl>
      </div>`;
    }
    if (o.mode === 'chips-macos') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="battery"${panelId}>
        <div class="np-head">
          <div><h3 class="np-title">Battery</h3><p class="np-subtitle">Power adapter · macOS states</p></div>
          <span class="np-chip" data-tone="ok">Fully charged</span>
        </div>
        <div class="np-card">
          <div class="np-hero"><strong>100<small>%</small></strong><span class="np-hero-meta">Fully charged</span></div>
          <div class="bat-gauge"><i style="width:100%"></i></div>
        </div>
        <div style="display:flex;flex-wrap:wrap;gap:6px">
          <span class="np-chip" data-tone="ok">On power</span>
          <span class="np-chip">On battery</span>
          <span class="np-chip" data-tone="ok">Charging</span>
        </div>
        <ul class="ai-msg-list">
          <li><strong>On power:</strong> On power · not charging</li>
          <li><strong>Estimating (AC):</strong> Charging · estimating time</li>
          <li><strong>Estimating (DC):</strong> On battery · estimating time</li>
        </ul>
      </div>`;
    }
    if (o.mode === 'win-linux') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="battery"${panelId}>
        <div class="np-head">
          <div><h3 class="np-title">Battery</h3><p class="np-subtitle">Windows &amp; Linux (no estimate)</p></div>
          <span class="np-chip" data-tone="ok">Plugged in</span>
        </div>
        <div class="np-card">
          <div class="np-hero"><strong>80<small>%</small></strong><span class="np-hero-meta">Plugged in · not charging</span></div>
          <div class="bat-gauge"><i style="width:80%"></i></div>
        </div>
        <ul class="ai-msg-list">
          <li><strong>Charging:</strong> Charging</li>
          <li><strong>Discharging:</strong> On battery</li>
          <li><strong>Held charge:</strong> Plugged in · not charging</li>
        </ul>
      </div>`;
    }

    return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="battery"${panelId}>
      <div class="np-head">
        <div>
          <h3 class="np-title" tabindex="-1">Battery</h3>
          <p class="np-subtitle">${esc(BATTERY_DATA.subtitle)}</p>
        </div>
        <span class="np-chip" data-tone="ok">${esc(BATTERY_DATA.chip)}</span>
      </div>
      <div class="np-card">
        <div class="np-hero">
          <strong>${BATTERY_DATA.percent}<small>%</small></strong>
          <span class="np-hero-meta">${esc(BATTERY_DATA.statusLine)}</span>
        </div>
        <div class="bat-gauge" aria-hidden="true"><i style="width:${BATTERY_DATA.percent}%"></i></div>
      </div>
      <figure style="margin:0;display:flex;flex-direction:column;gap:5px" aria-label="Charge over the last 12 hours">
        <div class="bat-hist-head">
          <span class="np-caps">Last 12 hours</span>
          <span class="bat-hist-key"><span data-s="charging">Charging</span><span data-s="battery">On battery</span></span>
        </div>
        <div class="bat-hist-bars" aria-hidden="true">
          ${BATTERY_DATA.history.map((b) => `<i data-state="${b.state}" style="height:${b.pct}%"></i>`).join('')}
        </div>
        <figcaption class="np-chart-axis"><span>12 h ago</span><span>6 h</span><span>Now</span></figcaption>
      </figure>
      <dl class="bat-facts">
        ${BATTERY_DATA.health
          .map(
            (h) => `<div class="bat-facts-row">
              <dt>${esc(h.name)}</dt>
              <dd>${esc(h.value)}${h.bar != null ? `<span class="bat-mini-bar" aria-hidden="true"><i style="width:${h.bar}%"></i></span>` : ''}</dd>
            </div>`
          )
          .join('')}
      </dl>
      <div class="bat-awake">
        ${ICONS.cup(14)}
        <span>Keeping the display awake for ${esc(BATTERY_DATA.awake.duration)}</span>
        <span class="bat-awake-stop"><kbd class="np-kbd">${BATTERY_DATA.awake.stopChord}</kbd> stops</span>
      </div>
    </div>`;
  }

  function renderSoundPanel(themeShort, polarity, state, opts) {
    const o = opts || {};
    const panelId = o.id ? ` id="${esc(o.id)}"` : '';
    const isLight = polarity === 'light' ? ' is-light' : '';

    if (o.mode === 'no-output') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="sound"${panelId}>
        <div class="np-head"><div><h3 class="np-title">Sound</h3><p class="np-subtitle">No sound output</p></div></div>
        <div class="np-card">
          <div class="snd-row">
            <button type="button" class="np-btn np-btn-sq" disabled aria-label="Mute">${ICONS.volume(true, 14)}</button>
            <input type="range" class="snd-slider" min="0" max="100" value="0" disabled style="--p:0%" aria-label="Volume" />
            <span class="snd-val">—</span>
          </div>
          <p class="np-alert" role="alert">There is no default sound output.</p>
        </div>
      </div>`;
    }

    if (o.mode === 'error') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="sound"${panelId}>
        <div class="np-head"><div><h3 class="np-title">Sound</h3><p class="np-subtitle">LG UltraFine HDMI</p></div></div>
        <div class="np-card">
          <div class="snd-row">
            <button type="button" class="np-btn np-btn-sq" disabled aria-label="Mute">${ICONS.volume(false, 14)}</button>
            <input type="range" class="snd-slider" min="0" max="100" value="50" disabled style="--p:50%" aria-label="Volume" />
            <span class="snd-val">—</span>
          </div>
          <p class="np-alert" role="alert">This output has no volume control.</p>
        </div>
      </div>`;
    }

    if (o.mode === 'errors-all') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="sound"${panelId}>
        <div class="np-head"><div><h3 class="np-title">Sound</h3><p class="np-subtitle">Device &amp; service alerts</p></div></div>
        <div style="display:flex;flex-direction:column;gap:6px">
          <p class="np-alert" role="alert" style="margin:0">The default sound output has changed.</p>
          <p class="np-alert" role="alert" style="margin:0">Could not change volume for this output.</p>
          <p class="np-alert" role="alert" style="margin:0">The sound service refused the request.</p>
        </div>
      </div>`;
    }

    if (o.mode === 'single') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="sound"${panelId}>
        <div class="np-head"><div><h3 class="np-title">Sound</h3><p class="np-subtitle">Output name unavailable</p></div></div>
        <div class="np-card">
          <div class="snd-row">
            <button type="button" class="np-btn np-btn-sq" aria-label="Mute" title="Mute">${ICONS.volume(false, 14)}</button>
            <input type="range" class="snd-slider" min="0" max="100" value="62" style="--p:62%" aria-label="Volume" />
            <span class="snd-val">62%</span>
          </div>
        </div>
      </div>`;
    }

    const vol = state.volume;
    const muted = state.muted;
    const curOut = SOUND_DATA.outputs.find((x) => x.id === state.outputId) || SOUND_DATA.outputs[0];

    return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="sound"${panelId}>
      <div class="np-head">
        <div>
          <h3 class="np-title" tabindex="-1">Sound</h3>
          <p class="np-subtitle" data-sound-subtitle>${esc(curOut.name)}</p>
        </div>
      </div>
      <div class="np-card">
        <div class="snd-row">
          <button type="button" class="np-btn np-btn-sq" data-action="sound-mute" aria-label="Mute" aria-pressed="${muted}" title="${muted ? 'Unmute' : 'Mute'}">
            ${ICONS.volume(muted, 14)}
          </button>
          <input type="range" class="snd-slider" data-action="sound-slider" min="0" max="100" value="${vol}" style="--p:${vol}%"${muted ? ' data-muted="true"' : ''} aria-label="Volume" aria-valuetext="${vol}%" />
          <span class="snd-val" data-sound-val>${vol}%</span>
        </div>
      </div>
      <section aria-label="Output devices">
        <div class="np-caps">Output</div>
        <ul class="snd-outputs" role="list">
          ${SOUND_DATA.outputs
            .map(
              (out) => `<li>
                <button type="button" class="snd-output-btn" data-action="sound-output" data-output-id="${out.id}" aria-pressed="${out.id === curOut.id}" title="${esc(out.name)}">
                  ${ICONS.outputGlyph(out.name, 14)}
                  <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(out.name)}</span>
                  <span class="snd-output-check" aria-hidden="true">${ICONS.check(13)}</span>
                </button>
              </li>`
            )
            .join('')}
        </ul>
      </section>
    </div>`;
  }

  function renderClockPanel(themeShort, polarity, state, opts) {
    const o = opts || {};
    const panelId = o.id ? ` id="${esc(o.id)}"` : '';
    const isLight = polarity === 'light' ? ' is-light' : '';

    if (o.mode === 'unavailable') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="clock"${panelId}>
        <h3 class="sr-only">Clock</h3>
        <p class="np-empty">Clock unavailable</p>
      </div>`;
    }

    const offset = state.calOffset || 0;
    const cal = buildCalendarMonth(offset);

    return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="clock"${panelId}>
      <h3 class="sr-only np-title" tabindex="-1">Clock</h3>
      <div class="clk-today">
        <time class="clk-big-time" datetime="2026-12-14T09:41:00">09:41</time>
        <div class="clk-date-stack">
          <strong>Monday 14 December</strong>
          <span>Week 51</span>
        </div>
      </div>
      <section aria-label="Calendar" style="display:flex;flex-direction:column;gap:8px">
        <div class="clk-month-head">
          <h4 aria-live="polite">${esc(cal.title)}</h4>
          <button type="button" class="np-btn" data-action="cal-today"${offset === 0 ? ' aria-disabled="true" disabled' : ''}>Today</button>
          <button type="button" class="np-btn np-btn-sq" data-action="cal-prev" aria-label="Previous month">${ICONS.chevLeft(13)}</button>
          <button type="button" class="np-btn np-btn-sq" data-action="cal-next" aria-label="Next month">${ICONS.chevRight(13)}</button>
        </div>
        <table class="clk-table">
          <thead>
            <tr>
              <th scope="col"><abbr title="ISO week">Wk</abbr></th>
              ${WEEKDAYS_2.map((w) => `<th scope="col">${w}</th>`).join('')}
            </tr>
          </thead>
          <tbody>
            ${cal.weeks
              .map(
                (row) => `<tr>
                  <th scope="row" class="clk-wk" aria-label="Week ${row.wk}">${row.wk}</th>
                  ${row.days
                    .map(
                      (d) =>
                        `<td aria-label="${esc(d.label)}"${d.isToday ? ' aria-current="date"' : ''}${!d.inMonth ? ' data-outside="true"' : ''}><span>${d.day}</span></td>`
                    )
                    .join('')}
                </tr>`
              )
              .join('')}
          </tbody>
        </table>
      </section>
    </div>`;
  }

  function renderAiPanel(themeShort, polarity, state, opts) {
    const o = opts || {};
    const panelId = o.id ? ` id="${esc(o.id)}"` : '';
    const isLight = polarity === 'light' ? ' is-light' : '';
    const mode = o.mode || 'normal';
    const checking = mode === 'checking' || !!(state && state.aiChecking);

    if (mode === 'not-configured') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="ai"${panelId}>
        <div class="np-head"><div><h3 class="np-title">AI usage</h3></div></div>
        <div class="np-card">
          <p style="margin:0;font-size:12px;color:var(--p-ink-m)">
            Add accounts to check on the <button type="button" class="ai-link-btn">Workspace bar page</button>. Nimble uses your sign-ins on this computer.
          </p>
        </div>
      </div>`;
    }

    if (mode === 'waiting-429') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="ai"${panelId}>
        <div class="np-head">
          <div><h3 class="np-title">AI usage</h3><p class="np-subtitle">Checked 12 min ago</p></div>
          <button type="button" class="np-btn">${ICONS.refresh(12)} Refresh</button>
        </div>
        <div class="ai-cols np-caps" aria-hidden="true"><span>Limit</span><span></span><span>Left</span><span>Resets in</span></div>
        <div class="ai-acct-list">
          <section class="ai-acct" data-status="stale" aria-label="Claude · Personal">
            <header class="ai-acct-head">
              <span class="ai-acct-tile">${providerMarkSvg('claude', 13)}</span>
              <h4 class="ai-acct-name">Claude · Personal</h4>
              <span class="ai-plan-chip">Max 5x</span>
              <span class="ai-stale-badge" title="Checked 12 min ago">Waiting · 429</span>
            </header>
            <ul class="ai-limit-list">
              <li class="ai-limit-item" data-tone="warn">
                <div class="ai-limit-row">
                  <span class="ai-limit-name">Session<em>5 h</em></span>
                  <div class="ai-meter" role="img" aria-label="Session 5 h: 58% left, 12% behind pace"><span class="ai-meter-fill" style="width:58%"></span><span class="ai-pace-tick" style="left:70%"></span></div>
                  <strong class="ai-limit-pct">58%</strong>
                  <span class="ai-limit-reset">2 h 10 min</span>
                </div>
              </li>
            </ul>
            <p class="np-note-warn" style="margin:0">Claude is limiting usage checks, so Nimble is waiting. Next check at 10:52.</p>
          </section>
        </div>
      </div>`;
    }

    if (mode === 'critical-signin') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="ai"${panelId}>
        <div class="np-head">
          <div><h3 class="np-title">AI usage</h3><p class="np-subtitle">Checked at an unknown time</p></div>
          <button type="button" class="np-btn">${ICONS.refresh(12)} Refresh</button>
        </div>
        <div class="ai-cols np-caps" aria-hidden="true"><span>Limit</span><span></span><span>Left</span><span>Resets in</span></div>
        <div class="ai-acct-list">
          <section class="ai-acct" aria-label="Claude · Personal">
            <header class="ai-acct-head">
              <span class="ai-acct-tile">${providerMarkSvg('claude', 13)}</span>
              <h4 class="ai-acct-name">Claude · Personal</h4>
              <span class="ai-plan-chip">Max 5x</span>
            </header>
            <ul class="ai-limit-list">
              <li class="ai-limit-item" data-tone="bad">
                <div class="ai-limit-row">
                  <span class="ai-limit-name">Session<em>5 h</em></span>
                  <div class="ai-meter" role="img" aria-label="Session 5 h: 8% left, 38% behind pace"><span class="ai-meter-fill" style="width:8%"></span><span class="ai-pace-tick" style="left:46%"></span></div>
                  <strong class="ai-limit-pct">8%</strong>
                  <span class="ai-limit-reset">42 min</span>
                </div>
                <div class="ai-pace-callout is-bad">
                  <span>38% behind pace · runs out at 10:02</span>
                  <span class="ai-pace-legend">| even pace</span>
                </div>
              </li>
              <li class="ai-limit-item" data-tone="ok">
                <div class="ai-limit-row">
                  <span class="ai-limit-name">Weekly · OAuth apps</span>
                  <div class="ai-meter" role="img" aria-label="Weekly · OAuth apps: 44% left"><span class="ai-meter-fill" style="width:44%"></span><span class="ai-pace-tick" style="left:42%"></span></div>
                  <strong class="ai-limit-pct">44%</strong>
                  <span class="ai-limit-reset">now</span>
                </div>
              </li>
            </ul>
          </section>
          <section class="ai-acct" aria-label="Codex · Work">
            <header class="ai-acct-head">
              <span class="ai-acct-tile">${providerMarkSvg('codex', 13)}</span>
              <h4 class="ai-acct-name">Codex · Work</h4>
              <span class="ai-plan-chip">Plus</span>
              <span class="ai-signin-badge">Needs sign-in</span>
              <span class="ai-resets-chip is-none">${ICONS.refresh(11)} No resets</span>
            </header>
            <p style="margin:0;font-size:11.5px;color:var(--p-ink-m)">
              No reading. Reconnect Work on the <button type="button" class="ai-link-btn">Workspace bar page</button> to check limits.
              <button type="button" class="ai-link-btn" style="margin-left:6px">Reconnect →</button>
            </p>
          </section>
        </div>
      </div>`;
    }

    if (mode === 'errors') {
      return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="ai"${panelId}>
        <div class="np-head">
          <div><h3 class="np-title">AI usage</h3><p class="np-subtitle">Checked just now</p></div>
          <button type="button" class="np-btn">${ICONS.refresh(12)} Refresh</button>
        </div>
        <p class="np-alert" role="alert" style="margin:0">Claude returned HTTP 500.</p>
        <div>
          <div class="np-caps" style="margin-bottom:5px">All provider status messages (PANELS.md §8)</div>
          <ul class="ai-msg-list">
            ${AI_ERROR_MESSAGES.map((m) => {
              const cls = /429|waiting/.test(m) ? 'is-warn' : /HTTP 500|timed out|Could not|Reconnect/.test(m) ? 'is-bad' : '';
              return `<li class="${cls}">${esc(m)}</li>`;
            }).join('')}
          </ul>
        </div>
      </div>`;
    }

    const accountsHtml = AI_DATA.accounts
      .map((acct) => {
        const isStale = acct.status === 'stale';
        let lastGroup = null;
        const rowsHtml = acct.limits
          .map((lim) => {
            const grpHtml = lim.group && lim.group !== lastGroup ? `<li class="ai-group-label">${esc(lim.group)}</li>` : '';
            lastGroup = lim.group || null;
            const aria = lim.unlimited
              ? `${lim.name}`
              : `${lim.group ? lim.group + ' · ' : ''}${lim.name}${lim.window ? ' ' + lim.window : ''}: ${lim.remaining}% left${lim.behind ? `, ${lim.behind}% behind pace` : ''}`;
            const paceCallout =
              lim.behind > 0
                ? `<div class="ai-pace-callout${lim.tone === 'bad' ? ' is-bad' : ''}">
                    <span>${lim.behind}% behind pace · runs out at ${esc(lim.runsOutAt)}</span>
                    <span class="ai-pace-legend">| even pace</span>
                  </div>`
                : '';
            if (lim.unlimited) {
              return `${grpHtml}<li class="ai-limit-item" data-tone="ok">
                <div class="ai-limit-row">
                  <span class="ai-limit-name" title="${esc(lim.name)}">${esc(lim.name)}</span>
                  <div class="ai-unlimited-track" role="img" aria-label="Unlimited">Unlimited</div>
                  <span class="ai-limit-reset">${esc(lim.resetsIn)}</span>
                </div>
              </li>`;
            }
            return `${grpHtml}<li class="ai-limit-item" data-tone="${lim.tone}">
              <div class="ai-limit-row">
                <span class="ai-limit-name" title="${esc(aria)}">${esc(lim.name)}${lim.window ? `<em>${esc(lim.window)}</em>` : ''}</span>
                <div class="ai-meter" role="img" aria-label="${esc(aria)}">
                  <span class="ai-meter-fill" style="width:${lim.remaining}%"></span>
                  ${lim.pace != null ? `<span class="ai-pace-tick" style="left:${lim.pace}%" title="Even pace (${lim.pace}%)"></span>` : ''}
                </div>
                <strong class="ai-limit-pct">${lim.remaining}%</strong>
                <span class="ai-limit-reset">${esc(lim.resetsIn)}</span>
              </div>
              ${paceCallout}
            </li>`;
          })
          .join('');

        return `<section class="ai-acct" data-status="${acct.status}" aria-label="${esc(acct.name)}">
          <header class="ai-acct-head">
            <span class="ai-acct-tile">${providerMarkSvg(acct.provider, 13)}</span>
            <h4 class="ai-acct-name">${esc(acct.name)}</h4>
            <span class="ai-plan-chip">${esc(acct.plan)}</span>
            ${isStale ? `<span class="ai-stale-badge" title="${esc(acct.checkedText)}">Stale · ${acct.ageMinutes} min ago</span>` : ''}
            ${
              acct.resets != null
                ? `<span class="ai-resets-chip" title="Limit resets you can use now">${ICONS.refresh(11)} ${acct.resets} resets available</span>`
                : ''
            }
          </header>
          <ul class="ai-limit-list">${rowsHtml}</ul>
        </section>`;
      })
      .join('');

    return `<div class="npanel${isLight}" data-ptheme="${themeShort}" data-pkind="ai"${panelId}>
      <div class="np-head">
        <div>
          <h3 class="np-title" tabindex="-1">AI usage</h3>
          <p class="np-subtitle">${checking ? 'Checking accounts…' : AI_DATA.checkedLabel}</p>
        </div>
        <button type="button" class="np-btn" data-action="ai-refresh"${checking ? ' aria-disabled="true" disabled' : ''}>
          ${ICONS.refresh(12)} ${checking ? 'Checking…' : 'Refresh'}
        </button>
      </div>
      <div class="ai-cols np-caps" aria-hidden="true"><span>Limit</span><span></span><span>Left</span><span>Resets in</span></div>
      <div class="ai-acct-list">${accountsHtml}</div>
    </div>`;
  }

  /* --- Render Workspace Buttons Track --- */
  function renderWsButtons(wsList, activeWs, isVertical, opts) {
    const o = opts || {};
    return `<div class="nbar-ws-track${isVertical ? ' is-vertical' : ''}${o.extraClass ? ' ' + o.extraClass : ''}" data-ws-track>
      <span class="nbar-ws-indicator" data-ws-indicator aria-hidden="true"></span>
      ${wsList
        .map((ws) => {
          const isCur = ws.id === activeWs;
          const tip = `Workspace ${ws.name} · ${isCur ? 'Current on this display.' : ws.showingElsewhere ? 'Showing on another display.' : ''} ${ws.windows} ${ws.windows === 1 ? 'window' : 'windows'}`;
          return `<button type="button" class="nbar-ws-btn" data-action="ws-click" data-ws="${ws.id}" aria-label="Workspace ${esc(ws.name)}" title="${esc(tip)}"${isCur ? ' aria-current="true"' : ''}${ws.occupied ? ' data-occupied="true"' : ''}${ws.showingElsewhere ? ' data-showing-elsewhere="true"' : ''}>${ws.num}</button>`;
        })
        .join('')}
      ${o.overflowCount ? `<button type="button" class="nbar-ws-btn" data-action="ws-overflow" aria-label="${o.overflowCount} more Workspaces" title="${o.overflowCount} more Workspaces">+${o.overflowCount}</button>` : ''}
    </div>`;
  }

  /* --- Render Themed Bar for Any Theme × Edge × Display --- */
  function renderBar(theme, opts) {
    const { edge, display, polarity, activeWs, aiMode, volume, muted, awake, openPanel } = opts;
    const isVert = edge === 'left' || edge === 'right';
    const isNotchedTop = display === 'macbook' && edge === 'top';
    const isLight = polarity === 'light' ? ' is-light' : '';
    const ws = WORKSPACES.find((w) => w.id === activeWs) || WORKSPACES[0];
    const exp = (k) => (openPanel === k ? ' aria-expanded="true"' : '');

    const frontAppHtml = `<span class="nbar-front" title="${esc(ws.frontApp.name)} — ${esc(ws.frontApp.title)}">
      ${ICONS.app(ws.frontApp.name, 14)}
      ${!isVert ? `<span class="nbar-front-name">${esc(ws.frontApp.name)}</span>` : ''}
    </span>`;

    // Display awake cup: clean centred icon on rails (no "Awk" text), amber chip in Aurora
    const awakeBtn = awake
      ? `<button type="button" class="nbar-reading is-awake${theme.shortId === 'aurora' ? ' ir-chip ir-chip-awake' : theme.shortId === 'capsule' ? ' pr-reading' : ''}${isVert ? ' is-vertical' : ''}" data-action="awake-off" aria-label="Let the display sleep" title="Display is kept awake for ${esc(BATTERY_DATA.awake.duration)}. Click to let it sleep.">${ICONS.cup(isVert ? 15 : 14)}</button>`
      : '';

    const cpuBtn = `<button type="button" class="nbar-reading${theme.shortId === 'aurora' ? ' ir-chip ir-chip-cpu' : theme.shortId === 'capsule' ? ' pr-reading' : ''}${isVert ? ' is-vertical' : ''}" data-action="panel-toggle" data-panel="cpu" aria-label="CPU: ${CPU_DATA.percent}%"${exp('cpu')}>${ICONS.cpu(14)}<span class="r-val">${CPU_DATA.percent}%</span></button>`;

    const memBtn = `<button type="button" class="nbar-reading${theme.shortId === 'aurora' ? ' ir-chip ir-chip-mem' : theme.shortId === 'capsule' ? ' pr-reading' : ''}${isVert ? ' is-vertical' : ''}" data-action="panel-toggle" data-panel="memory" aria-label="Memory: ${MEMORY_DATA.percent}%"${exp('memory')}>${ICONS.memory(14)}<span class="r-val">${MEMORY_DATA.percent}%</span></button>`;

    const batBtn = `<button type="button" class="nbar-reading is-charging${theme.shortId === 'aurora' ? ' ir-chip ir-chip-bat' : theme.shortId === 'capsule' ? ' pr-reading' : ''}${isVert ? ' is-vertical' : ''}" data-action="panel-toggle" data-panel="battery" aria-label="Battery: ${BATTERY_DATA.percent}%, charging"${exp('battery')}>${ICONS.battery(BATTERY_DATA.percent, 'charging', 16)}<span class="r-val">${BATTERY_DATA.percent}%</span></button>`;

    const volBtn = `<button type="button" class="nbar-reading${muted ? ' is-muted' : ''}${theme.shortId === 'aurora' ? ' ir-chip ir-chip-vol' : theme.shortId === 'capsule' ? ' pr-reading' : ''}${isVert ? ' is-vertical' : ''}" data-action="panel-toggle" data-panel="sound" aria-label="Volume: ${muted ? 'muted' : volume + '%'}"${exp('sound')}>${ICONS.volume(muted, 14)}<span class="r-val">${volume}%</span></button>`;

    // AI capsule: compact 4-mark on notched top & Dynamic Capsule (never drops accounts!), 2x2 rail grid on vertical rails
    const aiCompact = theme.shortId === 'capsule' || isNotchedTop;
    const aiBtn = `<button type="button" class="nbar-reading${theme.shortId === 'aurora' ? ' ir-chip ir-chip-ai' : theme.shortId === 'capsule' ? ' pr-ai-chip' : ''}${isVert ? ' is-vertical' : ''}" data-action="panel-toggle" data-panel="ai" aria-label="AI usage: 58% left (Claude 5-hour), 2 min old"${exp('ai')}>${renderAiCapsuleContent(aiMode, { vertical: isVert, compact: aiCompact, behindPace: true })}</button>`;

    const clockStacked = `<span class="nbar-clock-stacked"><span class="ck-h">09</span><span class="ck-m">41</span></span>`;

    /* --- 1. MONOLITH --- */
    if (theme.shortId === 'monolith') {
      if (isVert) {
        const showWsInVert = display !== 'macbook';
        return `<div class="nbar theme-monolith bar-vert edge-${edge}${isLight}" role="toolbar" aria-label="Monolith bar">
          <div class="nm-side-group">
            ${showWsInVert ? `<div class="nm-side-cap">${renderWsButtons(WORKSPACES, activeWs, true)}</div>` : ''}
            <div class="nm-side-cap"><span class="nm-side-app" title="${esc(ws.frontApp.name)} — ${esc(ws.frontApp.title)}">${ICONS.app(ws.frontApp.name, 16)}</span></div>
            <div class="nm-side-cap">${aiBtn}</div>
          </div>
          <div class="nm-side-group">
            <div class="nm-side-cap">${cpuBtn}${memBtn}</div>
            <div class="nm-side-cap">${awakeBtn}${batBtn}${volBtn}</div>
            <div class="nm-side-cap">
              <button type="button" class="nbar-reading is-vertical nm-side-clock" data-action="panel-toggle" data-panel="clock" aria-label="Clock: Mon 14 Dec 09:41"${exp('clock')}>${clockStacked}</button>
            </div>
          </div>
        </div>`;
      }

      const hideCenterOnMacBottom = display === 'macbook' && edge === 'bottom';
      const centerSlot = isNotchedTop
        ? `<div class="nm-sleeve" data-ws-sleeve>
            <div class="nm-notch-track" data-ws-track>
              <span class="nbar-ws-indicator" data-ws-indicator aria-hidden="true"></span>
              <div class="nm-ws-half-left">
                ${WORKSPACES.slice(0, 3)
                  .map(
                    (w) =>
                      `<button type="button" class="nbar-ws-btn" data-action="ws-click" data-ws="${w.id}" aria-label="Workspace ${esc(w.name)}"${w.id === activeWs ? ' aria-current="true"' : ''}${w.occupied ? ' data-occupied="true"' : ''}${w.showingElsewhere ? ' data-showing-elsewhere="true"' : ''}>${w.num}</button>`
                  )
                  .join('')}
              </div>
              <div class="nm-cam-gap" aria-hidden="true"></div>
              <div class="nm-ws-half-right">
                ${WORKSPACES.slice(3)
                  .map(
                    (w) =>
                      `<button type="button" class="nbar-ws-btn" data-action="ws-click" data-ws="${w.id}" aria-label="Workspace ${esc(w.name)}"${w.id === activeWs ? ' aria-current="true"' : ''}${w.occupied ? ' data-occupied="true"' : ''}${w.showingElsewhere ? ' data-showing-elsewhere="true"' : ''}>${w.num}</button>`
                  )
                  .join('')}
              </div>
            </div>
          </div>`
        : hideCenterOnMacBottom
          ? `<div aria-hidden="true"></div>`
          : `<div class="nm-nonotch-tab">${renderWsButtons(WORKSPACES, activeWs, false)}</div>`;

      return `<div class="nbar theme-monolith bar-horiz edge-${edge}${isLight}" role="toolbar" aria-label="Monolith bar">
        <div class="nm-zone-left">
          <div class="nm-cap nm-cap-front">${frontAppHtml}</div>
          <div class="nm-cap">${aiBtn}</div>
        </div>
        ${centerSlot}
        <div class="nm-zone-right">
          <div class="nm-cap">${cpuBtn}${memBtn}</div>
          <div class="nm-cap">${awakeBtn}${batBtn}${volBtn}</div>
          <div class="nm-cap">
            <button type="button" class="nbar-reading" data-action="panel-toggle" data-panel="clock" aria-label="Clock: Mon 14 Dec 09:41"${exp('clock')}>
              <span class="nm-date">Mon 14 Dec</span><span class="nm-time">09:41</span>
            </button>
          </div>
        </div>
      </div>`;
    }

    /* --- 2. VELLUM --- */
    if (theme.shortId === 'vellum') {
      if (isVert) {
        return `<div class="nbar theme-vellum bar-vert edge-${edge}${isLight}" role="toolbar" aria-label="Vellum bar">
          <div class="cm-vert-card">
            <div class="cm-vert-group">${renderWsButtons(WORKSPACES, activeWs, true)}</div>
            <span class="cm-vert-rule" aria-hidden="true"></span>
            <div class="cm-vert-group">
              <span class="nbar-front" title="${esc(ws.frontApp.name)} — ${esc(ws.frontApp.title)}" style="height:28px">${ICONS.app(ws.frontApp.name, 16)}</span>
              ${aiBtn}
            </div>
            <span class="cm-vert-rule" aria-hidden="true"></span>
            <div class="cm-vert-group">
              ${cpuBtn}${memBtn}
              <span class="cm-vert-rule" aria-hidden="true"></span>
              ${awakeBtn}${batBtn}${volBtn}
              <span class="cm-vert-rule" aria-hidden="true"></span>
              <button type="button" class="nbar-reading is-vertical cm-vert-clock" data-action="panel-toggle" data-panel="clock" aria-label="Clock: Mon 14 Dec 09:41"${exp('clock')}>${clockStacked}</button>
            </div>
          </div>
        </div>`;
      }

      if (isNotchedTop) {
        return `<div class="nbar theme-vellum bar-horiz edge-top${isLight}" role="toolbar" aria-label="Vellum bar">
          <div class="cm-notch-split">
            <div class="cm-split-card is-left">
              <div class="cm-left">${frontAppHtml}<span class="cm-sep"></span>${aiBtn}</div>
              <span class="cm-sep"></span>
              <div class="cm-right">${renderWsButtons(WORKSPACES.slice(0, 3), activeWs, false)}</div>
            </div>
            <div aria-hidden="true"></div>
            <div class="cm-split-card is-right">
              <div class="cm-left">${renderWsButtons(WORKSPACES.slice(3), activeWs, false)}</div>
              <span class="cm-sep"></span>
              <div class="cm-right">
                ${cpuBtn}${memBtn}<span class="cm-sep"></span>${awakeBtn}${batBtn}${volBtn}<span class="cm-sep"></span>
                <button type="button" class="nbar-reading" data-action="panel-toggle" data-panel="clock" aria-label="Clock: Mon 14 Dec 09:41"${exp('clock')}>
                  <span style="opacity:.6;margin-right:4px">Mon 14 Dec</span><strong>09:41</strong>
                </button>
              </div>
            </div>
          </div>
        </div>`;
      }

      return `<div class="nbar theme-vellum bar-horiz edge-${edge}${isLight}" role="toolbar" aria-label="Vellum bar">
        <div class="cm-surface">
          <div class="cm-left">
            ${renderWsButtons(WORKSPACES, activeWs, false)}
            <span class="cm-sep"></span>
            ${frontAppHtml}
            <span class="cm-sep"></span>
            ${aiBtn}
          </div>
          <div class="cm-right">
            ${cpuBtn}${memBtn}
            <span class="cm-sep"></span>
            ${awakeBtn}${batBtn}${volBtn}
            <span class="cm-sep"></span>
            <button type="button" class="nbar-reading" data-action="panel-toggle" data-panel="clock" aria-label="Clock: Mon 14 Dec 09:41"${exp('clock')}>
              <span style="opacity:.6;margin-right:4px">Mon 14 Dec</span><strong>09:41</strong>
            </button>
          </div>
        </div>
      </div>`;
    }

    /* --- 3. HYPRGLASS AURORA --- */
    if (theme.shortId === 'aurora') {
      if (isVert) {
        return `<div class="nbar theme-aurora bar-vert edge-${edge}${isLight}" role="toolbar" aria-label="HyprGlass Aurora bar">
          <div class="ir-vert-island">
            <div class="ir-ws-well">${renderWsButtons(WORKSPACES, activeWs, true)}</div>
          </div>
          <div class="ir-vert-island">
            <span class="nbar-front" title="${esc(ws.frontApp.name)} — ${esc(ws.frontApp.title)}" style="height:28px">${ICONS.app(ws.frontApp.name, 16)}</span>
            ${aiBtn}
          </div>
          <div class="ir-vert-island">
            ${cpuBtn}${memBtn}${awakeBtn}${batBtn}${volBtn}
            <button type="button" class="nbar-reading is-vertical ir-vert-clock" data-action="panel-toggle" data-panel="clock" aria-label="Clock: Mon 14 Dec 09:41"${exp('clock')}>${clockStacked}</button>
          </div>
        </div>`;
      }

      if (isNotchedTop) {
        return `<div class="nbar theme-aurora bar-horiz edge-top is-notched-top${isLight}" role="toolbar" aria-label="HyprGlass Aurora bar">
          <div class="ir-flank">
            <div class="ir-island">
              <div class="ir-ws-well">${renderWsButtons(WORKSPACES, activeWs, false)}</div>
              <span class="ir-front-fixed">${frontAppHtml}</span>
            </div>
            <div class="ir-island">${aiBtn}</div>
          </div>
          <div aria-hidden="true"></div>
          <div class="ir-flank is-right">
            <div class="ir-island" style="gap:5px">${cpuBtn}${memBtn}${awakeBtn}${batBtn}${volBtn}</div>
            <div class="ir-island">
              <button type="button" class="nbar-reading ir-clock-btn" data-action="panel-toggle" data-panel="clock" aria-label="Clock: Mon 14 Dec 09:41"${exp('clock')}>
                <span class="ir-clock-date">Mon 14 Dec</span><span class="ir-clock-time">09:41</span>
              </button>
            </div>
          </div>
        </div>`;
      }

      return `<div class="nbar theme-aurora bar-horiz edge-${edge}${isLight}" role="toolbar" aria-label="HyprGlass Aurora bar">
        <div class="ir-island ir-left">
          <div class="ir-ws-well">${renderWsButtons(WORKSPACES, activeWs, false)}</div>
          <span class="ir-front-fixed">${frontAppHtml}</span>
          ${aiBtn}
        </div>
        <div class="ir-island ir-center">
          <button type="button" class="nbar-reading ir-clock-btn" data-action="panel-toggle" data-panel="clock" aria-label="Clock: Mon 14 Dec 09:41"${exp('clock')}>
            <span class="ir-clock-date">Mon 14 Dec</span><span class="ir-clock-time">09:41</span>
          </button>
        </div>
        <div class="ir-island ir-right">
          ${cpuBtn}${memBtn}${awakeBtn}${batBtn}${volBtn}
        </div>
      </div>`;
    }

    /* --- 4. DYNAMIC CAPSULE --- */
    const capsuleFrontIcon = `<span class="nbar-front pr-front-icon" title="${esc(ws.frontApp.name)} — ${esc(ws.frontApp.title)}">${ICONS.app(ws.frontApp.name, 14)}</span>`;

    if (isVert) {
      return `<div class="nbar theme-capsule bar-vert edge-${edge}${isLight}" role="toolbar" aria-label="Dynamic Capsule bar">
        <div class="pr-vert-pill">
          <div class="pr-ws-well">${renderWsButtons(WORKSPACES, activeWs, true)}</div>
          <span class="pr-vert-sep" aria-hidden="true"></span>
          ${capsuleFrontIcon}
          ${aiBtn}
          <span class="pr-vert-sep" aria-hidden="true"></span>
          ${cpuBtn}${memBtn}${awakeBtn}${batBtn}${volBtn}
          <span class="pr-vert-sep" aria-hidden="true"></span>
          <button type="button" class="nbar-reading is-vertical pr-vert-clock" data-action="panel-toggle" data-panel="clock" aria-label="Clock: 09:41"${exp('clock')}>${clockStacked}</button>
        </div>
      </div>`;
    }

    if (isNotchedTop) {
      return `<div class="nbar theme-capsule bar-horiz edge-top is-notched-top${isLight}" role="toolbar" aria-label="Dynamic Capsule bar">
        <div class="pr-notch-shell">
          <div class="pr-notch-ear is-left">
            ${capsuleFrontIcon}
            <span class="pr-sep"></span>
            ${aiBtn}
            <span class="pr-sep"></span>
            <div class="pr-ws-well">${renderWsButtons(WORKSPACES.slice(0, 3), activeWs, false)}</div>
          </div>
          <div class="pr-notch-core" aria-hidden="true"></div>
          <div class="pr-notch-ear is-right">
            <div class="pr-ws-well">${renderWsButtons(WORKSPACES.slice(3), activeWs, false)}</div>
            <span class="pr-sep"></span>
            ${cpuBtn}${memBtn}${awakeBtn}${batBtn}${volBtn}
            <span class="pr-sep"></span>
            <button type="button" class="nbar-reading pr-reading" data-action="panel-toggle" data-panel="clock" aria-label="Clock: 09:41"${exp('clock')}>
              <span class="pr-clock-time">09:41</span>
            </button>
          </div>
        </div>
      </div>`;
    }

    return `<div class="nbar theme-capsule bar-horiz edge-${edge}${isLight}" role="toolbar" aria-label="Dynamic Capsule bar">
      <div class="pr-pill" data-snap-pill>
        <div class="pr-ws-well">${renderWsButtons(WORKSPACES, activeWs, false)}</div>
        <span class="pr-sep"></span>
        ${capsuleFrontIcon}
        <span class="pr-sep"></span>
        ${aiBtn}
        <span class="pr-sep"></span>
        ${cpuBtn}${memBtn}${awakeBtn}${batBtn}${volBtn}
        <span class="pr-sep"></span>
        <button type="button" class="nbar-reading pr-reading" data-action="panel-toggle" data-panel="clock" aria-label="Clock: 09:41"${exp('clock')}>
          <span class="pr-clock-time">09:41</span>
        </button>
      </div>
    </div>`;
  }

  /* --- Render Monolith Notch Tab (for non-top edges on MacBook) --- */
  function renderMonolithNotchTab(activeWs, polarity) {
    const isLight = polarity === 'light' ? ' is-light' : '';
    return `<div class="monolith-notch-tab-wrap">
      <div class="nbar theme-monolith${isLight}" style="width:auto;min-height:38px;padding:0">
        <div class="nm-sleeve">
          <div class="nm-notch-track" data-ws-track>
            <span class="nbar-ws-indicator" data-ws-indicator aria-hidden="true"></span>
            <div class="nm-ws-half-left">
              ${WORKSPACES.slice(0, 3)
                .map(
                  (w) =>
                    `<button type="button" class="nbar-ws-btn" data-action="ws-click" data-ws="${w.id}" aria-label="Workspace ${esc(w.name)}"${w.id === activeWs ? ' aria-current="true"' : ''}${w.occupied ? ' data-occupied="true"' : ''}${w.showingElsewhere ? ' data-showing-elsewhere="true"' : ''}>${w.num}</button>`
                )
                .join('')}
            </div>
            <div class="nm-cam-gap" aria-hidden="true"></div>
            <div class="nm-ws-half-right">
              ${WORKSPACES.slice(3)
                .map(
                  (w) =>
                    `<button type="button" class="nbar-ws-btn" data-action="ws-click" data-ws="${w.id}" aria-label="Workspace ${esc(w.name)}"${w.id === activeWs ? ' aria-current="true"' : ''}${w.occupied ? ' data-occupied="true"' : ''}${w.showingElsewhere ? ' data-showing-elsewhere="true"' : ''}>${w.num}</button>`
                )
                .join('')}
            </div>
          </div>
        </div>
      </div>
    </div>`;
  }

  /* --- Helper: Wrap Workspace Track Inside Each Theme's Real Bar Housing --- */
  function wrapInThemeWsHousing(themeShort, polarity, innerHtml, extraClass) {
    const isLight = polarity === 'light' ? ' is-light' : '';
    const ec = extraClass ? ' ' + extraClass : '';
    if (themeShort === 'monolith') {
      return `<div class="nbar theme-monolith${isLight}" style="display:inline-flex"><div class="nm-sleeve${ec}" style="margin-right:0;height:36px">${innerHtml}</div></div>`;
    }
    if (themeShort === 'vellum') {
      return `<div class="nbar theme-vellum${isLight}" style="display:inline-flex"><div class="cm-surface${ec}" style="padding:0 6px;height:36px">${innerHtml}</div></div>`;
    }
    if (themeShort === 'aurora') {
      return `<div class="nbar theme-aurora${isLight}" style="display:inline-flex"><div class="ir-island${ec}" style="padding:0 5px"><div class="ir-ws-well">${innerHtml}</div></div></div>`;
    }
    return `<div class="nbar theme-capsule${isLight}" style="display:inline-flex"><div class="pr-pill${ec}" style="padding:0 5px"><div class="pr-ws-well">${innerHtml}</div></div></div>`;
  }

  /* --- Render Mini Layout Glyph SVG --- */
  function renderMiniLayoutSvg(layout) {
    if (layout === 'accordion') {
      return `<svg class="notice-mini" viewBox="0 0 32 20" aria-hidden="true">
        <rect x="1" y="1" width="17" height="18" rx="2.5" fill="currentColor" fill-opacity="0.88"/>
        <rect x="20" y="1" width="4.5" height="18" rx="1.8" fill="currentColor" fill-opacity="0.4"/>
        <rect x="26.5" y="1" width="4.5" height="18" rx="1.8" fill="currentColor" fill-opacity="0.25"/>
      </svg>`;
    }
    if (layout === 'scrolling') {
      return `<svg class="notice-mini" viewBox="0 0 32 20" aria-hidden="true">
        <rect x="1" y="1" width="12" height="18" rx="2.5" fill="currentColor" fill-opacity="0.4"/>
        <rect x="15" y="1" width="12" height="18" rx="2.5" fill="currentColor" fill-opacity="0.9"/>
        <rect x="29" y="1" width="3" height="18" rx="1.2" fill="currentColor" fill-opacity="0.28"/>
      </svg>`;
    }
    if (layout === 'zones') {
      return `<svg class="notice-mini" viewBox="0 0 32 20" aria-hidden="true">
        <rect x="1" y="1" width="19" height="18" rx="2.5" fill="currentColor" fill-opacity="0.9"/>
        <rect x="22" y="1" width="9" height="8" rx="2" fill="currentColor" fill-opacity="0.5"/>
        <rect x="22" y="11" width="9" height="8" rx="2" fill="currentColor" fill-opacity="0.32"/>
      </svg>`;
    }
    return `<svg class="notice-mini" viewBox="0 0 32 20" aria-hidden="true">
      <rect x="1" y="1" width="14" height="18" rx="2.5" fill="currentColor" fill-opacity="0.9"/>
      <rect x="17" y="1" width="14" height="8" rx="2" fill="currentColor" fill-opacity="0.5"/>
      <rect x="17" y="11" width="14" height="8" rx="2" fill="currentColor" fill-opacity="0.32"/>
    </svg>`;
  }

  /* --- Render Complete States Sheet (100% PANELS.md Coverage, Theme-Native, Equal Grid + Disclosures) --- */
  function renderStatesSheet(theme, polarity, wpId, state) {
    const isLight = polarity === 'light' ? ' is-light' : '';
    const s = theme.shortId;
    const cls = `theme-${s}${isLight}`;
    const expandAll = !!state.statesExpanded;
    const openAttr = expandAll ? ' open' : '';

    const nineWs = [
      WORKSPACES[0],
      WORKSPACES[1],
      WORKSPACES[2],
      WORKSPACES[3],
      WORKSPACES[4],
      { id: 6, num: '6', name: '6 Mail', occupied: true, showingElsewhere: false, windows: 1 },
      { id: 7, num: '7', name: '7 Ref', occupied: false, showingElsewhere: false, windows: 0 },
      { id: 8, num: '8', name: '8 Design', occupied: true, showingElsewhere: false, windows: 2 },
      { id: 9, num: '9', name: '9 Ops', occupied: false, showingElsewhere: false, windows: 0 },
    ];

    return `<div class="states-wrap ${cls}">
      ${wallpaperSvg(wpId)}
      <div class="states-inner">

        <!-- A. Capsule States (Theme-Native Bar Housings) -->
        <div class="states-group">
          <h4 class="states-group-title">A. Capsule states · Theme-native Workspaces, Overflow, Flash/Sweep, Readings, AI, Awake &amp; Bar errors</h4>
          <div class="states-row">
            <div class="state-tile">
              <div class="state-bar-preview">
                ${wrapInThemeWsHousing(s, polarity, renderWsButtons([WORKSPACES[0], WORKSPACES[1], WORKSPACES[3], WORKSPACES[4]], 1, false))}
              </div>
              <span class="state-caption">Theme-native Current (1) · Occupied (2) · Showing elsewhere (4) · Empty (5)</span>
            </div>

            <div class="state-tile">
              <div class="state-bar-preview">
                ${wrapInThemeWsHousing(s, polarity, renderWsButtons(nineWs, 1, false, { overflowCount: 3 }))}
              </div>
              <span class="state-caption">Overflow: 9 slots + +3 button (opens Overview)</span>
            </div>

            <div class="state-tile">
              <div class="state-bar-preview" style="gap:8px">
                ${wrapInThemeWsHousing(s, polarity, renderWsButtons(WORKSPACES.slice(0, 3), 1, false), 'ws-rim-flash')}
                ${wrapInThemeWsHousing(s, polarity, renderWsButtons(WORKSPACES.slice(0, 3), 2, false, { extraClass: 'ws-switch-sweep' }))}
              </div>
              <span class="state-caption">Fast-run rim flash (&lt;300 ms Bench) · Switch sweep</span>
            </div>

            <div class="state-tile">
              <div class="st-cap" title="Window management is off. Turn it on from Workspaces in Nimble.">
                ${ICONS.tilesOff(15)}
                <span style="font-size:11.5px;opacity:.75">Window management off</span>
              </div>
              <span class="state-caption">Management off (tiles-off icon · Overview disabled)</span>
            </div>

            <div class="state-tile">
              <div class="st-cap" style="gap:10px;flex-wrap:wrap;height:auto;min-height:32px;padding:5px 9px">
                <span class="nbar-reading is-charging">${ICONS.battery(84, 'charging', 16)} 84%</span>
                <span class="nbar-reading is-full">${ICONS.battery(100, 'full', 16)} 100%</span>
                <span class="nbar-reading is-low">${ICONS.battery(16, 'low', 16)} 16%</span>
                <span class="nbar-reading">${ICONS.battery(62, 'battery', 16)} 62%</span>
              </div>
              <span class="state-caption">Battery: Charging · Full / plugged in · Low (≤20%) · On battery</span>
            </div>

            <div class="state-tile">
              <div class="st-cap" style="gap:10px;flex-wrap:wrap;height:auto;min-height:32px;padding:5px 9px">
                <span class="nbar-reading is-muted">${ICONS.volume(true, 14)} 40%</span>
                <span class="nbar-reading">${ICONS.cpu(14)} —</span>
                <span class="nbar-reading">${ICONS.memory(14)} —</span>
                <span class="nbar-reading is-awake" title="Display is kept awake. Click to let it sleep.">${ICONS.cup(14)}</span>
              </div>
              <div class="st-cap st-err-pill" style="font-size:10.5px;padding:4px 8px">
                ${ICONS.warn(13)}
                <span class="st-err-text">This desktop has no service for keeping the display awake.</span>
              </div>
              <span class="state-caption">Muted · CPU/Mem “—” · Display awake cup &amp; error</span>
            </div>

            <div class="state-tile">
              <div class="st-cap" style="height:auto;min-height:34px;padding:4px 8px;flex-wrap:wrap;gap:6px">
                ${renderAiCapsuleContent('provider', {
                  hideReset: true,
                  items: [
                    { id: 'codex', pct: 81, tone: 'ok', label: 'Codex 81% ok' },
                    { id: 'claude', pct: 24, tone: 'warn', label: 'Claude 24% warn' },
                    { id: 'copilot', pct: 8, tone: 'bad', label: 'Copilot 8% bad' },
                    { id: 'antigravity', pct: 90, tone: 'ok', stale: true, label: 'Antigravity 90% stale' },
                    { id: 'claude', pct: 58, tone: 'warn', waiting: true, label: 'Waiting 429' },
                    { id: 'codex', pct: null, signedOut: true, label: 'Signed out' },
                    { id: 'copilot', pct: null, label: 'No reading' },
                  ],
                })}
              </div>
              <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap">
                <div class="st-cap" style="height:32px;padding:0 8px">${renderAiCapsuleContent('provider', { compact: true, moreCount: 2 })}</div>
                <div class="st-cap" style="height:auto;padding:4px 7px">${renderAiCapsuleContent('provider', { vertical: true })}</div>
              </div>
              <span class="state-caption">AI By provider: ok · warn · bad · stale · 429 · signed out · “—” · +2 cue · rail</span>
            </div>

            <div class="state-tile">
              <div class="st-cap" style="gap:9px;height:auto;min-height:34px;padding:5px 9px;flex-wrap:wrap">
                ${renderAiCapsuleContent('lowest', { lowestPct: 81, lowestProvider: 'codex', behindPace: false })}
                ${renderAiCapsuleContent('lowest', { lowestPct: 58, lowestProvider: 'claude', behindPace: true })}
                ${renderAiCapsuleContent('lowest', { lowestPct: 24, lowestProvider: 'claude' })}
                ${renderAiCapsuleContent('lowest', { lowestPct: 8, lowestProvider: 'claude' })}
                ${renderAiCapsuleContent('lowest', { lowestPct: 76, lowestProvider: 'antigravity', stale: true })}
                ${renderAiCapsuleContent('lowest', { lowestPct: 58, lowestProvider: 'claude', waiting: true })}
                ${renderAiCapsuleContent('lowest', { lowestPct: null, lowestProvider: 'codex', signedOut: true })}
                ${renderAiCapsuleContent('lowest', { noReading: true })}
              </div>
              <span class="state-caption">AI Lowest: ok · behind pace · warn &lt;30% · bad &lt;10% · stale · 429 · signed out · AI —</span>
            </div>

            <div class="state-tile">
              <div class="st-cap" style="gap:8px" title="Narrow display (&lt; 1500 pt): Memory icon-only, Clock without date, Front app icon-only">
                ${ICONS.app('Ghostty', 14)}
                <span style="opacity:.3">|</span>
                <span class="nbar-reading">${ICONS.cpu(13)} 23%</span>
                <span class="nbar-reading" aria-label="Memory 61%">${ICONS.memory(13)}</span>
                <span class="nbar-reading"><strong>09:41</strong></span>
              </div>
              <span class="state-caption">Narrow display (&lt; 1500 pt): icon-only front app &amp; mem, no date</span>
            </div>

            <div class="state-tile is-span-2">
              <div style="display:flex;align-items:flex-start;gap:8px">
                <div class="st-cap st-err-pill state-rail-err" title="${esc(BAR_ERRORS[0])} (Rail form: text hidden)">
                  ${ICONS.warn(15)}
                </div>
                <div class="state-err-list">
                  ${BAR_ERRORS.map(
                    (err) => `<div class="st-cap st-err-pill" style="font-size:11px;min-height:26px;padding:3px 8px" title="${esc(err)}">${ICONS.warn(13)}<span class="st-err-text">${esc(err)}</span></div>`
                  ).join('')}
                </div>
              </div>
              <span class="state-caption">Bar errors: vertical rail icon-only form + all 5 PANELS.md messages</span>
            </div>
          </div>
        </div>

        <!-- B. Panel States (Per-Panel Disclosures for Clean Scanning) -->
        <div class="states-group">
          <div class="states-group-head">
            <h4 class="states-group-title">B. Panel states · Per-panel disclosures (all empty, loading, error, platform &amp; non-happy states)</h4>
            <button type="button" class="ctrl-btn" data-action="toggle-all-states" aria-pressed="${expandAll}">${expandAll ? 'Collapse all' : 'Expand all panel states'}</button>
          </div>

          <div class="state-disclosure-list">
            <details class="state-disclosure" data-disc="ai"${openAttr}>
              <summary><span>AI usage panel states</span><span class="sd-meta">429 · &lt;10% · OAuth · now · Checking… · All 10 messages · Not configured</span></summary>
              <div class="state-disclosure-body">
                <div class="states-row is-panels">
                  <div class="state-tile is-panel-tile">${renderAiPanel(s, polarity, state, { mode: 'waiting-429' })}<span class="state-caption">Waiting after 429 back-off</span></div>
                  <div class="state-tile is-panel-tile">${renderAiPanel(s, polarity, state, { mode: 'critical-signin' })}<span class="state-caption">&lt;10% red · Weekly · OAuth apps · reset “now” · Needs sign-in · Unknown time</span></div>
                  <div class="state-tile is-panel-tile">${renderAiPanel(s, polarity, state, { mode: 'checking' })}<span class="state-caption">Refresh in progress (“Checking…”)</span></div>
                  <div class="state-tile is-panel-tile">${renderAiPanel(s, polarity, state, { mode: 'errors' })}<span class="state-caption">HTTP 500 alert + all 10 PANELS.md messages</span></div>
                  <div class="state-tile is-panel-tile">${renderAiPanel(s, polarity, state, { mode: 'not-configured' })}<span class="state-caption">Not configured (with Linux sign-in note)</span></div>
                </div>
              </div>
            </details>

            <details class="state-disclosure" data-disc="cpu"${openAttr}>
              <summary><span>CPU panel states</span><span class="sd-meta">High load · Very high load · Measuring · Windows/Linux monitors</span></summary>
              <div class="state-disclosure-body">
                <div class="states-row is-panels">
                  <div class="state-tile is-panel-tile">${renderCpuPanel(s, polarity, { mode: 'high' })}<span class="state-caption">High load (≥70%) · Windows Task Manager</span></div>
                  <div class="state-tile is-panel-tile">${renderCpuPanel(s, polarity, { mode: 'very-high' })}<span class="state-caption">Very high load (≥90%) · Linux monitors &amp; hidden footer</span></div>
                  <div class="state-tile is-panel-tile">${renderCpuPanel(s, polarity, { mode: 'measuring' })}<span class="state-caption">No samples · Measuring · No active apps · Open monitor error</span></div>
                </div>
              </div>
            </details>

            <details class="state-disclosure" data-disc="memory"${openAttr}>
              <summary><span>Memory panel states</span><span class="sd-meta">Pressure warning · Critical · Unavailable · Windows/Linux Page file</span></summary>
              <div class="state-disclosure-body">
                <div class="states-row is-panels">
                  <div class="state-tile is-panel-tile">${renderMemoryPanel(s, polarity, { mode: 'warning' })}<span class="state-caption">macOS · Pressure warning</span></div>
                  <div class="state-tile is-panel-tile">${renderMemoryPanel(s, polarity, { mode: 'critical' })}<span class="state-caption">macOS · Critical pressure</span></div>
                  <div class="state-tile is-panel-tile">${renderMemoryPanel(s, polarity, { mode: 'unavailable' })}<span class="state-caption">macOS · Pressure &amp; installed memory unavailable</span></div>
                  <div class="state-tile is-panel-tile">${renderMemoryPanel(s, polarity, { mode: 'windows-linux' })}<span class="state-caption">Windows &amp; Linux · single bar, Page file, no pressure chip</span></div>
                </div>
              </div>
            </details>

            <details class="state-disclosure" data-disc="battery"${openAttr}>
              <summary><span>Battery panel states</span><span class="sd-meta">Low · Service · Fully charged · On power · Estimating · Win/Linux · No battery</span></summary>
              <div class="state-disclosure-body">
                <div class="states-row is-panels">
                  <div class="state-tile is-panel-tile">${renderBatteryPanel(s, polarity, { mode: 'low' })}<span class="state-caption">Low battery (red) &amp; Service recommended</span></div>
                  <div class="state-tile is-panel-tile">${renderBatteryPanel(s, polarity, { mode: 'chips-macos' })}<span class="state-caption">macOS chips (Fully charged, On power, On battery) &amp; estimating lines</span></div>
                  <div class="state-tile is-panel-tile">${renderBatteryPanel(s, polarity, { mode: 'win-linux' })}<span class="state-caption">Windows &amp; Linux (Plugged in, Charging, On battery — no estimate)</span></div>
                  <div class="state-tile is-panel-tile">${renderBatteryPanel(s, polarity, { mode: 'nobattery' })}<span class="state-caption">No battery</span></div>
                </div>
              </div>
            </details>

            <details class="state-disclosure" data-disc="sound"${openAttr}>
              <summary><span>Sound panel states</span><span class="sd-meta">No output · No volume control · All 5 errors · Single output</span></summary>
              <div class="state-disclosure-body">
                <div class="states-row is-panels">
                  <div class="state-tile is-panel-tile">${renderSoundPanel(s, polarity, state, { mode: 'no-output' })}<span class="state-caption">No sound output</span></div>
                  <div class="state-tile is-panel-tile">${renderSoundPanel(s, polarity, state, { mode: 'error' })}<span class="state-caption">This output has no volume control</span></div>
                  <div class="state-tile is-panel-tile">${renderSoundPanel(s, polarity, state, { mode: 'errors-all' })}<span class="state-caption">Changed output · Volume change failed · Linux service refused</span></div>
                  <div class="state-tile is-panel-tile">${renderSoundPanel(s, polarity, state, { mode: 'single' })}<span class="state-caption">Single output / Output name unavailable (picker hidden)</span></div>
                </div>
              </div>
            </details>

            <details class="state-disclosure" data-disc="overview-clock"${openAttr}>
              <summary><span>Overview &amp; Clock states</span><span class="sd-meta">Layout override (Use default layout) · Loading… · No Workspaces · Clock unavailable</span></summary>
              <div class="state-disclosure-body">
                <div class="states-row is-panels">
                  <div class="state-tile is-panel-tile">${renderOverviewPanel(s, polarity, state, { mode: 'override' })}<span class="state-caption">Overview · Workspace layout override (“Use default layout”)</span></div>
                  <div class="state-tile is-panel-tile">${renderOverviewPanel(s, polarity, state, { mode: 'loading' })}<span class="state-caption">Overview · Loading Workspaces…</span></div>
                  <div class="state-tile is-panel-tile">${renderOverviewPanel(s, polarity, state, { mode: 'empty' })}<span class="state-caption">Overview · No Workspaces</span></div>
                  <div class="state-tile is-panel-tile">${renderClockPanel(s, polarity, state, { mode: 'unavailable' })}<span class="state-caption">Clock · Clock unavailable</span></div>
                </div>
              </div>
            </details>
          </div>
        </div>

        <!-- C. Bench Progress (Notch Sleeve, Floating Bar, All Modes, Steps, Cancelling/Cancelled, All 6 Glyphs) -->
        <div class="states-group">
          <h4 class="states-group-title">C. Bench progress · Notch sleeve &amp; floating placements, Launch / Switch / Rearrange, Cancelling, Cancelled &amp; 6 glyphs</h4>
          <div class="states-row is-wide">
            <div class="state-tile">
              <div class="bench-placement-stage">
                <div class="bench-notch-sleeve" role="status">
                  <div class="bench-notch-toprow">
                    <div class="bench-ear-l">
                      <span class="bench-plate c1">${ICONS.benchGlyph('diamond', 11)}</span>
                      <strong>Writing</strong>
                      <span class="bench-mode">Launch</span>
                    </div>
                    <div class="bench-notch-cam" aria-hidden="true"></div>
                    <span class="bench-ratio" style="text-align:right">3 / 5</span>
                  </div>
                  <div class="bench-chin">
                    <span class="bench-icon-tile">${ICONS.terminal(15)}</span>
                    <div class="bench-copy">
                      <span class="bench-title">npm run dev</span>
                      <span class="bench-sub">Opening app… · Running command… · Placing window…</span>
                    </div>
                    <span class="bench-ring" aria-label="60%">
                      <svg class="bench-ring-svg" viewBox="0 0 30 30"><circle cx="15" cy="15" r="12" fill="none" stroke="currentColor" stroke-opacity=".18" stroke-width="2.2"/><circle cx="15" cy="15" r="12" fill="none" stroke="#8297ff" stroke-width="2.2" stroke-dasharray="45 76" stroke-linecap="round"/></svg>
                      60%
                    </span>
                  </div>
                </div>
              </div>
              <span class="state-caption">In notch sleeve (${s === 'monolith' ? 'or Monolith Notch Tab' : 'ears flank camera'}) · Running (app/command/place)</span>
            </div>

            <div class="state-tile">
              <div class="bench-placement-stage">
                <div class="bench-float-bar-strip"><span>1 2 3 4 5</span><span>09:41</span></div>
                <div class="bench-card" role="status" style="width:calc(100% - 16px)">
                  <div class="bench-ears">
                    <div class="bench-ear-l">
                      <span class="bench-plate c2">${ICONS.benchGlyph('tri', 11)}</span>
                      <strong>Writing</strong>
                      <span class="bench-mode">Rearrange</span>
                    </div>
                    <span class="bench-ratio" style="color:var(--b-ok,#5cd6a0)">5 / 5</span>
                  </div>
                  <div class="bench-chin">
                    <span class="bench-icon-tile is-ok">${ICONS.check(15)}</span>
                    <div class="bench-copy">
                      <span class="bench-title">Writing arranged · Writing is ready</span>
                      <span class="bench-sub">Switched to Writing · 5 settled · Workspace 2</span>
                    </div>
                    <span class="bench-ring" style="color:var(--b-ok,#5cd6a0)" aria-label="100%">
                      <svg class="bench-ring-svg" viewBox="0 0 30 30"><circle cx="15" cy="15" r="12" fill="none" stroke="currentColor" stroke-width="2.2"/></svg>
                      ${ICONS.check(13)}
                    </span>
                  </div>
                </div>
              </div>
              <span class="state-caption">Floating from notchless bar · Rearrange &amp; clean success</span>
            </div>

            <div class="state-tile">
              <div class="bench-card" role="status" style="width:100%">
                <div class="bench-ears">
                  <div class="bench-ear-l">
                    <span class="bench-plate c5">${ICONS.benchGlyph('bars', 11)}</span>
                    <strong>Work</strong>
                    <span class="bench-mode">→ Switch</span>
                  </div>
                  <span class="bench-ratio" style="color:var(--b-warn,#f0b470)">4 / 5</span>
                </div>
                <div class="bench-chin">
                  <span class="bench-icon-tile is-warn">${ICONS.warn(15)}</span>
                  <div class="bench-copy">
                    <span class="bench-title">2 problems · Layout incomplete</span>
                    <span class="bench-sub">1 unavailable · 1 window unplaced</span>
                  </div>
                  <button type="button" class="np-btn" style="padding:4px 8px;font-size:11px">Details ↗</button>
                </div>
              </div>
              <div class="bench-card" role="status" style="width:100%;padding:8px 10px">
                <div class="bench-chin">
                  <span class="bench-icon-tile">${ICONS.globe(14)}</span>
                  <div class="bench-copy">
                    <span class="bench-title">Opening URL… · Opening folder…</span>
                    <span class="bench-sub">Finishing current step…</span>
                  </div>
                  <span class="bench-mode">Cancelling</span>
                </div>
              </div>
              <span class="state-caption">Problems (Details ↗) · URL/folder steps · Cancelling</span>
            </div>

            <div class="state-tile">
              <div class="bench-card" role="status" style="width:100%">
                <div class="bench-ears">
                  <div class="bench-ear-l">
                    <span class="bench-plate c6">${ICONS.benchGlyph('cross', 11)}</span>
                    <strong>Research</strong>
                    <span class="bench-mode">Launch</span>
                  </div>
                  <span class="bench-ratio" style="color:var(--b-bad,#ec7a80)">3 / 5</span>
                </div>
                <div class="bench-chin">
                  <span class="bench-icon-tile is-bad">${ICONS.xMark(15)}</span>
                  <div class="bench-copy">
                    <span class="bench-title">Cancelled</span>
                    <span class="bench-sub">3 of 5 settled</span>
                  </div>
                </div>
              </div>
              <div style="display:flex;align-items:center;gap:6px;flex-wrap:wrap;padding-top:2px">
                ${[
                  ['ring', 'c1'],
                  ['square', 'c2'],
                  ['tri', 'c3'],
                  ['diamond', 'c4'],
                  ['bars', 'c5'],
                  ['cross', 'c6'],
                ]
                  .map(([g, c]) => `<span class="bench-plate ${c}" title="${g} (${c})">${ICONS.benchGlyph(g, 11)}</span>`)
                  .join('')}
                <span class="bench-icon-tile" style="width:20px;height:20px;border-radius:5px" title="Folder kind">${ICONS.folder(12)}</span>
              </div>
              <span class="state-caption">Cancelled (3 of 5 settled) · All 6 Bench glyphs &amp; colours (c1–c6)</span>
            </div>
          </div>
        </div>

        <!-- D. Layout-Change Notices (In the bar inside theme bar, Drop, All, + 4 Notch Shapes) -->
        <div class="states-group">
          <h4 class="states-group-title">D. Layout-change notices · In the bar (replacing Workspace numbers), Drop, All &amp; 4 shapes (hang, stem, slab, row)</h4>
          <div class="states-row">
            <div class="state-tile">
              <div class="state-bar-preview">
                ${wrapInThemeWsHousing(
                  s,
                  polarity,
                  `<span style="display:inline-flex;align-items:center;gap:7px;padding:0 10px;font-size:12px;font-weight:600">${renderMiniLayoutSvg('accordion')}<span>Accordion</span></span>`
                )}
              </div>
              <span class="state-caption">In the bar (replaces Workspace numbers inside ${esc(theme.name)}’s bar)</span>
            </div>

            <div class="state-tile">
              <div style="display:flex;flex-wrap:wrap;gap:8px;align-items:flex-start">
                <div class="notice-pill notice-shape-hang" role="img" aria-label="Hang shape · Zones Two-Thirds Studio">
                  ${renderMiniLayoutSvg('zones')}
                  <span><strong>Zones</strong> <span style="opacity:.68;font-size:11px">Two-Thirds Studio</span></span>
                </div>
                <div class="notice-pill notice-shape-stem" role="img" aria-label="Stem shape · Tiles">
                  ${renderMiniLayoutSvg('tiles')}
                  <span><strong>Tiles</strong></span>
                </div>
              </div>
              <span class="state-caption">Drop shapes: hang (flush with notch) · stem (necked drop)</span>
            </div>

            <div class="state-tile">
              <div style="display:flex;flex-direction:column;gap:7px;width:100%">
                <div class="notice-pill notice-shape-slab" role="img" aria-label="Slab shape · Scrolling">
                  ${renderMiniLayoutSvg('scrolling')}
                  <span><strong>Scrolling</strong> <span style="opacity:.62;font-size:10.5px">slab</span></span>
                </div>
                <div class="notice-pill notice-shape-row" role="img" aria-label="Row shape · Accordion">
                  ${renderMiniLayoutSvg('accordion')}
                  <span><strong>Accordion</strong> <span style="opacity:.62;font-size:10.5px">row</span></span>
                </div>
              </div>
              <span class="state-caption">Shapes: slab (flat band) · row (compact inline pill)</span>
            </div>

            <div class="state-tile is-span-2">
              <div class="notice-scroll-x">
                <div class="notice-pill is-nowrap" style="gap:3px;padding:4px 6px" role="img" aria-label="All layouts: Tiles, Accordion, Scrolling, Zones active">
                  <span class="notice-choice">${renderMiniLayoutSvg('tiles')} Tiles</span>
                  <span class="notice-choice">${renderMiniLayoutSvg('accordion')} Accordion</span>
                  <span class="notice-choice">${renderMiniLayoutSvg('scrolling')} Scrolling</span>
                  <span class="notice-choice is-current">${renderMiniLayoutSvg('zones')} Zones</span>
                </div>
              </div>
              <span class="state-caption">All (four layouts with sliding marker on active · scrolls smoothly on 390 px)</span>
            </div>
          </div>
        </div>

      </div>
    </div>`;
  }

  /* --- Render Section 0: AI Usage, Rethought (Concise 2-Sentence Lead -> Live Capsules & Panel Immediately) --- */
  function initAiRethought() {
    const root = document.getElementById('ai-rethought');
    const demoState = { mode: 'normal', aiChecking: false };

    function render() {
      root.innerHTML = `
        <div class="section-head">
          <div>
            <div class="section-eyebrow">00 · Information Design Upgrade</div>
            <h2 class="section-title" id="ai-rethought-heading">AI usage, rethought</h2>
            <p class="ai-lead-note">
              By provider pairs every account mark with a 2 px health bar and tightest-account reset cue (collapsing cleanly to 4 marks on notched bars and a 2×2 stack on rails—never dropping accounts), while Lowest balance colours strictly by the 30% / 10% thresholds and adds a pace pip when burning fast above 30%. In the panel, the unused burn-rate warning from <code>format.ts</code> surfaces directly under at-risk rows beside clear <code>Stale · 22 min ago</code>, <code>Waiting · 429</code>, and <code>Needs sign-in</code> states.
            </p>
          </div>
        </div>

        <div class="ai-rethought-grid">
          <div class="ai-rationale">
            <div class="ai-capsule-compare">
              <div class="ai-cap-row">
                <span class="ai-cap-label">By provider (default) · Wide · Compact / Notched (all 4 marks) · +2 Overflow · Vertical rail</span>
                <div class="ai-cap-samples">
                  <div class="st-cap" style="height:36px;padding:0 10px">${renderAiCapsuleContent('provider', {})}</div>
                  <div class="st-cap" style="height:34px;padding:0 8px">${renderAiCapsuleContent('provider', { compact: true })}</div>
                  <div class="st-cap" style="height:34px;padding:0 8px">${renderAiCapsuleContent('provider', { compact: true, moreCount: 2 })}</div>
                  <div class="st-cap" style="height:auto;padding:4px 8px">${renderAiCapsuleContent('provider', { vertical: true })}</div>
                </div>
              </div>

              <div class="ai-cap-row">
                <span class="ai-cap-label">By provider states · Ok · Warn (&lt;30%) · Critical (&lt;10%) · Stale · Waiting (429) · Signed out · No reading (“—”)</span>
                <div class="ai-cap-samples">
                  <div class="st-cap" style="height:auto;min-height:36px;padding:4px 10px;flex-wrap:wrap">
                    ${renderAiCapsuleContent('provider', {
                      hideReset: true,
                      items: [
                        { id: 'codex', pct: 81, tone: 'ok', label: 'Codex 81% healthy' },
                        { id: 'claude', pct: 24, tone: 'warn', label: 'Claude 24% warn (<30%)' },
                        { id: 'copilot', pct: 8, tone: 'bad', label: 'Copilot 8% critical (<10%)' },
                        { id: 'antigravity', pct: 76, tone: 'ok', stale: true, label: 'Antigravity 76% stale' },
                        { id: 'claude', pct: 58, tone: 'warn', waiting: true, label: 'Claude waiting after 429' },
                        { id: 'codex', pct: null, signedOut: true, label: 'Codex signed out' },
                        { id: 'copilot', pct: null, label: 'No reading' },
                      ],
                    })}
                  </div>
                </div>
              </div>

              <div class="ai-cap-row">
                <span class="ai-cap-label">Lowest balance · Healthy · Behind pace · Warn (&lt;30%) · Critical (&lt;10%) · Stale · 429 · Signed out · No reading · Rail</span>
                <div class="ai-cap-samples">
                  <div class="ai-cap-sample-cell">
                    <div class="st-cap">${renderAiCapsuleContent('lowest', { lowestPct: 81, lowestProvider: 'codex', behindPace: false })}</div>
                    <span class="ai-cap-sample-tag">Healthy</span>
                  </div>
                  <div class="ai-cap-sample-cell">
                    <div class="st-cap">${renderAiCapsuleContent('lowest', { lowestPct: 58, lowestProvider: 'claude', behindPace: true })}</div>
                    <span class="ai-cap-sample-tag">Behind pace</span>
                  </div>
                  <div class="ai-cap-sample-cell">
                    <div class="st-cap">${renderAiCapsuleContent('lowest', { lowestPct: 24, lowestProvider: 'claude' })}</div>
                    <span class="ai-cap-sample-tag">Warn &lt;30%</span>
                  </div>
                  <div class="ai-cap-sample-cell">
                    <div class="st-cap">${renderAiCapsuleContent('lowest', { lowestPct: 8, lowestProvider: 'claude' })}</div>
                    <span class="ai-cap-sample-tag">Critical &lt;10%</span>
                  </div>
                  <div class="ai-cap-sample-cell">
                    <div class="st-cap">${renderAiCapsuleContent('lowest', { lowestPct: 76, lowestProvider: 'antigravity', stale: true })}</div>
                    <span class="ai-cap-sample-tag">Stale</span>
                  </div>
                  <div class="ai-cap-sample-cell">
                    <div class="st-cap">${renderAiCapsuleContent('lowest', { lowestPct: 58, lowestProvider: 'claude', waiting: true })}</div>
                    <span class="ai-cap-sample-tag">429 Waiting</span>
                  </div>
                  <div class="ai-cap-sample-cell">
                    <div class="st-cap">${renderAiCapsuleContent('lowest', { lowestPct: null, lowestProvider: 'codex', signedOut: true })}</div>
                    <span class="ai-cap-sample-tag">Signed out</span>
                  </div>
                  <div class="ai-cap-sample-cell">
                    <div class="st-cap">${renderAiCapsuleContent('lowest', { noReading: true })}</div>
                    <span class="ai-cap-sample-tag">No reading</span>
                  </div>
                  <div class="ai-cap-sample-cell">
                    <div class="st-cap" style="height:40px;padding:0 8px">${renderAiCapsuleContent('lowest', { lowestPct: 58, vertical: true })}</div>
                    <span class="ai-cap-sample-tag">Rail</span>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <div class="ai-rethought-stage">
            <div class="ai-demo-controls">
              <div class="ctrl-group" role="group" aria-label="Inspect AI panel state">
                ${[
                  ['normal', 'Sample + Pace'],
                  ['waiting-429', '429 Waiting'],
                  ['critical-signin', '<10% & Sign-in'],
                  ['checking', 'Checking…'],
                  ['errors', 'All 10 Messages'],
                  ['not-configured', 'Not configured'],
                ]
                  .map(
                    ([k, lbl]) =>
                      `<button type="button" class="ctrl-btn" data-ai-demo="${k}" aria-pressed="${demoState.mode === k}">${lbl}</button>`
                  )
                  .join('')}
              </div>
            </div>
            ${renderAiPanel('neutral', 'dark', demoState, { mode: demoState.mode, id: 'ai-rethought-panel' })}
          </div>
        </div>
      `;

      root.querySelectorAll('[data-ai-demo]').forEach((btn) => {
        btn.addEventListener('click', () => {
          demoState.mode = btn.dataset.aiDemo;
          render();
        });
      });

      const refBtn = root.querySelector('[data-action="ai-refresh"]');
      if (refBtn) {
        refBtn.addEventListener('click', () => {
          demoState.aiChecking = true;
          render();
          setTimeout(() => {
            demoState.aiChecking = false;
            render();
          }, 900);
        });
      }
    }

    render();
  }

  /* --- Position Sliding Workspace Indicators --- */
  function positionIndicators(container, instant) {
    container.querySelectorAll('[data-ws-track]').forEach((track) => {
      const ind = track.querySelector('[data-ws-indicator]');
      const cur = track.querySelector('.nbar-ws-btn[aria-current="true"]');
      if (!ind) return;
      if (instant) ind.style.transition = 'none';
      if (!cur) {
        ind.style.opacity = '0';
      } else {
        ind.style.opacity = '1';
        const isVert = track.classList.contains('is-vertical');
        if (isVert) {
          const y = cur.offsetTop + Math.round((cur.offsetHeight - ind.offsetHeight) / 2);
          ind.style.transform = `translateY(${y}px)`;
        } else {
          const w = cur.offsetWidth - 2;
          const x = cur.offsetLeft + 1;
          ind.style.width = `${w}px`;
          ind.style.transform = `translateX(${x}px)`;
        }
      }
      if (instant) {
        void ind.offsetWidth;
        ind.style.transition = '';
      }
    });
    container.querySelectorAll('[data-snap-pill]').forEach((pill) => {
      pill.style.width = '';
      const w = Math.ceil(pill.offsetWidth);
      if (w > 0) pill.style.width = `${w}px`;
    });
  }

  /* --- Compute Reserved Scene Insets for Any Theme × Edge × Display --- */
  function getSceneInsets(theme, edge, display) {
    const isMac = display === 'macbook';
    let top = 12;
    let bottom = 12;
    let left = 12;
    let right = 12;

    if (isMac && edge !== 'top') {
      top = theme.shortId === 'monolith' ? 48 : 42;
    }

    if (edge === 'top') {
      if (theme.shortId === 'monolith') top = isMac ? 48 : 46;
      else if (theme.shortId === 'vellum') top = 56;
      else if (theme.shortId === 'aurora') top = 58;
      else top = isMac ? 48 : 54;
    } else if (edge === 'bottom') {
      if (theme.shortId === 'monolith') bottom = 46;
      else if (theme.shortId === 'vellum') bottom = 56;
      else if (theme.shortId === 'aurora') bottom = 58;
      else bottom = 54;
    } else if (edge === 'left') {
      left = theme.shortId === 'vellum' || theme.shortId === 'capsule' ? 68 : 70;
    } else if (edge === 'right') {
      right = theme.shortId === 'vellum' || theme.shortId === 'capsule' ? 68 : 70;
    }

    return { top, bottom, left, right };
  }

  /* --- Anchor Open Panel Inside Desktop Canvas (Fixes Monolith Notch Tab + Exact 6px Panel Gap) --- */
  function positionAnchoredPanel(canvas, slot, edge, panelKind, triggerEl, animate) {
    const cw = canvas.offsetWidth;
    const ch = canvas.offsetHeight;
    const margin = 10;
    const gap = 6;
    const panelWidths = { overview: 700, cpu: 380, memory: 380, ai: 400, battery: 340, sound: 320, clock: 312 };
    const pw = Math.min(panelWidths[panelKind] || 360, cw - margin * 2);
    slot.style.width = `${pw}px`;
    slot.classList.remove('from-top', 'from-bottom', 'from-left', 'from-right');

    const inNotchTab = !!(triggerEl && triggerEl.closest('.monolith-notch-tab-wrap'));
    const effectiveEdge = inNotchTab ? 'top' : edge;

    const cRect = canvas.getBoundingClientRect();
    const scale = cRect.width / cw || 1;
    let tx = cw / 2;
    let ty = 48;
    let tTop = 44;
    let tBottom = 44;
    let tLeft = 56;
    let tRight = cw - 56;

    if (inNotchTab) {
      const sleeve = triggerEl.closest('.nm-sleeve') || triggerEl;
      const r = sleeve.getBoundingClientRect();
      tx = (r.left - cRect.left + r.width / 2) / scale;
      tBottom = (r.bottom - cRect.top) / scale;
    } else if (triggerEl) {
      const r = triggerEl.getBoundingClientRect();
      tx = (r.left - cRect.left + r.width / 2) / scale;
      ty = (r.top - cRect.top) / scale;
      tTop = (r.top - cRect.top) / scale;
      tBottom = (r.bottom - cRect.top) / scale;
      tLeft = (r.left - cRect.left) / scale;
      tRight = (r.right - cRect.left) / scale;
    }

    slot.style.top = '';
    slot.style.bottom = '';
    slot.style.left = '';
    slot.style.right = '';
    if (!animate) {
      slot.style.animation = 'none';
    } else {
      slot.style.animation = '';
    }

    if (effectiveEdge === 'top') {
      slot.classList.add('from-top');
      const left = Math.max(margin, Math.min(cw - pw - margin, Math.round(tx - pw / 2)));
      slot.style.left = `${left}px`;
      slot.style.top = `${Math.round(tBottom + gap)}px`;
    } else if (effectiveEdge === 'bottom') {
      slot.classList.add('from-bottom');
      const left = Math.max(margin, Math.min(cw - pw - margin, Math.round(tx - pw / 2)));
      slot.style.left = `${left}px`;
      slot.style.bottom = `${Math.round(ch - tTop + gap)}px`;
    } else if (effectiveEdge === 'left') {
      slot.classList.add('from-left');
      slot.style.left = `${Math.round(tRight + gap)}px`;
      const estH = slot.offsetHeight || 380;
      const top = Math.max(margin, Math.min(ch - estH - margin, Math.round(ty)));
      slot.style.top = `${top}px`;
    } else {
      slot.classList.add('from-right');
      slot.style.right = `${Math.round(cw - tLeft + gap)}px`;
      const estH = slot.offsetHeight || 380;
      const top = Math.max(margin, Math.min(ch - estH - margin, Math.round(ty)));
      slot.style.top = `${top}px`;
    }
  }

  /* --- Interactive Chart Wiring (Hover + Keyboard Slider) --- */
  function wireChartSliders(container) {
    container.querySelectorAll('[data-chart-slider]').forEach((wrap) => {
      if (wrap.dataset.wired) return;
      wrap.dataset.wired = '1';
      const kind = wrap.dataset.chartSlider;
      const box = wrap.closest('.np-chart-box');
      const themeShort = (box && box.dataset.chartTheme) || 'monolith';
      const samples = kind === 'cpu' ? CPU_DATA.samples : MEMORY_DATA.samplesGb;
      const maxVal = kind === 'cpu' ? 100 : MEMORY_DATA.totalGb;

      const updateIdx = (idx) => {
        const clamped = Math.max(0, Math.min(samples.length - 1, idx));
        const secsAgo = (samples.length - 1 - clamped) * 2;
        const v = kind === 'cpu' ? `${samples[clamped]}%` : `${samples[clamped].toFixed(1)} GB`;
        const text = secsAgo === 0 ? `now: ${v}` : `${secsAgo} s ago: ${v}`;
        wrap.setAttribute('aria-valuenow', String(clamped));
        wrap.setAttribute('aria-valuetext', text);
        const ro = box && box.querySelector('[data-chart-readout]');
        if (ro) ro.textContent = text;
        const chart = renderHistoryChartSvg(samples, maxVal, {
          themeShort,
          showHalfGrid: kind === 'cpu',
          showAvgLine: kind === 'cpu',
          showNowDot: true,
          inspectIdx: clamped,
        });
        wrap.innerHTML = chart.html;
      };

      wrap.addEventListener('pointermove', (ev) => {
        const r = wrap.getBoundingClientRect();
        const ratio = Math.max(0, Math.min(1, (ev.clientX - r.left) / Math.max(1, r.width)));
        updateIdx(Math.round(ratio * (samples.length - 1)));
      });
      wrap.addEventListener('keydown', (ev) => {
        const cur = Number(wrap.getAttribute('aria-valuenow') || samples.length - 1);
        if (ev.key === 'ArrowLeft') { ev.preventDefault(); updateIdx(cur - 1); }
        else if (ev.key === 'ArrowRight') { ev.preventDefault(); updateIdx(cur + 1); }
        else if (ev.key === 'Home') { ev.preventDefault(); updateIdx(0); }
        else if (ev.key === 'End') { ev.preventDefault(); updateIdx(samples.length - 1); }
      });
    });
  }

  /* --- Overview Grid Keyboard Navigation (Arrows + Enter, PANELS.md §2) --- */
  function wireOverviewKeyboard(container) {
    container.querySelectorAll('.npanel[data-pkind="overview"]').forEach((panel) => {
      if (panel.dataset.ovKeyWired) return;
      panel.dataset.ovKeyWired = '1';
      panel.addEventListener('keydown', (ev) => {
        if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(ev.key)) return;
        const active = document.activeElement;
        if (!active || !panel.contains(active) || active.dataset.ovRow == null) return;
        const row = Number(active.dataset.ovRow);
        const rowEls = (r) => Array.from(panel.querySelectorAll(`[data-ov-row="${r}"]`));
        const curRow = rowEls(row);
        const idx = curRow.indexOf(active);
        if (idx === -1) return;
        ev.preventDefault();
        if (ev.key === 'ArrowLeft') {
          curRow[(idx - 1 + curRow.length) % curRow.length].focus();
        } else if (ev.key === 'ArrowRight') {
          curRow[(idx + 1) % curRow.length].focus();
        } else if (ev.key === 'ArrowDown' || ev.key === 'ArrowUp') {
          const nextRowNum = ev.key === 'ArrowDown' ? (row + 1) % 3 : (row + 2) % 3;
          const nextRow = rowEls(nextRowNum);
          if (nextRow.length) nextRow[Math.min(idx, nextRow.length - 1)].focus();
        }
      });
    });
  }

  /* --- Track Active Theme Section for Global Bar Keyboard Shortcuts (⌥B / ⌥⇧T) --- */
  let activeSectionController = null;

  /* --- Render One Complete Theme Section (Targeted Updates, Smooth Transitions, Focus & Hover) --- */
  function mountThemeSection(theme, index) {
    const section = document.createElement('section');
    section.className = 'theme-section';
    section.id = theme.id;

    const qTheme = params.get('theme');
    const matchTheme = !qTheme || qTheme === theme.id || qTheme === theme.shortId;
    const initDisplay =
      matchTheme && (params.get('display') === 'external' || params.get('display') === 'macbook')
        ? params.get('display')
        : theme.shortId === 'monolith'
          ? 'macbook'
          : 'external';
    const initEdge =
      matchTheme && ['top', 'bottom', 'left', 'right'].includes(params.get('edge')) ? params.get('edge') : 'top';
    const initWp = matchTheme && params.get('wp') === '1' ? 1 : 0;
    const initPanel =
      matchTheme && ['overview', 'cpu', 'memory', 'battery', 'sound', 'clock', 'ai'].includes(params.get('openPanel'))
        ? params.get('openPanel')
        : null;
    const initExpandStates = params.get('expandStates') === '1';

    const state = {
      display: initDisplay,
      edge: initEdge,
      wpIndex: initWp,
      activeWs: 1,
      aiMode: params.get('aiMode') === 'lowest' ? 'lowest' : theme.shortId === 'capsule' ? 'lowest' : 'provider',
      openPanel: initPanel,
      pinnedPanel: !!initPanel,
      lastTriggerSelector: null,
      volume: SOUND_DATA.volume,
      muted: SOUND_DATA.muted,
      outputId: SOUND_DATA.currentId,
      awake: true,
      calOffset: 0,
      aiChecking: false,
      wsLayouts: { 1: 'tiles', 2: 'accordion', 3: 'scrolling', 4: 'zones', 5: 'tiles' },
      wsOverrides: { 1: false, 2: true, 3: false, 4: true, 5: false },
      viewMode: window.innerWidth < 680 ? 'pan' : 'fit',
      statesExpanded: initExpandStates,
    };

    let hoverOpenTimer = null;
    let hoverCloseTimer = null;
    let lastOpenedPanel = state.openPanel;

    function clearHoverTimers() {
      clearTimeout(hoverOpenTimer);
      clearTimeout(hoverCloseTimer);
      hoverOpenTimer = null;
      hoverCloseTimer = null;
    }

    function renderPanelByKind(kind, polarity, opts) {
      if (kind === 'overview') return renderOverviewPanel(theme.shortId, polarity, state, opts);
      if (kind === 'cpu') return renderCpuPanel(theme.shortId, polarity, opts);
      if (kind === 'memory') return renderMemoryPanel(theme.shortId, polarity, opts);
      if (kind === 'battery') return renderBatteryPanel(theme.shortId, polarity, opts);
      if (kind === 'sound') return renderSoundPanel(theme.shortId, polarity, state, opts);
      if (kind === 'clock') return renderClockPanel(theme.shortId, polarity, state, opts);
      if (kind === 'ai') return renderAiPanel(theme.shortId, polarity, state, opts);
      return '';
    }

    function buildSkeleton() {
      section.innerHTML = `
        <header class="theme-header">
          <div>
            <div class="theme-badges">
              <span class="theme-badge">0${index + 1} · ${esc(theme.layout)}</span>
              <span class="theme-badge ${theme.style === 'Riced' ? 'is-riced' : 'is-minimal'}">${esc(theme.style)}</span>
              <span class="theme-badge">${esc(theme.id)}</span>
            </div>
            <h2 class="section-title">${esc(theme.name)}</h2>
            <p class="section-desc">${esc(theme.pitch)}</p>
            <p class="theme-audience">${esc(theme.audience)}</p>
          </div>
        </header>

        <!-- 01. Live Desktop -->
        <div class="subblock">
          <div class="subblock-head">
            <h3 class="subblock-title"><span class="subblock-num">01</span> Live Desktop</h3>
            <span class="subblock-hint">Tap a Workspace to switch (tap current for Overview) · Hover or tap any capsule · ⌥B bar focus · ⌥⇧T layouts</span>
          </div>

          <div class="desktop-toolbar" data-slot="toolbar"></div>

          <div class="notch-policy-banner">
            <strong>MacBook notch policy (${esc(theme.notchNonTopPolicy)}):</strong>
            <span>${esc(theme.notchNonTopReason)}</span>
          </div>

          <div class="desktop-stage-outer" data-stage-outer>
            <div class="desktop-stage-scaler" data-stage-scaler>
              <div class="desktop-canvas" data-desktop-canvas></div>
            </div>
          </div>

          <div class="mobile-panel-sheet" data-mobile-panel-sheet aria-live="polite"></div>
        </div>

        <!-- 02. Close-ups at Real Size (All 4 Edges, Both Displays) -->
        <div class="subblock">
          <div class="subblock-head">
            <h3 class="subblock-title"><span class="subblock-num">02</span> Close-ups at 1:1 Real Size · All Four Edges &amp; Both Displays</h3>
            <span class="subblock-hint">1 CSS px = 1 bar px · Horizontal bars scroll inside their frame on narrow screens</span>
          </div>
          <div class="closeups-grid" data-slot="closeups"></div>
        </div>

        <!-- 03. Panel Sheet (All 7 Panels at Real Size) -->
        <div class="subblock">
          <div class="subblock-head">
            <h3 class="subblock-title"><span class="subblock-num">03</span> All Seven Panels · Real Size</h3>
            <span class="subblock-hint">Every control is live: switch layouts, inspect CPU/Memory charts, drag Sound volume, page Clock months, refresh AI</span>
          </div>
          <div data-slot="panel-sheet"></div>
        </div>

        <!-- 04. States Sheet -->
        <div class="subblock">
          <div class="subblock-head">
            <h3 class="subblock-title"><span class="subblock-num">04</span> States Sheet · Capsules, Panel States, Bench Progress &amp; Layout Notices</h3>
            <span class="subblock-hint">100% PANELS.md coverage in ${esc(theme.name)}’s native materials and markers</span>
          </div>
          <div data-slot="states-sheet"></div>
        </div>

        <!-- 05. Wallpapers & Specification -->
        <div class="subblock">
          <div class="subblock-head">
            <h3 class="subblock-title"><span class="subblock-num">05</span> Bespoke Wallpapers &amp; Theme Spec</h3>
            <span class="subblock-hint">Procedural vector artworks ready for 5K PNG export · Click a wallpaper card to activate it above</span>
          </div>
          <div class="wp-cards" data-slot="wp-cards"></div>
          <div class="spec-grid">
            <div class="spec-box">
              <h4>Bar Tokens · Every Edge</h4>
              <dl class="spec-dl">
                ${theme.spec.barEdges
                  .map(
                    (b) => `<div class="spec-row">
                      <dt>${esc(b.edge)}</dt>
                      <dd><strong>${esc(b.thickness)}</strong> · Margin: ${esc(b.margin)} · Radius: ${esc(b.radius)}<br/>${esc(b.material)}</dd>
                    </div>`
                  )
                  .join('')}
                <div class="spec-row"><dt>Motion</dt><dd>${esc(theme.spec.motion)}</dd></div>
              </dl>
            </div>
            <div class="spec-box">
              <h4>Panels, Tones &amp; Missing Preset Fields</h4>
              <dl class="spec-dl">
                <div class="spec-row"><dt>Surface</dt><dd>${esc(theme.spec.panels.surface)}</dd></div>
                <div class="spec-row"><dt>Radius &amp; Blur</dt><dd>${esc(theme.spec.panels.radiusBlur)}</dd></div>
                <div class="spec-row"><dt>Typography</dt><dd>${esc(theme.spec.panels.type)}</dd></div>
                <div class="spec-row"><dt>Charts &amp; Meters</dt><dd>${esc(theme.spec.panels.chartsMeters)}</dd></div>
                <div class="spec-row"><dt>Semantic Tones</dt><dd>${esc(theme.spec.panels.tones)}</dd></div>
                <div class="spec-row"><dt>Pace Marker</dt><dd>${esc(theme.spec.panels.paceMarker)}</dd></div>
                <div class="spec-row"><dt>New preset fields</dt><dd><code>${esc(theme.spec.missingFields)}</code></dd></div>
              </dl>
            </div>
          </div>
        </div>
      `;
    }

    function renderToolbar() {
      const slot = section.querySelector('[data-slot="toolbar"]');
      slot.innerHTML = `
        <div class="toolbar-group">
          <span class="toolbar-label">Display</span>
          <div class="ctrl-group" role="group" aria-label="Display type">
            <button type="button" class="ctrl-btn" data-ctl="display" data-val="macbook" aria-pressed="${state.display === 'macbook'}">Notched MacBook</button>
            <button type="button" class="ctrl-btn" data-ctl="display" data-val="external" aria-pressed="${state.display === 'external'}">External</button>
          </div>
        </div>

        <div class="toolbar-group">
          <span class="toolbar-label">Edge</span>
          <div class="ctrl-group" role="group" aria-label="Bar edge">
            ${['top', 'bottom', 'left', 'right']
              .map(
                (e) =>
                  `<button type="button" class="ctrl-btn" data-ctl="edge" data-val="${e}" aria-pressed="${state.edge === e}">${e[0].toUpperCase() + e.slice(1)}</button>`
              )
              .join('')}
          </div>
        </div>

        <div class="toolbar-group">
          <span class="toolbar-label">Wallpaper</span>
          <div class="ctrl-group" role="group" aria-label="Theme wallpaper">
            ${theme.wallpapers
              .map(
                (w, i) =>
                  `<button type="button" class="ctrl-btn ctrl-btn-wp" data-ctl="wp" data-val="${i}" aria-pressed="${state.wpIndex === i}"><span class="wp-thumb-mini">${wallpaperSvg(w.id)}</span>${esc(w.name)}</button>`
              )
              .join('')}
          </div>
        </div>

        <div class="toolbar-group">
          <span class="toolbar-label">AI</span>
          <div class="ctrl-group" role="group" aria-label="AI capsule mode">
            <button type="button" class="ctrl-btn" data-ctl="aiMode" data-val="provider" aria-pressed="${state.aiMode === 'provider'}">By provider</button>
            <button type="button" class="ctrl-btn" data-ctl="aiMode" data-val="lowest" aria-pressed="${state.aiMode === 'lowest'}">Lowest</button>
          </div>
        </div>

        <div class="toolbar-group">
          <span class="toolbar-label">Scale</span>
          <div class="ctrl-group" role="group" aria-label="Desktop preview scale">
            <button type="button" class="ctrl-btn" data-ctl="viewMode" data-val="fit" aria-pressed="${state.viewMode === 'fit'}">Fit</button>
            <button type="button" class="ctrl-btn" data-ctl="viewMode" data-val="pan" aria-pressed="${state.viewMode === 'pan'}">1:1 Pan</button>
          </div>
        </div>
      `;
    }

    function renderWpCards() {
      const slot = section.querySelector('[data-slot="wp-cards"]');
      slot.innerHTML = theme.wallpapers
        .map(
          (w, i) => `<article class="wp-card${state.wpIndex === i ? ' is-selected' : ''}">
            <div class="wp-thumb">${wallpaperSvg(w.id)}</div>
            <div class="wp-card-body">
              <div class="wp-card-head">
                <strong>${esc(w.name)}</strong>
                <button type="button" class="ctrl-btn" data-ctl="wp" data-val="${i}" aria-pressed="${state.wpIndex === i}">${w.polarity === 'dark' ? 'Dark' : 'Light'} · ${state.wpIndex === i ? 'Active' : 'Apply'}</button>
              </div>
              <p>${esc(w.desc)}</p>
              <p style="font-family:var(--font-mono);font-size:10.5px;opacity:.75">${esc(w.recipe)}</p>
            </div>
          </article>`
        )
        .join('');
    }

    function renderCloseups() {
      const slot = section.querySelector('[data-slot="closeups"]');
      // Preserve scrollLeft across updates
      const savedScrolls = Array.from(slot.querySelectorAll('.closeup-scroll')).map((el) => el.scrollLeft);
      const wp = theme.wallpapers[state.wpIndex];
      const polarity = wp.polarity;
      const isLight = polarity === 'light' ? ' is-light' : '';
      const activeWsObj = WORKSPACES.find((w) => w.id === state.activeWs) || WORKSPACES[0];
      const barCommon = {
        polarity,
        activeWs: state.activeWs,
        aiMode: state.aiMode,
        volume: state.volume,
        muted: state.muted,
        awake: state.awake,
        openPanel: null,
      };

      const macBottomTopStrip =
        theme.shortId === 'monolith'
          ? renderMonolithNotchTab(state.activeWs, polarity)
          : `<div class="macos-menubar-hint" aria-hidden="true">
              <div class="mb-left"><span class="mb-bold"></span><span class="mb-bold">${esc(activeWsObj.frontApp.name)}</span><span>File</span><span>Edit</span><span>View</span><span>Window</span></div>
              <div class="mb-right"><span>Wi-Fi</span><span>Mon 14 Dec 09:41</span></div>
            </div>`;

      slot.innerHTML = `
        <div class="closeup-card">
          <div class="closeup-head"><strong>Top · Notched MacBook (180 × 32 px camera)</strong><span>1:1 · camera clear</span></div>
          <div class="closeup-scroll">
            <div class="closeup-horiz-stage is-notched${isLight}">
              ${wallpaperSvg(wp.id)}
              <div class="macbook-notch"></div>
              <div style="position:relative;z-index:45;width:100%">
                ${renderBar(theme, { ...barCommon, edge: 'top', display: 'macbook' })}
              </div>
            </div>
          </div>
        </div>

        <div class="closeup-card">
          <div class="closeup-head"><strong>Top · External Display (notchless)</strong><span>1:1 · no fake notch</span></div>
          <div class="closeup-scroll">
            <div class="closeup-horiz-stage${isLight}">
              ${wallpaperSvg(wp.id)}
              <div style="position:relative;z-index:45;width:100%">
                ${renderBar(theme, { ...barCommon, edge: 'top', display: 'external' })}
              </div>
            </div>
          </div>
        </div>

        <div class="closeup-card">
          <div class="closeup-head"><strong>Bottom · External Display (notchless)</strong><span>1:1 · panels open upward</span></div>
          <div class="closeup-scroll">
            <div class="closeup-horiz-stage is-bottom${isLight}">
              ${wallpaperSvg(wp.id)}
              <div style="position:relative;z-index:45;width:100%">
                ${renderBar(theme, { ...barCommon, edge: 'bottom', display: 'external' })}
              </div>
            </div>
          </div>
        </div>

        <div class="closeup-card">
          <div class="closeup-head"><strong>Bottom · Notched MacBook (${esc(theme.notchNonTopPolicy)})</strong><span>1:1 · top notch strip + bottom bar</span></div>
          <div class="closeup-scroll">
            <div class="closeup-horiz-stage is-notched is-bottom${isLight}" style="height:112px">
              ${wallpaperSvg(wp.id)}
              <div class="macbook-notch"></div>
              ${macBottomTopStrip}
              <div style="position:relative;z-index:45;width:100%">
                ${renderBar(theme, { ...barCommon, edge: 'bottom', display: 'macbook' })}
              </div>
            </div>
          </div>
        </div>

        <div class="closeup-vert-pair">
          <div class="closeup-card">
            <div class="closeup-head"><strong>Left Edge (Vertical)</strong><span>1:1 · panels open right</span></div>
            <div class="closeup-vert-stage${isLight}">
              ${wallpaperSvg(wp.id)}
              <div class="closeup-vert-bar-wrap">
                ${renderBar(theme, { ...barCommon, edge: 'left', display: 'external' })}
              </div>
              <div class="closeup-crop-win">
                <div class="scene-win-bar" style="padding:0 0 8px"><span class="scene-dots"><i></i><i></i><i></i></span><strong>Ghostty</strong><span class="scene-win-title">nimble — zsh</span></div>
                <div class="scene-win-line" style="font-family:var(--font-mono);font-size:11.5px;opacity:.8">cargo clippy --all-targets</div>
                <div class="scene-win-line" style="font-family:var(--font-mono);font-size:11.5px;opacity:.7">Finished dev profile in 1.12s</div>
              </div>
            </div>
          </div>

          <div class="closeup-card">
            <div class="closeup-head"><strong>Right Edge (Vertical)</strong><span>1:1 · panels open left</span></div>
            <div class="closeup-vert-stage is-right${isLight}">
              ${wallpaperSvg(wp.id)}
              <div class="closeup-vert-bar-wrap">
                ${renderBar(theme, { ...barCommon, edge: 'right', display: 'external' })}
              </div>
              <div class="closeup-crop-win">
                <div class="scene-win-bar" style="padding:0 0 8px"><span class="scene-dots"><i></i><i></i><i></i></span><strong>Zed</strong><span class="scene-win-title">BarFace.tsx</span></div>
                <div class="scene-win-line" style="font-family:var(--font-mono);font-size:11.5px;opacity:.8">anchor: "sideways-top"</div>
                <div class="scene-win-line" style="font-family:var(--font-mono);font-size:11.5px;opacity:.7">gap: 6px · direction: away</div>
              </div>
            </div>
          </div>
        </div>
      `;

      requestAnimationFrame(() => {
        positionIndicators(slot, true);
        slot.querySelectorAll('.closeup-scroll').forEach((sc, idx) => {
          if (savedScrolls[idx] != null && savedScrolls[idx] > 0) {
            sc.scrollLeft = savedScrolls[idx];
          } else if (sc.scrollWidth > sc.clientWidth + 4 && (sc.querySelector('.is-notched') || theme.shortId === 'capsule')) {
            sc.scrollLeft = Math.round((sc.scrollWidth - sc.clientWidth) / 2);
          }
        });
      });
    }

    function renderPanelSheet() {
      const slot = section.querySelector('[data-slot="panel-sheet"]');
      const ovScroll = slot.querySelector('.panel-sheet-overview-scroll');
      const savedOvScroll = ovScroll ? ovScroll.scrollLeft : 0;
      const wp = theme.wallpapers[state.wpIndex];
      const polarity = wp.polarity;
      const isLight = polarity === 'light' ? ' is-light' : '';

      slot.innerHTML = `
        <div class="panel-sheet-wrap${isLight}">
          ${wallpaperSvg(wp.id)}
          <div class="panel-sheet-inner">
            <div>
              <div class="panel-sheet-label" style="margin-bottom:6px">Workspaces Overview · max 720 px</div>
              <div class="panel-sheet-overview-scroll">
                ${renderOverviewPanel(theme.shortId, polarity, state, { id: `${theme.id}-overview` })}
              </div>
            </div>
            <div class="panel-sheet-grid">
              <div class="panel-sheet-cell" style="max-width:400px">
                <div class="panel-sheet-label">AI Usage (Rethought) · max 400 px</div>
                ${renderAiPanel(theme.shortId, polarity, state, { id: `${theme.id}-ai` })}
              </div>
              <div class="panel-sheet-cell" style="max-width:380px">
                <div class="panel-sheet-label">CPU · max 380 px</div>
                ${renderCpuPanel(theme.shortId, polarity, { id: `${theme.id}-cpu` })}
              </div>
              <div class="panel-sheet-cell" style="max-width:380px">
                <div class="panel-sheet-label">Memory · max 380 px</div>
                ${renderMemoryPanel(theme.shortId, polarity, { id: `${theme.id}-memory` })}
              </div>
              <div class="panel-sheet-cell" style="max-width:340px">
                <div class="panel-sheet-label">Battery · max 340 px</div>
                ${renderBatteryPanel(theme.shortId, polarity, { id: `${theme.id}-battery` })}
              </div>
              <div class="panel-sheet-cell" style="max-width:320px">
                <div class="panel-sheet-label">Sound · max 320 px</div>
                ${renderSoundPanel(theme.shortId, polarity, state, { id: `${theme.id}-sound` })}
              </div>
              <div class="panel-sheet-cell" style="max-width:312px">
                <div class="panel-sheet-label">Clock &amp; Calendar · max 312 px</div>
                ${renderClockPanel(theme.shortId, polarity, state, { id: `${theme.id}-clock` })}
              </div>
            </div>
          </div>
        </div>
      `;

      const newOvScroll = slot.querySelector('.panel-sheet-overview-scroll');
      if (newOvScroll && savedOvScroll > 0) newOvScroll.scrollLeft = savedOvScroll;
      wireChartSliders(slot);
      wireOverviewKeyboard(slot);
    }

    function renderStates() {
      const slot = section.querySelector('[data-slot="states-sheet"]');
      const openDiscs = new Set();
      slot.querySelectorAll('.state-disclosure[open]').forEach((d) => openDiscs.add(d.dataset.disc));
      const wp = theme.wallpapers[state.wpIndex];
      slot.innerHTML = renderStatesSheet(theme, wp.polarity, wp.id, state);
      if (openDiscs.size > 0 && !state.statesExpanded) {
        slot.querySelectorAll('.state-disclosure').forEach((d) => {
          if (openDiscs.has(d.dataset.disc)) d.setAttribute('open', '');
        });
      }
      requestAnimationFrame(() => positionIndicators(slot, true));
    }

    function scrollPanStageToBar() {
      const outer = section.querySelector('[data-stage-outer]');
      if (!outer || state.viewMode !== 'pan') return;
      const cw = state.display === 'macbook' ? 1512 : 1440;
      const ch = state.display === 'macbook' ? 982 : 900;
      if (state.edge === 'top') {
        outer.scrollTop = 0;
        outer.scrollLeft = Math.max(0, Math.round((cw - outer.clientWidth) / 2));
      } else if (state.edge === 'bottom') {
        outer.scrollTop = Math.max(0, ch - outer.clientHeight);
        outer.scrollLeft = Math.max(0, Math.round((cw - outer.clientWidth) / 2));
      } else if (state.edge === 'left') {
        outer.scrollTop = 0;
        outer.scrollLeft = 0;
      } else {
        outer.scrollTop = 0;
        outer.scrollLeft = Math.max(0, cw - outer.clientWidth);
      }
    }

    function scaleDesktop(scrollToBar) {
      const outer = section.querySelector('[data-stage-outer]');
      const scaler = section.querySelector('[data-stage-scaler]');
      const canvas = section.querySelector('[data-desktop-canvas]');
      if (!outer || !scaler || !canvas) return;
      const cw = Number(scaler.dataset.cw);
      const ch = Number(scaler.dataset.ch);

      if (state.viewMode === 'pan') {
        outer.classList.add('is-pan-mode');
        scaler.style.width = `${cw}px`;
        scaler.style.height = `${ch}px`;
        canvas.style.transform = 'scale(1)';
        if (scrollToBar) requestAnimationFrame(scrollPanStageToBar);
      } else {
        outer.classList.remove('is-pan-mode');
        scaler.style.width = '100%';
        const avail = scaler.clientWidth || 340;
        const scale = Math.min(1, avail / cw);
        scaler.style.height = `${Math.round(ch * scale)}px`;
        canvas.style.transform = `scale(${scale})`;
      }
    }

    function updateDesktopPopover(animate, focusPanel) {
      const canvas = section.querySelector('[data-desktop-canvas]');
      const layer = canvas && canvas.querySelector('.desktop-popover-layer');
      const mobileSheet = section.querySelector('[data-mobile-panel-sheet]');
      if (!canvas || !layer) return;

      const wp = theme.wallpapers[state.wpIndex];
      const polarity = wp.polarity;
      const useMobileSheet = window.innerWidth < 680 && state.viewMode === 'pan';

      // Update aria-expanded on bar buttons cleanly without rebuilding the bar
      canvas.querySelectorAll('[data-action="panel-toggle"]').forEach((btn) => {
        if (btn.dataset.panel === state.openPanel) btn.setAttribute('aria-expanded', 'true');
        else btn.removeAttribute('aria-expanded');
      });

      if (!state.openPanel) {
        layer.innerHTML = '';
        if (mobileSheet) {
          mobileSheet.classList.remove('is-open');
          mobileSheet.innerHTML = '';
        }
        lastOpenedPanel = null;
        return;
      }

      if (useMobileSheet && mobileSheet) {
        layer.innerHTML = '';
        mobileSheet.classList.add('is-open');
        mobileSheet.innerHTML = `
          <div class="mobile-panel-sheet-head">
            <span>Anchored ${esc(state.openPanel)} panel · 1:1 mobile sheet</span>
            <button type="button" class="np-btn" data-action="close-panel">Close</button>
          </div>
          <div class="mobile-panel-sheet-body">
            ${renderPanelByKind(state.openPanel, polarity, {})}
          </div>
        `;
        wireChartSliders(mobileSheet);
        wireOverviewKeyboard(mobileSheet);
        if (focusPanel) focusOpenedPanel(mobileSheet, state.openPanel);
      } else {
        if (mobileSheet) {
          mobileSheet.classList.remove('is-open');
          mobileSheet.innerHTML = '';
        }
        const shouldAnim = animate && state.openPanel !== lastOpenedPanel;
        layer.innerHTML = `<div class="desktop-popover-slot" data-popover-slot>${renderPanelByKind(state.openPanel, polarity, {})}</div>`;
        const slot = layer.querySelector('[data-popover-slot]');
        const trigger =
          state.openPanel === 'overview'
            ? canvas.querySelector('.nbar-ws-btn[aria-current="true"]')
            : canvas.querySelector(`[data-panel="${state.openPanel}"]`);
        positionAnchoredPanel(canvas, slot, state.edge, state.openPanel, trigger, shouldAnim);
        wireChartSliders(slot);
        wireOverviewKeyboard(slot);
        if (focusPanel) focusOpenedPanel(slot, state.openPanel);
      }
      lastOpenedPanel = state.openPanel;
    }

    function focusOpenedPanel(container, kind) {
      requestAnimationFrame(() => {
        if (kind === 'sound') {
          const slider = container.querySelector('.snd-slider');
          if (slider && !slider.disabled) {
            slider.focus({ preventScroll: true });
            return;
          }
        }
        if (kind === 'overview' && state.focusOverviewLayout) {
          state.focusOverviewLayout = false;
          const activeLayout = container.querySelector('.ov-layout-btn[aria-pressed="true"]') || container.querySelector('.ov-layout-btn');
          if (activeLayout) {
            activeLayout.focus({ preventScroll: true });
            return;
          }
        }
        const title = container.querySelector('.np-title');
        if (title) title.focus({ preventScroll: true });
      });
    }

    /* Smooth workspace switch in live desktop: keeps the bar DOM & glides the existing indicator! */
    function updateActiveWorkspaceInPlace() {
      const canvas = section.querySelector('[data-desktop-canvas]');
      if (!canvas) return;
      const activeWsObj = WORKSPACES.find((w) => w.id === state.activeWs) || WORKSPACES[0];

      // Update aria-current on existing bar workspace buttons so indicator glides smoothly from previous slot!
      canvas.querySelectorAll('.nbar-ws-btn[data-ws]').forEach((btn) => {
        const id = Number(btn.dataset.ws);
        if (id === state.activeWs) btn.setAttribute('aria-current', 'true');
        else btn.removeAttribute('aria-current');
      });
      positionIndicators(canvas, false);

      // Update front app label & icon
      canvas.querySelectorAll('.nbar-front').forEach((el) => {
        el.setAttribute('title', `${activeWsObj.frontApp.name} — ${activeWsObj.frontApp.title}`);
        const svg = el.querySelector('svg');
        if (svg) svg.outerHTML = ICONS.app(activeWsObj.frontApp.name, el.classList.contains('nm-side-app') ? 16 : 14);
        const nameEl = el.querySelector('.nbar-front-name');
        if (nameEl) nameEl.textContent = activeWsObj.frontApp.name;
      });
      canvas.querySelectorAll('.nm-side-app').forEach((el) => {
        el.setAttribute('title', `${activeWsObj.frontApp.name} — ${activeWsObj.frontApp.title}`);
        el.innerHTML = ICONS.app(activeWsObj.frontApp.name, 16);
      });

      // Update scene windows
      const winsInner = canvas.querySelector('.scene-windows-inner');
      if (winsInner) {
        winsInner.innerHTML = buildSceneWindowsHtml(activeWsObj);
      }
      const mbApp = canvas.querySelector('.macos-menubar-hint .mb-app');
      if (mbApp) mbApp.textContent = activeWsObj.frontApp.name;
    }

    function buildSceneWindowsHtml(activeWsObj) {
      return activeWsObj.sceneWindows.length
        ? activeWsObj.sceneWindows
            .map(
              (win) => `<div class="scene-win" style="left:${win.x}%;top:${win.y}%;width:${win.w}%;height:${win.h}%">
                <div class="scene-win-frame">
                  <div class="scene-win-bar">
                    <span class="scene-dots"><i></i><i></i><i></i></span>
                    <strong>${esc(win.app)}</strong>
                    <span class="scene-win-title">${esc(win.title)}</span>
                  </div>
                  <div class="scene-win-body">
                    ${win.lines.map((l) => `<div class="scene-win-line">${esc(l)}</div>`).join('')}
                  </div>
                </div>
              </div>`
            )
            .join('')
        : `<div class="scene-empty-state"><span class="scene-empty-pill">${esc(activeWsObj.name)} · No windows</span></div>`;
    }

    function renderLiveDesktop(opts) {
      const o = opts || {};
      const wp = theme.wallpapers[state.wpIndex];
      const polarity = wp.polarity;
      const isMac = state.display === 'macbook';
      const canvasW = isMac ? 1512 : 1440;
      const canvasH = isMac ? 982 : 900;
      const insets = getSceneInsets(theme, state.edge, state.display);
      const activeWsObj = WORKSPACES.find((w) => w.id === state.activeWs) || WORKSPACES[0];

      const scaler = section.querySelector('[data-stage-scaler]');
      const canvas = section.querySelector('[data-desktop-canvas]');
      scaler.dataset.cw = String(canvasW);
      scaler.dataset.ch = String(canvasH);
      canvas.className = `desktop-canvas${polarity === 'light' ? ' is-light' : ''}`;
      canvas.style.width = `${canvasW}px`;
      canvas.style.height = `${canvasH}px`;

      const barCommon = {
        polarity,
        activeWs: state.activeWs,
        aiMode: state.aiMode,
        volume: state.volume,
        muted: state.muted,
        awake: state.awake,
        openPanel: state.openPanel,
      };

      const macTopNotchExtra =
        isMac && state.edge !== 'top'
          ? theme.shortId === 'monolith'
            ? renderMonolithNotchTab(state.activeWs, polarity)
            : `<div class="macos-menubar-hint" aria-hidden="true">
                <div class="mb-left"><span class="mb-bold"></span><span class="mb-bold mb-app">${esc(activeWsObj.frontApp.name)}</span><span>File</span><span>Edit</span><span>View</span><span>Window</span></div>
                <div class="mb-right"><span>Wi-Fi</span><span>Mon 14 Dec 09:41</span></div>
              </div>`
          : '';

      canvas.innerHTML = `
        ${wallpaperSvg(wp.id)}
        ${isMac ? '<div class="macbook-notch" aria-label="MacBook camera notch"></div>' : ''}
        ${macTopNotchExtra}
        <div class="scene-windows" style="top:${insets.top}px;bottom:${insets.bottom}px;left:${insets.left}px;right:${insets.right}px" data-action="scene-bg">
          <div class="scene-windows-inner">${buildSceneWindowsHtml(activeWsObj)}</div>
        </div>
        <div class="bar-mount edge-${state.edge}${isMac && (state.edge === 'left' || state.edge === 'right') ? (theme.shortId === 'monolith' ? ' below-notchtab' : ' below-menubar') : ''}">
          ${renderBar(theme, { ...barCommon, edge: state.edge, display: state.display })}
        </div>
        <div class="desktop-popover-layer"></div>
      `;

      scaleDesktop(!!o.scrollToBar);
      requestAnimationFrame(() => {
        positionIndicators(canvas, true);
        updateDesktopPopover(!!o.animatePanel, !!o.focusPanel);
      });
    }

    function updateVolumeInBars() {
      section.querySelectorAll('[data-panel="sound"]').forEach((btn) => {
        btn.classList.toggle('is-muted', state.muted);
        btn.setAttribute('aria-label', `Volume: ${state.muted ? 'muted' : state.volume + '%'}`);
        const svg = btn.querySelector('svg');
        if (svg) svg.outerHTML = ICONS.volume(state.muted, 14);
        const val = btn.querySelector('.r-val');
        if (val) val.textContent = `${state.volume}%`;
      });
    }

    /* --- Delegated Event Handling (Zero Listener Leaks, Preserves Focus & Scroll!) --- */
    function wireDelegatedEvents() {
      section.addEventListener('pointerdown', () => {
        activeSectionController = controller;
      });
      section.addEventListener('focusin', () => {
        activeSectionController = controller;
      });

      // Click delegation
      section.addEventListener('click', (ev) => {
        const ctlBtn = ev.target.closest('[data-ctl]');
        if (ctlBtn) {
          const ctl = ctlBtn.dataset.ctl;
          const val = ctlBtn.dataset.val;
          if (ctl === 'display') {
            state.display = val;
            renderToolbar();
            renderLiveDesktop({ scrollToBar: true });
          } else if (ctl === 'edge') {
            state.edge = val;
            renderToolbar();
            renderLiveDesktop({ scrollToBar: true });
          } else if (ctl === 'wp') {
            state.wpIndex = Number(val);
            renderToolbar();
            renderWpCards();
            renderLiveDesktop({});
            renderCloseups();
            renderPanelSheet();
            renderStates();
          } else if (ctl === 'aiMode') {
            state.aiMode = val;
            renderToolbar();
            renderLiveDesktop({});
            renderCloseups();
          } else if (ctl === 'viewMode') {
            state.viewMode = val;
            renderToolbar();
            scaleDesktop(true);
            updateDesktopPopover(false, false);
          }
          // Restore focus to matching control button
          const nextFocus = section.querySelector(`[data-ctl="${ctl}"][data-val="${val}"]`);
          if (nextFocus) nextFocus.focus({ preventScroll: true });
          return;
        }

        const actBtn = ev.target.closest('[data-action]');
        if (!actBtn) return;
        const action = actBtn.dataset.action;

        if (action === 'ws-click') {
          const id = Number(actBtn.dataset.ws);
          const inDesktop = !!actBtn.closest('[data-desktop-canvas]');
          if (id === state.activeWs && inDesktop) {
            state.openPanel = state.openPanel === 'overview' ? null : 'overview';
            state.pinnedPanel = !!state.openPanel;
            state.lastTriggerSelector = `.nbar-ws-btn[data-ws="${id}"]`;
            updateDesktopPopover(true, !!state.openPanel);
          } else {
            state.activeWs = id;
            if (inDesktop) {
              state.openPanel = null;
              state.pinnedPanel = false;
            }
            updateActiveWorkspaceInPlace();
            updateDesktopPopover(false, false);
            renderPanelSheet();
            renderCloseups();
          }
          return;
        }

        if (action === 'panel-toggle') {
          const inDesktop = !!actBtn.closest('[data-desktop-canvas]');
          if (!inDesktop) return;
          clearHoverTimers();
          const panel = actBtn.dataset.panel;
          if (state.openPanel === panel && state.pinnedPanel) {
            state.openPanel = null;
            state.pinnedPanel = false;
          } else {
            state.openPanel = panel;
            state.pinnedPanel = true;
            state.lastTriggerSelector = `[data-panel="${panel}"]`;
          }
          updateDesktopPopover(true, !!state.openPanel);
          return;
        }

        if (action === 'close-panel') {
          closeDesktopPanel(true);
          return;
        }

        if (action === 'scene-bg') {
          if (state.openPanel) closeDesktopPanel(false);
          return;
        }

        if (action === 'awake-off') {
          state.awake = false;
          renderLiveDesktop({});
          renderCloseups();
          return;
        }

        if (action === 'ov-switch') {
          state.activeWs = Number(actBtn.dataset.ws);
          state.openPanel = null;
          state.pinnedPanel = false;
          updateActiveWorkspaceInPlace();
          updateDesktopPopover(false, false);
          renderPanelSheet();
          renderCloseups();
          return;
        }

        if (action === 'ov-layout') {
          state.wsLayouts[state.activeWs] = actBtn.dataset.layout;
          state.wsOverrides[state.activeWs] = actBtn.dataset.layout !== 'tiles';
          updateDesktopPopover(false, false);
          renderPanelSheet();
          const refoc = section.querySelector(`.npanel[data-pkind="overview"] [data-layout="${actBtn.dataset.layout}"]`);
          if (refoc) refoc.focus({ preventScroll: true });
          return;
        }

        if (action === 'ov-default') {
          state.wsLayouts[state.activeWs] = 'tiles';
          state.wsOverrides[state.activeWs] = false;
          updateDesktopPopover(false, false);
          renderPanelSheet();
          return;
        }

        if (action === 'sound-mute') {
          state.muted = !state.muted;
          updateVolumeInBars();
          updateDesktopPopover(false, false);
          renderPanelSheet();
          return;
        }

        if (action === 'sound-output') {
          state.outputId = Number(actBtn.dataset.outputId);
          updateDesktopPopover(false, false);
          renderPanelSheet();
          return;
        }

        if (action === 'cal-prev') {
          state.calOffset -= 1;
          updateDesktopPopover(false, false);
          renderPanelSheet();
          return;
        }
        if (action === 'cal-next') {
          state.calOffset += 1;
          updateDesktopPopover(false, false);
          renderPanelSheet();
          return;
        }
        if (action === 'cal-today') {
          state.calOffset = 0;
          updateDesktopPopover(false, false);
          renderPanelSheet();
          return;
        }

        if (action === 'ai-refresh') {
          state.aiChecking = true;
          updateDesktopPopover(false, false);
          renderPanelSheet();
          setTimeout(() => {
            state.aiChecking = false;
            updateDesktopPopover(false, false);
            renderPanelSheet();
          }, 900);
          return;
        }

        if (action === 'toggle-all-states') {
          state.statesExpanded = !state.statesExpanded;
          const disclosures = section.querySelectorAll('.state-disclosure');
          disclosures.forEach((d) => {
            if (state.statesExpanded) d.setAttribute('open', '');
            else d.removeAttribute('open');
          });
          actBtn.setAttribute('aria-pressed', String(state.statesExpanded));
          actBtn.textContent = state.statesExpanded ? 'Collapse all' : 'Expand all panel states';
          return;
        }
      });

      // Live Sound Slider updates without rebuilding panel
      section.addEventListener('input', (ev) => {
        const inp = ev.target.closest('[data-action="sound-slider"]');
        if (!inp) return;
        state.volume = Number(inp.value);
        section.querySelectorAll('[data-action="sound-slider"]').forEach((s) => {
          s.value = String(state.volume);
          s.style.setProperty('--p', `${state.volume}%`);
          s.setAttribute('aria-valuetext', `${state.volume}%`);
        });
        section.querySelectorAll('[data-sound-val]').forEach((v) => {
          v.textContent = `${state.volume}%`;
        });
        updateVolumeInBars();
      });

      // Hover open/close on (hover: hover) devices (PANELS.md §13: 140 ms open, 60 ms switch, 280 ms leave; Overview never hovers!)
      if (CAN_HOVER) {
        const canvas = section.querySelector('[data-desktop-canvas]');
        canvas.addEventListener('pointerover', (ev) => {
          const cap = ev.target.closest('[data-action="panel-toggle"]');
          if (cap) {
            if (state.pinnedPanel) return;
            clearHoverTimers();
            const panel = cap.dataset.panel;
            if (state.openPanel === panel) return;
            const delay = state.openPanel ? 60 : 140;
            hoverOpenTimer = setTimeout(() => {
              state.openPanel = panel;
              state.pinnedPanel = false;
              state.lastTriggerSelector = `[data-panel="${panel}"]`;
              updateDesktopPopover(true, false);
            }, delay);
            return;
          }
          if (ev.target.closest('[data-popover-slot]')) {
            clearTimeout(hoverCloseTimer);
            hoverCloseTimer = null;
          }
        });

        canvas.addEventListener('pointerout', (ev) => {
          if (state.pinnedPanel || !state.openPanel) return;
          const fromCapOrPanel = ev.target.closest('[data-action="panel-toggle"], [data-popover-slot]');
          if (!fromCapOrPanel) return;
          const to = ev.relatedTarget;
          if (to && to.closest && to.closest('[data-action="panel-toggle"], [data-popover-slot]')) return;
          clearTimeout(hoverOpenTimer);
          clearTimeout(hoverCloseTimer);
          hoverCloseTimer = setTimeout(() => {
            if (!state.pinnedPanel) {
              state.openPanel = null;
              updateDesktopPopover(false, false);
            }
          }, 280);
        });
      }

      // Bar keyboard navigation (PANELS.md §13: Arrows, Home, End between Workspaces)
      section.addEventListener('keydown', (ev) => {
        const wsBtn = ev.target.closest('[data-desktop-canvas] .nbar-ws-btn[data-ws]');
        if (!wsBtn) return;
        const allWs = Array.from(section.querySelectorAll('[data-desktop-canvas] .nbar-ws-btn[data-ws]'));
        const idx = allWs.indexOf(wsBtn);
        if (idx === -1) return;
        if (ev.key === 'ArrowRight' || ev.key === 'ArrowDown') {
          ev.preventDefault();
          allWs[(idx + 1) % allWs.length].focus();
        } else if (ev.key === 'ArrowLeft' || ev.key === 'ArrowUp') {
          ev.preventDefault();
          allWs[(idx - 1 + allWs.length) % allWs.length].focus();
        } else if (ev.key === 'Home') {
          ev.preventDefault();
          allWs[0].focus();
        } else if (ev.key === 'End') {
          ev.preventDefault();
          allWs[allWs.length - 1].focus();
        }
      });
    }

    function closeDesktopPanel(restoreFocus) {
      clearHoverTimers();
      const triggerSel = state.lastTriggerSelector;
      state.openPanel = null;
      state.pinnedPanel = false;
      updateDesktopPopover(false, false);
      if (restoreFocus && triggerSel) {
        const canvas = section.querySelector('[data-desktop-canvas]');
        const trig = canvas && canvas.querySelector(triggerSel);
        if (trig) trig.focus({ preventScroll: true });
      }
    }

    const controller = {
      focusBar: () => {
        const cur = section.querySelector('[data-desktop-canvas] .nbar-ws-btn[aria-current="true"]');
        if (cur) cur.focus();
      },
      openLayoutPicker: () => {
        state.openPanel = 'overview';
        state.pinnedPanel = true;
        state.focusOverviewLayout = true;
        state.lastTriggerSelector = `.nbar-ws-btn[data-ws="${state.activeWs}"]`;
        updateDesktopPopover(true, true);
      },
      closeIfOpen: (restoreFocus) => {
        if (state.openPanel) {
          closeDesktopPanel(restoreFocus);
          return true;
        }
        return false;
      },
      containsTarget: (el) => section.contains(el),
      containsPanelOrBar: (el) => !!(el && el.closest && (el.closest('[data-popover-slot]') || el.closest('[data-mobile-panel-sheet]') || el.closest('.bar-mount') || el.closest('.monolith-notch-tab-wrap'))),
    };

    // Document-level outside click & Escape handling
    document.addEventListener('click', (ev) => {
      if (!state.openPanel) return;
      if (controller.containsPanelOrBar(ev.target)) return;
      closeDesktopPanel(false);
    });

    document.addEventListener('keydown', (ev) => {
      if (ev.key === 'Escape' && state.openPanel) {
        closeDesktopPanel(true);
      }
    });

    buildSkeleton();
    renderToolbar();
    renderWpCards();
    renderLiveDesktop({ scrollToBar: state.viewMode === 'pan' });
    renderCloseups();
    renderPanelSheet();
    renderStates();
    wireDelegatedEvents();

    const ro = new ResizeObserver(() => {
      scaleDesktop(false);
      positionIndicators(section, true);
      if (state.openPanel) updateDesktopPopover(false, false);
    });
    ro.observe(section);

    if (!activeSectionController) activeSectionController = controller;
    return section;
  }

  /* --- Global Bar Shortcuts (⌥B / Alt+B and ⌥⇧T / Alt+Shift+T from PANELS.md §2 & §13) --- */
  function wireGlobalShortcuts() {
    document.addEventListener('keydown', (ev) => {
      if (!activeSectionController) return;
      if (ev.altKey && !ev.metaKey && !ev.ctrlKey && !ev.shiftKey && ev.code === 'KeyB') {
        ev.preventDefault();
        activeSectionController.focusBar();
      } else if (ev.altKey && ev.shiftKey && !ev.metaKey && !ev.ctrlKey && ev.code === 'KeyT') {
        ev.preventDefault();
        activeSectionController.openLayoutPicker();
      }
    });
  }

  /* --- Sticky Nav Active Highlight --- */
  function wireNavHighlight() {
    const links = Array.from(document.querySelectorAll('.nav-link'));
    const targets = links.map((a) => document.querySelector(a.getAttribute('href'))).filter(Boolean);
    const io = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) {
            links.forEach((l) => l.classList.toggle('is-active', l.getAttribute('href') === '#' + entry.target.id));
          }
        });
      },
      { rootMargin: '-25% 0px -65% 0px' }
    );
    targets.forEach((el) => io.observe(el));
  }

  /* --- Boot --- */
  function boot() {
    initAiRethought();
    const root = document.getElementById('themes-root');
    THEMES.forEach((theme, i) => {
      root.appendChild(mountThemeSection(theme, i));
    });
    wireGlobalShortcuts();
    wireNavHighlight();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot);
  } else {
    boot();
  }
})();
