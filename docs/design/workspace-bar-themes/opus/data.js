/* Workspace bar themes, Claude Opus: sample data, icons, the four themes and
   their wallpapers. Everything here is plain data; app.js draws it. */
window.T = (() => {
  /* ------------------------------------------------------------ icons */
  const s = (d, extra = '') => `<svg class="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"${extra}>${d}</svg>`;
  const I = {
    cpu: s('<rect x="7" y="7" width="10" height="10" rx="2"/><rect x="10" y="10" width="4" height="4" rx=".8" fill="currentColor" stroke="none"/><path d="M10 3.5v2M14 3.5v2M10 18.5v2M14 18.5v2M3.5 10h2M3.5 14h2M18.5 10h2M18.5 14h2"/>'),
    mem: s('<rect x="3" y="7" width="18" height="9" rx="2"/><path d="M7 10.5v2M11 10.5v2M15 10.5v2M6 16v2.5M10 16v2.5M14 16v2.5M18 16v2.5"/>'),
    cup: s('<path d="M5 9.5h11v3.5a5 5 0 0 1-5 5h-1a5 5 0 0 1-5-5z"/><path d="M16 10.5h1.2a2.4 2.4 0 0 1 0 4.8H15.6"/><path d="M8.5 3.5c-.6.9.6 1.6 0 2.6M12 3.5c-.6.9.6 1.6 0 2.6"/>'),
    volOn: s('<path d="M4 9.5h3l4.5-4v13L7 14.5H4z"/><path d="M15 9.2a4 4 0 0 1 0 5.6M17.6 6.8a7.4 7.4 0 0 1 0 10.4"/>'),
    volOff: s('<path d="M4 9.5h3l4.5-4v13L7 14.5H4z"/><path d="M15.5 9.5l5 5M20.5 9.5l-5 5"/>'),
    tilesOff: s('<rect x="4" y="4" width="7" height="7" rx="1.5"/><rect x="13" y="4" width="7" height="7" rx="1.5"/><rect x="4" y="13" width="7" height="7" rx="1.5"/><path d="M13.5 13.5l6 6M19.5 13.5l-6 6"/>'),
    warn: s('<path d="M12 4.2l8.6 15H3.4z"/><path d="M12 10v4"/><circle cx="12" cy="16.8" r=".4" fill="currentColor"/>'),
    check: s('<path d="M5 12.5l4.5 4.5L19 7.5"/>'),
    x: s('<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>'),
    refresh: s('<path d="M19 12a7 7 0 1 1-2.05-4.95"/><path d="M19 4.5V9h-4.5"/>'),
    ext: s('<path d="M8 16L16 8M9.5 8H16v6.5"/>'),
    left: s('<path d="M14.5 6.5L9 12l5.5 5.5"/>'),
    right: s('<path d="M9.5 6.5L15 12l-5.5 5.5"/>'),
    headphones: s('<path d="M4.5 15v-2.5a7.5 7.5 0 0 1 15 0V15"/><rect x="3.5" y="14" width="4" height="6" rx="1.6"/><rect x="16.5" y="14" width="4" height="6" rx="1.6"/>'),
    display: s('<rect x="3" y="4.5" width="18" height="12" rx="2"/><path d="M9 20h6M12 16.5V20"/>'),
    laptop: s('<rect x="5" y="5.5" width="14" height="9.5" rx="1.6"/><path d="M2.5 18.5h19"/>'),
    speaker: s('<rect x="6" y="3.5" width="12" height="17" rx="2.5"/><circle cx="12" cy="14" r="3"/><circle cx="12" cy="7.5" r=".9" fill="currentColor"/>'),
    term: s('<path d="M5 7.5l4 4.5-4 4.5M12 17h7"/>'),
    globe: s('<circle cx="12" cy="12" r="8"/><path d="M4 12h16M12 4c2.4 2.4 2.4 13.6 0 16M12 4c-2.4 2.4-2.4 13.6 0 16"/>'),
    folder: s('<path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>'),
    app: s('<rect x="4.5" y="4.5" width="15" height="15" rx="4"/><path d="M9 12h6M12 9v6"/>'),
    code: s('<path d="M8.5 7.5L4 12l4.5 4.5M15.5 7.5L20 12l-4.5 4.5"/>'),
    pen: s('<path d="M5 19l1-4.5L15.5 5a2.1 2.1 0 0 1 3 3L9 17.5z"/><path d="M13.5 7l3 3"/>'),
    chat: s('<path d="M5 6.5h14a1.5 1.5 0 0 1 1.5 1.5v7.5A1.5 1.5 0 0 1 19 17h-8l-4.5 3.5V17H5a1.5 1.5 0 0 1-1.5-1.5V8A1.5 1.5 0 0 1 5 6.5z"/>'),
    music: s('<path d="M9 17.5V6l10-2v11.5"/><circle cx="6.5" cy="17.5" r="2.5"/><circle cx="16.5" cy="15.5" r="2.5"/>'),
    doc: s('<path d="M7 3.5h7l4 4V20a.5.5 0 0 1-.5.5h-10.5a.5.5 0 0 1-.5-.5V4a.5.5 0 0 1 .5-.5z"/><path d="M14 3.5V8h4M9.5 12.5h5M9.5 16h5"/>'),
    kbd: s('<rect x="3" y="6.5" width="18" height="11" rx="2"/><path d="M7 10h.01M10 10h.01M13 10h.01M16 10h.01M8 14h8"/>'),
    ghost: `<svg class="i" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3.2a7 7 0 0 0-7 7v10.1l2.3-1.6 2.3 1.6 2.4-1.6 2.4 1.6 2.3-1.6 2.3 1.6V10.2a7 7 0 0 0-7-7z" fill="currentColor"/><path d="M8.6 10.2l2 1.6-2 1.6M12.6 13.6h2.8" stroke="var(--ghost-ink,#000)" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>`,
  };
  /* Layout glyphs: three windows in each layout, so the notice can morph. */
  const LAYOUT_RECTS = {
    tiles: [[0, 0, 11, 20], [13, 0, 11, 9], [13, 11, 11, 9]],
    accordion: [[0, 0, 15, 20], [17, 0, 3, 20], [21, 0, 3, 20]],
    scrolling: [[-4, 0, 10, 20], [8, 0, 10, 20], [20, 0, 10, 20]],
    zones: [[0, 0, 7, 20], [9, 0, 6, 20], [17, 0, 7, 20]],
  };
  const layoutGlyph = (k) => `<svg class="lg" viewBox="-1 -1 26 22" aria-hidden="true">${LAYOUT_RECTS[k].map(([x, y, w, h]) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="2"/>`).join('')}</svg>`;
  const BENCH_GLYPH = {
    ring: '<circle cx="12" cy="12" r="6" fill="none" stroke="currentColor" stroke-width="2.4"/>',
    square: '<rect x="6.5" y="6.5" width="11" height="11" rx="2" fill="currentColor"/>',
    tri: '<path d="M12 5.5l7 12.5H5z" fill="currentColor"/>',
    diamond: '<path d="M12 4.5l7.5 7.5-7.5 7.5L4.5 12z" fill="currentColor"/>',
    bars: '<path d="M7 7v10M12 5v14M17 9v6" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"/>',
    cross: '<path d="M12 5v14M5 12h14" stroke="currentColor" stroke-width="3" stroke-linecap="round"/>',
  };
  const benchGlyph = (k) => `<svg class="i" viewBox="0 0 24 24" aria-hidden="true">${BENCH_GLYPH[k]}</svg>`;

  /* Provider marks, the same paths Nimble draws (ProviderMark.tsx). */
  const P_CLAUDE = 'M4.709 15.955l4.72-2.647.08-.23-.08-.128H9.2l-.79-.048-2.698-.073-2.339-.097-2.266-.122-.571-.121L0 11.784l.055-.352.48-.321.686.06 1.52.103 2.278.158 1.652.097 2.449.255h.389l.055-.157-.134-.098-.103-.097-2.358-1.596-2.552-1.688-1.336-.972-.724-.491-.364-.462-.158-1.008.656-.722.881.06.225.061.893.686 1.908 1.476 2.491 1.833.365.304.145-.103.019-.073-.164-.274-1.355-2.446-1.446-2.49-.644-1.032-.17-.619a2.97 2.97 0 01-.104-.729L6.283.134 6.696 0l.996.134.42.364.62 1.414 1.002 2.229 1.555 3.03.456.898.243.832.091.255h.158V9.01l.128-1.706.237-2.095.23-2.695.08-.76.376-.91.747-.492.584.28.48.685-.067.444-.286 1.851-.559 2.903-.364 1.942h.212l.243-.242.985-1.306 1.652-2.064.73-.82.85-.904.547-.431h1.033l.76 1.129-.34 1.166-1.064 1.347-.881 1.142-1.264 1.7-.79 1.36.073.11.188-.02 2.856-.606 1.543-.28 1.841-.315.833.388.091.395-.328.807-1.969.486-2.309.462-3.439.813-.042.03.049.061 1.549.146.662.036h1.622l3.02.225.79.522.474.638-.079.485-1.215.62-1.64-.389-3.829-.91-1.312-.329h-.182v.11l1.093 1.068 2.006 1.81 2.509 2.33.127.578-.322.455-.34-.049-2.205-1.657-.851-.747-1.926-1.62h-.128v.17l.444.649 2.345 3.521.122 1.08-.17.353-.608.213-.668-.122-1.374-1.925-1.415-2.167-1.143-1.943-.14.08-.674 7.254-.316.37-.729.28-.607-.461-.322-.747.322-1.476.389-1.924.315-1.53.286-1.9.17-.632-.012-.042-.14.018-1.434 1.967-2.18 2.945-1.726 1.845-.414.164-.717-.37.067-.662.401-.589 2.388-3.036 1.44-1.882.93-1.086-.006-.158h-.055L4.132 18.56l-1.13.146-.487-.456.061-.746.231-.243 1.908-1.312-.006.006z';
  const P_CODEX = 'M8.086.457a6.105 6.105 0 013.046-.415c1.333.153 2.521.72 3.564 1.7a.117.117 0 00.107.029c1.408-.346 2.762-.224 4.061.366l.063.03.154.076c1.357.703 2.33 1.77 2.918 3.198.278.679.418 1.388.421 2.126a5.655 5.655 0 01-.18 1.631.167.167 0 00.04.155 5.982 5.982 0 011.578 2.891c.385 1.901-.01 3.615-1.183 5.14l-.182.22a6.063 6.063 0 01-2.934 1.851.162.162 0 00-.108.102c-.255.736-.511 1.364-.987 1.992-1.199 1.582-2.962 2.462-4.948 2.451-1.583-.008-2.986-.587-4.21-1.736a.145.145 0 00-.14-.032c-.518.167-1.04.191-1.604.185a5.924 5.924 0 01-2.595-.622 6.058 6.058 0 01-2.146-1.781c-.203-.269-.404-.522-.551-.821a7.74 7.74 0 01-.495-1.283 6.11 6.11 0 01-.017-3.064.166.166 0 00.008-.074.115.115 0 00-.037-.064 5.958 5.958 0 01-1.38-2.202 5.196 5.196 0 01-.333-1.589 6.915 6.915 0 01.188-2.132c.45-1.484 1.309-2.648 2.577-3.493.282-.188.55-.334.802-.438.286-.12.573-.22.861-.304a.129.129 0 00.087-.087A6.016 6.016 0 015.635 2.31C6.315 1.464 7.132.846 8.086.457zm-.804 7.85a.848.848 0 00-1.473.842l1.694 2.965-1.688 2.848a.849.849 0 001.46.864l1.94-3.272a.849.849 0 00.007-.854l-1.94-3.393zm5.446 6.24a.849.849 0 000 1.695h4.848a.849.849 0 000-1.696h-4.848z';
  const P_COPILOT = 'M19.245 5.364c1.322 1.36 1.877 3.216 2.11 5.817.622 0 1.2.135 1.592.654l.73.964c.21.278.323.61.323.955v2.62c0 .339-.173.669-.453.868C20.239 19.602 16.157 21.5 12 21.5c-4.6 0-9.205-2.583-11.547-4.258-.28-.2-.452-.53-.453-.868v-2.62c0-.345.113-.679.321-.956l.73-.963c.392-.517.974-.654 1.593-.654l.029-.297c.25-2.446.81-4.213 2.082-5.52 2.461-2.54 5.71-2.851 7.146-2.864h.198c1.436.013 4.685.323 7.146 2.864zm-7.244 4.328c-.284 0-.613.016-.962.05-.123.447-.305.85-.57 1.108-1.05 1.023-2.316 1.18-2.994 1.18-.638 0-1.306-.13-1.851-.464-.516.165-1.012.403-1.044.996a65.882 65.882 0 00-.063 2.884l-.002.48c-.002.563-.005 1.126-.013 1.69.002.326.204.63.51.765 2.482 1.102 4.83 1.657 6.99 1.657 2.156 0 4.504-.555 6.985-1.657a.854.854 0 00.51-.766c.03-1.682.006-3.372-.076-5.053-.031-.596-.528-.83-1.046-.996-.546.333-1.212.464-1.85.464-.677 0-1.942-.157-2.993-1.18-.266-.258-.447-.661-.57-1.108-.32-.032-.64-.049-.96-.05zm-2.525 4.013c.539 0 .976.426.976.95v1.753c0 .525-.437.95-.976.95a.964.964 0 01-.976-.95v-1.752c0-.525.437-.951.976-.951zm5 0c.539 0 .976.426.976.95v1.753c0 .525-.437.95-.976.95a.964.964 0 01-.976-.95v-1.752c0-.525.437-.951.976-.951zM7.635 5.087c-1.05.102-1.935.438-2.385.906-.975 1.037-.765 3.668-.21 4.224.405.394 1.17.657 1.995.657h.09c.649-.013 1.785-.176 2.73-1.11.435-.41.705-1.433.675-2.47-.03-.834-.27-1.52-.63-1.813-.39-.336-1.275-.482-2.265-.394zm6.465.394c-.36.292-.6.98-.63 1.813-.03 1.037.24 2.06.675 2.47.968.957 2.136 1.104 2.776 1.11h.044c.825 0 1.59-.263 1.995-.657.555-.556.765-3.187-.21-4.224-.45-.468-1.335-.804-2.385-.906-.99-.088-1.875.058-2.265.394zM12 7.615c-.24 0-.525.015-.84.044.03.16.045.336.06.526l-.001.159a2.94 2.94 0 01-.014.25c.225-.022.425-.027.612-.028h.366c.187 0 .387.006.612.028-.015-.146-.015-.277-.015-.409.015-.19.03-.365.06-.526a9.29 9.29 0 00-.84-.044z';
  const P_AG = 'M21.751 22.607c1.34 1.005 3.35.335 1.508-1.508C17.73 15.74 18.904 1 12.037 1 5.17 1 6.342 15.74.815 21.1c-2.01 2.009.167 2.511 1.507 1.506 5.192-3.517 4.857-9.714 9.715-9.714 4.857 0 4.522 6.197 9.714 9.715z';
  let gid = 0;
  const mark = (p) => {
    const g = `pm${++gid}`;
    if (p === 'claude') return `<svg class="pm" viewBox="0 0 24 24" aria-hidden="true"><path d="${P_CLAUDE}" fill="#D97757"/></svg>`;
    if (p === 'codex') return `<svg class="pm" viewBox="0 0 24 24" aria-hidden="true"><defs><linearGradient id="${g}" x1="12" x2="12" y1="0" y2="24" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#B1A7FF"/><stop offset=".5" stop-color="#7A9DFF"/><stop offset="1" stop-color="#3941FF"/></linearGradient></defs><path d="${P_CODEX}" fill="url(#${g})" fill-rule="evenodd"/></svg>`;
    if (p === 'copilot') return `<svg class="pm" viewBox="0 0 24 24" aria-hidden="true"><path d="${P_COPILOT}" fill="currentColor" fill-rule="evenodd"/></svg>`;
    if (p === 'antigravity') return `<svg class="pm" viewBox="0 0 24 24" aria-hidden="true"><defs><linearGradient id="${g}" x1="0" x2="24" y1="22" y2="2" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#3186FF"/><stop offset=".35" stop-color="#00B95C"/><stop offset=".65" stop-color="#FFE432"/><stop offset="1" stop-color="#FC413D"/></linearGradient></defs><path d="${P_AG}" fill="url(#${g})"/></svg>`;
    return `<span class="pm pm-mono" aria-hidden="true">${(p || '?').charAt(0).toUpperCase()}</span>`;
  };

  /* ------------------------------------------------------------ sample data */
  const NOW = { h: 14, m: 41, date: new Date(2026, 11, 14) };
  /* Workspace 6 is showing on the other display. */
  const WS = [
    { n: 1, name: 'Code', glyph: 'code' },
    { n: 2, name: 'Writing', glyph: 'pen' },
    { n: 3, name: 'Web', glyph: 'globe' },
    { n: 4, name: 'Chat', glyph: 'chat' },
    { n: 5, name: 'Music', glyph: 'music' },
    { n: 6, name: 'Docs', glyph: 'doc' },
  ];
  const APPS = {
    Ghostty: { tone: 1, ic: 'ghost' }, Zed: { tone: 2, ic: 'code' }, Obsidian: { tone: 3, ic: 'pen' },
    Firefox: { tone: 4, ic: 'globe' }, Slack: { tone: 5, ic: 'chat' }, Mail: { tone: 6, ic: 'doc' },
    Calendar: { tone: 1, ic: 'doc' }, Preview: { tone: 2, ic: 'doc' }, Spotify: { tone: 3, ic: 'music' },
  };
  const WIN = {
    1: [{ app: 'Ghostty', title: 'nimble — zsh', k: 'term' }, { app: 'Zed', title: 'preset.ts — nimble', k: 'code' }],
    2: [{ app: 'Obsidian', title: 'Bar themes.md', k: 'doc' }, { app: 'Obsidian', title: 'Outline', k: 'notes' }],
    3: [{ app: 'Firefox', title: 'Workspace bar — Nimble', k: 'web' }],
    4: [{ app: 'Slack', title: '#design', k: 'chat' }, { app: 'Mail', title: 'Inbox — 3 unread', k: 'mail' }, { app: 'Calendar', title: 'December 2026', k: 'cal' }],
    5: [],
    6: [{ app: 'Preview', title: 'PANELS.md', k: 'doc' }],
  };
  const CPU = {
    pct: 23, cores: { p: [38, 64, 22, 18, 71, 12], e: [9, 14, 6, 11] },
    hist: [18, 21, 19, 24, 31, 27, 22, 20, 19, 23, 26, 34, 41, 37, 29, 24, 21, 19, 22, 25, 23, 20, 18, 21, 27, 30, 26, 22, 21, 23],
    apps: [['Zed', 12.4], ['Ghostty', 6.1], ['Firefox', 5.8], ['WindowServer', 4.2], ['Slack', 3.9], ['Nimble', 1.2], ['Obsidian', 1.1], ['Mail', 0.8], ['Calendar', 0.4], ['Spotlight', 0.3]],
  };
  const MEM = {
    used: 9.8, total: 16, pct: 61, swap: [1.2, 2],
    parts: [['Apps', 6.1, 'a'], ['Wired', 2.2, 'w'], ['Compressed', 1.5, 'c'], ['Cached files', 4.3, 'f']],
    hist: [9.3, 9.3, 9.4, 9.4, 9.5, 9.4, 9.4, 9.5, 9.6, 9.6, 9.7, 9.9, 10.2, 10.1, 9.9, 9.8, 9.7, 9.7, 9.8, 9.8, 9.7, 9.7, 9.8, 9.8, 9.9, 9.9, 9.8, 9.8, 9.8, 9.8],
    apps: [['Firefox', 2.4], ['Zed', 1.6], ['Slack', 1.1], ['Obsidian', 0.9], ['Ghostty', 0.5], ['WindowServer', 0.5], ['Mail', 0.4], ['Nimble', 0.2], ['Calendar', 0.2], ['Spotlight', 0.1]],
  };
  /* 24 half-hours, oldest first: b = on battery, l = low, c = charging, n = no data. */
  const BAT = {
    pct: 84,
    hist: 'bbbbbnnbbbbbbbbllllccccc'.split('').map((k, i) => ({ k, v: [96, 93, 90, 86, 83, 0, 0, 78, 72, 66, 60, 53, 47, 41, 35, 29, 22, 19, 16, 14, 31, 52, 70, 84][i] })),
    health: [['Maximum capacity', '91%', 91], ['Cycle count', '312'], ['Condition', 'Normal'], ['Temperature', '31 °C']],
  };
  const OUTPUTS = [
    { name: 'MacBook Pro Speakers', g: 'laptop' },
    { name: 'AirPods Pro', g: 'headphones' },
    { name: 'Studio Display', g: 'display' },
    { name: 'USB Audio Interface', g: 'speaker' },
  ];
  /* AI accounts. pace = where even use until the reset would leave you. */
  const AI = [
    { id: 'claude', p: 'claude', name: 'Claude · Personal', plan: 'Max 5x', age: 2, limits: [
      { name: 'Session', win: '5 h', left: 58, reset: '2 h 10 min', pace: 70, behind: 12, runsOut: '16:40', short: true },
      { name: 'Weekly', left: 72, reset: '3 d 4 h', pace: 45 },
      { name: 'Weekly · Sonnet', left: 90, reset: '3 d 4 h', pace: 45 },
    ] },
    { id: 'codex', p: 'codex', name: 'Codex · Work', plan: 'Plus', age: 2, resets: 2, limits: [
      { name: 'Session', win: '5 h', left: 100, reset: '4 h 48 min', pace: 96, short: true },
      { name: 'Weekly', left: 81, reset: '5 d 2 h', pace: 73 },
    ] },
    { id: 'copilot', p: 'copilot', name: 'Copilot · Personal', plan: 'Individual Pro', age: 2, limits: [
      { name: 'Premium interactions', left: 94, reset: '17 d', pace: 55, short: true },
      { name: 'Completions · Unlimited', unlimited: true },
    ] },
    { id: 'antigravity', p: 'antigravity', name: 'Antigravity · Personal', plan: 'Pro', age: 22, stale: true, limits: [
      { group: 'Gemini models', name: 'Gemini 3 Pro', left: 90, reset: '3 h 12 min', pace: 64 },
      { group: 'Claude models', name: 'Claude Sonnet', left: 76, reset: '3 h 12 min', pace: 64, short: true },
    ] },
  ];
  const tone = (v) => (v == null ? 'none' : v < 10 ? 'bad' : v < 30 ? 'warn' : 'ok');

  /* ------------------------------------------------------------ wallpapers */
  const svg = (body, defs = '') => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 1000" preserveAspectRatio="xMidYMid slice"><defs>${defs}</defs>${body}</svg>`;
  const url = (x) => `url('data:image/svg+xml;utf8,${encodeURIComponent(x).replace(/'/g, "%27")}')`;
  const dune = (y, amp, ph, fill, k = 1) => {
    let d = `M0 ${y}`;
    for (let x = 0; x <= 1600; x += 40) {
      const yy = y + Math.sin((x / 1600) * Math.PI * 2 * k + ph) * amp + Math.sin((x / 1600) * Math.PI * 5.3 + ph * 2) * amp * 0.28;
      d += ` L${x} ${yy.toFixed(1)}`;
    }
    return `<path d="${d} L1600 1000 L0 1000Z" fill="${fill}"/>`;
  };
  const stones = (list) => list.map(([x, y, rx, ry, rot, a, b, hi]) => `<g transform="translate(${x} ${y}) rotate(${rot})"><ellipse rx="${rx + 6}" ry="${ry + 4}" cy="${ry * 0.38}" fill="#000" opacity=".22" filter="url(#sh)"/><ellipse rx="${rx}" ry="${ry}" fill="url(#${a})"/><ellipse rx="${rx * 0.62}" ry="${ry * 0.36}" cx="${-rx * 0.18}" cy="${-ry * 0.42}" fill="${hi}" opacity=".5" filter="url(#bl)"/><ellipse rx="${rx}" ry="${ry}" fill="none" stroke="${b}" stroke-width="1.2" opacity=".5"/></g>`).join('');
  const caustic = (n, seed, stroke, op, w) => {
    let out = '';
    for (let i = 0; i < n; i++) {
      const y = 120 + i * (760 / n) + Math.sin(seed + i) * 40;
      let d = `M-40 ${y.toFixed(0)}`;
      for (let x = 0; x <= 1680; x += 120) {
        const yy = y + Math.sin(x / 210 + i * 1.7 + seed) * (38 + i * 3) + Math.cos(x / 97 + i) * 12;
        d += ` S${(x - 60).toFixed(0)} ${(yy + 22).toFixed(0)} ${x} ${yy.toFixed(0)}`;
      }
      out += `<path d="${d}" fill="none" stroke="${stroke}" stroke-width="${w + (i % 3) * 0.6}" opacity="${(op * (0.5 + ((i * 37) % 10) / 20)).toFixed(2)}"/>`;
    }
    return out;
  };
  const dots = (n, seed, fill, maxR) => {
    let out = '';
    for (let i = 0; i < n; i++) {
      const x = (Math.sin(i * 12.9898 + seed) * 43758.5453 % 1 + 1) % 1 * 1600;
      const y = (Math.sin(i * 78.233 + seed) * 12543.13 % 1 + 1) % 1 * 1000;
      const r = 0.6 + ((i * 7) % 10) / 10 * maxR;
      out += `<circle cx="${x.toFixed(0)}" cy="${y.toFixed(0)}" r="${r.toFixed(1)}" fill="${fill}" opacity="${(0.25 + ((i * 13) % 10) / 14).toFixed(2)}"/>`;
    }
    return out;
  };

  const WALL = {
    /* Bead: a pearl hanging under the bar. */
    'bead-pearl': {
      name: 'Pearl', mode: 'dark', desc: 'A single pearl of light under the pill, on graphite with a faint nacre ring.',
      how: 'SVG 1600 × 1000, slice: a radial graphite ground (#1A1B20 to #08090B), a 560 px pearl glow at 50% / 8% (white 16% to 0) with a nacre rim (pink #F3C6D8, blue #BFD3FF at 9%), and three concentric hairlines at 4%.',
      css: url(svg(
        `<rect width="1600" height="1000" fill="url(#g)"/><circle cx="800" cy="70" r="560" fill="url(#p)"/><circle cx="800" cy="70" r="330" fill="none" stroke="url(#n)" stroke-width="40" opacity=".5" filter="url(#b)"/>${[420, 520, 640].map((r) => `<circle cx="800" cy="70" r="${r}" fill="none" stroke="#fff" stroke-opacity=".04"/>`).join('')}<rect width="1600" height="1000" fill="url(#v)"/>`,
        `<radialGradient id="g" cx=".5" cy=".05" r="1"><stop offset="0" stop-color="#1c1d23"/><stop offset=".6" stop-color="#0e0f12"/><stop offset="1" stop-color="#08090b"/></radialGradient><radialGradient id="p"><stop offset="0" stop-color="#fff" stop-opacity=".16"/><stop offset=".45" stop-color="#d9dcef" stop-opacity=".05"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient><linearGradient id="n" x1="0" x2="1"><stop offset="0" stop-color="#f3c6d8" stop-opacity=".09"/><stop offset=".5" stop-color="#fff" stop-opacity=".03"/><stop offset="1" stop-color="#bfd3ff" stop-opacity=".09"/></linearGradient><radialGradient id="v" cx=".5" cy=".5" r=".75"><stop offset=".6" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".45"/></radialGradient><filter id="b"><feGaussianBlur stdDeviation="18"/></filter>`)),
      swatch: 'radial-gradient(circle at 50% 8%, #3a3b44, #0e0f12 60%)',
    },
    'bead-linen': {
      name: 'Linen', mode: 'light', desc: 'Warm linen with the same pearl, now a soft sheen, and a weave you only see up close.',
      how: 'SVG 1600 × 1000, slice: a vertical ground #F4F2EE to #E6E2DA, a 600 px pearl sheen at 50% / 8% (white 85% to 0) with a nacre rim at 12%, and a 4 px weave of horizontal hairlines at 2.5%.',
      css: url(svg(
        `<rect width="1600" height="1000" fill="url(#g)"/><rect width="1600" height="1000" fill="url(#w)"/><circle cx="800" cy="70" r="600" fill="url(#p)"/><circle cx="800" cy="70" r="340" fill="none" stroke="url(#n)" stroke-width="44" filter="url(#b)"/>${[430, 540, 660].map((r) => `<circle cx="800" cy="70" r="${r}" fill="none" stroke="#6b5f4f" stroke-opacity=".06"/>`).join('')}`,
        `<linearGradient id="g" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#f6f4f0"/><stop offset="1" stop-color="#e4dfd6"/></linearGradient><pattern id="w" width="4" height="4" patternUnits="userSpaceOnUse"><path d="M0 .5h4" stroke="#5b4e3c" stroke-opacity=".025"/></pattern><radialGradient id="p"><stop offset="0" stop-color="#fff" stop-opacity=".85"/><stop offset=".5" stop-color="#fff" stop-opacity=".25"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient><linearGradient id="n" x1="0" x2="1"><stop offset="0" stop-color="#e9b9cc" stop-opacity=".14"/><stop offset=".5" stop-color="#fff" stop-opacity=".1"/><stop offset="1" stop-color="#b3c7f2" stop-opacity=".16"/></linearGradient><filter id="b"><feGaussianBlur stdDeviation="20"/></filter>`)),
      swatch: 'radial-gradient(circle at 50% 8%, #fff, #e6e1d8 65%)',
    },
    /* Pebbles: stones on a shore. */
    'pebbles-shore': {
      name: 'Shore', mode: 'light', desc: 'Pale sand with a drift of smooth stones in the lower corner, away from the bar.',
      how: 'SVG 1600 × 1000, slice: sand #EEEAE3 to #DCD5CA, eleven ellipse stones (greige, slate and bone gradients, a 0.36-height highlight blurred 6 px, a contact shadow blurred 14 px at 22%), placed below 55% height and right of 45% width.',
      css: url(svg(
        `<rect width="1600" height="1000" fill="url(#g)"/><ellipse cx="1200" cy="860" rx="900" ry="340" fill="#cfc6b8" opacity=".35" filter="url(#bb)"/>${stones([
          [1180, 760, 120, 74, -8, 'sA', '#fff', '#fff'], [1360, 640, 78, 52, 14, 'sB', '#fff', '#fff'], [1010, 880, 92, 56, 6, 'sC', '#fff', '#fff'], [1470, 860, 130, 82, -16, 'sB', '#fff', '#fff'],
          [870, 760, 54, 36, 20, 'sA', '#fff', '#fff'], [1290, 930, 64, 40, 0, 'sC', '#fff', '#fff'], [1540, 640, 44, 30, 30, 'sA', '#fff', '#fff'], [760, 900, 40, 26, -10, 'sB', '#fff', '#fff'],
          [1100, 610, 36, 24, 10, 'sC', '#fff', '#fff'], [1420, 520, 30, 20, -24, 'sC', '#fff', '#fff'], [960, 680, 28, 19, 0, 'sB', '#fff', '#fff']])}`,
        `<linearGradient id="g" x1="0" x2=".6" y1="0" y2="1"><stop offset="0" stop-color="#f1ede7"/><stop offset="1" stop-color="#d9d1c5"/></linearGradient><radialGradient id="sA" cx=".4" cy=".35"><stop offset="0" stop-color="#bdb4a8"/><stop offset="1" stop-color="#8c8377"/></radialGradient><radialGradient id="sB" cx=".4" cy=".35"><stop offset="0" stop-color="#9da3a8"/><stop offset="1" stop-color="#5f666d"/></radialGradient><radialGradient id="sC" cx=".4" cy=".35"><stop offset="0" stop-color="#e7e1d6"/><stop offset="1" stop-color="#b3a998"/></radialGradient><filter id="sh" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="14"/></filter><filter id="bl" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="6"/></filter><filter id="bb" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="80"/></filter>`)),
      swatch: 'radial-gradient(ellipse at 75% 85%, #8c8377 0 8%, transparent 9%), radial-gradient(ellipse at 88% 70%, #5f666d 0 6%, transparent 7%), linear-gradient(160deg, #f1ede7, #d9d1c5)',
    },
    'pebbles-slate': {
      name: 'Wet slate', mode: 'dark', desc: 'The same stones after rain: dark, glossy, each with one cool rim of light.',
      how: 'SVG 1600 × 1000, slice: slate #1B1E21 to #0B0C0E, the same eleven stones in charcoal gradients with a cool rim (#9FB4C4 at 50%) and a wet highlight blurred 6 px, plus a 900 × 340 haze at 10%.',
      css: url(svg(
        `<rect width="1600" height="1000" fill="url(#g)"/><ellipse cx="1200" cy="860" rx="900" ry="340" fill="#3a4550" opacity=".18" filter="url(#bb)"/>${stones([
          [1180, 760, 120, 74, -8, 'sA', '#9fb4c4', '#d7e3ec'], [1360, 640, 78, 52, 14, 'sB', '#9fb4c4', '#d7e3ec'], [1010, 880, 92, 56, 6, 'sC', '#9fb4c4', '#d7e3ec'], [1470, 860, 130, 82, -16, 'sB', '#9fb4c4', '#d7e3ec'],
          [870, 760, 54, 36, 20, 'sA', '#9fb4c4', '#d7e3ec'], [1290, 930, 64, 40, 0, 'sC', '#9fb4c4', '#d7e3ec'], [1540, 640, 44, 30, 30, 'sA', '#9fb4c4', '#d7e3ec'], [760, 900, 40, 26, -10, 'sB', '#9fb4c4', '#d7e3ec'],
          [1100, 610, 36, 24, 10, 'sC', '#9fb4c4', '#d7e3ec'], [1420, 520, 30, 20, -24, 'sC', '#9fb4c4', '#d7e3ec'], [960, 680, 28, 19, 0, 'sB', '#9fb4c4', '#d7e3ec']])}`,
        `<linearGradient id="g" x1="0" x2=".6" y1="0" y2="1"><stop offset="0" stop-color="#1d2024"/><stop offset="1" stop-color="#0a0b0d"/></linearGradient><radialGradient id="sA" cx=".4" cy=".35"><stop offset="0" stop-color="#3a3f45"/><stop offset="1" stop-color="#16191c"/></radialGradient><radialGradient id="sB" cx=".4" cy=".35"><stop offset="0" stop-color="#2d3238"/><stop offset="1" stop-color="#0f1113"/></radialGradient><radialGradient id="sC" cx=".4" cy=".35"><stop offset="0" stop-color="#45484c"/><stop offset="1" stop-color="#1c1e21"/></radialGradient><filter id="sh" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="14"/></filter><filter id="bl" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="6"/></filter><filter id="bb" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="80"/></filter>`)),
      swatch: 'radial-gradient(ellipse at 75% 85%, #3a3f45 0 8%, transparent 9%), radial-gradient(ellipse at 88% 70%, #2d3238 0 6%, transparent 7%), linear-gradient(160deg, #1d2024, #0a0b0d)',
    },
    /* Ember: dunes on the same slant as the segments. */
    'ember-dusk': {
      name: 'Dusk dunes', mode: 'dark', desc: 'A low sun behind five ridges of dune, with heat streaks on the bar’s own −14° slant.',
      how: 'SVG 1600 × 1000, slice: sky #1A0F0B to #5A2414, a sun at 70% / 62% (#FFC27A to #E76F51, 150 px) with a 420 px glow, six streaks skewed −14° at 5%, and five dune ridges (sum of two sines) from #3A1C10 to #0F0907.',
      css: url(svg(
        `<rect width="1600" height="1000" fill="url(#sky)"/><circle cx="1120" cy="620" r="420" fill="url(#glow)"/><circle cx="1120" cy="620" r="150" fill="url(#sun)"/><g transform="skewX(-14)" opacity=".06" fill="#ffd2a1">${[0, 1, 2, 3, 4, 5].map((i) => `<rect x="${380 + i * 190}" y="0" width="${18 + (i % 3) * 14}" height="1000"/>`).join('')}</g>${dune(600, 34, 0.4, '#3d1d10', 1.2)}${dune(680, 40, 2.2, '#2c140b', 0.9)}${dune(760, 30, 4.1, '#1f0e08', 1.4)}${dune(850, 36, 1.3, '#160a06', 1.1)}${dune(930, 22, 3.2, '#0f0705', 1.6)}`,
        `<linearGradient id="sky" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#140c09"/><stop offset=".45" stop-color="#2a130b"/><stop offset=".7" stop-color="#5a2414"/><stop offset="1" stop-color="#2a120a"/></linearGradient><radialGradient id="sun" cx=".45" cy=".4"><stop offset="0" stop-color="#ffc27a"/><stop offset=".7" stop-color="#f4a259"/><stop offset="1" stop-color="#e76f51"/></radialGradient><radialGradient id="glow"><stop offset="0" stop-color="#f4a259" stop-opacity=".35"/><stop offset="1" stop-color="#e76f51" stop-opacity="0"/></radialGradient>`)),
      swatch: 'radial-gradient(circle at 70% 62%, #f4a259 0 9%, transparent 10%), linear-gradient(#1a0f0b, #5a2414 70%, #160a06)',
    },
    'ember-noon': {
      name: 'Sandstone', mode: 'light', desc: 'The same dunes at noon: bleached apricot ridges under a pale sun.',
      how: 'SVG 1600 × 1000, slice: sky #FBF3E8 to #F3D9BD, a pale sun at 70% / 30% (#FFF6E8 to #F7C894, 120 px) with a 380 px glow, the same six −14° streaks at 7% white, and five ridges from #EBC9A3 to #C9854F.',
      css: url(svg(
        `<rect width="1600" height="1000" fill="url(#sky)"/><circle cx="1120" cy="300" r="380" fill="url(#glow)"/><circle cx="1120" cy="300" r="120" fill="url(#sun)"/><g transform="skewX(-14)" opacity=".18" fill="#fff">${[0, 1, 2, 3, 4, 5].map((i) => `<rect x="${380 + i * 190}" y="0" width="${18 + (i % 3) * 14}" height="1000"/>`).join('')}</g>${dune(600, 34, 0.4, '#efd3b2', 1.2)}${dune(680, 40, 2.2, '#e8c299', 0.9)}${dune(760, 30, 4.1, '#ddae7f', 1.4)}${dune(850, 36, 1.3, '#d39a66', 1.1)}${dune(930, 22, 3.2, '#c9854f', 1.6)}`,
        `<linearGradient id="sky" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#fcf6ee"/><stop offset=".6" stop-color="#f7e6d0"/><stop offset="1" stop-color="#f1d4b4"/></linearGradient><radialGradient id="sun"><stop offset="0" stop-color="#fffaf2"/><stop offset="1" stop-color="#f7c894"/></radialGradient><radialGradient id="glow"><stop offset="0" stop-color="#fbd7aa" stop-opacity=".7"/><stop offset="1" stop-color="#fbd7aa" stop-opacity="0"/></radialGradient>`)),
      swatch: 'radial-gradient(circle at 70% 30%, #fff6e8 0 9%, transparent 10%), linear-gradient(#fbf3e8, #e8c299 70%, #c9854f)',
    },
    /* Tide: light through water, teal to violet like the rim. */
    'tide-abyss': {
      name: 'Abyss', mode: 'dark', desc: 'Deep water with caustic ribbons that run teal to violet, the rim’s own gradient.',
      how: 'SVG 1600 × 1000, slice: depth #0A1A2C to #02060D, a 700 px glow at 30% / 0% (#2DD4BF at 18%), fourteen caustic paths (smooth sines) stroked with the rim gradient #2DD4BF → #60A5FA → #A78BFA at 17–34% and blurred 1.5 px, and 120 plankton dots at up to 2 px.',
      css: url(svg(
        `<rect width="1600" height="1000" fill="url(#g)"/><circle cx="480" cy="0" r="700" fill="url(#gl)"/><g filter="url(#b)">${caustic(14, 1.2, 'url(#rim)', 0.34, 1.6)}</g>${dots(120, 3.1, '#9be7ff', 1.4)}<rect width="1600" height="1000" fill="url(#v)"/>`,
        `<linearGradient id="g" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#0b1d31"/><stop offset=".55" stop-color="#061223"/><stop offset="1" stop-color="#02060d"/></linearGradient><radialGradient id="gl"><stop offset="0" stop-color="#2dd4bf" stop-opacity=".18"/><stop offset="1" stop-color="#2dd4bf" stop-opacity="0"/></radialGradient><linearGradient id="rim" x1="0" x2="1"><stop offset="0" stop-color="#2dd4bf"/><stop offset=".5" stop-color="#60a5fa"/><stop offset="1" stop-color="#a78bfa"/></linearGradient><radialGradient id="v" cx=".5" cy=".4" r=".8"><stop offset=".55" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".5"/></radialGradient><filter id="b"><feGaussianBlur stdDeviation="1.5"/></filter>`)),
      swatch: 'radial-gradient(circle at 30% 0, rgb(45 212 191 / .35), transparent 45%), linear-gradient(#0b1d31, #02060d)',
    },
    'tide-shallows': {
      name: 'Shallows', mode: 'light', desc: 'Sunlit shallows: a pale aqua floor netted with bright caustics.',
      how: 'SVG 1600 × 1000, slice: floor #EAF8F8 to #C9E9EE, a 700 px sun pool at 30% / 0% (white 80%), fourteen caustic paths stroked white at 50–90% and the rim gradient at 10%, blurred 1.5 px.',
      css: url(svg(
        `<rect width="1600" height="1000" fill="url(#g)"/><circle cx="480" cy="0" r="760" fill="url(#gl)"/><g filter="url(#b)">${caustic(14, 1.2, '#ffffff', 0.9, 2.2)}${caustic(14, 2.3, 'url(#rim)', 0.12, 1.4)}</g>`,
        `<linearGradient id="g" x1="0" x2=".4" y1="0" y2="1"><stop offset="0" stop-color="#eef9f9"/><stop offset=".6" stop-color="#d6f0f1"/><stop offset="1" stop-color="#bfe2ea"/></linearGradient><radialGradient id="gl"><stop offset="0" stop-color="#fff" stop-opacity=".8"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient><linearGradient id="rim" x1="0" x2="1"><stop offset="0" stop-color="#0e9384"/><stop offset=".5" stop-color="#2b6fd6"/><stop offset="1" stop-color="#7c5ad9"/></linearGradient><filter id="b"><feGaussianBlur stdDeviation="1.5"/></filter>`)),
      swatch: 'radial-gradient(circle at 30% 0, #fff, transparent 50%), linear-gradient(#eef9f9, #bfe2ea)',
    },
  };

  /* ------------------------------------------------------------ themes
     geo: h = horizontal thickness, m = margin from the edge, v = vertical
     thickness, gap = window gap, notch = how the theme meets the camera. */
  const EASE = {
    out: 'cubic-bezier(.3,.7,.1,1)',
    spring: 'cubic-bezier(.34,1.5,.55,1)',
    snap: 'cubic-bezier(.2,.9,.15,1)',
  };
  const THEMES = [
    {
      key: 'bead', id: 'opus-bead', name: 'Bead', from: 'Pill', kind: 'Minimal', shape: 'pill', group: 'tray',
      pitch: 'One bead of smoked glass sized to what you turned on. Dots for Workspaces, figures for readings, and a pearl of light in the wallpaper right under it.',
      who: 'People who want almost no bar: focus-mode writers, ultrawide owners, anyone who hides the Dock.',
      walls: ['bead-pearl', 'bead-linen'],
      geo: { h: 28, m: 6, v: 40, gap: 10, r: 14 },
      motion: { ws: 280, ease: EASE.out, win: 'rise', panel: 'grow' },
      notchTop: 'The pill becomes a black sleeve strung on the camera: the dots split 3 and 3 either side and both ears are the same width, so the camera sits in the middle of the bead. The sleeve is solid black on every wallpaper, so it reads as part of the hardware.',
      notchSide: 'Left to macOS: the menu bar keeps its row. The camera only grows a short tab while a Bench runs or a layout changes, because a side pill cannot show either.',
      spec: [
        ['Top, bottom', 'One centred pill, 28 px tall, 6 px from the edge; width fits its content: about 780 px on the MacBook with every capsule on, 680 px on a 1440 pt display; round the camera the sleeve is about 1030 px. Windows start 10 px past it'],
        ['Left, right', 'One centred column, 40 px wide, 6 px from the edge, radius 20; capsules 36 px square, icon over a 10.5 px value; clock 14 over 41'],
        ['Notched top', 'Solid {#000000} sleeve, 32 px, flush with the top, bottom radius 16, 6 px flares; the ears are padded to the same width so the camera is centred'],
        ['Radius', 'Pill 14 (full); Workspace hit area 18 × 28; panels 18; panel blocks 12'],
        ['Material', 'Dark: {#0E0E11} at 78%, blur 20, saturation 1.4, 0.5 px white 10% hairline, shadow 0 8 20 −10 black 50%. Light: {#FFFFFF} at 72%, black 8% hairline'],
        ['Type', 'Geist 12.5 px / 500, tabular figures; panel titles 14 / 600; heroes 30 / 600 with −0.02 em tracking'],
        ['Workspaces', 'Dots: current is a 14 × 6 bar in ink, occupied a 5 px dot at 62%, empty a 6 px ring at 45%, showing elsewhere a 3 px dot inside a 1.3 px ring set 2 px out'],
        ['Panels', 'Same smoked glass at 84%, blur 30, radius 18, 0.5 px hairline; sections split by 1 px rules at 8%; charts are ink lines on 6% ink fills; meters 4 px ink'],
        ['Tones', 'Only state is coloured: ok is ink, warn {#F2B35B} (light {#A86100}), bad {#FF6B6B} (light {#C93636}), charging {#7BD88F} (light {#24863A}), signal {#F5B544}'],
        ['Pace marker', 'A 1.5 × 12 px ink tick across the 4 px meter; the gap between the fill and the tick is hatched in warn when behind'],
        ['Motion', 'The bar glides 280 ms cubic-bezier(.3,.7,.1,1) from wherever it is; windows fade and rise 10 px in 220 ms; panels grow out of the pill from 96% in 240 ms'],
        ['New preset fields', 'clockFormat: "time", wsMarker: "dot-bar", notchSleeve: "solid", panelMaterial: "bar", aiStyle: "ring-mark"'],
      ],
    },
    {
      key: 'pebbles', id: 'opus-pebbles', name: 'Pebbles', from: 'Islands', kind: 'Minimal', shape: 'islands', group: 'grouped',
      pitch: 'Smooth stones of glass with nothing between them. The current Workspace is a drop that stretches as it slides; point at the stone and the dots become numbers.',
      who: 'People who like the islands look and want it calm: no colour, nothing to read until they need it.',
      walls: ['pebbles-shore', 'pebbles-slate'],
      geo: { h: 30, m: 8, v: 40, gap: 12, r: 15 },
      motion: { ws: 300, ease: EASE.out, win: 'fade', panel: 'rise' },
      notchTop: 'The Workspaces stone splits into two stones that hug the camera, 3 dots and 3 dots, 8 px from it. The other stones keep to the ends of the row, so nothing ever sits behind the camera.',
      notchSide: 'Left to macOS: the menu bar keeps its row. The camera grows a short black tab only while a Bench runs or a layout changes; the stones down the side cannot show either.',
      spec: [
        ['Top, bottom', 'Separate stones 30 px tall, 8 px from the edge and the sides, 8 px between stones; windows start 12 px past them'],
        ['Left, right', 'Stones 40 px wide, 8 px from the edge, stacked top, middle and bottom; capsules 36 px square with icon over value'],
        ['Notched top', 'Stones 28 px tall at 2 px from the top inside the 32 px row; the two Workspace stones stop 8 px short of the camera'],
        ['Radius', 'Stones 15 (full); panels 22; inner panel stones 14'],
        ['Material', 'Dark: {#16171A} at 62%, blur 20, saturation 1.4, 0.5 px white 12%, shadow 0 6 16 −8 black 35%. Light: {#FFFFFF} at 60%, black 8%'],
        ['Type', 'Geist 12.5 px / 500, tabular figures; revealed numbers 11 px / 600'],
        ['Workspaces', 'Dots in 22 px slots. Current: a 16 × 6 drop in ink. Occupied: 6 px dot. Empty: 7 px ring at 45%. Showing elsewhere: a ring with a dot inside. Pointing at or tabbing into the stone turns the dots into numbers and swells the drop into a 20 px pill; occupied keeps a 3 px dot under its number'],
        ['Panels', 'Glass at 86%, blur 28, radius 22; each section is an inner stone ({#FFFFFF} 4%, radius 14); charts in ink at 70% with a 10% fill'],
        ['Tones', 'Ok is ink, warn {#E7B35A} (light {#9A6200}), bad {#F07A6A} (light {#C2402E}), charging {#86CF9A} (light {#2F7D45}), signal {#F2B544}'],
        ['Pace marker', 'A 2 px ink pebble that sits on the 6 px meter; behind pace, the stretch between fill and pebble is a warn dashed line'],
        ['Motion', 'The drop slides 300 ms and stretches to 1.9× half way, like liquid (leading edge 180 ms, trailing edge 300 ms); windows crossfade 200 ms; panels rise 8 px from their stone in 220 ms'],
        ['New preset fields', 'wsLabel: "dot", markerStretch: 1.9, wsReveal: "hover", islandGap: 10, panelSections: "stones"'],
      ],
    },
    {
      key: 'ember', id: 'opus-ember', name: 'Ember', from: 'Strip', kind: 'Riced', shape: 'strip', group: 'grouped',
      pitch: 'Warm terminal segments on a −14° slant across a solid strip. The current Workspace is a hot amber block that snaps into place like a cursor.',
      who: 'People who miss powerline bars and want something warmer and cleaner.',
      walls: ['ember-dusk', 'ember-noon'],
      geo: { h: 28, m: 0, v: 44, gap: 8, r: 0 },
      motion: { ws: 200, ease: EASE.snap, win: 'wipe', panel: 'wipe' },
      notchTop: 'The strip grows to 32 px so it is as tall as the camera and stays solid edge to edge; the Workspace segment breaks round the camera, 3 blocks either side, with its slanted ends facing it.',
      notchSide: 'Left to macOS: the menu bar keeps its row. The camera grows a short ember tab only while a Bench runs or a layout changes; the strip down the side cannot show either.',
      spec: [
        ['Top, bottom', 'Solid strip edge to edge, 28 px, flush; a 1 px amber line at 24% along its inner edge. Segments are parallelograms skewed −14° drawn 20 px tall inside it, with 28 px targets'],
        ['Left, right', 'Solid column 44 px wide, flush, full height; segments slant −14° on their top and bottom edges; capsules 36 px square, icon over value'],
        ['Notched top', 'Strip 32 px; the Workspace segment splits round the 180 px camera with 10 px clear either side; the other segments keep to the ends'],
        ['Radius', '0 for the strip; segments 3 px corners; panels 6'],
        ['Material', 'Opaque. Dark: strip {#15100D}, segments {#34271F}. Light: strip {#F3E9DA}, segments {#E6D3BA}. No blur'],
        ['Type', 'JetBrains Mono 12 px / 500, clock 700, tabular; day and date in amber caps'],
        ['Workspaces', 'Numbers in 26 × 28 slots. Current: amber block with a warm glow and a dark figure. Occupied: cream figure with a 3 px amber dot. Empty: dim figure. Showing elsewhere: a 1.5 px amber outline block'],
        ['Panels', 'Opaque {#1D1612} (light {#F8F0E4}), radius 6, a slanted amber header band, JetBrains Mono; charts amber line on a rust-to-clear fill; meters made of 4 px slanted blocks'],
        ['Tones', 'Ok sage {#8AB17D}, warn amber {#F4A259}, bad rust {#E76F51}; light: {#4F7A43}, {#A8590F}, {#C4512F}. Signal is amber'],
        ['Pace marker', 'A slanted 2 px amber cursor across the meter; behind pace, the blocks between fill and cursor are outlined in amber'],
        ['Motion', 'The block snaps 200 ms cubic-bezier(.2,.9,.15,1), no overshoot; windows wipe in 48 px from the side you moved toward; panels wipe down (up from a bottom bar, sideways from a side) in 200 ms'],
        ['New preset fields', 'segments: "slant", skew: −14, readingColors (a colour per reading), font: "jetbrains", panelHeader: "band"'],
      ],
    },
    {
      key: 'tide', id: 'opus-tide', name: 'Tide', from: 'Card', kind: 'Riced', shape: 'card', group: 'grouped',
      pitch: 'A deep-sea card with a teal-to-violet rim. Workspaces are glyphs in discs, readings are rings, and the current Workspace glows.',
      who: 'Hyprland-style ricers who want rings, glyphs and gradients and still need to read the bar at a glance.',
      walls: ['tide-abyss', 'tide-shallows'],
      geo: { h: 36, m: 8, v: 48, gap: 8, r: 18 },
      motion: { ws: 320, ease: EASE.spring, win: 'slide', panel: 'spring' },
      notchTop: 'The card splits into two cards either side of the camera, 28 px tall and 2 px from the top, so both float in the 32 px row. The Workspace discs sit on the inner ends, 3 and 3, so the camera reads as the hinge of one card.',
      notchSide: 'Left to macOS: the menu bar keeps its row. The camera grows a short tab with the rim only while a Bench runs or a layout changes; the card down the side cannot show either.',
      spec: [
        ['Top, bottom', 'One floating card 36 px tall, 8 px from the edge and the sides, radius 18; windows share its left and right edges and start 8 px past it'],
        ['Left, right', 'A floating column 48 px wide, 8 px from the edge, top and bottom, radius 24; discs and rings stack 36 px apart'],
        ['Notched top', 'Two cards 28 px tall, 2 px from the top, ending 10 px from the camera; the rim runs teal on the left card and blue to violet on the right'],
        ['Radius', 'Card 18; Workspace discs 13; rings 22; panels 16'],
        ['Material', 'Dark: {#08121F} at 74%, blur 24, saturation 1.6, a 1 px rim {#2DD4BF} → {#60A5FA} → {#A78BFA}, shadow 0 12 32 −12 {#020A14}. Light: {#FFFFFF} at 72%, rim {#0E9384} → {#2B6FD6} → {#7C5AD9}'],
        ['Type', 'Geist 12.5 px / 500, clock 650, tabular figures'],
        ['Workspaces', 'Glyphs in 26 px discs. Current: teal-to-blue disc with a soft glow and a dark glyph. Occupied: light glyph on a 6% disc. Empty: glyph at 35%, no disc. Showing elsewhere: a 1.5 px teal ring'],
        ['Panels', 'Glass at 88%, blur 24, radius 16, the same gradient rim; heroes carry a 44 px ring; meters run teal to blue; a reading’s panel takes its ring colour for its chart and meters'],
        ['Tones', 'Ok teal {#2DD4BF}, warn {#FBBF5E}, bad {#FB7185}; light: {#0E9384}, {#B26A00}, {#D23C5A}. Signal is warn'],
        ['Pace marker', 'A white 6 px diamond on the 6 px meter; behind pace, the gap glows warn'],
        ['Motion', 'The disc springs 320 ms cubic-bezier(.34,1.5,.55,1) from wherever it is; windows slide 56 px the way you went; panels spring out of the card from 92% in 260 ms'],
        ['New preset fields', 'rim: "gradient" with rimColors, readingStyle: "ring", wsLabel: "icon", panelTint: "reading"'],
      ],
    },
  ];

  return { I, mark, layoutGlyph, benchGlyph, NOW, WS, APPS, WIN, CPU, MEM, BAT, OUTPUTS, AI, tone, WALL, THEMES, EASE };
})();
