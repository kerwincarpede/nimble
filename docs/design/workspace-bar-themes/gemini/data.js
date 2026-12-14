/* ==========================================================================
   Nimble Workspace Bar Themes — Antigravity (Gemini)
   Data, SVG Icons, Procedural Wallpapers & Theme Specifications
   ========================================================================== */

(function () {
  'use strict';

  /* --- Provider Marks (exact geometry from src/nimble/src/bar/ai-usage/ProviderMark.tsx) --- */
  const PROVIDER_PATHS = {
    claude:
      'M4.709 15.955l4.72-2.647.08-.23-.08-.128H9.2l-.79-.048-2.698-.073-2.339-.097-2.266-.122-.571-.121L0 11.784l.055-.352.48-.321.686.06 1.52.103 2.278.158 1.652.097 2.449.255h.389l.055-.157-.134-.098-.103-.097-2.358-1.596-2.552-1.688-1.336-.972-.724-.491-.364-.462-.158-1.008.656-.722.881.06.225.061.893.686 1.908 1.476 2.491 1.833.365.304.145-.103.019-.073-.164-.274-1.355-2.446-1.446-2.49-.644-1.032-.17-.619a2.97 2.97 0 01-.104-.729L6.283.134 6.696 0l.996.134.42.364.62 1.414 1.002 2.229 1.555 3.03.456.898.243.832.091.255h.158V9.01l.128-1.706.237-2.095.23-2.695.08-.76.376-.91.747-.492.584.28.48.685-.067.444-.286 1.851-.559 2.903-.364 1.942h.212l.243-.242.985-1.306 1.652-2.064.73-.82.85-.904.547-.431h1.033l.76 1.129-.34 1.166-1.064 1.347-.881 1.142-1.264 1.7-.79 1.36.073.11.188-.02 2.856-.606 1.543-.28 1.841-.315.833.388.091.395-.328.807-1.969.486-2.309.462-3.439.813-.042.03.049.061 1.549.146.662.036h1.622l3.02.225.79.522.474.638-.079.485-1.215.62-1.64-.389-3.829-.91-1.312-.329h-.182v.11l1.093 1.068 2.006 1.81 2.509 2.33.127.578-.322.455-.34-.049-2.205-1.657-.851-.747-1.926-1.62h-.128v.17l.444.649 2.345 3.521.122 1.08-.17.353-.608.213-.668-.122-1.374-1.925-1.415-2.167-1.143-1.943-.14.08-.674 7.254-.316.37-.729.28-.607-.461-.322-.747.322-1.476.389-1.924.315-1.53.286-1.9.17-.632-.012-.042-.14.018-1.434 1.967-2.18 2.945-1.726 1.845-.414.164-.717-.37.067-.662.401-.589 2.388-3.036 1.44-1.882.93-1.086-.006-.158h-.055L4.132 18.56l-1.13.146-.487-.456.061-.746.231-.243 1.908-1.312-.006.006z',
    codex:
      'M8.086.457a6.105 6.105 0 013.046-.415c1.333.153 2.521.72 3.564 1.7a.117.117 0 00.107.029c1.408-.346 2.762-.224 4.061.366l.063.03.154.076c1.357.703 2.33 1.77 2.918 3.198.278.679.418 1.388.421 2.126a5.655 5.655 0 01-.18 1.631.167.167 0 00.04.155 5.982 5.982 0 011.578 2.891c.385 1.901-.01 3.615-1.183 5.14l-.182.22a6.063 6.063 0 01-2.934 1.851.162.162 0 00-.108.102c-.255.736-.511 1.364-.987 1.992-1.199 1.582-2.962 2.462-4.948 2.451-1.583-.008-2.986-.587-4.21-1.736a.145.145 0 00-.14-.032c-.518.167-1.04.191-1.604.185a5.924 5.924 0 01-2.595-.622 6.058 6.058 0 01-2.146-1.781c-.203-.269-.404-.522-.551-.821a7.74 7.74 0 01-.495-1.283 6.11 6.11 0 01-.017-3.064.166.166 0 00.008-.074.115.115 0 00-.037-.064 5.958 5.958 0 01-1.38-2.202 5.196 5.196 0 01-.333-1.589 6.915 6.915 0 01.188-2.132c.45-1.484 1.309-2.648 2.577-3.493.282-.188.55-.334.802-.438.286-.12.573-.22.861-.304a.129.129 0 00.087-.087A6.016 6.016 0 015.635 2.31C6.315 1.464 7.132.846 8.086.457zm-.804 7.85a.848.848 0 00-1.473.842l1.694 2.965-1.688 2.848a.849.849 0 001.46.864l1.94-3.272a.849.849 0 00.007-.854l-1.94-3.393zm5.446 6.24a.849.849 0 000 1.695h4.848a.849.849 0 000-1.696h-4.848z',
    copilot:
      'M19.245 5.364c1.322 1.36 1.877 3.216 2.11 5.817.622 0 1.2.135 1.592.654l.73.964c.21.278.323.61.323.955v2.62c0 .339-.173.669-.453.868C20.239 19.602 16.157 21.5 12 21.5c-4.6 0-9.205-2.583-11.547-4.258-.28-.2-.452-.53-.453-.868v-2.62c0-.345.113-.679.321-.956l.73-.963c.392-.517.974-.654 1.593-.654l.029-.297c.25-2.446.81-4.213 2.082-5.52 2.461-2.54 5.71-2.851 7.146-2.864h.198c1.436.013 4.685.323 7.146 2.864zm-7.244 4.328c-.284 0-.613.016-.962.05-.123.447-.305.85-.57 1.108-1.05 1.023-2.316 1.18-2.994 1.18-.638 0-1.306-.13-1.851-.464-.516.165-1.012.403-1.044.996a65.882 65.882 0 00-.063 2.884l-.002.48c-.002.563-.005 1.126-.013 1.69.002.326.204.63.51.765 2.482 1.102 4.83 1.657 6.99 1.657 2.156 0 4.504-.555 6.985-1.657a.854.854 0 00.51-.766c.03-1.682.006-3.372-.076-5.053-.031-.596-.528-.83-1.046-.996-.546.333-1.212.464-1.85.464-.677 0-1.942-.157-2.993-1.18-.266-.258-.447-.661-.57-1.108-.32-.032-.64-.049-.96-.05zm-2.525 4.013c.539 0 .976.426.976.95v1.753c0 .525-.437.95-.976.95a.964.964 0 01-.976-.95v-1.752c0-.525.437-.951.976-.951zm5 0c.539 0 .976.426.976.95v1.753c0 .525-.437.95-.976.95a.964.964 0 01-.976-.95v-1.752c0-.525.437-.951.976-.951zM7.635 5.087c-1.05.102-1.935.438-2.385.906-.975 1.037-.765 3.668-.21 4.224.405.394 1.17.657 1.995.657h.09c.649-.013 1.785-.176 2.73-1.11.435-.41.705-1.433.675-2.47-.03-.834-.27-1.52-.63-1.813-.39-.336-1.275-.482-2.265-.394zm6.465.394c-.36.292-.6.98-.63 1.813-.03 1.037.24 2.06.675 2.47.968.957 2.136 1.104 2.776 1.11h.044c.825 0 1.59-.263 1.995-.657.555-.556.765-3.187-.21-4.224-.45-.468-1.335-.804-2.385-.906-.99-.088-1.875.058-2.265.394zM12 7.615c-.24 0-.525.015-.84.044.03.16.045.336.06.526l-.001.159a2.94 2.94 0 01-.014.25c.225-.022.425-.027.612-.028h.366c.187 0 .387.006.612.028-.015-.146-.015-.277-.015-.409.015-.19.03-.365.06-.526a9.29 9.29 0 00-.84-.044z',
    antigravity:
      'M21.751 22.607c1.34 1.005 3.35.335 1.508-1.508C17.73 15.74 18.904 1 12.037 1 5.17 1 6.342 15.74.815 21.1c-2.01 2.009.167 2.511 1.507 1.506 5.192-3.517 4.857-9.714 9.715-9.714 4.857 0 4.522 6.197 9.714 9.715z',
  };

  let _uid = 0;
  function providerMarkSvg(id, size) {
    const s = size || 14;
    const gid = 'pm-' + (++_uid);
    if (id === 'claude') {
      return `<svg class="ai-mark" width="${s}" height="${s}" viewBox="0 0 24 24" aria-hidden="true"><path d="${PROVIDER_PATHS.claude}" fill="#D97757"/></svg>`;
    }
    if (id === 'codex') {
      return `<svg class="ai-mark" width="${s}" height="${s}" viewBox="0 0 24 24" aria-hidden="true"><defs><linearGradient id="${gid}" x1="12" x2="12" y1="0" y2="24" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#B1A7FF"/><stop offset=".5" stop-color="#7A9DFF"/><stop offset="1" stop-color="#3941FF"/></linearGradient></defs><path d="${PROVIDER_PATHS.codex}" fill="url(#${gid})" fill-rule="evenodd" clip-rule="evenodd"/></svg>`;
    }
    if (id === 'copilot') {
      return `<svg class="ai-mark" width="${s}" height="${s}" viewBox="0 0 24 24" aria-hidden="true"><path d="${PROVIDER_PATHS.copilot}" fill="currentColor" fill-rule="evenodd"/></svg>`;
    }
    if (id === 'antigravity') {
      return `<svg class="ai-mark" width="${s}" height="${s}" viewBox="0 0 24 24" aria-hidden="true"><defs><linearGradient id="${gid}" x1="0" x2="24" y1="22" y2="2" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#3186FF"/><stop offset=".35" stop-color="#00B95C"/><stop offset=".65" stop-color="#FFE432"/><stop offset="1" stop-color="#FC413D"/></linearGradient></defs><path d="${PROVIDER_PATHS.antigravity}" fill="url(#${gid})" fill-rule="evenodd"/></svg>`;
    }
    const ch = (id || '?').charAt(0).toUpperCase();
    return `<span class="ai-monogram" style="width:${s}px;height:${s}px" aria-hidden="true">${ch}</span>`;
  }

  /* --- Crisp Inline SVG Glyphs (14x14 / 16x16 whole-pixel aligned) --- */
  const ICONS = {
    cpu: (s = 14) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="4" y="4" width="8" height="8" rx="1.5"/><path d="M6 1.5v2.5M10 1.5v2.5M6 12v2.5M10 12v2.5M1.5 6H4M1.5 10H4M12 6h2.5M12 10h2.5"/></svg>`,
    memory: (s = 14) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2" y="4.5" width="12" height="6" rx="1.2"/><path d="M4.5 10.5v2M8 10.5v2M11.5 10.5v2M5 7.5h1M8 7.5h1M11 7.5h.5"/></svg>`,
    battery: (pct = 84, mode = 'charging', s = 16) => {
      const w = Math.max(1, Math.round((Math.max(0, Math.min(100, pct)) / 100) * 8));
      const bolt =
        mode === 'charging'
          ? `<path d="M7.6 5.2L5.8 8.3h1.8l-.6 2.5 2-3.1H7.2l.4-2.5z" fill="currentColor" stroke="none"/>`
          : '';
      return `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="1.5" y="4.5" width="11" height="7" rx="1.6"/><path d="M14 6.8v2.4" stroke-width="1.6"/>${
        mode === 'charging' ? bolt : `<rect x="3" y="6" width="${w}" height="4" rx="0.6" fill="currentColor" stroke="none"/>`
      }</svg>`;
    },
    volume: (muted = false, s = 14) =>
      muted
        ? `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 6h2.6L8 3v10L4.6 10H2z"/><path d="M10.8 6.2l3.4 3.6M14.2 6.2l-3.4 3.6"/></svg>`
        : `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 6h2.6L8 3v10L4.6 10H2z"/><path d="M10.4 5.6a3.4 3.4 0 0 1 0 4.8M12.4 3.8a6 6 0 0 1 0 8.4"/></svg>`,
    cup: (s = 14) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2.5 6h8v4.2a3.2 3.2 0 0 1-3.2 3.2H5.7a3.2 3.2 0 0 1-3.2-3.2V6z"/><path d="M10.5 7h1.6a1.7 1.7 0 0 1 0 3.4h-1.6"/><path d="M5 2.5v1.6M8 2.5v1.6"/></svg>`,
    tilesOff: (s = 14) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2.2" y="2.2" width="4.6" height="11.6" rx="1"/><rect x="9.2" y="2.2" width="4.6" height="5" rx="1"/><rect x="9.2" y="9" width="4.6" height="4.8" rx="1"/><path d="M1.8 14.2L14.2 1.8" stroke-width="1.7"/></svg>`,
    warn: (s = 14) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 2.4L14 13.2H2L8 2.4z"/><path d="M8 6.4v3.2M8 11.4h.01"/></svg>`,
    refresh: (s = 13) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M13.5 8a5.5 5.5 0 1 1-1.4-3.7"/><path d="M13.5 2.5v2.8h-2.8"/></svg>`,
    chevLeft: (s = 13) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10 3.5L5.5 8 10 12.5"/></svg>`,
    chevRight: (s = 13) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 3.5L10.5 8 6 12.5"/></svg>`,
    check: (s = 13) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.5 8.4L6.6 11.4 12.6 4.8"/></svg>`,
    clock: (s = 14) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="8" cy="8" r="5.8"/><path d="M8 4.8V8l2.2 1.4"/></svg>`,
    app: (name, s = 14) => {
      if (name === 'Ghostty') {
        return `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2" y="2.5" width="12" height="11" rx="2.2"/><path d="M5 6.3L7.2 8.2 5 10.1M8.6 10.1H11.2"/></svg>`;
      }
      if (name === 'Obsidian') {
        return `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 2L13 5.8 11.2 13.5 5 13.5 3 6.2z"/><path d="M8 2L6.8 8.2 11.2 13.5"/></svg>`;
      }
      if (name === 'Safari' || name === 'Arc') {
        return `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="8" cy="8" r="5.8"/><path d="M10.4 5.6L8.8 8.8 5.6 10.4 7.2 7.2z"/></svg>`;
      }
      if (name === 'Slack') {
        return `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5.5 2.5v11M10.5 2.5v11M2.5 5.5h11M2.5 10.5h11"/></svg>`;
      }
      return `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2.5" y="2.5" width="11" height="11" rx="2.5"/><path d="M2.5 6h11"/></svg>`;
    },
    outputGlyph: (name, s = 14) => {
      const path = /airpods|headphone|buds|beats|headset/i.test(name)
        ? 'M5 3a2.2 2.2 0 0 0-2.2 2.2c0 1.6 1.4 2.4 2.2 2.4v5.4M11 3a2.2 2.2 0 0 1 2.2 2.2c0 1.6-1.4 2.4-2.2 2.4v5.4'
        : /display|hdmi|tv|monitor|hisense|lg |dell/i.test(name)
          ? 'M1.8 2.6h12.4v8.4H1.8zM6 13.6h4M8 11v2.6'
          : /macbook|built-in|speakers/i.test(name)
            ? 'M3 3.5h10v7H3zM1.5 12.5h13'
            : 'M2 6h2.5L8 3v10L4.5 10H2zM10.3 6a3 3 0 0 1 0 4';
      return `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${path}"/></svg>`;
    },
    benchGlyph: (shape, s = 11) => {
      if (shape === 'diamond')
        return `<svg width="${s}" height="${s}" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M6 1.5L10.5 6 6 10.5 1.5 6z"/></svg>`;
      if (shape === 'bars')
        return `<svg width="${s}" height="${s}" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M3 2.5v7M6 2.5v7M9 2.5v7"/></svg>`;
      if (shape === 'square')
        return `<svg width="${s}" height="${s}" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5"><rect x="2.2" y="2.2" width="7.6" height="7.6" rx="1.4"/></svg>`;
      if (shape === 'tri')
        return `<svg width="${s}" height="${s}" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"><path d="M6 2L10.4 9.8H1.6L6 2z"/></svg>`;
      if (shape === 'cross')
        return `<svg width="${s}" height="${s}" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M6 2v8M2 6h8"/></svg>`;
      return `<svg width="${s}" height="${s}" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5"><circle cx="6" cy="6" r="3.8"/></svg>`;
    },
    xMark: (s = 14) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8"/></svg>`,
    terminal: (s = 14) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2" y="3" width="12" height="10" rx="2"/><path d="M5 6.5L7.4 8.2 5 9.9M8.8 10h2.4"/></svg>`,
    globe: (s = 14) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><circle cx="8" cy="8" r="5.8"/><ellipse cx="8" cy="8" rx="2.6" ry="5.8"/><path d="M2.4 8h11.2"/></svg>`,
    folder: (s = 14) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linejoin="round" aria-hidden="true"><path d="M2 4.2a1.2 1.2 0 0 1 1.2-1.2h3.1l1.4 1.5h5.1A1.2 1.2 0 0 1 14 5.7v6.1a1.2 1.2 0 0 1-1.2 1.2H3.2A1.2 1.2 0 0 1 2 11.8V4.2z"/></svg>`,
    clockTiny: (s = 9) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><circle cx="6" cy="6" r="4.6"/><path d="M6 3.5V6l1.7 1.1"/></svg>`,
    slash: (s = 12) =>
      `<svg width="${s}" height="${s}" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M2 10L10 2"/></svg>`,
  };

  /* --- Shared Sample Data (from BRIEF.md & PANELS.md) --- */
  const WORKSPACES = [
    {
      id: 1,
      num: '1',
      name: '1 Code',
      short: 'Code',
      occupied: true,
      showingElsewhere: false,
      windows: 3,
      chord: '⌥1',
      layout: 'tiles',
      layoutOverride: false,
      zoneLayoutName: 'Two-Thirds Studio',
      frontApp: { name: 'Ghostty', title: 'nimble — zsh' },
      sceneWindows: [
        { app: 'Ghostty', title: 'nimble — zsh', tone: 1, x: 0, y: 0, w: 56, h: 100, lines: ['cargo test --manifest-path src-tauri/Cargo.toml', 'running 142 tests · all passed in 0.84s', '✓ workspace_bar::themes::edge_anchoring'] },
        { app: 'Zed', title: 'BarFace.tsx — nimble', tone: 2, x: 56, y: 0, w: 44, h: 58, lines: ['export function BarFace({ edge, theme }) {', '  return <BarShell edge={edge} />;', '}'] },
        { app: 'Arc', title: 'localhost:1420 — Docs', tone: 3, x: 56, y: 58, w: 44, h: 42, lines: ['Nimble · Workspace Bar Themes', 'Edge: Top · Bottom · Left · Right'] },
      ],
      tiles: [
        { app: 'Ghostty', initials: 'Gh', tone: 1, x: 0.02, y: 0.04, width: 0.54, height: 0.92 },
        { app: 'Zed', initials: 'Ze', tone: 2, x: 0.58, y: 0.04, width: 0.4, height: 0.52 },
        { app: 'Arc', initials: 'Ar', tone: 3, x: 0.58, y: 0.59, width: 0.4, height: 0.37 },
      ],
    },
    {
      id: 2,
      num: '2',
      name: '2 Writing',
      short: 'Writing',
      occupied: true,
      showingElsewhere: false,
      windows: 2,
      chord: '⌥2',
      layout: 'accordion',
      layoutOverride: true,
      zoneLayoutName: 'Editorial Split',
      frontApp: { name: 'Obsidian', title: 'Bar themes spec.md' },
      sceneWindows: [
        { app: 'Obsidian', title: 'Bar themes spec.md', tone: 4, x: 0, y: 0, w: 62, h: 100, lines: ['# Workspace Bar Themes', 'Every edge, both displays, all seven panels.', 'Target: 9.5 across visual, polish, usability.'] },
        { app: 'Preview', title: 'Typography notes.pdf', tone: 5, x: 62, y: 0, w: 38, h: 100, lines: ['Geist 13 pt tabular figures', 'Geist Mono for keys & captions'] },
      ],
      tiles: [
        { app: 'Obsidian', initials: 'Ob', tone: 4, x: 0.02, y: 0.04, width: 0.6, height: 0.92 },
        { app: 'Preview', initials: 'Pr', tone: 5, x: 0.64, y: 0.04, width: 0.34, height: 0.92 },
      ],
    },
    {
      id: 3,
      num: '3',
      name: '3 Web',
      short: 'Web',
      occupied: true,
      showingElsewhere: false,
      windows: 2,
      chord: '⌥3',
      layout: 'scrolling',
      layoutOverride: false,
      zoneLayoutName: 'Wide Browser',
      frontApp: { name: 'Safari', title: 'kerwincarpede.github.io/nimble' },
      sceneWindows: [
        { app: 'Safari', title: 'Nimble Documentation', tone: 3, x: 0, y: 0, w: 68, h: 100, lines: ['nimble.dev / docs / workspace-bar', 'Configure layouts, themes, and AI usage'] },
        { app: 'Notes', title: 'Release checklist', tone: 6, x: 68, y: 0, w: 32, h: 100, lines: ['[x] Top / Bottom / Left / Right', '[x] Notched & External displays'] },
      ],
      tiles: [
        { app: 'Safari', initials: 'Sa', tone: 3, x: 0.02, y: 0.04, width: 0.66, height: 0.92 },
        { app: 'Notes', initials: 'No', tone: 6, x: 0.7, y: 0.04, width: 0.28, height: 0.92 },
      ],
    },
    {
      id: 4,
      num: '4',
      name: '4 Chat',
      short: 'Chat',
      occupied: true,
      showingElsewhere: true,
      windows: 2,
      chord: '⌥4',
      layout: 'zones',
      layoutOverride: true,
      zoneLayoutName: 'Two-Thirds Studio',
      frontApp: { name: 'Slack', title: '#design-review' },
      sceneWindows: [
        { app: 'Slack', title: '#design-review', tone: 5, x: 0, y: 0, w: 54, h: 100, lines: ['Fable: every edge and panel checked.', 'Kerwin: love the pace warning in AI usage.'] },
        { app: 'Linear', title: 'NMB-412 Bar themes', tone: 1, x: 54, y: 0, w: 46, h: 100, lines: ['In Progress · 4 Complete Themes', 'Monolith · Vellum · HyprGlass · Capsule'] },
      ],
      tiles: [
        { app: 'Slack', initials: 'Sl', tone: 5, x: 0.02, y: 0.04, width: 0.52, height: 0.92 },
        { app: 'Linear', initials: 'Li', tone: 1, x: 0.56, y: 0.04, width: 0.42, height: 0.92 },
      ],
    },
    {
      id: 5,
      num: '5',
      name: '5 Music',
      short: 'Music',
      occupied: false,
      showingElsewhere: false,
      windows: 0,
      chord: '⌥5',
      layout: 'tiles',
      layoutOverride: false,
      zoneLayoutName: 'Two-Thirds Studio',
      frontApp: { name: 'Ghostty', title: 'nimble — zsh' },
      sceneWindows: [],
      tiles: [],
    },
  ];

  const SECONDARY_DISPLAY_WORKSPACES = [
    {
      id: 4,
      num: '4',
      name: '4 Chat',
      windows: 2,
      showing: true,
      chord: '⌥4',
      tiles: [
        { app: 'Slack', initials: 'Sl', tone: 5, x: 0.02, y: 0.04, width: 0.52, height: 0.92 },
        { app: 'Linear', initials: 'Li', tone: 1, x: 0.56, y: 0.04, width: 0.42, height: 0.92 },
      ],
    },
    {
      id: 6,
      num: '6',
      name: '6 Mail',
      windows: 1,
      showing: false,
      chord: '⌥6',
      tiles: [{ app: 'Mail', initials: 'Ma', tone: 2, x: 0.03, y: 0.04, width: 0.94, height: 0.92 }],
    },
    {
      id: 7,
      num: '7',
      name: '7 Ref',
      windows: 0,
      showing: false,
      chord: '⌥7',
      tiles: [],
    },
  ];

  const CPU_DATA = {
    percent: 23,
    loadLevel: 'normal',
    loadLabel: 'Normal load',
    cores: 10,
    performanceCores: 6,
    efficiencyCores: 4,
    samples: [18, 21, 19, 24, 31, 28, 22, 20, 25, 36, 48, 64, 52, 39, 29, 24, 21, 26, 22, 19, 27, 34, 30, 24, 20, 22, 25, 21, 24, 23],
    coreLoads: [42, 68, 31, 24, 19, 15, 18, 12, 9, 7],
    topApps: [
      { rank: 1, name: 'rust-analyzer', initials: 'ra', tone: 1, val: 14.2 },
      { rank: 2, name: 'Ghostty', initials: 'Gh', tone: 2, val: 8.4 },
      { rank: 3, name: 'Arc Helper', initials: 'AH', tone: 3, val: 6.1 },
      { rank: 4, name: 'Zed', initials: 'Ze', tone: 4, val: 4.8 },
      { rank: 5, name: 'WindowServer', initials: 'WS', tone: 5, val: 3.6 },
      { rank: 6, name: 'nimble', initials: 'ni', tone: 1, val: 2.1 },
      { rank: 7, name: 'Obsidian', initials: 'Ob', tone: 4, val: 1.5 },
      { rank: 8, name: 'Slack', initials: 'Sl', tone: 6, val: 1.1 },
      { rank: 9, name: 'coreaudiod', initials: 'ca', tone: 3, val: 0.7 },
      { rank: 10, name: 'Spotlight', initials: 'Sp', tone: 2, val: 0.4 },
    ],
  };

  const MEMORY_DATA = {
    percent: 61,
    usedGb: 9.8,
    totalGb: 16,
    pressure: 'normal',
    pressureLabel: 'Normal pressure',
    swapUsedGb: 1.4,
    swapTotalGb: 4,
    breakdown: [
      { key: 'apps', label: 'Apps', gb: 5.2, pct: 32.5 },
      { key: 'wired', label: 'Wired', gb: 2.1, pct: 13.1 },
      { key: 'compressed', label: 'Compressed', gb: 1.3, pct: 8.1 },
      { key: 'cached', label: 'Cached files', gb: 1.2, pct: 7.5 },
    ],
    samplesGb: [8.6, 8.7, 8.9, 9.0, 9.2, 9.5, 9.8, 10.1, 10.6, 11.4, 11.2, 10.7, 10.3, 10.0, 9.9, 9.7, 9.6, 9.8, 10.1, 10.2, 10.0, 9.9, 9.8, 9.7, 9.7, 9.8, 9.9, 9.8, 9.8, 9.8],
    topApps: [
      { rank: 1, name: 'Arc', initials: 'Ar', tone: 3, val: 2.8 },
      { rank: 2, name: 'rust-analyzer', initials: 'ra', tone: 1, val: 1.9 },
      { rank: 3, name: 'Zed', initials: 'Ze', tone: 2, val: 1.2 },
      { rank: 4, name: 'Ghostty', initials: 'Gh', tone: 1, val: 0.8 },
      { rank: 5, name: 'Obsidian', initials: 'Ob', tone: 4, val: 0.7 },
      { rank: 6, name: 'Slack', initials: 'Sl', tone: 5, val: 0.6 },
      { rank: 7, name: 'Docker', initials: 'Do', tone: 3, val: 0.5 },
      { rank: 8, name: 'WindowServer', initials: 'WS', tone: 6, val: 0.4 },
      { rank: 9, name: 'nimble', initials: 'ni', tone: 1, val: 0.2 },
      { rank: 10, name: 'Linear', initials: 'Li', tone: 2, val: 0.2 },
    ],
  };

  const BATTERY_DATA = {
    percent: 84,
    subtitle: 'Power adapter',
    chip: 'Charging',
    power: 'charging',
    statusLine: 'Charging · about 1 h 20 min until full',
    history: [
      { pct: 96, state: 'battery' }, { pct: 91, state: 'battery' }, { pct: 85, state: 'battery' },
      { pct: 79, state: 'battery' }, { pct: 74, state: 'battery' }, { pct: 68, state: 'battery' },
      { pct: 61, state: 'battery' }, { pct: 55, state: 'battery' }, { pct: 48, state: 'battery' },
      { pct: 41, state: 'battery' }, { pct: 33, state: 'battery' }, { pct: 26, state: 'battery' },
      { pct: 18, state: 'low' },     { pct: 14, state: 'low' },     { pct: 0,  state: 'empty' },
      { pct: 22, state: 'charging' },{ pct: 31, state: 'charging' },{ pct: 40, state: 'charging' },
      { pct: 49, state: 'charging' },{ pct: 57, state: 'charging' },{ pct: 64, state: 'charging' },
      { pct: 71, state: 'charging' },{ pct: 78, state: 'charging' },{ pct: 84, state: 'charging' },
    ],
    health: [
      { name: 'Maximum capacity', value: '94%', bar: 94 },
      { name: 'Cycle count', value: '142' },
      { name: 'Condition', value: 'Normal', condition: 'normal' },
      { name: 'Temperature', value: '31 °C' },
    ],
    awake: {
      active: true,
      duration: '1 h 25 min',
      stopChord: '⌥⇧A',
    },
  };

  const SOUND_DATA = {
    volume: 40,
    muted: false,
    currentId: 1,
    outputs: [
      { id: 1, name: 'AirPods Pro', kind: 'headphones' },
      { id: 2, name: 'Studio Display Speakers', kind: 'display' },
      { id: 3, name: 'MacBook Pro Speakers', kind: 'laptop' },
      { id: 4, name: 'CalDigit TS4 Audio', kind: 'generic' },
    ],
  };

  /* Exact AI sample data from BRIEF.md */
  const AI_DATA = {
    checkedAgeMin: 2,
    checkedLabel: 'Checked 2 min ago',
    lowestPercent: 58,
    lowestProvider: 'claude',
    lowestProviderName: 'Claude',
    lowestLimit: 'Session 5 h',
    lowestReset: '2 h 10 min',
    accounts: [
      {
        id: 'claude-personal',
        provider: 'claude',
        name: 'Claude · Personal',
        plan: 'Max 5x',
        status: 'ok',
        ageMinutes: 2,
        checkedText: 'Checked 2 min ago',
        limits: [
          {
            name: 'Session',
            window: '5 h',
            remaining: 58,
            pace: 70,
            behind: 12,
            runsOutAt: '16:40',
            resetsIn: '2 h 10 min',
            tone: 'warn',
          },
          {
            name: 'Weekly',
            window: null,
            remaining: 72,
            pace: 64,
            behind: 0,
            resetsIn: '3 d 4 h',
            tone: 'ok',
          },
          {
            name: 'Weekly · Sonnet',
            window: null,
            remaining: 90,
            pace: 64,
            behind: 0,
            resetsIn: '3 d 4 h',
            tone: 'ok',
          },
        ],
      },
      {
        id: 'codex-work',
        provider: 'codex',
        name: 'Codex · Work',
        plan: 'Plus',
        status: 'ok',
        ageMinutes: 2,
        checkedText: 'Checked 2 min ago',
        resets: 2,
        limits: [
          {
            name: 'Session',
            window: '5 h',
            remaining: 100,
            pace: 96,
            behind: 0,
            resetsIn: '4 h 48 min',
            tone: 'ok',
          },
          {
            name: 'Weekly',
            window: null,
            remaining: 81,
            pace: 74,
            behind: 0,
            resetsIn: '5 d 2 h',
            tone: 'ok',
          },
        ],
      },
      {
        id: 'copilot-personal',
        provider: 'copilot',
        name: 'Copilot · Personal',
        plan: 'Individual Pro',
        status: 'ok',
        ageMinutes: 2,
        checkedText: 'Checked 2 min ago',
        limits: [
          {
            name: 'Premium interactions',
            window: null,
            remaining: 94,
            pace: 56,
            behind: 0,
            resetsIn: '17 d',
            tone: 'ok',
          },
          {
            name: 'Completions · Unlimited',
            window: null,
            remaining: 100,
            pace: null,
            behind: 0,
            resetsIn: '—',
            unlimited: true,
            tone: 'ok',
          },
        ],
      },
      {
        id: 'antigravity-personal',
        provider: 'antigravity',
        name: 'Antigravity · Personal',
        plan: 'Pro',
        status: 'stale',
        ageMinutes: 22,
        checkedText: 'Checked 22 min ago',
        limits: [
          {
            group: 'Gemini models',
            name: 'Gemini 3 Pro',
            window: null,
            remaining: 90,
            pace: 68,
            behind: 0,
            resetsIn: '3 h 12 min',
            tone: 'ok',
          },
          {
            group: 'Claude models',
            name: 'Claude Sonnet',
            window: null,
            remaining: 76,
            pace: 68,
            behind: 0,
            resetsIn: '3 h 12 min',
            tone: 'ok',
          },
        ],
      },
    ],
  };

  /* --- Procedural Wallpaper SVG Artwork (crisp at 5K, unique IDs per instance, zero external files) --- */
  let _wpUid = 0;
  function wallpaperSvg(wpId) {
    const u = ++_wpUid;
    switch (wpId) {
      /* 1. Monolith — Obsidian Monolith (Dark) */
      case 'monolith-obsidian':
        return `<svg class="wp-art" viewBox="0 0 1512 982" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
          <defs>
            <linearGradient id="mo-bg-${u}" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stop-color="#06070a"/>
              <stop offset="50%" stop-color="#11151e"/>
              <stop offset="100%" stop-color="#080a0f"/>
            </linearGradient>
            <linearGradient id="mo-slab1-${u}" x1="0" y1="0" x2="0.85" y2="1">
              <stop offset="0%" stop-color="#2a303f" stop-opacity="0.78"/>
              <stop offset="100%" stop-color="#090b10" stop-opacity="0.96"/>
            </linearGradient>
            <linearGradient id="mo-slab2-${u}" x1="1" y1="0" x2="0.2" y2="1">
              <stop offset="0%" stop-color="#3a4154" stop-opacity="0.58"/>
              <stop offset="100%" stop-color="#0b0d13" stop-opacity="0.94"/>
            </linearGradient>
            <radialGradient id="mo-shaft-${u}" cx="50%" cy="4%" r="66%">
              <stop offset="0%" stop-color="#e2e8f6" stop-opacity="0.18"/>
              <stop offset="46%" stop-color="#8b96b0" stop-opacity="0.07"/>
              <stop offset="100%" stop-color="#000000" stop-opacity="0"/>
            </radialGradient>
            <filter id="mo-grain-${u}" x="0" y="0" width="100%" height="100%">
              <feTurbulence type="fractalNoise" baseFrequency="0.8" numOctaves="2" stitchTiles="stitch"/>
              <feColorMatrix type="saturate" values="0"/>
            </filter>
          </defs>
          <rect width="1512" height="982" fill="url(#mo-bg-${u})"/>
          <rect width="1512" height="982" fill="url(#mo-shaft-${u})"/>
          <polygon points="0,982 320,140 660,140 440,982" fill="url(#mo-slab1-${u})"/>
          <polygon points="560,982 810,105 1185,105 980,982" fill="url(#mo-slab2-${u})"/>
          <polygon points="1080,982 1280,205 1512,205 1512,982" fill="url(#mo-slab1-${u})" opacity="0.78"/>
          <line x1="320" y1="140" x2="0" y2="982" stroke="#eef2fb" stroke-opacity="0.18" stroke-width="1.3"/>
          <line x1="810" y1="105" x2="560" y2="982" stroke="#eef2fb" stroke-opacity="0.22" stroke-width="1.3"/>
          <line x1="1280" y1="205" x2="1080" y2="982" stroke="#eef2fb" stroke-opacity="0.15" stroke-width="1.1"/>
          <rect width="1512" height="982" filter="url(#mo-grain-${u})" opacity="0.028"/>
        </svg>`;

      /* 2. Monolith — Limestone Gallery (Light) — with cast slab shadows & 3% stone grain */
      case 'monolith-limestone':
        return `<svg class="wp-art" viewBox="0 0 1512 982" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
          <defs>
            <linearGradient id="ml-bg-${u}" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stop-color="#eceff4"/>
              <stop offset="52%" stop-color="#dce1eb"/>
              <stop offset="100%" stop-color="#cad1df"/>
            </linearGradient>
            <linearGradient id="ml-p1-${u}" x1="0" y1="0" x2="0.9" y2="1">
              <stop offset="0%" stop-color="#ffffff" stop-opacity="0.94"/>
              <stop offset="68%" stop-color="#e4e8f1" stop-opacity="0.82"/>
              <stop offset="100%" stop-color="#c3cbd9" stop-opacity="0.7"/>
            </linearGradient>
            <linearGradient id="ml-p2-${u}" x1="0.1" y1="0" x2="0.85" y2="1">
              <stop offset="0%" stop-color="#fafbfd" stop-opacity="0.92"/>
              <stop offset="65%" stop-color="#d8dee9" stop-opacity="0.78"/>
              <stop offset="100%" stop-color="#b5bfcf" stop-opacity="0.65"/>
            </linearGradient>
            <radialGradient id="ml-sun-${u}" cx="22%" cy="10%" r="60%">
              <stop offset="0%" stop-color="#ffffff" stop-opacity="0.82"/>
              <stop offset="100%" stop-color="#eceff4" stop-opacity="0"/>
            </radialGradient>
            <filter id="ml-sh-${u}" x="-15%" y="-15%" width="140%" height="140%">
              <feGaussianBlur stdDeviation="24"/>
            </filter>
            <filter id="ml-grain-${u}" x="0" y="0" width="100%" height="100%">
              <feTurbulence type="fractalNoise" baseFrequency="0.85" numOctaves="2" stitchTiles="stitch"/>
              <feColorMatrix type="saturate" values="0"/>
            </filter>
          </defs>
          <rect width="1512" height="982" fill="url(#ml-bg-${u})"/>
          <rect width="1512" height="982" fill="url(#ml-sun-${u})"/>
          <polygon points="44,982 324,148 666,148 464,982" fill="#182032" fill-opacity="0.08" filter="url(#ml-sh-${u})"/>
          <polygon points="0,982 280,120 622,120 420,982" fill="url(#ml-p1-${u})"/>
          <polygon points="602,982 864,108 1254,108 1054,982" fill="#182032" fill-opacity="0.085" filter="url(#ml-sh-${u})"/>
          <polygon points="560,982 820,80 1212,80 1012,982" fill="url(#ml-p2-${u})"/>
          <polygon points="1126,982 1354,226 1536,226 1536,982" fill="#182032" fill-opacity="0.07" filter="url(#ml-sh-${u})"/>
          <polygon points="1090,982 1320,200 1512,200 1512,982" fill="url(#ml-p1-${u})" opacity="0.88"/>
          <line x1="280" y1="120" x2="0" y2="982" stroke="#ffffff" stroke-opacity="0.95" stroke-width="1.6"/>
          <line x1="622" y1="120" x2="420" y2="982" stroke="#182032" stroke-opacity="0.09" stroke-width="1.2"/>
          <line x1="820" y1="80" x2="560" y2="982" stroke="#ffffff" stroke-opacity="0.95" stroke-width="1.6"/>
          <line x1="1212" y1="80" x2="1012" y2="982" stroke="#182032" stroke-opacity="0.1" stroke-width="1.2"/>
          <line x1="1320" y1="200" x2="1090" y2="982" stroke="#ffffff" stroke-opacity="0.88" stroke-width="1.4"/>
          <rect width="1512" height="982" filter="url(#ml-grain-${u})" opacity="0.032"/>
        </svg>`;

      /* 3. Vellum — Graphite Linen (Dark) */
      case 'vellum-graphite':
        return `<svg class="wp-art" viewBox="0 0 1512 982" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
          <defs>
            <linearGradient id="vg-bg-${u}" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stop-color="#0c0f17"/>
              <stop offset="50%" stop-color="#171d2c"/>
              <stop offset="100%" stop-color="#0f121c"/>
            </linearGradient>
            <radialGradient id="vg-g1-${u}" cx="24%" cy="24%" r="54%">
              <stop offset="0%" stop-color="#53628b" stop-opacity="0.38"/>
              <stop offset="100%" stop-color="#121622" stop-opacity="0"/>
            </radialGradient>
            <radialGradient id="vg-g2-${u}" cx="78%" cy="76%" r="56%">
              <stop offset="0%" stop-color="#707a9c" stop-opacity="0.28"/>
              <stop offset="100%" stop-color="#0d1018" stop-opacity="0"/>
            </radialGradient>
            <linearGradient id="vg-fold1-${u}" x1="0" y1="0" x2="1" y2="0.65">
              <stop offset="0%" stop-color="#ffffff" stop-opacity="0.11"/>
              <stop offset="100%" stop-color="#ffffff" stop-opacity="0.015"/>
            </linearGradient>
            <filter id="vg-grain-${u}" x="0" y="0" width="100%" height="100%">
              <feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="2" stitchTiles="stitch"/>
              <feColorMatrix type="saturate" values="0"/>
            </filter>
          </defs>
          <rect width="1512" height="982" fill="url(#vg-bg-${u})"/>
          <rect width="1512" height="982" fill="url(#vg-g1-${u})"/>
          <rect width="1512" height="982" fill="url(#vg-g2-${u})"/>
          <path d="M-40,260 C380,100 790,340 1220,76 C1370,-12 1470,12 1560,-20 L1560,1020 L-40,1020 Z" fill="url(#vg-fold1-${u})" opacity="0.45"/>
          <path d="M-40,470 C410,280 820,560 1240,240 C1380,136 1470,160 1560,120 L1560,1020 L-40,1020 Z" fill="url(#vg-fold1-${u})" opacity="0.72"/>
          <path d="M-40,740 C360,500 680,835 1120,520 C1310,386 1440,420 1560,350 L1560,1020 L-40,1020 Z" fill="url(#vg-fold1-${u})"/>
          <path d="M-40,470 C410,280 820,560 1240,240 C1380,136 1470,160 1560,120" fill="none" stroke="#e4e9f7" stroke-opacity="0.14" stroke-width="1.1"/>
          <path d="M-40,740 C360,500 680,835 1120,520 C1310,386 1440,420 1560,350" fill="none" stroke="#e4e9f7" stroke-opacity="0.2" stroke-width="1.3"/>
          <rect width="1512" height="982" filter="url(#vg-grain-${u})" opacity="0.03"/>
        </svg>`;

      /* 4. Vellum — Cotton Rag (Light) — 3 layered paper folds, cast shadows & 3% paper grain */
      case 'vellum-cotton':
        return `<svg class="wp-art" viewBox="0 0 1512 982" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
          <defs>
            <linearGradient id="vc-bg-${u}" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stop-color="#f5f2eb"/>
              <stop offset="50%" stop-color="#e8ecf5"/>
              <stop offset="100%" stop-color="#d5deed"/>
            </linearGradient>
            <radialGradient id="vc-warm-${u}" cx="18%" cy="16%" r="54%">
              <stop offset="0%" stop-color="#fff9ee" stop-opacity="0.95"/>
              <stop offset="100%" stop-color="#f5f2eb" stop-opacity="0"/>
            </radialGradient>
            <radialGradient id="vc-cool-${u}" cx="82%" cy="78%" r="58%">
              <stop offset="0%" stop-color="#b9cae8" stop-opacity="0.58"/>
              <stop offset="100%" stop-color="#e8ecf5" stop-opacity="0"/>
            </radialGradient>
            <linearGradient id="vc-sheet1-${u}" x1="0" y1="0" x2="0.8" y2="1">
              <stop offset="0%" stop-color="#ffffff" stop-opacity="0.86"/>
              <stop offset="100%" stop-color="#d6dfee" stop-opacity="0.52"/>
            </linearGradient>
            <linearGradient id="vc-sheet2-${u}" x1="0.1" y1="0" x2="0.9" y2="1">
              <stop offset="0%" stop-color="#fcfaf5" stop-opacity="0.88"/>
              <stop offset="100%" stop-color="#cad5e8" stop-opacity="0.58"/>
            </linearGradient>
            <filter id="vc-sh-${u}" x="-10%" y="-10%" width="120%" height="130%">
              <feGaussianBlur stdDeviation="16"/>
            </filter>
            <filter id="vc-grain-${u}" x="0" y="0" width="100%" height="100%">
              <feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="3" stitchTiles="stitch"/>
              <feColorMatrix type="saturate" values="0"/>
            </filter>
          </defs>
          <rect width="1512" height="982" fill="url(#vc-bg-${u})"/>
          <rect width="1512" height="982" fill="url(#vc-warm-${u})"/>
          <rect width="1512" height="982" fill="url(#vc-cool-${u})"/>
          <path d="M-40,248 C390,94 780,350 1230,90 C1380,4 1470,32 1560,0 L1560,1020 L-40,1020 Z" fill="#8b9ab8" fill-opacity="0.14" filter="url(#vc-sh-${u})"/>
          <path d="M-40,230 C390,76 780,332 1230,72 C1380,-14 1470,14 1560,-18 L1560,1020 L-40,1020 Z" fill="url(#vc-sheet1-${u})"/>
          <path d="M-40,486 C420,280 830,570 1260,248 C1395,148 1475,176 1560,136 L1560,1020 L-40,1020 Z" fill="#8494b5" fill-opacity="0.16" filter="url(#vc-sh-${u})"/>
          <path d="M-40,468 C420,262 830,552 1260,230 C1395,130 1475,158 1560,118 L1560,1020 L-40,1020 Z" fill="url(#vc-sheet2-${u})"/>
          <path d="M-40,746 C340,518 710,836 1160,524 C1340,398 1440,432 1560,352 L1560,1020 L-40,1020 Z" fill="#7d8eb0" fill-opacity="0.18" filter="url(#vc-sh-${u})"/>
          <path d="M-40,728 C340,500 710,818 1160,506 C1340,380 1440,414 1560,334 L1560,1020 L-40,1020 Z" fill="url(#vc-sheet1-${u})"/>
          <path d="M-40,230 C390,76 780,332 1230,72 C1380,-14 1470,14 1560,-18" fill="none" stroke="#ffffff" stroke-opacity="0.92" stroke-width="1.5"/>
          <path d="M-40,468 C420,262 830,552 1260,230 C1395,130 1475,158 1560,118" fill="none" stroke="#ffffff" stroke-opacity="0.96" stroke-width="1.6"/>
          <path d="M-40,728 C340,500 710,818 1160,506 C1340,380 1440,414 1560,334" fill="none" stroke="#ffffff" stroke-opacity="0.96" stroke-width="1.8"/>
          <rect width="1512" height="982" filter="url(#vc-grain-${u})" opacity="0.032"/>
        </svg>`;

      /* 5. HyprGlass Aurora — Boreal Refraction (Dark) — dual crossing aurora ribbons + star grain */
      case 'aurora-boreal':
        return `<svg class="wp-art" viewBox="0 0 1512 982" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
          <defs>
            <linearGradient id="ab-bg-${u}" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stop-color="#050712"/>
              <stop offset="50%" stop-color="#0a0f22"/>
              <stop offset="100%" stop-color="#060916"/>
            </linearGradient>
            <radialGradient id="ab-r1-${u}" cx="22%" cy="16%" r="54%">
              <stop offset="0%" stop-color="#8297ff" stop-opacity="0.48"/>
              <stop offset="55%" stop-color="#4e5ce0" stop-opacity="0.16"/>
              <stop offset="100%" stop-color="#050712" stop-opacity="0"/>
            </radialGradient>
            <radialGradient id="ab-r2-${u}" cx="78%" cy="26%" r="50%">
              <stop offset="0%" stop-color="#58d1dc" stop-opacity="0.4"/>
              <stop offset="55%" stop-color="#22859c" stop-opacity="0.15"/>
              <stop offset="100%" stop-color="#050712" stop-opacity="0"/>
            </radialGradient>
            <radialGradient id="ab-r3-${u}" cx="54%" cy="86%" r="52%">
              <stop offset="0%" stop-color="#7c5cff" stop-opacity="0.34"/>
              <stop offset="100%" stop-color="#050712" stop-opacity="0"/>
            </radialGradient>
            <linearGradient id="ab-ribbon-${u}" x1="0" y1="0" x2="1" y2="0.4">
              <stop offset="0%" stop-color="#8297ff" stop-opacity="0.46"/>
              <stop offset="48%" stop-color="#58d1dc" stop-opacity="0.38"/>
              <stop offset="100%" stop-color="#9e7bff" stop-opacity="0.3"/>
            </linearGradient>
            <linearGradient id="ab-ribbon2-${u}" x1="1" y1="0" x2="0" y2="0.8">
              <stop offset="0%" stop-color="#58d1dc" stop-opacity="0.34"/>
              <stop offset="50%" stop-color="#a875ff" stop-opacity="0.32"/>
              <stop offset="100%" stop-color="#5cd6a0" stop-opacity="0.2"/>
            </linearGradient>
            <filter id="ab-grain-${u}" x="0" y="0" width="100%" height="100%">
              <feTurbulence type="fractalNoise" baseFrequency="0.92" numOctaves="2" stitchTiles="stitch"/>
              <feColorMatrix type="saturate" values="0"/>
            </filter>
          </defs>
          <rect width="1512" height="982" fill="url(#ab-bg-${u})"/>
          <rect width="1512" height="982" fill="url(#ab-r1-${u})"/>
          <rect width="1512" height="982" fill="url(#ab-r2-${u})"/>
          <rect width="1512" height="982" fill="url(#ab-r3-${u})"/>
          <path d="M-80,220 C310,490 660,130 1070,450 C1280,610 1420,460 1590,560 L1590,650 C1400,560 1250,690 1040,540 C640,240 290,580 -80,320 Z" fill="url(#ab-ribbon2-${u})" opacity="0.62"/>
          <path d="M-80,220 C310,490 660,130 1070,450 C1280,610 1420,460 1590,560" fill="none" stroke="#c0a4ff" stroke-opacity="0.36" stroke-width="1.2"/>
          <path d="M-80,540 C260,260 540,680 960,320 C1190,120 1370,220 1590,110 L1590,340 C1350,430 1160,340 930,520 C520,840 240,460 -80,740 Z" fill="url(#ab-ribbon-${u})" opacity="0.62"/>
          <path d="M-80,540 C260,260 540,680 960,320 C1190,120 1370,220 1590,110" fill="none" stroke="#a6b8ff" stroke-opacity="0.48" stroke-width="1.6"/>
          <path d="M-80,650 C290,370 590,770 1010,410 C1230,220 1390,310 1590,210" fill="none" stroke="#6ce2ec" stroke-opacity="0.34" stroke-width="1.2"/>
          <g fill="#e8eeff" opacity="0.45">
            <circle cx="142" cy="118" r="1.1"/><circle cx="388" cy="84" r="0.9"/><circle cx="614" cy="146" r="1.2"/>
            <circle cx="940" cy="96" r="1"/><circle cx="1220" cy="162" r="1.3"/><circle cx="1390" cy="78" r="0.9"/>
            <circle cx="246" cy="760" r="1"/><circle cx="848" cy="812" r="1.1"/><circle cx="1312" cy="728" r="1"/>
          </g>
          <rect width="1512" height="982" filter="url(#ab-grain-${u})" opacity="0.026"/>
        </svg>`;

      /* 6. HyprGlass Aurora — Glacier Prism (Light) */
      case 'aurora-glacier':
        return `<svg class="wp-art" viewBox="0 0 1512 982" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
          <defs>
            <linearGradient id="ag-bg-${u}" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stop-color="#ebf0ff"/>
              <stop offset="50%" stop-color="#dff2f7"/>
              <stop offset="100%" stop-color="#e7eafb"/>
            </linearGradient>
            <radialGradient id="ag-r1-${u}" cx="20%" cy="22%" r="52%">
              <stop offset="0%" stop-color="#8da1ff" stop-opacity="0.42"/>
              <stop offset="100%" stop-color="#ebf0ff" stop-opacity="0"/>
            </radialGradient>
            <radialGradient id="ag-r2-${u}" cx="80%" cy="24%" r="50%">
              <stop offset="0%" stop-color="#58d1dc" stop-opacity="0.38"/>
              <stop offset="100%" stop-color="#dff2f7" stop-opacity="0"/>
            </radialGradient>
            <radialGradient id="ag-r3-${u}" cx="52%" cy="86%" r="48%">
              <stop offset="0%" stop-color="#f5c98e" stop-opacity="0.32"/>
              <stop offset="100%" stop-color="#e7eafb" stop-opacity="0"/>
            </radialGradient>
            <linearGradient id="ag-ribbon-${u}" x1="0" y1="0" x2="1" y2="0.4">
              <stop offset="0%" stop-color="#5c72ed" stop-opacity="0.26"/>
              <stop offset="50%" stop-color="#0e9aa7" stop-opacity="0.24"/>
              <stop offset="100%" stop-color="#7c68f2" stop-opacity="0.2"/>
            </linearGradient>
            <linearGradient id="ag-ribbon2-${u}" x1="1" y1="0" x2="0" y2="0.8">
              <stop offset="0%" stop-color="#0e9aa7" stop-opacity="0.18"/>
              <stop offset="50%" stop-color="#6c5ce7" stop-opacity="0.16"/>
              <stop offset="100%" stop-color="#5cd6a0" stop-opacity="0.14"/>
            </linearGradient>
          </defs>
          <rect width="1512" height="982" fill="url(#ag-bg-${u})"/>
          <rect width="1512" height="982" fill="url(#ag-r1-${u})"/>
          <rect width="1512" height="982" fill="url(#ag-r2-${u})"/>
          <rect width="1512" height="982" fill="url(#ag-r3-${u})"/>
          <path d="M-80,230 C310,490 660,150 1070,450 C1280,610 1420,460 1590,560 L1590,640 C1400,550 1250,680 1040,530 C640,250 290,570 -80,310 Z" fill="url(#ag-ribbon2-${u})"/>
          <path d="M-80,540 C260,260 540,680 960,320 C1190,120 1370,220 1590,110 L1590,340 C1350,430 1160,340 930,520 C520,840 240,460 -80,740 Z" fill="url(#ag-ribbon-${u})"/>
          <path d="M-80,540 C260,260 540,680 960,320 C1190,120 1370,220 1590,110" fill="none" stroke="#ffffff" stroke-opacity="0.92" stroke-width="1.8"/>
          <path d="M-80,230 C310,490 660,150 1070,450 C1280,610 1420,460 1590,560" fill="none" stroke="#ffffff" stroke-opacity="0.72" stroke-width="1.3"/>
        </svg>`;

      /* 7. Dynamic Capsule — Velvet Eclipse (Dark) — off-centre eclipse (72% x, 38% y) + top-pill corona */
      case 'capsule-eclipse':
        return `<svg class="wp-art" viewBox="0 0 1512 982" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
          <defs>
            <linearGradient id="ce-bg-${u}" x1="0.5" y1="0" x2="0.5" y2="1">
              <stop offset="0%" stop-color="#05060f"/>
              <stop offset="48%" stop-color="#0d1125"/>
              <stop offset="100%" stop-color="#070915"/>
            </linearGradient>
            <radialGradient id="ce-topbloom-${u}" cx="50%" cy="2%" r="48%">
              <stop offset="0%" stop-color="#8297ff" stop-opacity="0.34"/>
              <stop offset="52%" stop-color="#4c60e6" stop-opacity="0.1"/>
              <stop offset="100%" stop-color="#05060f" stop-opacity="0"/>
            </radialGradient>
            <radialGradient id="ce-corona-${u}" cx="72%" cy="38%" r="44%">
              <stop offset="0%" stop-color="#9aa9ff" stop-opacity="0.54"/>
              <stop offset="42%" stop-color="#5368eb" stop-opacity="0.22"/>
              <stop offset="100%" stop-color="#05060f" stop-opacity="0"/>
            </radialGradient>
            <radialGradient id="ce-core-${u}" cx="50%" cy="50%" r="50%">
              <stop offset="0%" stop-color="#060710"/>
              <stop offset="85%" stop-color="#0b0e20"/>
              <stop offset="100%" stop-color="#8b9eff" stop-opacity="0.72"/>
            </radialGradient>
          </defs>
          <rect width="1512" height="982" fill="url(#ce-bg-${u})"/>
          <rect width="1512" height="982" fill="url(#ce-topbloom-${u})"/>
          <rect width="1512" height="982" fill="url(#ce-corona-${u})"/>
          <circle cx="756" cy="40" r="340" fill="none" stroke="#8297ff" stroke-opacity="0.18" stroke-width="1"/>
          <circle cx="1088" cy="373" r="460" fill="none" stroke="#8297ff" stroke-opacity="0.13" stroke-width="1"/>
          <circle cx="1088" cy="373" r="320" fill="none" stroke="#a6b6ff" stroke-opacity="0.24" stroke-width="1.2"/>
          <circle cx="1088" cy="373" r="208" fill="url(#ce-core-${u})" stroke="#a6b6ff" stroke-opacity="0.58" stroke-width="1.6"/>
          <path d="M180,373 A908,320 0 0,1 1600,373" fill="none" stroke="#8297ff" stroke-opacity="0.2" stroke-width="1"/>
        </svg>`;

      /* 8. Dynamic Capsule — Porcelain Halo (Light) — off-centre halo (72% x, 38% y) + upper pill corona */
      case 'capsule-halo':
      default:
        return `<svg class="wp-art" viewBox="0 0 1512 982" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
          <defs>
            <linearGradient id="ch-bg-${u}" x1="0.5" y1="0" x2="0.5" y2="1">
              <stop offset="0%" stop-color="#f0f3fc"/>
              <stop offset="52%" stop-color="#e4e9fa"/>
              <stop offset="100%" stop-color="#ebeff8"/>
            </linearGradient>
            <radialGradient id="ch-topbloom-${u}" cx="50%" cy="2%" r="48%">
              <stop offset="0%" stop-color="#697ef2" stop-opacity="0.28"/>
              <stop offset="55%" stop-color="#9aa9ff" stop-opacity="0.09"/>
              <stop offset="100%" stop-color="#f0f3fc" stop-opacity="0"/>
            </radialGradient>
            <radialGradient id="ch-corona-${u}" cx="72%" cy="38%" r="46%">
              <stop offset="0%" stop-color="#6378f0" stop-opacity="0.38"/>
              <stop offset="48%" stop-color="#9aa9ff" stop-opacity="0.17"/>
              <stop offset="100%" stop-color="#f0f3fc" stop-opacity="0"/>
            </radialGradient>
            <radialGradient id="ch-disc-${u}" cx="50%" cy="50%" r="50%">
              <stop offset="0%" stop-color="#ffffff" stop-opacity="0.95"/>
              <stop offset="80%" stop-color="#edf1fc" stop-opacity="0.9"/>
              <stop offset="100%" stop-color="#5d73eb" stop-opacity="0.4"/>
            </radialGradient>
          </defs>
          <rect width="1512" height="982" fill="url(#ch-bg-${u})"/>
          <rect width="1512" height="982" fill="url(#ch-topbloom-${u})"/>
          <rect width="1512" height="982" fill="url(#ch-corona-${u})"/>
          <circle cx="756" cy="40" r="340" fill="none" stroke="#485fdf" stroke-opacity="0.14" stroke-width="1"/>
          <circle cx="1088" cy="373" r="460" fill="none" stroke="#485fdf" stroke-opacity="0.11" stroke-width="1"/>
          <circle cx="1088" cy="373" r="320" fill="none" stroke="#485fdf" stroke-opacity="0.22" stroke-width="1.2"/>
          <circle cx="1088" cy="373" r="208" fill="url(#ch-disc-${u})" stroke="#ffffff" stroke-opacity="0.96" stroke-width="1.9"/>
          <path d="M180,373 A908,320 0 0,1 1600,373" fill="none" stroke="#485fdf" stroke-opacity="0.15" stroke-width="1"/>
        </svg>`;
    }
  }

  /* --- Four Complete Themes --- */
  const THEMES = [
    {
      id: 'gemini-monolith',
      shortId: 'monolith',
      name: 'Monolith',
      layout: 'Nimble',
      style: 'Minimal',
      pitch: 'Obsidian notch architecture with smoked-glass wings, solid inverted ink selection, and strictly signal-only colour.',
      audience: 'For people who want the MacBook notch absorbed into one quiet instrument and monochrome panels that never compete with code.',
      notchNonTopPolicy: 'Notch tab at top centre',
      notchNonTopReason:
        'When Monolith moves to Bottom, Left, or Right on a notched MacBook, a compact matte-black Notch Tab stays wrapped around the camera to hold Workspaces, Bench progress, and layout notices—turning dead bezel space into always-visible context while freeing the full edge for readings.',
      wallpapers: [
        {
          id: 'monolith-obsidian',
          name: 'Obsidian Monolith',
          polarity: 'dark',
          desc: 'Raking silver-grey architectural light planes over deep slate obsidian (#07080b → #272c38).',
          recipe: 'SVG 5K (5120×2880): diagonal linear gradient #07080b→#11141b→#090b0f, top radial light shaft #dbe2f2 16%, three slanted architectural slab polygons with 1.2 px #eef2fb 14% leading edges.',
        },
        {
          id: 'monolith-limestone',
          name: 'Limestone Gallery',
          polarity: 'light',
          desc: 'Sculpted limestone planes (#eceff4 → #cad1df) with cast gallery shadows and 3% architectural stone grain.',
          recipe: 'SVG 5K (5120×2880): diagonal alabaster gradient #eceff4→#cad1df, three stepped limestone polygons with blurred #182032 8% cast shadows, crisp 1.6 px white bevel seams and 3% feTurbulence stone grain.',
        },
      ],
      spec: {
        barEdges: [
          { edge: 'Top (MacBook)', thickness: '38 px sleeve / 30 px wings', margin: '0 px top sleeve · 4 px top / 10 px side wings', radius: '0 0 12 px sleeve · 9 px wings', material: '#000000→#06070a sleeve; smoked/pearl glass blur(28px) saturate(1.35); compact front app (max 160 px)' },
          { edge: 'Top (External)', thickness: '34 px tab / 30 px wings', margin: '0 px top tab · 4 px / 10 px wings', radius: '0 0 11 px tab · 9 px wings', material: 'Capsule glass on tab & wings (no fake black slab); narrow compaction below 1280 pt' },
          { edge: 'Bottom', thickness: '34 px tab / 30 px wings', margin: '0 px bottom tab · 4 px / 10 px wings', radius: '11 px 11 px 0 0 tab · 9 px wings', material: 'Capsule glass; panels open upward; MacBook Notch Tab opens Overview downward clear of camera' },
          { edge: 'Left / Right', thickness: '48 px column', margin: '8 px from edge · 10 px vertical', radius: '10 px stacked capsules', material: 'Stacked glass capsules; panels open sideways 6 px from edge top-aligned; By provider shows 4-mark microbars' },
        ],
        panels: {
          surface: 'Architectural monolith slab with 3 px matte-black top collar continuing the sleeve; Dark rgba(20,22,27,.90)→rgba(14,16,20,.96) · Light rgba(255,255,255,.95)→rgba(244,246,251,.92)',
          radiusBlur: '10 px radius · blur(28px) saturate(1.35) · 3 px top obsidian band + 1 px edge + inverted solid ink selection',
          type: 'Geist 13 pt tabular figures · Geist Mono 10–11 pt caps, keys & captions',
          chartsMeters: 'Strictly signal-only monochrome: crisp linear ink stroke, stepped neutral slate memory segments (100/62/40/24% ink), amber strictly for warnings',
          tones: 'ok #5cd6a0/#15804f · warn #f0b470/#9c5412 · bad #ec7a80/#b8283e · awake signal #f0b470',
          paceMarker: '2 px crisp high-contrast vertical needle with inline amber burn-rate callout when behind pace',
        },
        motion: 'Drop & glide (`nimble`): 220 ms cubic-bezier(0.22, 1, 0.36, 1) solid pill glide; 180 ms panel grow from trigger; instant under prefers-reduced-motion. Narrow threshold: < 1280 pt (1440 pt external keeps full labels).',
        missingFields: 'sleeveEdgeRadius, nonNotchTabMaterial, notchTabOnSideEdges, panelTopCollarPx, panelBlurSaturate, narrowThresholdPt, wallpaperPairId',
      },
    },
    {
      id: 'gemini-vellum',
      shortId: 'vellum',
      name: 'Vellum',
      layout: 'Card',
      style: 'Minimal',
      pitch: 'A single floating frosted vellum sheet inset 8 px from the edge, marked by a razor-thin glass hairline ring.',
      audience: 'For minimalists who love floating translucent cards, calm neutral typography, and tactile quiet precision.',
      notchNonTopPolicy: 'Leave notch strip to system menu bar',
      notchNonTopReason:
        'Vellum is a self-contained floating sheet inset 8 px from its edge—never attached to a display bezel. On Bottom, Left, or Right it leaves the top MacBook notch area cleanly to macOS so no extra chrome competes with the floating card.',
      wallpapers: [
        {
          id: 'vellum-graphite',
          name: 'Graphite Linen',
          polarity: 'dark',
          desc: 'Layered deep-ink vellum folds (#0d1018 → #171c29) with soft silver-indigo atmospheric bloom.',
          recipe: 'SVG 5K (5120×2880): diagonal slate gradient #0d1018→#171c29, two radial mist blooms (#4e5c82 34%, #6b7491 24%), two Bezier translucent vellum curves with 1.2 px #e4e9f7 16% rim strokes.',
        },
        {
          id: 'vellum-cotton',
          name: 'Cotton Rag',
          polarity: 'light',
          desc: 'Three layered studio cotton-paper folds (#f5f2eb → #d5deed) with soft #8494b5 crest shadows and 3% rag paper grain.',
          recipe: 'SVG 5K (5120×2880): warm-to-cool linen base #f5f2eb→#d5deed, warm cream & cool slate blooms, three translucent Bezier folds with 6–7% #8494b5 cast shadows, white specular crests and 3% feTurbulence (0.9) paper grain.',
        },
      ],
      spec: {
        barEdges: [
          { edge: 'Top (External)', thickness: '36 px floating card', margin: '8 px top & sides', radius: '12 px', material: 'Frosted vellum gradient blur(32px) saturate(1.4), 1 px edge + specular rim; narrow compaction below 1280 pt' },
          { edge: 'Top (MacBook)', thickness: '36 px content-fitted twin cards', margin: '8 px top · 6 px notch clearance', radius: '12 px', material: 'Two content-fitted floating vellum cards hugging the 180×32 px camera with zero dead stretch' },
          { edge: 'Bottom', thickness: '36 px floating card', margin: '8 px bottom & sides', radius: '12 px', material: 'Unified floating vellum card; panels open upward; MacBook top strip left to macOS menu bar' },
          { edge: 'Left / Right', thickness: '46 px content-sized vertical card', margin: '8 px edge · vertically centred', radius: '12 px', material: 'Content-sized vertical vellum sheet with hairline dividers; panels open sideways 6 px from edge' },
        ],
        panels: {
          surface: 'Translucent vellum sheet with 1 px hairline edge + crisp specular top rim and open editorial rules instead of filled wells; Dark rgba(22,24,30,.90)→rgba(16,18,24,.95) · Light rgba(255,255,255,.95)→rgba(247,249,253,.91)',
          radiusBlur: '12 px radius · blur(32px) saturate(1.4) · 1 px hairline ring selection (6% ink wash, no solid fill)',
          type: 'Geist 13 pt tabular figures · Geist Mono 10–11 pt labels; quiet ink hierarchy',
          chartsMeters: 'Fine 1.25 px ink hairline curve over dotted grid lines (2 3) with 8% wash and hollow circle points',
          tones: 'ok #5cd6a0/#15804f · warn #eab066/#9c5412 · bad #eb787e/#b8283e · focus ring #8297ff',
          paceMarker: '1.5 px ink hairline tick; crisp hairline-bordered behind-pace caption',
        },
        motion: 'Rise (`rise`): 220 ms cubic-bezier(0.2, 0.8, 0.2, 1) hairline-ring glide; backing-only 0.92× press; 200 ms panel rise from edge; instant under prefers-reduced-motion. Narrow threshold: < 1280 pt.',
        missingFields: 'splitCardAroundNotch, contentSizedVerticalCard, hairlineRuleSections, ringSelectionStyle, narrowThresholdPt, wallpaperPairId',
      },
    },
    {
      id: 'gemini-hyprglass-aurora',
      shortId: 'aurora',
      name: 'HyprGlass Aurora',
      layout: 'Islands',
      style: 'Riced',
      pitch: 'Refractive floating islands with a 1 px periwinkle-to-cyan gradient rim, spring workspace well, and chip-tinted panels.',
      audience: 'For r/unixporn and Waybar/Hyprland enthusiasts who want expressive glass depth, semantic chip colour, and zero bar surface.',
      notchNonTopPolicy: 'Leave notch strip to system menu bar',
      notchNonTopReason:
        'Islands has no bar surface and never welds to the bezel. On MacBook Top the islands flank the camera cleanly; on Bottom, Left, or Right the notch area stays open for macOS so the floating islands keep their clean silhouette.',
      wallpapers: [
        {
          id: 'aurora-boreal',
          name: 'Boreal Refraction',
          polarity: 'dark',
          desc: 'Deep midnight-indigo (#050712) crossed by dual opposing periwinkle-to-cyan aurora ribbons and fine star grain.',
          recipe: 'SVG 5K (5120×2880): obsidian-navy base #050712→#0a0f22, three radial blooms (#8297ff, #58d1dc, #7c5cff), primary periwinkle-cyan ribbon + secondary crossing violet-teal ribbon, star dust and 2.6% feTurbulence grain.',
        },
        {
          id: 'aurora-glacier',
          name: 'Glacier Prism',
          polarity: 'light',
          desc: 'Arctic daylight glass (#ebf0ff → #dff2f7) refracting crossing glacial ribbons, turquoise mist, and sunlit pearl.',
          recipe: 'SVG 5K (5120×2880): glacial wash #ebf0ff→#dff2f7, three pastel caustic blooms, two crossing translucent ribbons with 1.8 px white specular ridges.',
        },
      ],
      spec: {
        barEdges: [
          { edge: 'Top (External)', thickness: '38 px floating islands', margin: '8 px top · 10 px sides · 8 px gap', radius: '14 px', material: 'No bar surface; refractive glass blur(36px) saturate(1.8) + 1 px gradient rim; 28×28 px WS slots; 9% resting / 18% hover chip tint' },
          { edge: 'Top (MacBook)', thickness: '38 px four flanking islands', margin: '6 px top · 10 px sides', radius: '14 px', material: 'Four islands flanking camera cleanly; full MON 14 DEC 09:41 clock; amber chip on display-awake cup (26×26 px hit area)' },
          { edge: 'Bottom', thickness: '38 px three floating islands', margin: '8 px bottom · 10 px sides', radius: '14 px', material: 'Refractive islands with gradient rim; panels open upward with matching chip tint' },
          { edge: 'Left / Right', thickness: '48 px three vertical islands', margin: '8 px edge · 8 px gap', radius: '14 px', material: 'Vertical islands (Workspaces well / App+AI / Chips+Clock); panels open sideways 6 px from edge top-aligned' },
        ],
        panels: {
          surface: 'Gradient-rimmed refractive island with recessed chromatic glass wells & soft top radial wash matching panel kind',
          radiusBlur: '14 px radius · blur(36px) saturate(1.8) · 1 px aurora gradient border + luminous gradient-pill selection',
          type: 'Geist 13 pt tabular figures · Geist Mono 11 pt date/section chips (letter-spacing: 0)',
          chartsMeters: 'Chip-tinted chromatic glow area charts: CPU periwinkle (#8297ff), Memory cyan (#58d1dc), Battery emerald (#5cd6a0), Sound amber (#f2b866), AI aurora violet',
          tones: 'ok #5cd6a0/#158555 · warn #f2b866/#9c5808 · bad #f07482/#b8283e · chip tints synchronized bar↔panel',
          paceMarker: '2 px glowing cyan hairline tick; tinted amber behind-pace strip',
        },
        motion: 'Spread (`spread`): 260 ms spring cubic-bezier(0.34, 1.45, 0.64, 1) workspace pill glide; 220 ms island-tinted panel spread; instant under prefers-reduced-motion. Narrow threshold: < 1280 pt.',
        missingFields: 'islandGradientBorder, chipRestingAndHoverOpacity, panelPerKindTint, recessedWorkspaceWell, notchFourIslandSplit, narrowThresholdPt, wallpaperPairId',
      },
    },
    {
      id: 'gemini-dynamic-capsule',
      shortId: 'capsule',
      name: 'Dynamic Capsule',
      layout: 'Pill',
      style: 'Riced',
      pitch: 'A jewel-like double-rimmed crystal pill with recessed circular workspace track, glowing spring disc, and matched unfolding drawers.',
      audience: 'For focused desktops that want one sculptural, Dynamic-Island-inspired capsule floating cleanly over the wallpaper.',
      notchNonTopPolicy: 'Leave notch strip to system menu bar',
      notchNonTopReason:
        'Dynamic Capsule is a single sculptural pill. On MacBook Top it wraps the camera as a twin-ear crystal capsule; when docked on Bottom, Left, or Right it leaves the MacBook notch clean so only one capsule exists on screen.',
      wallpapers: [
        {
          id: 'capsule-eclipse',
          name: 'Velvet Eclipse',
          polarity: 'dark',
          desc: 'Obsidian-violet night (#05060f) with an off-centre eclipse (72% x, 38% y), orbital hairlines, and top-pill corona.',
          recipe: 'SVG 5K (5120×2880): vertical midnight gradient #05060f→#0d1125, upper top-edge corona bloom + off-centre eclipse disc at (72% x, 38% y) with luminous #a6b6ff rim and intersecting orbital hairlines.',
        },
        {
          id: 'capsule-halo',
          name: 'Porcelain Halo',
          polarity: 'light',
          desc: 'Cool pearl-ivory (#f0f3fc) with an off-centre periwinkle refraction halo (72% x, 38% y) and crisp upper pill corona.',
          recipe: 'SVG 5K (5120×2880): porcelain gradient #f0f3fc→#e4e9fa, upper lavender corona + off-centre frosted ivory disc at (72% x, 38% y) with 1.9 px white specular ring and orbital hairlines.',
        },
      ],
      spec: {
        barEdges: [
          { edge: 'Top (External)', thickness: '34 px centred crystal pill', margin: '8 px top · centred (integer-snapped width)', radius: '999 px', material: 'Double-rimmed crystal glass blur(36px) saturate(1.7); includes front app icon & all 4 AI marks; date hidden' },
          { edge: 'Top (MacBook)', thickness: '38 px content-fitted twin crystal ears', margin: '0 px top · 180×32 px black camera core', radius: '0 0 18 px 18 px ears', material: 'Only the 180 px camera core stays black; both content-sized ears wear the theme’s dark or light crystal glass & double rim' },
          { edge: 'Bottom', thickness: '34 px centred crystal pill', margin: '8 px bottom · centred', radius: '999 px', material: 'Double-rimmed crystal pill with front app & all 4 AI accounts; drawers unfold upward' },
          { edge: 'Left / Right', thickness: '46 px centred vertical pill', margin: '8 px edge · vertically centred', radius: '999 px', material: 'Vertical double-rimmed crystal pill with front app & 4-mark By provider; drawers unfold sideways 6 px from edge' },
        ],
        panels: {
          surface: 'Double-rimmed crystal drawer with centred top specular pill handle, 18 px radius, fully pill-shaped controls and circular today/selection discs',
          radiusBlur: '18 px radius · blur(36px) saturate(1.7) · double rim (top white specular + bottom periwinkle hairline) + soft halo',
          type: 'Geist 12–13 pt tabular figures · Geist Mono 10–11 pt pill labels; no date in bar capsule',
          chartsMeters: 'Smooth curved Bezier spline with luminous periwinkle stroke, floating circular beacon dot and pill-rounded progress tracks',
          tones: 'ok #5cd6a0/#158555 · warn #f2b866/#b86c10 · bad #f07482/#b8283e · pace pip only when behind pace & ≥ 30%',
          paceMarker: '2 px crisp glowing needle inside pill meter track + pill-styled behind-pace warning',
        },
        motion: 'Morph (`morph`): 270 ms spring cubic-bezier(0.34, 1.42, 0.64, 1) circular disc glide; 240 ms drawer unfold from pill; instant under prefers-reduced-motion. Narrow threshold: < 1280 pt.',
        missingFields: 'pillDoubleRimBottomColor, pillSnapIntegerWidth, notchCrystalEarWrap, panelCrownHandle, verticalCenteredPill, narrowThresholdPt, wallpaperPairId',
      },
    },
  ];

  /* --- All Bar Error Messages & Panel States (PANELS.md verbatim) --- */
  const BAR_ERRORS = [
    'Window management is off.',
    'Turn on the AI usage widget on the Workspace bar page first.',
    'The Workspace bar could not take the keyboard.',
    'Open the AI usage panel to refresh it.',
    'The Workspace bar can only turn display awake off.',
  ];

  const SOUND_ERRORS = [
    'There is no default sound output.',
    'The default sound output has changed.',
    'This output has no volume control.',
    'Could not change volume for this output.',
    'The sound service refused the request.',
  ];

  const AI_ERROR_MESSAGES = [
    'Install Claude Code to check limits.',
    'Sign in with Claude Code to check limits.',
    'Claude is limiting usage checks, so Nimble is waiting.',
    'Claude returned HTTP 500.',
    'The Claude check timed out.',
    'Could not check Claude limits.',
    'Claude returned no limits for this account.',
    'Could not read the Claude usage response.',
    'Codex sign-in was cancelled.',
    'Reconnect Work on the Workspace bar page to check limits.',
  ];

  window.NIMBLE_THEMES_DATA = {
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
  };
})();
