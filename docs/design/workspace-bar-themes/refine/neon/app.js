/* ==========================================================================
   Nimble Workspace Bar Themes — Interactive Prototype Engine
   Gemini 4 Neon · Monolith & Ember
   ========================================================================== */

(() => {
  const D = window.NEON_DATA;

  const HOVER_OPEN_MS = 140;
  const HOVER_SWITCH_MS = 60;
  const HOVER_CLOSE_MS = 280;

  /* Active section for keyboard shortcuts */
  let activeThemeId = "monolith";

  /* Per-theme reactive state (defaults match the owner's real 2-display desk) */
  const state = {
    monolith: {
      id: "monolith",
      name: "Monolith",
      tagline: "Architectural smoked glass and obsidian — crisp white ink, 12 pt internal hairlines, and a flush 32 pt notch sleeve.",
      badge: "Minimal · Smoked glass",
      display: "external", // HISENSE 4K default for Monolith
      notch: "auto",       // auto | on | off
      edge: "top",         // top | bottom
      palette: "obsidian",
      aiMode: "byProvider",
      showSys: false,
      focusOpacity: D.PALETTES.monolith.obsidian.focusOpacity,
      focusedWin: "left",
      activeWs: "1",
      showHints: false,
      panel: null,         // { id, mode: 'peek' | 'pinned' | 'keyboard', triggerEl }
      volume: 64,
      muted: false,
      soundOutput: 1,
      calOffset: 0,
      aiRefreshing: false,
      aiCheckedLabel: "Checked 2 min ago",
      overviewLayout: "Tiles",
      showcaseAiState: "default",
      showcaseBatState: "charging",
      showcasePinMode: "pinned",
    },
    ember: {
      id: "ember",
      name: "Ember",
      tagline: "Warm matte terminal segments slanted at −12° — calm 28% rest accents that ignite on hover, chamfered notch cap, and 45% brass-amber focus.",
      badge: "Riced · Slanted mono",
      display: "macbook",  // 14" MacBook Pro default for Ember
      notch: "auto",       // auto | on | off
      edge: "top",         // top | bottom
      palette: "carbon",   // Carbon palette default for Ember
      aiMode: "byProvider",
      showSys: false,      // CPU and Memory off on MacBook default
      focusOpacity: D.PALETTES.ember.carbon.focusOpacity,
      focusedWin: "left",
      activeWs: "1",
      showHints: false,
      panel: null,
      volume: 64,
      muted: false,
      soundOutput: 1,
      calOffset: 0,
      aiRefreshing: false,
      aiCheckedLabel: "Checked 2 min ago",
      overviewLayout: "Tiles",
      showcaseAiState: "default",
      showcaseBatState: "charging",
      showcasePinMode: "pinned",
    },
  };

  /* Hover timers per theme */
  const timers = {
    monolith: { open: null, close: null },
    ember: { open: null, close: null },
  };

  /* ========================================================================
     Helpers
     ======================================================================== */
  function getPalette(themeId) {
    const st = state[themeId];
    return D.PALETTES[themeId][st.palette];
  }

  function paletteCssVars(pal, focusOpacityOverride) {
    const op = focusOpacityOverride ?? pal.focusOpacity;
    return [
      `--surface:${pal.surface}`,
      `--surface-solid:${pal.surfaceSolid}`,
      `--segment:${pal.segment}`,
      `--segment-high:${pal.segmentHigh}`,
      `--notch-bg:${pal.notchBg}`,
      `--ink:${pal.ink}`,
      `--ink-muted:${pal.inkMuted}`,
      `--ink-dim:${pal.inkDim}`,
      `--accent:${pal.accent}`,
      `--on-accent:${pal.onAccent}`,
      `--focus-color:${pal.focus}`,
      `--focus-opacity:${op}`,
      `--focus-width:${pal.focusWidth}px`,
      `--ok:${pal.ok}`,
      `--warn:${pal.warn}`,
      `--bad:${pal.bad}`,
      `--signal:${pal.signal}`,
      `--panel:${pal.panel}`,
      `--line:${pal.line}`,
      `--line-strong:${pal.lineStrong}`,
      `--track:${pal.track}`,
      `--fill:${pal.fill}`,
      `--fill-hover:${pal.fillHover}`,
      `--chart:${pal.chart}`,
      `--meter:${pal.meter}`,
      `--pace:${pal.pace}`,
      `--win-bg:${pal.winBg}`,
      `--win-chrome:${pal.winChrome}`,
      `--win-border:${pal.winBorder}`,
      `--win-text:${pal.winText}`,
      `--win-muted:${pal.winMuted}`,
    ].join(";");
  }

  function effectiveNotch(displayKey, notchMode) {
    const disp = D.DISPLAYS[displayKey];
    if (notchMode === "on") return { drawNotch: true, hardwareCam: disp.hasHardwareNotch, notchOffOnHw: false };
    if (notchMode === "off") return { drawNotch: false, hardwareCam: disp.hasHardwareNotch, notchOffOnHw: disp.hasHardwareNotch };
    return { drawNotch: disp.hasHardwareNotch, hardwareCam: disp.hasHardwareNotch, notchOffOnHw: false };
  }

  function keyHintBadge(shortcut) {
    return `<span class="key-hint" aria-hidden="true">${shortcut}</span>`;
  }

  /* ========================================================================
     Bar Component Renderers
     ======================================================================== */
  function renderWsSlot(ws, activeId, opts = {}) {
    const isCur = ws.id === activeId;
    const label = `Workspace ${ws.name} · ${ws.label}`;
    const showHint = isCur && opts.interactive;
    return `
      <button type="button" class="ws-slot${isCur ? " wb-ws-trigger" : ""}"
        data-ws="${ws.id}"
        ${isCur ? `data-panel-trigger="overview" data-key="⌥W"` : ""}
        data-current="${isCur}"
        data-occupied="${!isCur && ws.occupied}"
        data-showing="${!isCur && ws.showingElsewhere}"
        aria-current="${isCur ? "true" : "false"}"
        aria-label="${label}"
        title="${label} · ${isCur ? "Current · click for Overview (⌥W)" : ws.showingElsewhere ? "Showing on another display" : `${ws.windows} windows`}"
        ${isCur && opts.expandedPanel === "overview" ? `aria-expanded="true"` : ""}
        ${isCur && opts.pinnedPanel === "overview" ? `data-pinned="true"` : ""}
        ${isCur && opts.kbPanel === "overview" ? `data-kb-active="true"` : ""}>
        <span>${ws.name}</span>
        ${showHint ? keyHintBadge("⌥W") : ""}
      </button>`;
  }

  function renderAiCapsuleInner(mode, accounts = D.AI_ACCOUNTS_DEFAULT, opts = {}) {
    if (mode === "lowest") {
      const pct = opts.pct !== undefined ? opts.pct : 58;
      const pace = opts.pace !== undefined ? opts.pace : 70;
      const tone = opts.tone ?? (pct !== null && pct < 10 ? "bad" : pct !== null && pct < 30 ? "warn" : "ok");
      const st = opts.state ?? "live";
      const behind = opts.behind ?? true;
      const name = opts.name !== undefined ? opts.name : "Claude";
      const hint = opts.hint !== undefined ? opts.hint : "5h · 2h10m";
      const r = 6.6;
      const paceRad = pace != null ? (pace / 100) * 2 * Math.PI : null;
      const px = paceRad != null ? (9 + r * Math.cos(paceRad)).toFixed(2) : null;
      const py = paceRad != null ? (9 + r * Math.sin(paceRad)).toFixed(2) : null;
      return `
        <span class="ai-lowest" data-tone="${tone}" data-state="${st}" data-behind="${behind}">
          <svg class="ai-ring" viewBox="0 0 18 18" aria-hidden="true">
            <circle class="ai-ring-track" cx="9" cy="9" r="${r}"/>
            ${pct !== null ? `<circle class="ai-ring-arc" cx="9" cy="9" r="${r}" pathLength="100" stroke-dasharray="${pct} 100"/>` : ""}
            ${behind && pct !== null && px !== null ? `<circle class="ai-ring-pip" cx="${px}" cy="${py}" r="1.9"/>` : ""}
          </svg>
          ${name && pct !== null ? `<span class="ai-lowest-name">${name}</span>` : ""}
          <span class="ai-prov-val">${behind && pct !== null ? `<span class="ai-behind-chev">↘</span>` : ""}${pct === null ? "AI —" : `${pct}<span class="wb-unit">%</span>`}</span>
          ${hint && pct !== null ? `<span class="ai-lowest-hint">${hint}</span>` : ""}
          ${st === "waiting" ? `<span class="ai-state-pip wait" title="Rate limited (429)">◷</span>` : ""}
          ${st === "error" ? `<span class="ai-state-pip err" title="Check failed">!</span>` : ""}
        </span>`;
    }

    const limit = opts.maxCount ?? 4;
    const shown = accounts.slice(0, limit);
    const more = accounts.length - shown.length;
    const r = 9.6;
    return (
      shown
        .map((a) => {
          const pct = a.capsulePct;
          const pace = a.capsulePace ?? null;
          const behind = Boolean(a.behind);
          const tone = a.capsuleTone || (pct !== null && pct < 10 ? "bad" : pct !== null && pct < 30 ? "warn" : "ok");
          const stateAttr = a.status || "live";
          const paceRad = behind && pct !== null && pace != null ? (pace / 100) * 2 * Math.PI : null;
          const px = paceRad != null ? (12 + r * Math.cos(paceRad)).toFixed(2) : null;
          const py = paceRad != null ? (12 + r * Math.sin(paceRad)).toFixed(2) : null;
          return `
            <span class="ai-prov" data-provider="${a.provider}" data-tone="${tone}" data-state="${stateAttr}" data-behind="${behind}">
              <span class="ai-emblem">
                <svg class="ai-ring ai-prov-ring" viewBox="0 0 24 24" aria-hidden="true">
                  <circle class="ai-ring-track" cx="12" cy="12" r="${r}"/>
                  ${pct !== null ? `<circle class="ai-ring-arc" cx="12" cy="12" r="${r}" pathLength="100" stroke-dasharray="${pct} 100"/>` : ""}
                  ${px !== null ? `<circle class="ai-ring-pip" cx="${px}" cy="${py}" r="2.15"/>` : ""}
                </svg>
                ${D.providerMarkSvg(a.provider, a.name)}
              </span>
              <span class="ai-prov-val">${behind && pct !== null ? `<span class="ai-behind-chev">↘</span>` : ""}${pct === null ? "—" : `${pct}<span class="wb-unit">%</span>`}</span>
              ${stateAttr === "waiting" ? `<span class="ai-state-pip wait" title="Rate limited (429)">◷</span>` : ""}
              ${stateAttr === "error" ? `<span class="ai-state-pip err" title="Check failed">!</span>` : ""}
            </span>`;
        })
        .join("") + (more > 0 ? `<span class="ai-more-pill">+${more}</span>` : "")
    );
  }

  function renderBar(themeId, opts = {}) {
    const st = state[themeId];
    const displayKey = opts.display ?? st.display;
    const notchMode = opts.notch ?? st.notch;
    const edge = opts.edge ?? st.edge;
    const aiMode = opts.aiMode ?? st.aiMode;
    const showSys = opts.showSys ?? st.showSys;
    const showCup = opts.showCup ?? false;
    const interactive = opts.interactive !== false;
    const { drawNotch, hardwareCam, notchOffOnHw } = effectiveNotch(displayKey, notchMode);
    const activeWsObj = D.WORKSPACES.find((w) => w.id === st.activeWs) || D.WORKSPACES[0];
    const expandedPanel = interactive ? st.panel?.id ?? null : null;
    const pinnedPanel = interactive && (st.panel?.mode === "pinned" || st.panel?.mode === "keyboard") ? st.panel.id : null;
    const kbPanel = interactive && st.panel?.mode === "keyboard" ? st.panel.id : null;

    const btnAttrs = (panelId, key, extra = "") => `
      data-panel-trigger="${panelId}" data-key="${key}"
      aria-haspopup="dialog"
      aria-expanded="${expandedPanel === panelId ? "true" : "false"}"
      ${pinnedPanel === panelId ? `data-pinned="true"` : ""}
      ${kbPanel === panelId ? `data-kb-active="true"` : ""}
      ${extra}`;

    const frontCap = `
      <div class="wb-cap" data-kind="app">
        <div class="wb-item wb-item-front" title="${activeWsObj.frontApp.name}">
          ${D.ICONS[activeWsObj.frontApp.icon]}
          <span class="wb-front-name">${activeWsObj.frontApp.name}</span>
        </div>
      </div>`;

    const aiCount = displayKey === "macbook" && aiMode === "byProvider" ? 3 : 4;
    const aiCap = `
      <div class="wb-cap" data-kind="ai">
        <button type="button" class="wb-item wb-item-ai" ${btnAttrs("aiUsage", "⌥A")} title="AI usage · Hover to peek, click to pin (⌥A)">
          ${renderAiCapsuleInner(aiMode, D.AI_ACCOUNTS_DEFAULT, { maxCount: aiCount })}
          ${interactive ? keyHintBadge("⌥A") : ""}
        </button>
      </div>`;

    const sysCap = showSys
      ? `<div class="wb-cap" data-kind="system">
          <button type="button" class="wb-item wb-item-cpu" ${btnAttrs("cpu", "⌥P")} title="CPU: 24% · Hover to peek (⌥P)">
            ${D.ICONS.cpu}<span class="wb-val-sys">24<span class="wb-unit">%</span></span>
            ${interactive ? keyHintBadge("⌥P") : ""}
          </button>
          <button type="button" class="wb-item wb-item-mem" ${btnAttrs("memory", "⌥M")} title="Memory: 51% · Hover to peek (⌥M)">
            ${D.ICONS.memory}<span class="wb-val-sys">51<span class="wb-unit">%</span></span>
            ${interactive ? keyHintBadge("⌥M") : ""}
          </button>
        </div>`
      : "";

    const deviceCap = `
      <div class="wb-cap" data-kind="device">
        ${showCup ? `<button type="button" class="wb-item wb-item-cup" title="Display is kept awake. Click to let it sleep.">${D.ICONS.cup}</button>` : ""}
        <button type="button" class="wb-item wb-item-bat" data-power="charging" ${btnAttrs("battery", "⌥B")} title="Battery: 84% · Charging (⌥B)">
          ${D.ICONS.battery(84, "charging")}<span>84<span class="wb-unit">%</span></span>
          ${interactive ? keyHintBadge("⌥B") : ""}
        </button>
        <button type="button" class="wb-item wb-item-vol" data-muted="${st.muted}" ${btnAttrs("volume", "⌥S")} title="Volume: ${st.muted ? "Muted" : st.volume + "%"} (⌥S)">
          ${D.ICONS.speaker(st.muted, st.volume)}<span class="wb-vol-num">${st.volume}<span class="wb-unit">%</span></span>
          ${interactive ? keyHintBadge("⌥S") : ""}
        </button>
      </div>`;

    const clockCap = `
      <div class="wb-cap" data-kind="clock">
        <button type="button" class="wb-item wb-item-clock" ${btnAttrs("clock", "⌥D")} title="Clock: Mon 14 Dec · 14:41 (⌥D)">
          <span class="wb-date">Mon 14 Dec</span>
          <span class="wb-time">14:41</span>
          ${interactive ? keyHintBadge("⌥D") : ""}
        </button>
      </div>`;

    const wsOpts = { interactive, expandedPanel, pinnedPanel, kbPanel };
    const wsLeft = D.WORKSPACES.slice(0, 3).map((w) => renderWsSlot(w, st.activeWs, wsOpts)).join("");
    const wsRight = D.WORKSPACES.slice(3).map((w) => renderWsSlot(w, st.activeWs, wsOpts)).join("");
    const wsAll = D.WORKSPACES.map((w) => renderWsSlot(w, st.activeWs, wsOpts)).join("");

    let centreHtml = "";
    let inlineWsInStart = "";

    if (drawNotch) {
      if (themeId === "monolith") {
        centreHtml = `
          <nav class="wb-notch-sleeve" aria-label="Workspaces">
            <div class="ws-row">${wsLeft}</div>
            <div class="wb-notch-keystone">${!hardwareCam ? `<span class="wb-notch-keystone-pill" aria-hidden="true"></span>` : ""}</div>
            <div class="ws-row">${wsRight}</div>
          </nav>`;
      } else {
        centreHtml = `
          <nav class="wb-notch-sleeve" aria-label="Workspaces">
            <div class="wb-ember-notch-rail"><div class="ws-row">${wsLeft}</div></div>
            <div class="wb-ember-cap">${!hardwareCam ? `<span class="wb-notch-keystone-pill" aria-hidden="true"></span>` : ""}</div>
            <div class="wb-ember-notch-rail"><div class="ws-row">${wsRight}</div></div>
          </nav>`;
      }
    } else if (notchOffOnHw) {
      /* MacBook with Notch: Off — unsplit Workspaces tucked cleanly left of camera clear span */
      inlineWsInStart = `
        <nav class="wb-cap" data-kind="workspaces" aria-label="Workspaces">
          <div class="ws-row">${wsAll}</div>
        </nav>`;
    } else {
      /* Notchless display with Notch Auto / Off — Workspaces centred as one unified group */
      const wsWrapClass = themeId === "monolith" ? "wb-cap wb-ws-tab" : "wb-cap";
      centreHtml = `
        <div class="wb-zone wb-zone-centre">
          <nav class="${wsWrapClass}" data-kind="workspaces" aria-label="Workspaces">
            <div class="ws-row">${wsAll}</div>
          </nav>
        </div>`;
    }

    const startHtml = notchOffOnHw
      ? `<div class="wb-zone wb-zone-start"><div class="wb-start-left">${frontCap}${aiCap}</div>${inlineWsInStart}</div>`
      : `<div class="wb-zone wb-zone-start">${frontCap}${aiCap}</div>`;

    return `
      <div class="wb-bar" data-edge="${edge}" data-notched="${drawNotch}" data-notch-off-hw="${notchOffOnHw}">
        ${startHtml}
        ${centreHtml}
        <div class="wb-zone wb-zone-end">
          ${sysCap}
          ${deviceCap}
          ${clockCap}
        </div>
      </div>`;
  }

  /* ========================================================================
     Panel Renderers (Zero-loss PANELS.md for AI & Battery + interactive others)
     ======================================================================== */
  function renderModeFooter(mode, panelId = null) {
    const entry = panelId ? D.KEY_ORDER.find((k) => k.panel === panelId) : null;
    if (mode === "keyboard") {
      return `
        <div class="pnl-mode-foot">
          <span class="pnl-mode-tag pinned">Keyboard${entry ? ` · ${entry.badge}` : ""}</span>
          <span class="pnl-kbd-hints">
            <kbd class="pnl-kbd">←</kbd><kbd class="pnl-kbd">→</kbd> neighbour
            ${entry ? `<kbd class="pnl-kbd">${entry.badge}</kbd>` : ""}<kbd class="pnl-kbd">Esc</kbd> close
          </span>
        </div>`;
    }
    if (mode === "pinned") {
      return `
        <div class="pnl-mode-foot">
          <span class="pnl-mode-tag pinned">${D.ICONS.pin(true)} Pinned open</span>
          <span>Click capsule${entry ? `, <kbd class="pnl-kbd">${entry.badge}</kbd>` : ""} or <kbd class="pnl-kbd">Esc</kbd> to close</span>
        </div>`;
    }
    return `
      <div class="pnl-mode-foot">
        <span class="pnl-mode-tag">Hover peek</span>
        <span>Click to pin${entry ? ` · <kbd class="pnl-kbd">${entry.badge}</kbd> toggle` : ""}</span>
      </div>`;
  }

  function renderAiPanel(themeId, opts = {}) {
    const st = state[themeId];
    const mode = opts.mode || "peek";
    const variant = opts.variant || "default";
    const isPinned = mode === "pinned" || mode === "keyboard";
    const isKb = mode === "keyboard";
    const refreshing = opts.interactive && st.aiRefreshing;
    const subtitle = variant === "unconfigured"
      ? "Not configured"
      : refreshing
        ? "Checking accounts…"
        : variant === "alerts"
          ? "Checked at an unknown time"
          : st.aiCheckedLabel;

    const accounts = variant === "alerts" ? D.AI_ACCOUNTS_ALERTS : D.AI_ACCOUNTS_DEFAULT;

    const headHtml = `
      <header class="pnl-head">
        <div class="pnl-title-col">
          <h4 class="pnl-title">AI usage</h4>
          <span class="pnl-sub">${subtitle}</span>
        </div>
        <div class="pnl-head-actions">
          ${
            variant !== "unconfigured"
              ? `<button type="button" class="pnl-btn" data-action="ai-refresh" ${refreshing ? `aria-disabled="true"` : ""}>
                  ${D.ICONS.refresh}<span>${refreshing ? "Checking…" : "Refresh"}</span>
                </button>`
              : ""
          }
          <button type="button" class="pnl-btn pnl-pin-btn" data-action="toggle-pin" aria-pressed="${isPinned}" title="${isPinned ? "Pinned · click to unpin" : "Pin panel open"}">
            ${D.ICONS.pin(isPinned)}
          </button>
        </div>
      </header>`;

    let bodyHtml = "";
    if (variant === "unconfigured") {
      bodyHtml = `
        <p class="ai-empty-note">
          Add accounts to check on the <strong style="text-decoration:underline;cursor:pointer">Workspace bar page</strong>. Nimble checks only the providers you add and stores the last good reading locally.
        </p>`;
    } else {
      const calloutHtml =
        variant === "default"
          ? themeId === "monolith"
            ? `<div class="ai-banner" role="note">
                <span>12% behind pace · runs out at 11:20 (31 min before 11:51)</span>
                <span class="ai-banner-key"><i></i>even pace</span>
              </div>`
            : `<div class="ai-ember-hero" role="note">
                <span class="pnl-caps">Closest to its limit</span>
                <span class="ai-ember-hero-name">${D.providerMarkSvg("claude")}<span>Claude · Personal · 5 h</span></span>
                <strong class="ai-ember-hero-val">58%<small>left</small></strong>
                <div class="ai-meter">
                  <span class="ai-fill" style="width:58%;background:var(--warn)"></span>
                  <span class="ai-pace" style="left:70%"></span>
                </div>
                <span class="ai-ember-hero-note">12% behind pace · runs out at 11:20 (31 min before 11:51 reset)</span>
              </div>`
          : "";

      const colsHtml = `
        <div class="ai-cols pnl-caps" aria-hidden="true">
          <span>Limit</span><span>Even pace</span><span>Left</span><span>Resets in</span>
        </div>`;

      const accountsHtml = accounts
        .map((acct) => {
          let lastGroup = null;
          const rows = acct.limits
            .map((lim) => {
              let gRow = "";
              if (lim.group && lim.group !== lastGroup) {
                lastGroup = lim.group;
                gRow = `<li class="ai-group-hd">${lim.group}</li>`;
              }
              if (lim.unlimited) {
                return (
                  gRow +
                  `<li class="ai-row" data-unlimited="true">
                    <span class="ai-lim-name">${lim.name}</span>
                    <div class="ai-unlimited-chip">Unlimited</div>
                    <span class="ai-pct" style="color:var(--ink-muted)">—</span>
                    <span class="ai-reset">—</span>
                  </li>`
                );
              }
              return (
                gRow +
                `<li class="ai-row" data-tone="${lim.tone}" data-behind="${lim.behind > 0}">
                  <span class="ai-lim-name">${lim.name}${lim.window ? `<em>${lim.window}</em>` : ""}</span>
                  <div class="ai-meter" role="img" aria-label="${lim.name}: ${lim.remaining}% left">
                    <span class="ai-fill" style="width:${lim.remaining}%"></span>
                    ${lim.pace != null ? `<span class="ai-pace" style="left:${lim.pace}%"></span>` : ""}
                  </div>
                  <span class="ai-pct">${lim.remaining}%</span>
                  <span class="ai-reset">${lim.resetsIn}</span>
                </li>`
              );
            })
            .join("");

          const badges = [
            acct.plan ? `<span class="ai-plan-chip">${acct.plan}</span>` : "",
            acct.status === "waiting" ? `<span class="ai-badge" data-tone="warn">Waiting · 429</span>` : "",
            acct.status === "stale" ? `<span class="ai-badge">Stale · ${acct.ageMinutes} min ago</span>` : "",
            acct.signIn ? `<span class="ai-badge" data-tone="warn">Needs sign-in</span>` : "",
            acct.status === "error" ? `<span class="ai-badge" data-tone="bad">Error</span>` : "",
            acct.resetsAvailable != null
              ? `<span class="ai-resets-chip" data-none="${acct.resetsAvailable === 0}">${D.ICONS.refresh}${acct.resetsAvailable > 0 ? `${acct.resetsAvailable} resets available` : "No resets"}</span>`
              : "",
          ].join("");

          const extraMsg =
            acct.status === "waiting"
              ? `<p class="ai-alert-box" role="alert">${acct.message} Next check at ${acct.retryAt}.</p>`
              : acct.signIn
                ? `<p class="ai-empty-note">No reading. ${acct.message}</p><button type="button" class="pnl-btn" style="width:fit-content">Open Workspace bar page ↗</button>`
                : acct.status === "error"
                  ? `<p class="ai-alert-box" data-tone="bad" role="alert">No reading. ${acct.message}</p>`
                  : "";

          return `
            <section class="ai-acct" data-status="${acct.status}">
              <header class="ai-acct-head">
                <span class="ai-tile">${D.providerMarkSvg(acct.provider, acct.name)}</span>
                <h5 class="ai-acct-name">${acct.name}</h5>
                ${badges}
              </header>
              ${rows ? `<ul class="ai-rows">${rows}</ul>` : ""}
              ${extraMsg}
            </section>`;
        })
        .join("");

      const emberKey =
        themeId === "ember" && variant === "default"
          ? `<div class="ai-key-line">
              <span><i style="display:inline-block;width:2.5px;height:10px;background:var(--pace);transform:skewX(-12deg)"></i>Even pace until reset</span>
              <span><i style="display:inline-block;width:10px;height:5px;border:1px solid var(--warn)"></i>Behind pace</span>
            </div>`
          : "";

      bodyHtml = `${calloutHtml}${colsHtml}<div class="ai-acct-list">${accountsHtml}</div>${emberKey}`;
    }

    return `
      <article class="bar-panel" style="--pw:400px" data-pinned="${isPinned}" data-keyboard="${isKb}" role="dialog" aria-label="AI usage">
        ${headHtml}
        ${bodyHtml}
        ${renderModeFooter(mode, "aiUsage")}
      </article>`;
  }

  function renderBatteryPanel(themeId, opts = {}) {
    const mode = opts.mode || "peek";
    const variant = opts.variant || "charging";
    const bat = D.BATTERY_STATES[variant] || D.BATTERY_STATES.charging;
    const isPinned = mode === "pinned" || mode === "keyboard";
    const isKb = mode === "keyboard";
    const chipTone = bat.power === "low" ? "bad" : bat.power === "battery" ? "neutral" : "ok";

    const headHtml = `
      <header class="pnl-head">
        <div class="pnl-title-col">
          <h4 class="pnl-title">Battery</h4>
          <span class="pnl-sub">${bat.subtitle}</span>
        </div>
        <div class="pnl-head-actions">
          <span class="pnl-chip" data-tone="${chipTone}">${bat.chip}</span>
          <button type="button" class="pnl-btn pnl-pin-btn" data-action="toggle-pin" aria-pressed="${isPinned}" title="${isPinned ? "Pinned · click to unpin" : "Pin panel open"}">
            ${D.ICONS.pin(isPinned)}
          </button>
        </div>
      </header>`;

    let bodyHtml = "";
    if (bat.percent === null) {
      bodyHtml = `<p class="ai-empty-note">No battery installed on this computer. Running directly from power adapter.</p>`;
    } else {
      const barsHtml = bat.history
        .map((b) => `<i data-s="${b.s}" style="--h:${Math.max(b.p, 4)}%"></i>`)
        .join("");

      bodyHtml = `
        <section class="bat-hero-card" data-power="${bat.power}">
          <div class="bat-hero-top">
            <strong class="bat-big">${bat.percent}<small>%</small></strong>
            <span class="bat-status">${bat.statusLine}</span>
          </div>
          <div class="bat-gauge"><i style="width:${bat.percent}%"></i></div>
        </section>

        <figure class="bat-hist" style="margin:0" aria-label="Charge over the last 12 hours">
          <div class="bat-hist-head">
            <span class="pnl-caps">Last 12 hours</span>
            <span class="bat-hist-key">
              <span data-s="charging">Charging</span>
              <span data-s="battery">On battery</span>
            </span>
          </div>
          <div class="bat-bars">${barsHtml}</div>
          <figcaption class="bat-axis"><span>12 h ago</span><span>6 h</span><span>Now</span></figcaption>
        </figure>

        <div style="display:grid;gap:4px">
          ${themeId === "ember" ? `<span class="pnl-caps">Health</span>` : ""}
          <dl class="bat-health">
            <div class="bat-health-row">
              <dt>Maximum capacity</dt>
              <dd><span>${bat.health.maxCapacity}%</span><span class="bat-mini-bar"><i style="width:${bat.health.maxCapacity}%"></i></span></dd>
            </div>
            <div class="bat-health-row">
              <dt>Cycle count</dt>
              <dd>${bat.health.cycles}</dd>
            </div>
            <div class="bat-health-row">
              <dt>Condition</dt>
              <dd data-cond="${bat.health.condition === "Normal" ? "ok" : "warn"}">${bat.health.condition}</dd>
            </div>
            <div class="bat-health-row">
              <dt>Temperature</dt>
              <dd>${bat.health.temp}</dd>
            </div>
          </dl>
        </div>

        ${
          bat.awake
            ? `<div class="bat-awake">
                ${D.ICONS.cup}
                <span>Keeping the display awake for ${bat.awake.duration}</span>
                <span class="bat-awake-stop"><kbd class="pnl-kbd">${bat.awake.shortcut}</kbd> stops</span>
              </div>`
            : ""
        }`;
    }

    return `
      <article class="bar-panel" style="--pw:340px" data-pinned="${isPinned}" data-keyboard="${isKb}" role="dialog" aria-label="Battery">
        ${headHtml}
        ${bodyHtml}
        ${renderModeFooter(mode, "battery")}
      </article>`;
  }

  function renderCpuPanel(themeId, mode) {
    const isPinned = mode === "pinned" || mode === "keyboard";
    const isKb = mode === "keyboard";
    const pts = D.CPU_SAMPLES.map((v, i) => `${((i / (D.CPU_SAMPLES.length - 1)) * 320).toFixed(1)},${(50 - (v / 100) * 46).toFixed(1)}`).join(" ");
    const area = `0,52 ${pts} 320,52`;
    return `
      <article class="bar-panel" style="--pw:360px" data-pinned="${isPinned}" data-keyboard="${isKb}" role="dialog" aria-label="CPU">
        <header class="pnl-head">
          <div class="pnl-title-col">
            <h4 class="pnl-title">CPU</h4>
            <span class="pnl-sub">Last minute, every 2 s</span>
          </div>
          <div class="pnl-head-actions">
            <span class="pnl-chip" data-tone="ok">Normal load</span>
            <button type="button" class="pnl-btn pnl-pin-btn" data-action="toggle-pin" aria-pressed="${isPinned}">${D.ICONS.pin(isPinned)}</button>
          </div>
        </header>
        <div class="sys-hero">
          <strong>24%</strong>
          <span>14 cores · 10 performance · 4 efficiency</span>
        </div>
        <div class="sys-chart-box">
          <div style="display:flex;justify-content:space-between;font-size:10.5px;color:var(--ink-muted)">
            <span>100% scale</span><strong style="color:var(--ink)">now: 24%</strong><span>peak 54%</span>
          </div>
          <svg class="sys-chart-svg" viewBox="0 0 320 52" preserveAspectRatio="none">
            <line x1="0" y1="26" x2="320" y2="26" stroke="var(--line)" stroke-dasharray="3 3"/>
            <line x1="0" y1="36" x2="320" y2="36" stroke="var(--ink-muted)" stroke-opacity="0.45" stroke-dasharray="2 3"/>
            <polygon points="${area}" fill="var(--chart)" fill-opacity="0.14"/>
            <polyline points="${pts}" fill="none" stroke="var(--chart)" stroke-width="1.8" stroke-linejoin="round"/>
          </svg>
          <div class="bat-axis"><span>1 min ago</span><span>average 28%</span><span>now</span></div>
        </div>
        <div class="sys-cores">
          <div class="sys-core-group">
            <div class="sys-core-bars">${D.CPU_CORES_P.map((v) => `<i style="--h:${v}%" data-hot="${v >= 60}"></i>`).join("")}</div>
            <span class="pnl-caps">Performance</span>
          </div>
          <div class="sys-core-group">
            <div class="sys-core-bars">${D.CPU_CORES_E.map((v) => `<i style="--h:${v}%"></i>`).join("")}</div>
            <span class="pnl-caps">Efficiency</span>
          </div>
        </div>
        <div class="sys-apps">
          ${D.CPU_APPS.map((a) => `
            <div class="sys-app-row">
              <span class="sys-app-init">${a.initials}</span>
              <span>${a.name}</span>
              <span class="sys-app-track"><i style="width:${a.rel}%"></i></span>
              <span class="sys-app-val">${a.pct}</span>
            </div>`).join("")}
        </div>
        <div style="display:flex;justify-content:flex-start"><button type="button" class="pnl-btn">Open Activity Monitor ↗</button></div>
        ${renderModeFooter(mode, "cpu")}
      </article>`;
  }

  function renderMemoryPanel(themeId, mode) {
    const isPinned = mode === "pinned" || mode === "keyboard";
    const isKb = mode === "keyboard";
    const cols = themeId === "monolith"
      ? ["var(--ink)", "color-mix(in oklab,var(--ink) 62%,transparent)", "color-mix(in oklab,var(--ink) 38%,transparent)", "color-mix(in oklab,var(--ink) 22%,transparent)"]
      : ["var(--accent)", "var(--bad)", "var(--ok)", "color-mix(in oklab,var(--ink) 24%,transparent)"];
    return `
      <article class="bar-panel" style="--pw:360px" data-pinned="${isPinned}" data-keyboard="${isKb}" role="dialog" aria-label="Memory">
        <header class="pnl-head">
          <div class="pnl-title-col">
            <h4 class="pnl-title">Memory</h4>
            <span class="pnl-sub">Used out of installed</span>
          </div>
          <div class="pnl-head-actions">
            <span class="pnl-chip" data-tone="ok">Normal pressure</span>
            <button type="button" class="pnl-btn pnl-pin-btn" data-action="toggle-pin" aria-pressed="${isPinned}">${D.ICONS.pin(isPinned)}</button>
          </div>
        </header>
        <div class="sys-hero">
          <strong>18.4 GB</strong>
          <span>of 36 GB · Swap 1.2 of 4 GB</span>
        </div>
        <div class="mem-track">
          <span style="width:31%;background:${cols[0]}"></span>
          <span style="width:12%;background:${cols[1]}"></span>
          <span style="width:8%;background:${cols[2]}"></span>
          <span style="width:19%;background:${cols[3]}"></span>
        </div>
        <div class="mem-legend">
          <div class="mem-legend-item"><span class="mem-swatch"><i style="background:${cols[0]}"></i>Apps</span><strong>11.2 GB</strong></div>
          <div class="mem-legend-item"><span class="mem-swatch"><i style="background:${cols[1]}"></i>Wired</span><strong>4.3 GB</strong></div>
          <div class="mem-legend-item"><span class="mem-swatch"><i style="background:${cols[2]}"></i>Compressed</span><strong>2.9 GB</strong></div>
          <div class="mem-legend-item"><span class="mem-swatch"><i style="background:${cols[3]}"></i>Cached files</span><strong>6.8 GB</strong></div>
        </div>
        <div class="sys-apps">
          ${D.MEM_APPS.map((a) => `
            <div class="sys-app-row">
              <span class="sys-app-init">${a.initials}</span>
              <span>${a.name}</span>
              <span class="sys-app-track"><i style="width:${a.rel}%"></i></span>
              <span class="sys-app-val">${a.gb}</span>
            </div>`).join("")}
        </div>
        ${renderModeFooter(mode, "memory")}
      </article>`;
  }

  function renderSoundPanel(themeId, mode) {
    const st = state[themeId];
    const isPinned = mode === "pinned" || mode === "keyboard";
    const isKb = mode === "keyboard";
    const curOut = D.SOUND_OUTPUTS.find((o) => o.id === st.soundOutput) || D.SOUND_OUTPUTS[0];
    const outIcon = (k) => (k === "headphones" ? D.ICONS.headphones : k === "display" ? D.ICONS.displayOut : D.ICONS.laptopOut);
    return `
      <article class="bar-panel" style="--pw:320px" data-pinned="${isPinned}" data-keyboard="${isKb}" role="dialog" aria-label="Sound">
        <header class="pnl-head">
          <div class="pnl-title-col">
            <h4 class="pnl-title">Sound</h4>
            <span class="pnl-sub">${curOut.name}</span>
          </div>
          <div class="pnl-head-actions">
            <button type="button" class="pnl-btn pnl-pin-btn" data-action="toggle-pin" aria-pressed="${isPinned}">${D.ICONS.pin(isPinned)}</button>
          </div>
        </header>
        <div class="snd-row">
          <button type="button" class="pnl-btn" style="padding:4px 6px" data-action="toggle-mute" aria-pressed="${st.muted}" title="${st.muted ? "Unmute" : "Mute"}">
            ${D.ICONS.speaker(st.muted, st.volume)}
          </button>
          <input class="snd-slider" type="range" min="0" max="100" value="${st.volume}" data-action="set-vol" aria-label="Volume" style="${st.muted ? "opacity:0.45" : ""}"/>
          <strong style="text-align:right">${st.volume}%</strong>
        </div>
        <div class="snd-outputs">
          <span class="pnl-caps" style="margin-bottom:3px">Output</span>
          ${D.SOUND_OUTPUTS.map((o) => `
            <button type="button" class="snd-out-btn" data-action="set-output" data-out-id="${o.id}" aria-pressed="${o.id === st.soundOutput}">
              ${outIcon(o.kind)}
              <span>${o.name}</span>
              ${o.id === st.soundOutput ? D.ICONS.check : ""}
            </button>`).join("")}
        </div>
        ${renderModeFooter(mode, "volume")}
      </article>`;
  }

  function isoWeekNumber(date) {
    const t = new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate()));
    t.setUTCDate(t.getUTCDate() - ((t.getUTCDay() + 6) % 7) + 3);
    const jan1 = new Date(Date.UTC(t.getUTCFullYear(), 0, 1));
    return Math.floor((t - jan1) / 86400000 / 7) + 1;
  }

  function renderClockPanel(themeId, mode) {
    const st = state[themeId];
    const isPinned = mode === "pinned" || mode === "keyboard";
    const isKb = mode === "keyboard";
    const today = new Date(Date.UTC(2026, 11, 14, 12)); // Mon 14 Dec 2026
    const first = new Date(Date.UTC(2026, 11 + st.calOffset, 1, 12));
    const monthIdx = first.getUTCMonth();
    const monthLabel = first.toLocaleDateString("en-GB", { month: "long", year: "numeric", timeZone: "UTC" });
    const start = new Date(first);
    start.setUTCDate(1 - ((first.getUTCDay() + 6) % 7));

    let rowsHtml = "";
    const cur = new Date(start);
    for (let w = 0; w < 6; w++) {
      const thurs = new Date(cur);
      thurs.setUTCDate(cur.getUTCDate() + 3);
      const wk = isoWeekNumber(thurs);
      let cells = `<th class="clk-wk" scope="row">${wk}</th>`;
      for (let d = 0; d < 7; d++) {
        const dt = new Date(cur);
        dt.setUTCDate(cur.getUTCDate() + d);
        const inMonth = dt.getUTCMonth() === monthIdx;
        const isToday = dt.getUTCFullYear() === today.getUTCFullYear() && dt.getUTCMonth() === today.getUTCMonth() && dt.getUTCDate() === today.getUTCDate();
        cells += `<td data-outside="${!inMonth}" ${isToday ? `aria-current="date"` : ""}><span>${dt.getUTCDate()}</span></td>`;
      }
      rowsHtml += `<tr>${cells}</tr>`;
      cur.setUTCDate(cur.getUTCDate() + 7);
    }

    return `
      <article class="bar-panel" style="--pw:312px" data-pinned="${isPinned}" data-keyboard="${isKb}" role="dialog" aria-label="Clock">
        <div class="clk-today">
          <span class="clk-big">14:41</span>
          <div class="clk-date-col">
            <strong>Monday 14 December</strong>
            <span>Week 51</span>
          </div>
          <button type="button" class="pnl-btn pnl-pin-btn" data-action="toggle-pin" aria-pressed="${isPinned}">${D.ICONS.pin(isPinned)}</button>
        </div>
        <div class="clk-head">
          <h4>${monthLabel}</h4>
          <button type="button" class="pnl-btn" data-action="cal-today" ${st.calOffset === 0 ? `disabled style="opacity:0.45"` : ""}>Today</button>
          <button type="button" class="pnl-btn" style="padding:4px 6px" data-action="cal-prev" aria-label="Previous month">${D.ICONS.chevLeft}</button>
          <button type="button" class="pnl-btn" style="padding:4px 6px" data-action="cal-next" aria-label="Next month">${D.ICONS.chevRight}</button>
        </div>
        <table class="clk-grid">
          <thead>
            <tr><th>Wk</th><th>Mo</th><th>Tu</th><th>We</th><th>Th</th><th>Fr</th><th>Sa</th><th>Su</th></tr>
          </thead>
          <tbody>${rowsHtml}</tbody>
        </table>
        ${renderModeFooter(mode, "clock")}
      </article>`;
  }

  function renderOverviewPanel(themeId, mode) {
    const st = state[themeId];
    const isPinned = mode === "pinned" || mode === "keyboard";
    const isKb = mode === "keyboard";
    const layouts = ["Tiles", "Accordion", "Scrolling", "Zones"];
    return `
      <article class="bar-panel" style="--pw:520px" data-pinned="${isPinned}" data-keyboard="${isKb}" role="dialog" aria-label="Workspaces overview">
        <header class="pnl-head">
          <div class="pnl-title-col">
            <h4 class="pnl-title">Workspaces overview</h4>
            <span class="pnl-sub">Layout for Workspace ${st.activeWs} · ${st.overviewLayout}</span>
          </div>
          <div class="pnl-head-actions">
            <kbd class="pnl-kbd">⌥⇧T</kbd>
            <button type="button" class="pnl-btn pnl-pin-btn" data-action="toggle-pin" aria-pressed="${isPinned}">${D.ICONS.pin(isPinned)}</button>
          </div>
        </header>
        <div class="ov-layout-row">
          ${layouts.map((l) => `<button type="button" class="ov-layout-btn" data-action="set-layout" data-layout="${l}" aria-pressed="${st.overviewLayout === l}">${l}</button>`).join("")}
        </div>
        <span class="pnl-caps">${D.DISPLAYS[st.display].displayName}</span>
        <div class="ov-cards">
          ${D.WORKSPACES.map((w) => {
            const isCur = w.id === st.activeWs;
            return `
              <button type="button" class="ov-card" data-action="ov-switch" data-ws="${w.id}" aria-current="${isCur}">
                <div class="ov-thumb"><i></i><i></i></div>
                <div class="ov-card-row">
                  <strong>${w.name} · ${w.label}</strong>
                  <kbd class="pnl-kbd">${w.shortcut}</kbd>
                </div>
                <div class="ov-card-row" style="color:var(--ink-muted)">
                  <span>${w.windows} ${w.windows === 1 ? "window" : "windows"}</span>
                  ${isCur ? `<span class="pnl-chip" data-tone="ok" style="padding:1px 5px;font-size:9.5px">Current</span>` : w.showingElsewhere ? `<span class="ai-plan-chip">Showing</span>` : !w.occupied ? `<span>Empty</span>` : ""}
                </div>
              </button>`;
          }).join("")}
        </div>
        ${renderModeFooter(mode, "overview")}
      </article>`;
  }

  function renderPanelById(themeId, panelId, mode) {
    if (panelId === "aiUsage") return renderAiPanel(themeId, { mode, interactive: true });
    if (panelId === "battery") return renderBatteryPanel(themeId, { mode, variant: "charging" });
    if (panelId === "cpu") return renderCpuPanel(themeId, mode);
    if (panelId === "memory") return renderMemoryPanel(themeId, mode);
    if (panelId === "volume") return renderSoundPanel(themeId, mode);
    if (panelId === "clock") return renderClockPanel(themeId, mode);
    if (panelId === "overview") return renderOverviewPanel(themeId, mode);
    return "";
  }

  /* ========================================================================
     Section Builders (Live Desktop, Close-ups, Capsule Sheet, Panels, Spec)
     ======================================================================== */
  function buildLiveDesktopHtml(themeId) {
    const st = state[themeId];
    const pal = getPalette(themeId);
    const disp = D.DISPLAYS[st.display];
    const { drawNotch, hardwareCam } = effectiveNotch(st.display, st.notch);
    const barReserve = themeId === "monolith" ? (drawNotch || hardwareCam ? 32 : 42) : drawNotch || hardwareCam ? 32 : 28;
    const activeWs = D.WORKSPACES.find((w) => w.id === st.activeWs) || D.WORKSPACES[0];

    return `
      <div class="sub-block" id="${themeId}-desktop">
        <div class="sub-head">
          <h3>Live desktop</h3>
          <p>Hover capsules to peek, click to pin, click a window to shift focus, or press <kbd class="pnl-kbd">⌥A</kbd> <kbd class="pnl-kbd">⌥W</kbd> <kbd class="pnl-kbd">⌥P</kbd> <kbd class="pnl-kbd">⌥M</kbd> <kbd class="pnl-kbd">⌥B</kbd> <kbd class="pnl-kbd">⌥S</kbd> <kbd class="pnl-kbd">⌥D</kbd> (same key closes; <kbd class="pnl-kbd">←</kbd><kbd class="pnl-kbd">→</kbd> cycle; <kbd class="pnl-kbd">Esc</kbd> closes).</p>
        </div>

        <div class="controls-panel" data-controls="${themeId}">
          <div class="ctrl-group">
            <span class="ctrl-label">Display</span>
            <div class="seg-group">
              <button type="button" class="seg-btn" data-ctrl="display" data-val="macbook" aria-pressed="${st.display === "macbook"}">MacBook 14&quot;</button>
              <button type="button" class="seg-btn" data-ctrl="display" data-val="external" aria-pressed="${st.display === "external"}">External 4K</button>
            </div>
          </div>

          <div class="ctrl-group">
            <span class="ctrl-label">Notch</span>
            <div class="seg-group">
              <button type="button" class="seg-btn" data-ctrl="notch" data-val="auto" aria-pressed="${st.notch === "auto"}">Auto</button>
              <button type="button" class="seg-btn" data-ctrl="notch" data-val="on" aria-pressed="${st.notch === "on"}">On</button>
              <button type="button" class="seg-btn" data-ctrl="notch" data-val="off" aria-pressed="${st.notch === "off"}">Off</button>
            </div>
          </div>

          <div class="ctrl-group">
            <span class="ctrl-label">Edge</span>
            <div class="seg-group">
              <button type="button" class="seg-btn" data-ctrl="edge" data-val="top" aria-pressed="${st.edge === "top"}">Top</button>
              <button type="button" class="seg-btn" data-ctrl="edge" data-val="bottom" aria-pressed="${st.edge === "bottom"}">Bottom</button>
            </div>
          </div>

          <div class="ctrl-group">
            <span class="ctrl-label">AI</span>
            <div class="seg-group">
              <button type="button" class="seg-btn" data-ctrl="aiMode" data-val="byProvider" aria-pressed="${st.aiMode === "byProvider"}">Providers</button>
              <button type="button" class="seg-btn" data-ctrl="aiMode" data-val="lowest" aria-pressed="${st.aiMode === "lowest"}">Lowest</button>
            </div>
          </div>

          <div class="ctrl-group">
            <span class="ctrl-label">Palette</span>
            <div class="palette-pills">
              ${Object.values(D.PALETTES[themeId])
                .map(
                  (p) => `
                <button type="button" class="pal-btn" data-ctrl="palette" data-val="${p.id}" aria-pressed="${st.palette === p.id}">
                  <span class="pal-dot" style="background:linear-gradient(135deg,${p.swatch[0]} 50%,${p.swatch[1]} 50%)"></span>
                  <span>${p.name}</span>
                </button>`
                )
                .join("")}
            </div>
          </div>

          <div class="ctrl-group slider-group">
            <span class="ctrl-label">Focus opacity</span>
            <input class="focus-slider" type="range" min="0" max="100" value="${st.focusOpacity}" data-ctrl="focusOpacity" aria-label="${st.name} focus transparency"/>
            <span class="slider-val" data-focus-readout="${themeId}">${st.focusOpacity}%</span>
            <button type="button" class="mini-action-btn" data-ctrl="focusDefault" title="Reset to recommended default">Default (${pal.focusOpacity}%)</button>
            <button type="button" class="mini-action-btn" data-ctrl="toggleSys" aria-pressed="${st.showSys}">+ CPU · Mem</button>
            <button type="button" class="mini-action-btn" data-ctrl="toggleHints" aria-pressed="${st.showHints}">Key hints (⌥)</button>
          </div>
        </div>

        <div class="desktop-shell">
          <div class="desktop-viewport" data-skin="${themeId}" data-appearance="${pal.appearance}" style="${paletteCssVars(pal, st.focusOpacity)}">
            <div class="desktop-stage-scaler" data-scaler="${themeId}">
              <div class="desktop-canvas" data-canvas="${themeId}" data-edge="${st.edge}" data-hw-notch="${hardwareCam}"
                style="width:${disp.width}px;height:${disp.height}px;--bar-reserve:${barReserve}px;--win-r:${themeId === "monolith" ? "12px" : "8px"}">
                ${D.wallpaperSvg(themeId, pal.id)}
                ${hardwareCam ? `<div class="hw-camera" aria-hidden="true"></div>` : ""}

                <div class="wb-root" data-bar-root="${themeId}" data-edge="${st.edge}" data-hints="${st.showHints}">
                  ${renderBar(themeId, { interactive: true })}
                </div>

                <div class="dt-windows">
                  <div class="dt-win" data-win="left" data-focused="${st.focusedWin === "left"}">
                    <div class="dt-win-chrome">
                      <span class="dt-win-dots"><i></i><i></i><i></i></span>
                      <span class="dt-win-title">${activeWs.frontApp.name} — nimble / src-tauri / bar / styles.rs</span>
                      <span class="dt-win-tag">${st.focusedWin === "left" ? `Focused · ${pal.focus} @ ${st.focusOpacity}%` : "Inactive"}</span>
                    </div>
                    <div class="dt-win-body">
                      <div class="code-line"><span class="code-ln">1</span><span><span class="tk-c">// ${st.name} (${pal.name}) — calm focus ring decoupled from bar accent</span></span></div>
                      <div class="code-line"><span class="code-ln">2</span><span><span class="tk-k">pub struct</span> <span class="tk-f">ThemeFocus</span> {</span></div>
                      <div class="code-line"><span class="code-ln">3</span><span>    <span class="tk-k">pub</span> color: &amp;<span class="tk-k">'static str</span>,   <span class="tk-c">// "${pal.focus}"</span></span></div>
                      <div class="code-line"><span class="code-ln">4</span><span>    <span class="tk-k">pub</span> opacity: <span class="tk-f">u8</span>,          <span class="tk-c">// ${st.focusOpacity}% (default ${pal.focusOpacity}%)</span></span></div>
                      <div class="code-line"><span class="code-ln">5</span><span>    <span class="tk-k">pub</span> width: <span class="tk-f">f32</span>,           <span class="tk-c">// ${pal.focusWidth} px</span></span></div>
                      <div class="code-line"><span class="code-ln">6</span><span>}</span></div>
                      <div class="code-line"><span class="code-ln">7</span><span></span></div>
                      <div class="code-line"><span class="code-ln">8</span><span><span class="tk-k">pub enum</span> <span class="tk-f">NotchMode</span> { <span class="tk-s">Auto</span>, <span class="tk-s">On</span>, <span class="tk-s">Off</span> }</span></div>
                      <div class="code-line"><span class="code-ln">9</span><span><span class="tk-k">pub fn</span> <span class="tk-f">notch_datum</span>(display: &amp;<span class="tk-f">Display</span>, mode: <span class="tk-f">NotchMode</span>) -&gt; <span class="tk-f">u32</span> {</span></div>
                      <div class="code-line"><span class="code-ln">10</span><span>    <span class="tk-k">match</span> (display.has_camera(), mode) {</span></div>
                      <div class="code-line"><span class="code-ln">11</span><span>        (<span class="tk-n">true</span>, <span class="tk-s">Auto</span>) | (_, <span class="tk-s">On</span>) =&gt; <span class="tk-n">32</span>, <span class="tk-c">// exact camera height</span></span></div>
                      <div class="code-line"><span class="code-ln">12</span><span>        _ =&gt; <span class="tk-n">${themeId === "monolith" ? "30" : "28"}</span>,</span></div>
                      <div class="code-line"><span class="code-ln">13</span><span>    }</span></div>
                      <div class="code-line"><span class="code-ln">14</span><span>}</span></div>
                    </div>
                  </div>

                  <div class="dt-win" data-win="right" data-focused="${st.focusedWin === "right"}">
                    <div class="dt-win-chrome">
                      <span class="dt-win-dots"><i></i><i></i><i></i></span>
                      <span class="dt-win-title">Workspace ${activeWs.name} · ${activeWs.label}</span>
                      <span class="dt-win-tag">${st.focusedWin === "right" ? `Focused · ${pal.focus} @ ${st.focusOpacity}%` : "Click to focus"}</span>
                    </div>
                    <div class="dt-win-body">
                      <div class="dt-notes">
                        <h4>${disp.displayName}</h4>
                        <p>${disp.meta} · Wallpaper: <strong>${pal.wallpaperName}</strong> (${pal.wallpaperDesc})</p>
                        <ul class="dt-check-list">
                          <li><span class="dt-check-dot"></span>Hover any bar capsule for 140 ms to peek</li>
                          <li><span class="dt-check-dot"></span>Slide across capsules (60 ms) to glide without closing</li>
                          <li><span class="dt-check-dot"></span>Click capsule to pin; press Esc to dismiss</li>
                          <li><span class="dt-check-dot"></span>Drag Focus opacity slider to compare 0%–100%</li>
                        </ul>
                      </div>
                    </div>
                  </div>
                </div>

                <div class="wb-popover-host" data-popover-host="${themeId}"></div>
              </div>
            </div>
          </div>

          <div class="desktop-meta-bar">
            <span><strong>Option shortcuts</strong> (tap to toggle on touch):</span>
            <div class="quick-keys">
              ${D.KEY_ORDER.map(
                (k) => `
                <button type="button" class="qk-btn" data-quick-panel="${k.panel}" aria-expanded="${st.panel?.id === k.panel ? "true" : "false"}">
                  <kbd>${k.badge}</kbd><span>${k.label}</span>
                </button>`
              ).join("")}
            </div>
          </div>
        </div>
      </div>`;
  }

  function buildCloseupsHtml(themeId) {
    const st = state[themeId];
    const pal = getPalette(themeId);
    const vars = paletteCssVars(pal, st.focusOpacity);

    const strips = [
      {
        title: '1. Top edge · MacBook 14" (Notch: Auto)',
        note: "1512 × 982 · 32 pt flush datum · 185 × 32 pt hardware camera · 10 pt symmetric gap",
        display: "macbook",
        notch: "auto",
        edge: "top",
        hwCam: true,
        guide: "32 pt flush baseline · 185 px camera · 10 pt gap each side",
      },
      {
        title: '2. Top edge · MacBook 14" (Notch: Off)',
        note: "Unsplit Workspaces tucked cleanly beside camera · zero overlap behind hardware notch",
        display: "macbook",
        notch: "off",
        edge: "top",
        hwCam: true,
        guide: "Notch Off · unsplit Workspaces sit 12 pt clear of camera housing",
      },
      {
        title: "3. Top edge · External 4K (Notch: On)",
        note: themeId === "monolith"
          ? "Drawn obsidian keystone sleeve with concave flares matching MacBook"
          : "Drawn ±12° chamfered cap with amber rim matching MacBook",
        display: "external",
        notch: "on",
        edge: "top",
        hwCam: false,
        guide: "Drawn 185 × 32 pt theme-matched notch on external monitor",
      },
      {
        title: "4. Top edge · External 4K (Notch: Off)",
        note: "Notchless bar · Workspaces centred as one unified group",
        display: "external",
        notch: "off",
        edge: "top",
        hwCam: false,
        guide: "Notchless external · centred Workspaces group",
      },
      {
        title: "5. Bottom edge · External 4K",
        note: themeId === "monolith"
          ? "Inverted bottom Workspaces tab rising from screen edge · panels open upward"
          : "Flush bottom strip with 1 px top accent edge · panels open upward",
        display: "external",
        notch: "off",
        edge: "bottom",
        hwCam: false,
        guide: "Bottom edge · panels anchor 6 pt above capsules and open upward",
      },
    ];

    return `
      <div class="sub-block" id="${themeId}-closeups">
        <div class="sub-head">
          <h3>Close-ups at real size (1:1)</h3>
          <p>True pixel scale — scroll horizontally inside any strip on narrow screens.</p>
        </div>
        <div class="closeups-grid">
          ${strips
            .map(
              (s) => `
            <article class="closeup-card">
              <div class="closeup-meta">
                <span class="closeup-title">${s.title}</span>
                <span class="closeup-note">${s.note}</span>
              </div>
              <div class="closeup-scroll">
                <div class="closeup-stage" data-skin="${themeId}" data-appearance="${pal.appearance}" data-edge="${s.edge}" style="${vars}">
                  ${D.wallpaperSvg(themeId, pal.id)}
                  ${s.hwCam ? `<div class="hw-camera" aria-hidden="true"></div>` : ""}
                  <div class="wb-root is-closeup" data-edge="${s.edge}">
                    ${renderBar(themeId, { display: s.display, notch: s.notch, edge: s.edge, interactive: false, showSys: s.display === "external", showCup: s.display === "macbook" && s.notch === "auto" })}
                  </div>
                  <div class="closeup-guides">${s.guide}</div>
                  <div class="closeup-win-hint">
                    <span>Focused window (${pal.focus} @ ${st.focusOpacity}%)</span>
                  </div>
                </div>
              </div>
            </article>`
            )
            .join("")}
        </div>
      </div>`;
  }

  function buildCapsuleSheetHtml(themeId) {
    const st = state[themeId];
    const pal = getPalette(themeId);
    const vars = paletteCssVars(pal, st.focusOpacity);
    const stageBg = themeId === "monolith" ? `<div class="sheet-stage-bg">${D.wallpaperSvg(themeId, pal.id)}</div>` : "";

    const specimen = (label, inner) => `
      <div class="specimen">
        <span class="specimen-lbl">${label}</span>
        ${inner}
      </div>`;

    const aiByProvFull = renderAiCapsuleInner("byProvider", D.AI_ACCOUNTS_DEFAULT, { maxCount: 4 });
    const aiByProvStates = renderAiCapsuleInner(
      "byProvider",
      [
        { id: "w", provider: "claude", name: "Claude", capsulePct: 24, capsulePace: 56, capsuleTone: "warn", status: "live", behind: true },
        { id: "b", provider: "codex", name: "Codex", capsulePct: 8, capsulePace: 48, capsuleTone: "bad", status: "live", behind: true },
        { id: "wt", provider: "claude", name: "Claude", capsulePct: 58, capsulePace: 70, capsuleTone: "ok", status: "waiting" },
        { id: "si", provider: "copilot", name: "Copilot", capsulePct: null, status: "signin" },
        { id: "er", provider: "antigravity", name: "Antigravity", capsulePct: null, status: "error" },
        { id: "mg", provider: "custom", name: "Kilo", capsulePct: 88, capsuleTone: "ok", status: "live" },
      ],
      { maxCount: 6 }
    );
    const aiByProvOverflow = renderAiCapsuleInner("byProvider", D.AI_ACCOUNTS_DEFAULT, { maxCount: 2 });

    return `
      <div class="sub-block" id="${themeId}-capsules">
        <div class="sub-head">
          <h3>Capsule sheet</h3>
          <p>Every capsule state at 1:1 scale on the active palette (${pal.name}) — unified 14 pt icons, tabular digits, crisp dividers.</p>
        </div>

        <div class="sheet-grid" data-skin="${themeId}" data-appearance="${pal.appearance}" style="${vars}">
          <div class="sheet-card">
            <div class="sheet-card-head"><h4>Front app</h4><span>Non-interactive · 168 px max</span></div>
            <div class="sheet-stage">
              ${stageBg}
              ${specimen("Standard", `<div class="wb-cap" data-kind="app"><div class="wb-item wb-item-front">${D.ICONS.ghostty}<span class="wb-front-name">Ghostty</span></div></div>`)}
              ${specimen("Truncated", `<div class="wb-cap" data-kind="app"><div class="wb-item wb-item-front">${D.ICONS.zed}<span class="wb-front-name">Visual Studio Code — nimble</span></div></div>`)}
              ${specimen("Generic fallback", `<div class="wb-cap" data-kind="app"><div class="wb-item wb-item-front">${D.ICONS.genericApp}<span class="wb-front-name">Utility</span></div></div>`)}
              ${specimen("Narrow (icon only)", `<div class="wb-cap" data-kind="app"><div class="wb-item wb-item-front" style="padding:0 6px">${D.ICONS.ghostty}</div></div>`)}
            </div>
          </div>

          <div class="sheet-card">
            <div class="sheet-card-head"><h4>Workspaces</h4><span>Current · Occupied · Empty · Elsewhere · +N · Off</span></div>
            <div class="sheet-stage">
              ${stageBg}
              ${specimen(
                "All states + overflow",
                `<div class="wb-cap" data-kind="workspaces"><div class="ws-row">
                  <button type="button" class="ws-slot" data-current="true">1</button>
                  <button type="button" class="ws-slot" data-occupied="true">2</button>
                  <button type="button" class="ws-slot" data-showing="true">3</button>
                  <button type="button" class="ws-slot">4</button>
                  <button type="button" class="ws-slot ws-overflow">+3</button>
                </div></div>`
              )}
              ${specimen("Management off", `<div class="wb-cap" data-kind="workspaces"><span class="ws-mgmtoff" title="Window management is off">${D.ICONS.tilesOff}</span></div>`)}
            </div>
          </div>

          <div class="sheet-card full">
            <div class="sheet-card-head"><h4>AI usage — By provider &amp; Lowest balance</h4><span>Ok · Behind pace · Warn &lt;30% · Bad &lt;10% · Stale · 429 · Signed out · Error · Monogram · +N</span></div>
            <div class="sheet-stage">
              ${stageBg}
              ${specimen("By provider (4 accounts · behind pace + stale)", `<div class="wb-cap" data-kind="ai"><div class="wb-item wb-item-ai">${aiByProvFull}</div></div>`)}
              ${specimen("Warn · Critical · 429 Wait · Signed out · Error · Monogram", `<div class="wb-cap" data-kind="ai"><div class="wb-item wb-item-ai">${aiByProvStates}</div></div>`)}
              ${specimen("Crowded (+2 overflow)", `<div class="wb-cap" data-kind="ai"><div class="wb-item wb-item-ai">${aiByProvOverflow}</div></div>`)}
              ${specimen("Lowest · Behind pace", `<div class="wb-cap" data-kind="ai"><div class="wb-item wb-item-ai">${renderAiCapsuleInner("lowest", D.AI_ACCOUNTS_DEFAULT, { pct: 58, pace: 70, behind: true, name: "Claude", hint: "5h · 2h10m" })}</div></div>`)}
              ${specimen("Lowest · Warn (24%)", `<div class="wb-cap" data-kind="ai"><div class="wb-item wb-item-ai">${renderAiCapsuleInner("lowest", D.AI_ACCOUNTS_DEFAULT, { pct: 24, tone: "warn", behind: false, name: "Claude", hint: "42m" })}</div></div>`)}
              ${specimen("Lowest · Critical (8%)", `<div class="wb-cap" data-kind="ai"><div class="wb-item wb-item-ai">${renderAiCapsuleInner("lowest", D.AI_ACCOUNTS_DEFAULT, { pct: 8, pace: 48, tone: "bad", behind: true, name: "Claude", hint: "18m" })}</div></div>`)}
              ${specimen("Lowest · Stale", `<div class="wb-cap" data-kind="ai"><div class="wb-item wb-item-ai">${renderAiCapsuleInner("lowest", D.AI_ACCOUNTS_DEFAULT, { pct: 76, state: "stale", behind: false, name: "Antigravity", hint: "22m ago" })}</div></div>`)}
              ${specimen("Lowest · 429 Waiting", `<div class="wb-cap" data-kind="ai"><div class="wb-item wb-item-ai">${renderAiCapsuleInner("lowest", D.AI_ACCOUNTS_DEFAULT, { pct: 58, state: "waiting", behind: false, name: "Claude", hint: "10:52" })}</div></div>`)}
              ${specimen("Lowest · No reading", `<div class="wb-cap" data-kind="ai"><div class="wb-item wb-item-ai">${renderAiCapsuleInner("lowest", D.AI_ACCOUNTS_DEFAULT, { pct: null, state: "none", behind: false, name: null, hint: null })}</div></div>`)}
            </div>
          </div>

          <div class="sheet-card">
            <div class="sheet-card-head"><h4>CPU &amp; Memory</h4><span>Grouped with 12 pt divider · compact 2.35ch</span></div>
            <div class="sheet-stage">
              ${stageBg}
              ${specimen(
                "Grouped (Normal)",
                `<div class="wb-cap" data-kind="system">
                  <div class="wb-item wb-item-cpu">${D.ICONS.cpu}<span class="wb-val-sys">24<span class="wb-unit">%</span></span></div>
                  <div class="wb-item wb-item-mem">${D.ICONS.memory}<span class="wb-val-sys">51<span class="wb-unit">%</span></span></div>
                </div>`
              )}
              ${specimen(
                "High / Unavailable",
                `<div class="wb-cap" data-kind="system">
                  <div class="wb-item wb-item-cpu" style="color:var(--warn)">${D.ICONS.cpu}<span class="wb-val-sys">88<span class="wb-unit">%</span></span></div>
                  <div class="wb-item wb-item-mem" style="color:var(--ink-muted)">${D.ICONS.memory}<span>—</span></div>
                </div>`
              )}
              ${specimen("Narrow Memory (icon only)", `<div class="wb-cap" data-kind="system"><div class="wb-item wb-item-mem">${D.ICONS.memory}</div></div>`)}
            </div>
          </div>

          <div class="sheet-card">
            <div class="sheet-card-head"><h4>Battery</h4><span>Charging · Full · On battery · Low (&le;20%)</span></div>
            <div class="sheet-stage">
              ${stageBg}
              ${specimen("Charging", `<div class="wb-cap" data-kind="device"><div class="wb-item wb-item-bat" data-power="charging">${D.ICONS.battery(84, "charging")}<span>84<span class="wb-unit">%</span></span></div></div>`)}
              ${specimen("Full / Plugged", `<div class="wb-cap" data-kind="device"><div class="wb-item wb-item-bat" data-power="full">${D.ICONS.battery(100, "full")}<span>100<span class="wb-unit">%</span></span></div></div>`)}
              ${specimen("On battery", `<div class="wb-cap" data-kind="device"><div class="wb-item wb-item-bat" data-power="battery">${D.ICONS.battery(62, "battery")}<span>62<span class="wb-unit">%</span></span></div></div>`)}
              ${specimen("Low (16%)", `<div class="wb-cap" data-kind="device"><div class="wb-item wb-item-bat" data-power="low">${D.ICONS.battery(16, "low")}<span>16<span class="wb-unit">%</span></span></div></div>`)}
            </div>
          </div>

          <div class="sheet-card">
            <div class="sheet-card-head"><h4>Volume &amp; Clock</h4><span>Muted dims digits · date drops on narrow</span></div>
            <div class="sheet-stage">
              ${stageBg}
              ${specimen("Volume (64%)", `<div class="wb-cap" data-kind="device"><div class="wb-item wb-item-vol">${D.ICONS.speaker(false, 64)}<span class="wb-vol-num">64<span class="wb-unit">%</span></span></div></div>`)}
              ${specimen("Muted", `<div class="wb-cap" data-kind="device"><div class="wb-item wb-item-vol" data-muted="true">${D.ICONS.speaker(true, 0)}<span class="wb-vol-num">64<span class="wb-unit">%</span></span></div></div>`)}
              ${specimen("Clock (Full)", `<div class="wb-cap" data-kind="clock"><div class="wb-item wb-item-clock"><span class="wb-date">Mon 14 Dec</span><span class="wb-time">14:41</span></div></div>`)}
              ${specimen("Clock (Narrow)", `<div class="wb-cap" data-kind="clock"><div class="wb-item wb-item-clock"><span class="wb-time">14:41</span></div></div>`)}
            </div>
          </div>

          <div class="sheet-card">
            <div class="sheet-card-head"><h4>Display awake, Bar error &amp; Interaction</h4><span>Cup · Error · Pinned · Option key hints</span></div>
            <div class="sheet-stage">
              ${stageBg}
              ${specimen(
                "Awake cup + Device group",
                `<div class="wb-cap" data-kind="device">
                  <div class="wb-item wb-item-cup">${D.ICONS.cup}</div>
                  <div class="wb-item wb-item-bat" data-power="charging">${D.ICONS.battery(84, "charging")}<span>84<span class="wb-unit">%</span></span></div>
                  <div class="wb-item wb-item-vol">${D.ICONS.speaker(false, 64)}<span>64<span class="wb-unit">%</span></span></div>
                </div>`
              )}
              ${specimen("Bar error", `<div class="wb-cap wb-cap-err"><div class="wb-item wb-item-err">${D.ICONS.warn}<span class="wb-err-text">Window management is off.</span></div></div>`)}
              ${specimen(
                "Pinned + Option key hints",
                `<div class="wb-cap" data-kind="device" style="overflow:visible;margin-bottom:5px">
                  <div class="wb-item wb-item-bat" data-power="charging" data-pinned="true" aria-expanded="true" data-show-hint="true" data-kb-active="true">${D.ICONS.battery(84, "charging")}<span>84<span class="wb-unit">%</span></span>${keyHintBadge("⌥B")}</div>
                  <div class="wb-item wb-item-vol" data-show-hint="true">${D.ICONS.speaker(false, 64)}<span>64<span class="wb-unit">%</span></span>${keyHintBadge("⌥S")}</div>
                </div>`
              )}
            </div>
          </div>
        </div>
      </div>`;
  }

  function buildPanelsShowcaseHtml(themeId) {
    const st = state[themeId];
    const pal = getPalette(themeId);
    const vars = paletteCssVars(pal, st.focusOpacity);

    return `
      <div class="sub-block" id="${themeId}-panels">
        <div class="sub-head">
          <h3>Panels at real size</h3>
          <p>AI usage (400 px) and Battery (340 px) as hover peeks, plus Pinned &amp; Keyboard mode comparison.</p>
        </div>

        <div class="panels-grid" data-skin="${themeId}" data-appearance="${pal.appearance}" style="${vars}">
          <div class="panel-showcase-card" id="${themeId}-ai-usage">
            <div class="panel-showcase-head">
              <h4>AI usage · Hover peek (400 px)</h4>
              <div class="seg-group">
                <button type="button" class="seg-btn" data-showcase-ai="default" aria-pressed="${st.showcaseAiState === "default"}">Default</button>
                <button type="button" class="seg-btn" data-showcase-ai="alerts" aria-pressed="${st.showcaseAiState === "alerts"}">429 · &lt;10% · Sign-in</button>
                <button type="button" class="seg-btn" data-showcase-ai="unconfigured" aria-pressed="${st.showcaseAiState === "unconfigured"}">Empty</button>
              </div>
            </div>
            <div class="panel-backdrop">
              ${D.wallpaperSvg(themeId, pal.id)}
              ${renderAiPanel(themeId, { mode: "peek", variant: st.showcaseAiState, interactive: true })}
            </div>
          </div>

          <div class="panel-showcase-card" id="${themeId}-battery">
            <div class="panel-showcase-head">
              <h4>Battery · Hover peek (340 px)</h4>
              <div class="seg-group">
                <button type="button" class="seg-btn" data-showcase-bat="charging" aria-pressed="${st.showcaseBatState === "charging"}">Charging</button>
                <button type="button" class="seg-btn" data-showcase-bat="battery" aria-pressed="${st.showcaseBatState === "battery"}">Battery</button>
                <button type="button" class="seg-btn" data-showcase-bat="low" aria-pressed="${st.showcaseBatState === "low"}">Low</button>
                <button type="button" class="seg-btn" data-showcase-bat="none" aria-pressed="${st.showcaseBatState === "none"}">None</button>
              </div>
            </div>
            <div class="panel-backdrop">
              ${D.wallpaperSvg(themeId, pal.id)}
              ${renderBatteryPanel(themeId, { mode: "peek", variant: st.showcaseBatState })}
            </div>
          </div>

          <div class="panel-showcase-card" id="${themeId}-pinned">
            <div class="panel-showcase-head">
              <h4>Pinned vs Keyboard mode</h4>
              <div class="seg-group">
                <button type="button" class="seg-btn" data-showcase-pin="pinned" aria-pressed="${st.showcasePinMode === "pinned"}">Pinned (Click)</button>
                <button type="button" class="seg-btn" data-showcase-pin="keyboard" aria-pressed="${st.showcasePinMode === "keyboard"}">Keyboard (⌥B)</button>
              </div>
            </div>
            <div class="panel-backdrop">
              ${D.wallpaperSvg(themeId, pal.id)}
              ${renderBatteryPanel(themeId, { mode: st.showcasePinMode, variant: "battery" })}
            </div>
          </div>
        </div>
      </div>`;
  }

  function buildSpecHtml(themeId) {
    const spec = D.SPECS[themeId];
    return `
      <div class="sub-block" id="${themeId}-spec">
        <div class="sub-head">
          <h3>Implementation spec</h3>
          <p>${spec.summary}</p>
        </div>

        <div class="spec-grid">
          <div class="spec-card">
            <h4>Bar geometry per display &amp; notch mode (styles.rs · themes.css)</h4>
            <div class="table-wrap">
              <table class="spec-table">
                <thead>
                  <tr><th>Context</th><th>Height</th><th>Margins</th><th>Radius</th><th>Camera / Notch</th></tr>
                </thead>
                <tbody>
                  ${spec.geometry
                    .map(
                      (r) => `
                    <tr>
                      <td>${r.ctx}</td>
                      <td><code>${r.height}</code></td>
                      <td><code>${r.margin}</code></td>
                      <td><code>${r.radius}</code></td>
                      <td>${r.camera}</td>
                    </tr>`
                    )
                    .join("")}
                </tbody>
              </table>
            </div>
          </div>

          <div class="spec-card">
            <h4>Recommended focus highlight tokens per palette variant (themes.ts · palettes.json · highlight/mod.rs)</h4>
            <div class="table-wrap">
              <table class="spec-table">
                <thead>
                  <tr><th>Palette</th><th>Focus colour</th><th>Default opacity</th><th>Stroke</th><th>Intent</th></tr>
                </thead>
                <tbody>
                  ${spec.focusTable
                    .map(
                      (f) => `
                    <tr>
                      <td>${f.variant}</td>
                      <td><span class="swatch-chip"><i style="background:${f.focus}"></i>${f.focus}</span></td>
                      <td><code>${f.opacity}</code></td>
                      <td><code>${f.width}</code></td>
                      <td>${f.feel}</td>
                    </tr>`
                    )
                    .join("")}
                </tbody>
              </table>
            </div>
          </div>

          <div class="spec-two-col">
            <div class="spec-card">
              <h4>Material, typography, capsules &amp; motion</h4>
              <dl class="spec-kv">
                ${spec.capsules
                  .map(
                    (c) => `
                  <div class="spec-kv-row">
                    <dt>${c.token}</dt>
                    <dd>${c.value}</dd>
                  </div>`
                  )
                  .join("")}
              </dl>
            </div>

            <div class="spec-card">
              <h4>Fields Nimble lacks today</h4>
              <ul class="missing-list">
                ${spec.missingFields
                  .map(
                    (m) => `
                  <li class="missing-item">
                    <div class="missing-item-top">
                      <code>${m.field}</code>
                      <span class="missing-where">${m.where}</span>
                    </div>
                    <p>${m.why}</p>
                  </li>`
                  )
                  .join("")}
              </ul>
            </div>
          </div>
        </div>
      </div>`;
  }

  function renderThemeSection(themeId) {
    const st = state[themeId];
    const section = document.getElementById(`neon-${themeId}`);
    if (!section) return;

    section.innerHTML = `
      <div class="theme-banner">
        <div>
          <div class="theme-title-row">
            <h2 id="${themeId}-heading">${st.name}</h2>
            <span class="theme-badge">${st.badge}</span>
          </div>
          <p>${st.tagline}</p>
        </div>
      </div>

      <nav class="sub-nav" aria-label="${st.name} subsections">
        <a href="#${themeId}-desktop">Live desktop</a>
        <a href="#${themeId}-closeups">Close-ups (1:1)</a>
        <a href="#${themeId}-capsules">Capsule sheet</a>
        <a href="#${themeId}-panels">Panels</a>
        <a href="#${themeId}-spec">Spec</a>
      </nav>

      ${buildLiveDesktopHtml(themeId)}
      ${buildCloseupsHtml(themeId)}
      ${buildCapsuleSheetHtml(themeId)}
      ${buildPanelsShowcaseHtml(themeId)}
      ${buildSpecHtml(themeId)}
    `;

    wireThemeSection(themeId, section);
    scaleDesktop(themeId);
    if (st.panel) {
      mountLivePopover(themeId, st.panel.id, st.panel.mode, false);
    }
  }

  /* ========================================================================
     Desktop Viewport Scaling (Aspect-accurate, crisp on 390px and 1440px)
     ======================================================================== */
  function scaleDesktop(themeId) {
    const scaler = document.querySelector(`[data-scaler="${themeId}"]`);
    const canvas = document.querySelector(`[data-canvas="${themeId}"]`);
    if (!scaler || !canvas) return;
    const disp = D.DISPLAYS[state[themeId].display];
    const availW = scaler.clientWidth || 360;
    const scale = Math.min(1, availW / disp.width);
    canvas.style.transform = `scale(${scale})`;
    scaler.style.height = `${Math.round(disp.height * scale)}px`;
  }

  /* ========================================================================
     Live Bar + Popover Surgical Updates (No full re-renders on hover/drag!)
     ======================================================================== */
  function refreshLiveBar(themeId) {
    const barRoot = document.querySelector(`[data-bar-root="${themeId}"]`);
    if (!barRoot) return;
    const st = state[themeId];
    barRoot.dataset.edge = st.edge;
    barRoot.dataset.hints = String(st.showHints);
    barRoot.innerHTML = renderBar(themeId, { interactive: true });
    wireBarInteractions(themeId, barRoot);

    /* Sync quick-key pills */
    const section = document.getElementById(`neon-${themeId}`);
    section?.querySelectorAll("[data-quick-panel]").forEach((btn) => {
      btn.setAttribute("aria-expanded", String(st.panel?.id === btn.dataset.quickPanel));
    });
    const hintsBtn = section?.querySelector('[data-ctrl="toggleHints"]');
    if (hintsBtn) hintsBtn.setAttribute("aria-pressed", String(st.showHints));
  }

  function clearHoverTimers(themeId) {
    if (timers[themeId].open) {
      clearTimeout(timers[themeId].open);
      timers[themeId].open = null;
    }
    if (timers[themeId].close) {
      clearTimeout(timers[themeId].close);
      timers[themeId].close = null;
    }
  }

  function closeLivePopover(themeId) {
    clearHoverTimers(themeId);
    const st = state[themeId];
    if (!st.panel) return;
    st.panel = null;
    const host = document.querySelector(`[data-popover-host="${themeId}"]`);
    if (host) host.innerHTML = "";
    refreshLiveBar(themeId);
  }

  function mountLivePopover(themeId, panelId, mode, animateEnter = true) {
    const st = state[themeId];
    const host = document.querySelector(`[data-popover-host="${themeId}"]`);
    const canvas = document.querySelector(`[data-canvas="${themeId}"]`);
    const barRoot = document.querySelector(`[data-bar-root="${themeId}"]`);
    if (!host || !canvas || !barRoot) return;

    const wasOpen = Boolean(st.panel);
    st.panel = { id: panelId, mode };
    refreshLiveBar(themeId);

    const disp = D.DISPLAYS[st.display];
    const { drawNotch, hardwareCam } = effectiveNotch(st.display, st.notch);
    const barH = themeId === "monolith" ? (drawNotch || hardwareCam ? 32 : 42) : drawNotch || hardwareCam ? 32 : 28;
    const panelWidths = { overview: 520, cpu: 360, memory: 360, aiUsage: 400, battery: 340, volume: 320, clock: 312 };
    const pw = panelWidths[panelId] || 360;

    /* Find trigger x in unscaled canvas coordinates */
    const trigger = barRoot.querySelector(`[data-panel-trigger="${panelId}"]`);
    let centerX = disp.width / 2;
    if (trigger) {
      const cRect = canvas.getBoundingClientRect();
      const tRect = trigger.getBoundingClientRect();
      const scale = cRect.width / disp.width || 1;
      centerX = (tRect.left - cRect.left + tRect.width / 2) / scale;
    } else if (panelId === "cpu" || panelId === "memory") {
      centerX = disp.width - 300;
    }

    const left = Math.max(12, Math.min(disp.width - pw - 12, Math.round(centerX - pw / 2)));

    let pop = host.querySelector(".wb-popover");
    if (!pop) {
      pop = document.createElement("div");
      pop.className = "wb-popover";
      pop.dataset.skin = themeId;
      pop.dataset.edge = st.edge;
      if (animateEnter && !wasOpen) pop.classList.add("is-entering");
      host.appendChild(pop);

      pop.addEventListener("pointerenter", () => {
        if (timers[themeId].close) {
          clearTimeout(timers[themeId].close);
          timers[themeId].close = null;
        }
      });
      pop.addEventListener("pointerleave", () => {
        if (state[themeId].panel?.mode === "peek") {
          scheduleClose(themeId);
        }
      });
    }

    pop.dataset.edge = st.edge;
    pop.style.left = `${left}px`;
    if (st.edge === "top") {
      pop.style.top = `${barH + 6}px`;
      pop.style.bottom = "auto";
    } else {
      pop.style.bottom = `${barH + 6}px`;
      pop.style.top = "auto";
    }

    pop.innerHTML = renderPanelById(themeId, panelId, mode);
    wirePopoverControls(themeId, pop);

    if (pop.classList.contains("is-entering")) {
      requestAnimationFrame(() => pop.classList.remove("is-entering"));
    }
  }

  function scheduleClose(themeId) {
    if (timers[themeId].close) clearTimeout(timers[themeId].close);
    timers[themeId].close = setTimeout(() => {
      if (state[themeId].panel?.mode === "peek") {
        closeLivePopover(themeId);
      }
    }, HOVER_CLOSE_MS);
  }

  function wirePopoverControls(themeId, container) {
    const st = state[themeId];
    container.querySelectorAll("[data-action]").forEach((el) => {
      const action = el.dataset.action;
      if (action === "toggle-pin") {
        el.addEventListener("click", (e) => {
          e.stopPropagation();
          if (!st.panel) return;
          const nextMode = st.panel.mode === "peek" ? "pinned" : "peek";
          mountLivePopover(themeId, st.panel.id, nextMode, false);
        });
      } else if (action === "ai-refresh") {
        el.addEventListener("click", (e) => {
          e.stopPropagation();
          if (st.aiRefreshing) return;
          st.aiRefreshing = true;
          if (st.panel?.id === "aiUsage") mountLivePopover(themeId, "aiUsage", st.panel.mode, false);
          updateShowcasePanels(themeId);
          setTimeout(() => {
            st.aiRefreshing = false;
            st.aiCheckedLabel = "Checked just now";
            if (st.panel?.id === "aiUsage") mountLivePopover(themeId, "aiUsage", st.panel.mode, false);
            updateShowcasePanels(themeId);
          }, 900);
        });
      } else if (action === "toggle-mute") {
        el.addEventListener("click", (e) => {
          e.stopPropagation();
          st.muted = !st.muted;
          mountLivePopover(themeId, "volume", st.panel?.mode || "pinned", false);
        });
      } else if (action === "set-vol") {
        el.addEventListener("input", (e) => {
          st.volume = Number(e.target.value);
          if (st.volume > 0 && st.muted) st.muted = false;
          const strong = container.querySelector(".snd-row strong");
          if (strong) strong.textContent = `${st.volume}%`;
          refreshLiveBar(themeId);
        });
      } else if (action === "set-output") {
        el.addEventListener("click", (e) => {
          e.stopPropagation();
          st.soundOutput = Number(el.dataset.outId);
          mountLivePopover(themeId, "volume", st.panel?.mode || "pinned", false);
        });
      } else if (action === "cal-prev" || action === "cal-next" || action === "cal-today") {
        el.addEventListener("click", (e) => {
          e.stopPropagation();
          st.calOffset = action === "cal-today" ? 0 : st.calOffset + (action === "cal-prev" ? -1 : 1);
          mountLivePopover(themeId, "clock", st.panel?.mode || "pinned", false);
        });
      } else if (action === "set-layout") {
        el.addEventListener("click", (e) => {
          e.stopPropagation();
          st.overviewLayout = el.dataset.layout;
          mountLivePopover(themeId, "overview", st.panel?.mode || "pinned", false);
        });
      } else if (action === "ov-switch") {
        el.addEventListener("click", (e) => {
          e.stopPropagation();
          switchWorkspace(themeId, el.dataset.ws);
          closeLivePopover(themeId);
        });
      }
    });
  }

  function switchWorkspace(themeId, wsId) {
    const st = state[themeId];
    st.activeWs = wsId;
    const ws = D.WORKSPACES.find((w) => w.id === wsId) || D.WORKSPACES[0];
    refreshLiveBar(themeId);
    const section = document.getElementById(`neon-${themeId}`);
    const titleEl = section?.querySelector('[data-win="left"] .dt-win-title');
    if (titleEl) titleEl.textContent = `${ws.frontApp.name} — nimble / src-tauri / bar / styles.rs`;
    const rTitle = section?.querySelector('[data-win="right"] .dt-win-title');
    if (rTitle) rTitle.textContent = `Workspace ${ws.name} · ${ws.label}`;
  }

  function wireBarInteractions(themeId, barRoot) {
    const st = state[themeId];
    barRoot.querySelectorAll("[data-ws]").forEach((btn) => {
      const wsId = btn.dataset.ws;
      const isCur = btn.dataset.current === "true";
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        activeThemeId = themeId;
        if (isCur) {
          if (st.panel?.id === "overview" && st.panel.mode !== "peek") {
            closeLivePopover(themeId);
          } else {
            mountLivePopover(themeId, "overview", "pinned", true);
          }
        } else {
          switchWorkspace(themeId, wsId);
        }
      });
    });

    barRoot.querySelectorAll("[data-panel-trigger]").forEach((trigger) => {
      const panelId = trigger.dataset.panelTrigger;
      if (panelId === "overview") return; // Workspaces Overview opens on click or shortcut (never hover, per PANELS.md)

      trigger.addEventListener("pointerenter", (e) => {
        if (e.pointerType === "touch") return;
        activeThemeId = themeId;
        clearHoverTimers(themeId);
        if (st.panel?.mode === "pinned" || st.panel?.mode === "keyboard") return;
        const delay = st.panel ? HOVER_SWITCH_MS : HOVER_OPEN_MS;
        timers[themeId].open = setTimeout(() => {
          mountLivePopover(themeId, panelId, "peek", !st.panel);
        }, delay);
      });

      trigger.addEventListener("pointerleave", (e) => {
        if (e.pointerType === "touch") return;
        if (timers[themeId].open) {
          clearTimeout(timers[themeId].open);
          timers[themeId].open = null;
        }
        if (st.panel?.mode === "peek") {
          scheduleClose(themeId);
        }
      });

      trigger.addEventListener("click", (e) => {
        e.stopPropagation();
        activeThemeId = themeId;
        clearHoverTimers(themeId);
        if (st.panel?.id === panelId && (st.panel.mode === "pinned" || st.panel.mode === "keyboard")) {
          closeLivePopover(themeId);
        } else {
          mountLivePopover(themeId, panelId, "pinned", !st.panel);
        }
      });
    });
  }

  function updateShowcasePanels(themeId) {
    const section = document.getElementById(`neon-${themeId}`);
    const block = section?.querySelector(`#${themeId}-panels`);
    if (!block) return;
    const temp = document.createElement("div");
    temp.innerHTML = buildPanelsShowcaseHtml(themeId);
    const fresh = temp.firstElementChild;
    block.replaceWith(fresh);
    wireShowcaseControls(themeId, fresh);
  }

  function wireShowcaseControls(themeId, root) {
    const st = state[themeId];
    root.querySelectorAll("[data-showcase-ai]").forEach((btn) => {
      btn.addEventListener("click", () => {
        st.showcaseAiState = btn.dataset.showcaseAi;
        updateShowcasePanels(themeId);
      });
    });
    root.querySelectorAll("[data-showcase-bat]").forEach((btn) => {
      btn.addEventListener("click", () => {
        st.showcaseBatState = btn.dataset.showcaseBat;
        updateShowcasePanels(themeId);
      });
    });
    root.querySelectorAll("[data-showcase-pin]").forEach((btn) => {
      btn.addEventListener("click", () => {
        st.showcasePinMode = btn.dataset.showcasePin;
        updateShowcasePanels(themeId);
      });
    });
    root.querySelectorAll('[data-action="ai-refresh"]').forEach((btn) => {
      btn.addEventListener("click", () => {
        if (st.aiRefreshing) return;
        st.aiRefreshing = true;
        updateShowcasePanels(themeId);
        setTimeout(() => {
          st.aiRefreshing = false;
          st.aiCheckedLabel = "Checked just now";
          updateShowcasePanels(themeId);
        }, 900);
      });
    });
  }

  function wireThemeSection(themeId, section) {
    const st = state[themeId];

    section.addEventListener("pointerdown", () => {
      activeThemeId = themeId;
    });

    /* Control bar buttons */
    section.querySelectorAll("[data-ctrl]").forEach((el) => {
      const ctrl = el.dataset.ctrl;
      if (ctrl === "focusOpacity") {
        el.addEventListener("input", (e) => {
          const val = Number(e.target.value);
          st.focusOpacity = val;
          const readout = section.querySelector(`[data-focus-readout="${themeId}"]`);
          if (readout) readout.textContent = `${val}%`;
          const vp = section.querySelector(".desktop-viewport");
          if (vp) vp.style.setProperty("--focus-opacity", String(val));
          section.querySelectorAll(".closeup-stage").forEach((s) => s.style.setProperty("--focus-opacity", String(val)));
          const pal = getPalette(themeId);
          section.querySelectorAll('.dt-win[data-focused="true"] .dt-win-tag').forEach((tag) => {
            tag.textContent = `Focused · ${pal.focus} @ ${val}%`;
          });
          section.querySelectorAll(".closeup-win-hint span").forEach((sp) => {
            sp.textContent = `Focused window (${pal.focus} @ ${val}%)`;
          });
        });
      } else if (ctrl === "focusDefault") {
        el.addEventListener("click", () => {
          const pal = getPalette(themeId);
          st.focusOpacity = pal.focusOpacity;
          const slider = section.querySelector(".focus-slider");
          if (slider) {
            slider.value = String(pal.focusOpacity);
            slider.dispatchEvent(new Event("input"));
          }
        });
      } else if (ctrl === "toggleSys") {
        el.addEventListener("click", () => {
          st.showSys = !st.showSys;
          el.setAttribute("aria-pressed", String(st.showSys));
          refreshLiveBar(themeId);
          if (st.panel) mountLivePopover(themeId, st.panel.id, st.panel.mode, false);
        });
      } else if (ctrl === "toggleHints") {
        el.addEventListener("click", () => {
          activeThemeId = themeId;
          st.showHints = !st.showHints;
          refreshLiveBar(themeId);
        });
      } else {
        el.addEventListener("click", () => {
          activeThemeId = themeId;
          const val = el.dataset.val;
          if (ctrl === "palette") {
            st.palette = val;
            st.focusOpacity = D.PALETTES[themeId][val].focusOpacity;
          } else {
            st[ctrl] = val;
          }
          renderThemeSection(themeId);
        });
      }
    });

    /* Click desktop windows to shift focus or dismiss popover */
    section.querySelectorAll(".dt-win").forEach((win) => {
      win.addEventListener("click", () => {
        activeThemeId = themeId;
        if (st.panel) closeLivePopover(themeId);
        const which = win.dataset.win;
        st.focusedWin = which;
        const pal = getPalette(themeId);
        section.querySelectorAll(".dt-win").forEach((w) => {
          const isFoc = w.dataset.win === which;
          w.dataset.focused = String(isFoc);
          const tag = w.querySelector(".dt-win-tag");
          if (tag) tag.textContent = isFoc ? `Focused · ${pal.focus} @ ${st.focusOpacity}%` : "Click to focus";
        });
      });
    });

    /* Click empty wallpaper to dismiss open panel */
    const canvas = section.querySelector(`[data-canvas="${themeId}"]`);
    canvas?.addEventListener("click", (e) => {
      if (e.target === canvas || e.target.closest(".dt-wp")) {
        if (st.panel) closeLivePopover(themeId);
        if (st.showHints) {
          st.showHints = false;
          refreshLiveBar(themeId);
        }
      }
    });

    /* Quick keyboard peek buttons (ideal on phone touchscreens) */
    section.querySelectorAll("[data-quick-panel]").forEach((btn) => {
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        activeThemeId = themeId;
        const pid = btn.dataset.quickPanel;
        if (st.panel?.id === pid) {
          closeLivePopover(themeId);
        } else {
          if ((pid === "cpu" || pid === "memory") && !st.showSys) {
            st.showSys = true;
            const sysBtn = section.querySelector('[data-ctrl="toggleSys"]');
            if (sysBtn) sysBtn.setAttribute("aria-pressed", "true");
          }
          mountLivePopover(themeId, pid, "keyboard", !st.panel);
        }
      });
    });

    const barRoot = section.querySelector(`[data-bar-root="${themeId}"]`);
    if (barRoot) wireBarInteractions(themeId, barRoot);

    const panelsBlock = section.querySelector(`#${themeId}-panels`);
    if (panelsBlock) wireShowcaseControls(themeId, panelsBlock);
  }

  /* ========================================================================
     Global Keyboard Shortcuts (⌥A/B/P/M/S/D/W toggle, ←/→ neighbour, Esc close)
     ======================================================================== */
  document.addEventListener("keydown", (e) => {
    if (e.target.matches("input, textarea, select")) return;
    const st = state[activeThemeId];
    if (!st) return;

    /* Hold Option (Alt) to preview shortcut badges on the active bar */
    if (e.key === "Alt") {
      const barRoot = document.querySelector(`[data-bar-root="${activeThemeId}"]`);
      if (barRoot) barRoot.dataset.altHeld = "true";
      return;
    }

    if (e.key === "Escape") {
      if (st.panel || st.showHints) {
        e.preventDefault();
        st.showHints = false;
        closeLivePopover(activeThemeId);
        refreshLiveBar(activeThemeId);
      }
      return;
    }

    /* Option + key panel toggles (matches e.code for macOS Option characters like å, ∫, π, µ, ß, ∂, ∑) */
    if (e.altKey && !e.metaKey && !e.ctrlKey) {
      const k = e.key.toLowerCase();
      const match = D.KEY_ORDER.find((item) => item.code === e.code || item.key === k);
      if (match) {
        e.preventDefault();
        if (st.panel?.id === match.panel) {
          closeLivePopover(activeThemeId);
        } else {
          if ((match.panel === "cpu" || match.panel === "memory") && !st.showSys) {
            st.showSys = true;
            const sysBtn = document.querySelector(`#neon-${activeThemeId} [data-ctrl="toggleSys"]`);
            if (sysBtn) sysBtn.setAttribute("aria-pressed", "true");
          }
          mountLivePopover(activeThemeId, match.panel, "keyboard", !st.panel);
        }
        return;
      }
    }

    /* Arrow cycling between neighbouring capsule panels */
    if ((e.key === "ArrowRight" || e.key === "ArrowLeft") && st.panel) {
      e.preventDefault();
      const order = D.KEY_ORDER.filter((item) => st.showSys || (item.panel !== "cpu" && item.panel !== "memory"));
      const idx = order.findIndex((item) => item.panel === st.panel.id);
      const nextIdx = (idx + (e.key === "ArrowRight" ? 1 : -1) + order.length) % order.length;
      mountLivePopover(activeThemeId, order[nextIdx].panel, "keyboard", false);
    }
  });

  function clearAltHeld() {
    document.querySelectorAll("[data-bar-root][data-alt-held]").forEach((el) => {
      delete el.dataset.altHeld;
    });
  }

  document.addEventListener("keyup", (e) => {
    if (e.key === "Alt") clearAltHeld();
  });

  window.addEventListener("blur", clearAltHeld);

  /* ========================================================================
     Initial Mount & Nav Tracking
     ======================================================================== */
  function init() {
    const navMark = document.getElementById("nav-mark");
    if (navMark) navMark.innerHTML = D.ICONS.nimbleMark(18);

    const changesGrid = document.getElementById("changes-grid");
    if (changesGrid) {
      changesGrid.innerHTML = D.WHAT_CHANGED.map(
        (c) => `
        <article class="change-card">
          <span class="change-num">${c.num}</span>
          <h3>${c.title}</h3>
          <p>${c.summary}</p>
          <p class="change-detail">${c.detail}</p>
        </article>`
      ).join("");
    }

    renderThemeSection("monolith");
    renderThemeSection("ember");

    /* Keep live desktops scaled smoothly on resize */
    const ro = new ResizeObserver(() => {
      scaleDesktop("monolith");
      scaleDesktop("ember");
    });
    ro.observe(document.body);

    /* Track active top-level section in sticky nav */
    const navLinks = Array.from(document.querySelectorAll(".top-nav .nav-link"));
    const targets = ["what-changed", "neon-monolith", "neon-ember"].map((id) => document.getElementById(id)).filter(Boolean);
    const io = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            const id = entry.target.id;
            if (id === "neon-monolith") activeThemeId = "monolith";
            if (id === "neon-ember") activeThemeId = "ember";
            navLinks.forEach((a) => a.setAttribute("aria-current", String(a.getAttribute("href") === `#${id}`)));
          }
        }
      },
      { rootMargin: "-25% 0px -65% 0px", threshold: 0 }
    );
    targets.forEach((t) => io.observe(t));
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
