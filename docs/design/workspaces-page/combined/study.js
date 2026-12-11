/* Workspaces page study · combined design, built from the Claude Opus 5.5 prototype. Plain script: works from file://. */
(() => {
  'use strict';

  // ---------------------------------------------------------------- helpers
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const esc = (v) => String(v ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const clone = (v) => JSON.parse(JSON.stringify(v));
  const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
  const list = (parts) => parts.length < 2 ? parts.join('') : `${parts.slice(0, -1).join(', ')} and ${parts[parts.length - 1]}`;
  const cap = (s) => s ? s[0].toUpperCase() + s.slice(1) : s;
  const pct = (v) => `${(+v).toFixed(3)}%`;

  const P = {
    app: '<rect x="2" y="3" width="12" height="10" rx="2"/><path d="M2 6h12"/>',
    url: '<circle cx="8" cy="8" r="6"/><path d="M2 8h12M8 2c2.2 2.2 2.2 9.8 0 12M8 2c-2.2 2.2-2.2 9.8 0 12"/>',
    cmd: '<rect x="2" y="3" width="12" height="10" rx="2"/><path d="M5 7l2 1.5L5 10M8.5 10.5H11"/>',
    menu: '<path d="M3 4.5h10M3 8h10M3 11.5h6"/>',
    x: '<path d="M4 4l8 8M12 4l-8 8"/>',
    check: '<path d="M3.5 8.5l3 3 6-7"/>',
    chev: '<path d="M6 3.5L10.5 8 6 12.5"/>',
    down: '<path d="m3.5 6 4.5 4.5L12.5 6"/>',
    up: '<path d="m3.5 10 4.5-4.5 4.5 4.5"/>',
    more: '<circle cx="3.5" cy="8" r=".8"/><circle cx="8" cy="8" r=".8"/><circle cx="12.5" cy="8" r=".8"/>',
    plus: '<path d="M8 3v10M3 8h10"/>',
    search: '<circle cx="7" cy="7" r="4.5"/><path d="M10.5 10.5L14 14"/>',
    warn: '<path d="M8 2.5l6 10.5H2z"/><path d="M8 7v2.5M8 11.4v.1"/>',
    info: '<circle cx="8" cy="8" r="6"/><path d="M8 7.2v4M8 5v.1"/>',
    trash: '<path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.7 8.5h5.6l.7-8.5"/>',
    play: '<path d="M5 3.2v9.6l7.4-4.8z" fill="currentColor"/>',
    gear: '<path d="M6.55 3.53L6.88 1.8h2.24l.33 1.73 1.69.98 1.67-.58 1.12 1.94-1.33 1.15v1.96l1.33 1.15-1.12 1.94-1.67-.58-1.69.98-.33 1.73H6.88l-.33-1.73-1.69-.98-1.67.58-1.12-1.94 1.33-1.15V7.02L2.07 5.87l1.12-1.94 1.67.58z"/><circle cx="8" cy="8" r="1.9"/>',
    lock: '<rect x="3" y="7" width="10" height="7" rx="1.5"/><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2"/>',
    undo: '<path d="M6.5 3L2.5 7l4 4M3 7h6a4 4 0 0 1 4 4v2"/>',
    redo: '<path d="M9.5 3l4 4-4 4M13 7H7a4 4 0 0 0-4 4v2"/>',
    capture: '<path d="M2 5V3.5A1.5 1.5 0 0 1 3.5 2H5M11 2h1.5A1.5 1.5 0 0 1 14 3.5V5M14 11v1.5a1.5 1.5 0 0 1-1.5 1.5H11M5 14H3.5A1.5 1.5 0 0 1 2 12.5V11"/><rect x="5" y="5" width="6" height="6" rx="1"/>',
    key: '<rect x="1.5" y="4" width="13" height="8" rx="1.5"/><path d="M4 6.6h.1M6.5 6.6h.1M9 6.6h.1M11.5 6.6h.1M4.5 9.5h7"/>',
    display: '<rect x="1.8" y="2.5" width="12.4" height="8.5" rx="1.2"/><path d="M6 14h4M8 11v3"/>',
    bench: '<path d="M8 2.2l6 3.3L8 8.8 2 5.5z"/><path d="M2 8.8L8 12.1l6-3.3"/>',
    exclude: '<circle cx="8" cy="8" r="5.5"/><path d="M4.2 4.2l7.6 7.6"/>',
    float: '<rect x="2" y="2.7" width="8" height="6.6" rx="1" stroke-dasharray="1.7 1.7"/><rect x="6" y="6.7" width="8" height="6.6" rx="1"/>',
    tiles: '<rect x="2" y="3" width="5.5" height="10" rx="1"/><rect x="8.5" y="3" width="5.5" height="4.5" rx="1"/><rect x="8.5" y="8.5" width="5.5" height="4.5" rx="1"/>',
    globe: '<circle cx="8" cy="8" r="6"/><path d="M2 8h12M8 2c2.2 2.2 2.2 9.8 0 12M8 2c-2.2 2.2-2.2 9.8 0 12"/>',
    edit: '<path d="M10.5 2.5l3 3L6 13H3v-3z"/>',
  };
  const ic = (n, c = '') => `<svg class="i ${c}" viewBox="0 0 16 16" aria-hidden="true">${P[n] || ''}</svg>`;
  const GRIP = '<svg class="i fill" viewBox="0 0 16 16" aria-hidden="true"><circle cx="6" cy="4" r="1.1"/><circle cx="10" cy="4" r="1.1"/><circle cx="6" cy="8" r="1.1"/><circle cx="10" cy="8" r="1.1"/><circle cx="6" cy="12" r="1.1"/><circle cx="10" cy="12" r="1.1"/></svg>';
  const MARK = '<svg class="mark" viewBox="0 0 120 120" width="18" height="18" aria-hidden="true"><g class="mark-main"><rect x="14" y="16" width="42" height="88" rx="11"/></g><rect class="mark-win mark-side" x="64" y="64" width="42" height="40" rx="11"/><rect class="mark-stray" x="64" y="16" width="42" height="40" rx="11"/></svg>';

  // ---------------------------------------------------------------- constants from the code
  const PLATES = [['Blue', 'c1'], ['Teal', 'c2'], ['Green', 'c3'], ['Amber', 'c4'], ['Red', 'c5'], ['Purple', 'c6']];
  const LAYOUTS = [
    ['tiles', 'Tiles', 'Windows share the display side by side, splitting again as more open.'],
    ['accordion', 'Accordion', 'Windows overlap, each offset so its edge stays in reach.'],
    ['scrolling', 'Scrolling', 'One window in the centre. The others wait on each side.'],
    ['zones', 'Zones', 'Windows fill numbered areas that keep their space when empty.'],
  ];
  const SIDES = [['leading', 'Show their left side', 'Tucked on the left, off the edge on the right.'], ['edge', 'Run off the edge', 'The left window shows its right side.'], ['fit', 'Fit the space', 'Resized so you see all of them.']];
  const MAIN_ZONES = [['whole', 'One window'], ['top-and-bottom', 'Top and bottom'], ['halves', 'Halves'], ['main-and-two', 'Main and two']];
  const MAIN_FITS = { whole: 1, 'top-and-bottom': 2, halves: 2, 'main-and-two': 3 };
  const LAYOUT_NAME = { tiles: 'Tiles', accordion: 'Accordion', scrolling: 'Scrolling', zones: 'Zones' };
  const ZONE_PRESETS = {
    whole: { name: 'Whole display', cols: [0, 1] },
    halves: { name: 'Halves', cols: [0, 0.5, 1] },
    thirds: { name: 'Thirds', cols: [0, 1 / 3, 2 / 3, 1] },
    sides: { name: 'Main and sides', cols: [0, 0.25, 0.75, 1] },
  };
  const WIDGETS = [
    ['frontApp', 'Front app', true], ['workspaces', 'Workspaces', true], ['cpu', 'CPU', true], ['memory', 'Memory', true],
    ['ai', 'AI usage', false], ['battery', 'Battery', true], ['volume', 'Volume', true], ['clock', 'Clock', true],
  ];
  const WIDGET_NAME = Object.fromEntries(WIDGETS.map(([id, n]) => [id, n]));
  const BAR_LAYOUTS = [['auto', 'Default'], ['capsules', 'Capsules'], ['centre-wing', 'Centre wing'], ['full', 'Full bar'], ['rail-left', 'Left rail'], ['rail-right', 'Right rail']];
  const DIRS = [['left', 'Left'], ['down', 'Down'], ['up', 'Up'], ['right', 'Right']];
  const VERBS = [['focus', 'Focus', 'Move focus to the neighbouring window'], ['move', 'Move', 'Swap with the neighbouring window or move into an empty zone'], ['join', 'Join', 'Group the window with its neighbour']];
  const SINGLES = [
    ['previous', 'Previous window', 'In layout order'], ['next', 'Next window', 'In layout order'],
    ['resize shrink', 'Shrink', 'By 50 points'], ['resize grow', 'Grow', 'By 50 points'], ['balance', 'Even out sizes', ''],
    ['toggle-layout', 'Tiles or Accordion', 'For the focused window’s group'],
    ['cycle-layout', 'Cycle Workspace layout', 'Goes through the layouts included on Layout and spacing'],
    ['choose-layout', 'Choose Workspace layout', 'Opens all four layouts on the Workspace bar'],
    ['toggle-float', 'Float or tile', 'Takes it out of the layout, or puts it back'],
    ['toggle-fullscreen', 'Fill the display', 'Inside the edge gaps; press again to go back'],
    ['flatten', 'Flatten the layout', 'Puts every window back in one row'], ['close-others', 'Close other windows', ''],
    ['bar-focus', 'Focus the Workspace bar', 'Arrows move, Return switches, Esc leaves'],
    ['toggle-display-awake', 'Keep the display awake', 'Press again to let the display sleep'],
    ['toggle-nimble', 'Show or hide Nimble', 'Built in on macOS, and works with management off'],
  ];
  const BUILT_IN = { 'win:cycle-layout': '⌥T', 'win:toggle-nimble': '⌥`' };
  const SINGLE_NAME = Object.fromEntries(SINGLES.map(([c, n]) => [c, n]));
  const RULE = {
    layout: ['Use Workspace layout', 'No rule', 'Tiles or Accordion, like any app. Same as no rule.'],
    float: ['Float on its Workspace', 'Floats', 'Stays where you put it, hides with its Workspace.'],
    exclude: ['Exclude from management', 'Excluded', 'Skips automatic placement. On macOS, you can still send its windows to another Workspace.'],
  };
  const CONSEQUENCES = [
    ['Tiled', ['Yes', 1], ['No', 0], ['No', 0]], ['Hides with its Workspace', ['Yes', 1], ['Yes', 1], ['No', 0]],
    ['Send to a Workspace', ['Yes', 1], ['Yes', 1], ['No', 0]], ['Bench opens it', ['Yes', 1], ['Yes', 1], ['Yes', 1]],
    ['Bench places it', ['Yes', 1], ['Keeps size', 1], ['Not positioned', 0]], ['Status bar shows it', ['Yes', 1], ['Yes', 1], ['App name only', 1]],
  ];
  const APPS = [
    ['1Password', 'com.1password.1password'], ['Arc', 'company.thebrowser.Browser'], ['Calculator', 'com.apple.calculator'],
    ['Figma', 'com.figma.Desktop'], ['Finder', 'com.apple.finder'], ['Ghostty', 'com.mitchellh.ghostty'], ['Linear', 'com.linear'],
    ['Mail', 'com.apple.mail'], ['Notes', 'com.apple.Notes'], ['Raycast', 'com.raycast.macos'], ['Safari', 'com.apple.Safari'],
    ['Slack', 'com.tinyspeck.slackmacgap'], ['Spotify', 'com.spotify.client'], ['Superwhisper', 'com.superduper.superwhisper'],
    ['System Settings', 'com.apple.systempreferences'], ['Visual Studio Code', 'com.microsoft.VSCode'], ['Zoom', 'us.zoom.xos'],
  ];
  const HOOK_VARS = ['NIMBLE_FOCUSED_WORKSPACE', 'NIMBLE_PREVIOUS_WORKSPACE', 'NIMBLE_FOCUSED_APP', 'NIMBLE_FOCUSED_BUNDLE_ID'];
  const HOOKS = [
    ['deskChanged', 'When the focused Workspace changes', 'sketchybar --trigger nimble_workspace_change'],
    ['focusChanged', 'When another window takes focus', 'sketchybar --trigger nimble_front_app_change'],
  ];
  const AI_PROVIDERS = [['claude', 'Claude', 'Claude Code'], ['codex', 'Codex', 'Codex CLI'], ['copilot', 'GitHub Copilot', 'GitHub CLI'], ['antigravity', 'Antigravity', 'Antigravity CLI']];
  const SUGGEST_NAMES = ['Code', 'Web', 'Chat', 'Mail', 'Design', 'Docs', 'Notes', 'Music'];

  // Bar preset fields, as in src/bar/preset.ts.
  const sl = (key, label, min, max, step, unit = '') => ({ kind: 'slider', key, label, min, max, step, unit });
  const ch = (key, label, options) => ({ kind: 'choice', key, label, options });
  const tg = (key, label, description) => ({ kind: 'switch', key, label, description });
  const LOOK_SECTIONS = [
    { id: 'layout', title: 'Layout', fields: [
      ch('theme', 'Theme', [['glass', 'Glass'], ['black', 'Black']]),
      ch('group', 'Capsules', [['grouped', 'Grouped'], ['separate', 'Single'], ['tray', 'Tray'], ['tabs', 'Tabs']]),
      ch('capAlign', 'Capsules sit', [['edges', 'At the edges'], ['notch', 'Beside the notch']]),
      ch('railAlign', 'Rail sits', [['centre', 'Centred'], ['top', 'Under notch']]),
      tg('dividers', 'Dividers', 'Hairlines between readings'),
    ] },
    { id: 'notch', title: 'Notch and Workspaces', fields: [
      ch('wsPlace', 'Workspaces', [['notch', 'At notch'], ['auto', 'Left if no notch'], ['left', 'Left']]),
      ch('sleeve', 'Notch', [['black', 'Black'], ['glass', 'Glass'], ['split', 'Split']]),
      ch('cur', 'Current', [['pill', 'Pill'], ['ring', 'Ring'], ['bar', 'Bar'], ['dot', 'Dot']]),
      sl('flare', 'Top flare', 0, 18, 1, 'pt'), sl('sleeveR', 'Bottom radius', 2, 22, 1, 'pt'),
      sl('sleevePad', 'Side padding', 0, 24, 1, 'pt'), sl('camPad', 'Camera gap', 0, 30, 1, 'pt'),
      sl('slot', 'Slot width', 18, 36, 1, 'pt'), sl('slotH', 'Slot height', 16, 30, 1, 'pt'), sl('slotR', 'Slot radius', 2, 15, 0.5, 'pt'),
      sl('extH', 'External notch', 24, 40, 1, 'pt'), tg('extCam', 'External gap', 'Leave a camera gap in the notch tab'),
    ] },
    { id: 'glass', title: 'Glass', fields: [
      ch('ink', 'Text', [['auto', 'Auto'], ['light', 'Light'], ['dark', 'Dark']]),
      sl('blur', 'Blur', 0, 60, 1, 'px'), sl('tint', 'Tint', 0, 0.95, 0.01), sl('sat', 'Saturation', 1, 2.6, 0.05, '×'),
      sl('rim', 'Rim light', 0, 1, 0.05), sl('spec', 'Highlight', 0, 1, 0.05), sl('edgeA', 'Edge', 0, 1, 0.02),
      sl('shadow', 'Shadow', 0, 1, 0.05), sl('pblur', 'Panel blur', 0, 80, 1, 'px'), sl('ptint', 'Panel tint', 0.2, 1, 0.01),
    ] },
    { id: 'shape', title: 'Shape', fields: [
      sl('capH', 'Height', 20, 36, 1, 'pt'), sl('capR', 'Radius', 0, 18, 0.5, 'pt'), sl('gap', 'Gap', 0, 18, 1, 'pt'),
      sl('capPad', 'Inner padding', 0, 10, 0.5, 'pt'), sl('itemGap', 'Item spacing', 0, 8, 0.5, 'pt'),
      sl('inset', 'From top', 0, 12, 0.5, 'pt'), sl('edge', 'From side', 0, 40, 1, 'pt'), sl('panelR', 'Panel radius', 4, 26, 1, 'pt'),
    ] },
    { id: 'type', title: 'Type', fields: [
      ch('font', 'Face', [['geist', 'Geist'], ['inter', 'Inter'], ['sf', 'SF']]),
      sl('size', 'Size', 11, 15, 0.5, 'pt'), sl('weight', 'Weight', 400, 650, 10), sl('tracking', 'Tracking', -0.03, 0.03, 0.005, 'em'),
      ch('nums', 'Figures', [['proportional', 'Proportional'], ['tabular', 'Tabular']]),
    ] },
    { id: 'motion', title: 'Motion', fields: [
      sl('speed', 'Speed', 0.2, 2, 0.05, '×'), sl('bounce', 'Bounce', 0, 1, 0.05), sl('stagger', 'Stagger', 0, 90, 5, 'ms'),
      ch('open', 'Panels open', [['grow', 'From capsule'], ['drop', 'Drop']]),
      tg('sweep', 'Notch sweep', 'Light runs along the notch on switch'), tg('intro', 'Opening', 'Play when the bar appears'),
    ] },
  ];
  const DEFAULT_LOOK = {
    theme: 'glass', group: 'grouped', sleeve: 'black', ink: 'auto', blur: 32, tint: 0.2, sat: 1.45, rim: 0.55, edgeA: 0.22, shadow: 0.7, spec: 0.5, pblur: 40, ptint: 0.2,
    capH: 32, capR: 10, gap: 6, capPad: 3, itemGap: 3, inset: 6, edge: 28, dividers: true, panelR: 16,
    flare: 10, sleeveR: 12, sleevePad: 7, camPad: 8, slot: 26, slotH: 22, slotR: 6, cur: 'pill', extH: 32, extCam: false,
    font: 'geist', size: 13, weight: 500, tracking: 0, nums: 'tabular', speed: 1.5, bounce: 1, stagger: 40, open: 'grow', sweep: true, intro: true,
    railAlign: 'centre', wsPlace: 'notch', capAlign: 'edges',
  };
  const FOCUS_FRAME = { mark: 'frame', color: 'accent', blend: 0, width: 2, opacity: 100, roundness: 16, placement: 'outside', dimOthers: 0, motion: 'jump' };
  const FOCUS_PRESETS = [
    ['frame', 'Frame', 'A thin line around the window.', FOCUS_FRAME],
    ['aura', 'Aura', 'A soft glow that spills past the edge.', { ...FOCUS_FRAME, mark: 'aura', width: 4, opacity: 65 }],
    ['spotlight', 'Spotlight', 'A hairline, with every other window dimmed.', { ...FOCUS_FRAME, width: 1, opacity: 60, dimOthers: 45 }],
    ['corners', 'Corners', 'Brackets at the corners, in the Workspace colour.', { ...FOCUS_FRAME, mark: 'corners', width: 3, color: 'desk' }],
    ['tag', 'Tag', 'A thin line with a tab in the Workspace colour.', { ...FOCUS_FRAME, mark: 'tag', color: 'desk' }],
    ['flash', 'Flash', 'A bold frame that pulses when focus moves.', { ...FOCUS_FRAME, width: 5, motion: 'flash' }],
  ];
  const LOOK_KEYS = Object.keys(FOCUS_FRAME);

  // ---------------------------------------------------------------- scenarios
  function scenario(name) {
    const three = name === 'three';
    const first = name === 'first';
    const problems = name === 'problems';
    const displays = [{ id: 'builtin', name: 'Built-in Retina Display', w: 2056, h: 1291, main: true, builtIn: true, notched: true }];
    if (three) displays.push({ id: 'lg', name: 'LG UltraFine', w: 2560, h: 1440 }, { id: 'hisense', name: 'HISENSE', w: 1080, h: 1920, portrait: true });
    const away = problems ? [{ id: 'dell', name: 'Dell U2720Q', w: 2560, h: 1440, gaps: { horizontal: 6, vertical: 6, top: 6, bottom: 6, left: 6, right: 6 }, bar: true }] : [];
    const W = (id, name, o = {}) => ({ id, name, color: null, display: '', layout: null, displayLayouts: {}, zoneLayout: null, windows: [], enter: [], leave: [], benches: [], ...o });
    const workspaces = first ? [] : [
      W('main', 'Main', { windows: ['Ghostty', 'Safari', 'Slack', 'Notes'], layout: 'accordion', benches: [{ name: 'Morning', landing: true }] }),
      W('dev', 'Dev', { windows: ['Code', 'Ghostty', 'Chrome'], display: three ? 'lg' : '', enter: [{ command: 'open -a Ghostty' }],
        ...(three ? { enter: [{ command: 'open -a Ghostty' }, { bench: 'Coding' }], leave: [{ command: 'shortcuts run "Focus: Off"' }], benches: [{ name: 'Coding', landing: true }] } : {}) }),
      W('w3', '3', { display: three ? 'lg' : '' }),
      W('w4', '4', { windows: ['Figma'], display: three ? 'hisense' : problems ? 'dell' : '' }),
      W('w5', '5'),
      W('w6', '6', { windows: three ? ['Spotify', 'Music', 'Podcasts'] : [], display: three ? 'hisense' : '' }),
    ];
    if (three) { workspaces[1].windows = ['Code', 'Ghostty', 'Chrome', 'Linear']; workspaces[0].layout = 'scrolling'; }
    const keys = {};
    if (!first) {
      workspaces.forEach((w, i) => { keys[`switch:${w.id}`] = `⌥${i + 1}`; keys[`send:${w.id}`] = `⌥⇧${i + 1}`; });
      Object.assign(keys, { previous: '⌥[', next: '⌥]', back: '⌥B' });
      const letters = { left: 'H', down: 'J', up: 'K', right: 'L' };
      for (const [d] of DIRS) {
        keys[`win:focus ${d}`] = `⌥${letters[d]}`; keys[`win:move ${d}`] = `⌥⇧${letters[d]}`; keys[`win:join ${d}`] = `⌃⌥${letters[d]}`;
      }
      Object.assign(keys, { 'win:previous': '⌥,', 'win:next': '⌥.', 'win:resize shrink': problems ? '⌥H' : '⌥-', 'win:resize grow': '⌥=', 'win:toggle-float': '⌥F' });
    }
    const widgets = (off = []) => WIDGETS.map(([id, , on]) => ({ id, enabled: off.includes(id) ? false : (id === 'ai' ? false : on) }));
    const lgWidgets = WIDGETS.map(([id]) => ({ id, enabled: true }));
    return {
      name,
      displays, away,
      focused: first ? null : 'main',
      active: three ? { builtin: 'main', lg: 'dev', hisense: 'w6' } : { builtin: 'main' },
      paused: name === 'paused',
      managing: !first,
      workspaces,
      tiling: {
        layout: 'tiles', zoneLayout: 'halves', zoneLayouts: three ? [{ id: 'coding', name: 'Coding', cols: [0, 0.22, 0.72, 1] }] : [],
        dragMod: 'command', anim: { on: true, ms: 180, easing: 'ease-out' },
        inner: { horizontal: 8, vertical: 8 }, innerLinked: true,
        outer: { top: 10, bottom: 10, left: 10, right: 10 }, outerLinked: true, accordion: 30, cycle: ['tiles', 'accordion', 'scrolling', 'zones'],
        scrolling: { peek: [12, 12], linked: true, sides: 'leading', shared: 'narrow', zones: 'whole', ends: 'space', single: 'centre', animate: true, ms: 220 },
        displays: three ? { lg: { layout: 'zones', zoneLayout: 'coding', peek: [18, 18] }, hisense: { layout: 'scrolling', gaps: { horizontal: 12, vertical: 12, top: 16, bottom: 16, left: 16, right: 16 } } } : {},
        wrap: 'stop', keys,
      },
      bar: {
        enabled: true, menuBarAutoHide: false, preset: first ? 'Default' : 'Night',
        presets: [{ name: 'Default', readOnly: true, values: clone(DEFAULT_LOOK) }, ...(first ? [] : [{ name: 'Night', values: { ...clone(DEFAULT_LOOK), theme: 'black', cur: 'pill' } }])],
        notice: { enabled: true, style: 'drop', stay: 1200 },
        displays: { builtin: { layout: 'auto', widgets: widgets() }, lg: { layout: 'capsules', widgets: lgWidgets }, hisense: { layout: 'auto', widgets: widgets(['cpu', 'memory', 'battery', 'volume']) }, dell: { layout: 'full', widgets: widgets() } },
        ai: { display: 'byProvider', interval: 5, accounts: three ? [{ id: 'a1', provider: 'claude', name: 'Claude' }] : [] },
      },
      focus: { enabled: !first, ...clone(FOCUS_FRAME), signals: true, hideFull: true, hideMoving: false, ignore: [], presets: [], custom: null },
      rules: three ? [
        { id: 'r1', label: '1Password', ids: ['com.1password.1password'], kind: 'float' },
        { id: 'r2', label: 'Raycast', ids: ['com.raycast.macos'], kind: 'exclude' },
        { id: 'r3', label: 'System Settings', ids: ['com.apple.systempreferences'], kind: 'float' },
        { id: 'r4', label: 'Zoom', ids: ['us.zoom.xos', 'us.zoom.ZoomClips'], kind: 'float' },
      ] : [],
      overlay: three ? 'Superwhisper' : '',
      hooks: {
        deskChanged: three || problems ? 'sketchybar --trigger nimble_workspace_change' : '',
        focusChanged: '',
        results: three ? { deskChanged: { ok: true, code: 0, ago: '2 min ago' } }
          : problems ? { deskChanged: { ok: false, code: 127, message: 'sh: sketchybar: command not found' } } : {},
      },
    };
  }

  // ---------------------------------------------------------------- state
  const S = {
    theme: 'dark', scenario: 'one', route: { page: 'displays', ws: null, display: null, section: null },
    dialog: null, data: null, ui: {}, flash: null, wide: true,
  };
  const freshUi = () => ({
    recording: null, held: '', clash: null, keyNote: null, clearing: false,
    ruleOpen: null, ruleFilter: 'all', ruleText: '', overlayPick: false,
    preview: { display: null, layout: 'default', front: '2' }, scroll: { beside: false, at: 1 },
    focusMoved: false, focusSerial: 0, naming: false, presetName: '',
    adding: null, addDraft: '', addProblem: '', hookDraft: {}, hookRunning: null,
    renamingPreset: null, lookSection: 'layout', drag: null, saving: false,
  });

  // ---------------------------------------------------------------- model queries
  const D = () => S.data;
  const allDisplays = () => [...D().displays, ...D().away];
  const display = (id) => allDisplays().find((d) => d.id === id);
  const mainDisplay = () => D().displays.find((d) => d.main) || D().displays[0];
  const wsIndex = (w) => D().workspaces.indexOf(w);
  const wsById = (id) => D().workspaces.find((w) => w.id === id);
  const plateVar = (w, i = wsIndex(w)) => `var(--${w.color || PLATES[i % 6][1]})`;
  const shownOn = (w) => {
    if (!w.display) return { d: mainDisplay(), waiting: null };
    const d = D().displays.find((x) => x.id === w.display);
    return d ? { d, waiting: null } : { d: mainDisplay(), waiting: display(w.display) };
  };
  const wsOn = (did) => D().workspaces.filter((w) => shownOn(w).d.id === did);
  const activeOn = (did) => wsById(D().active[did]) || wsOn(did)[0] || null;
  const displayRule = (did) => D().tiling.displays[did] || {};
  const displayLayout = (did) => displayRule(did).layout || D().tiling.layout;
  const zonesFor = (id) => (ZONE_PRESETS[id] ? { id, ...ZONE_PRESETS[id] } : D().tiling.zoneLayouts.find((z) => z.id === id)) || { id: 'halves', ...ZONE_PRESETS.halves };
  const displayZones = (did) => zonesFor(displayRule(did).zoneLayout || D().tiling.zoneLayout);
  const wsLayout = (w, did) => (w && (w.displayLayouts[did] || w.layout)) || displayLayout(did);
  const wsZones = (w, did) => zonesFor((w && w.zoneLayout) || displayRule(did).zoneLayout || D().tiling.zoneLayout);
  const sharedGaps = () => ({ ...D().tiling.inner, ...D().tiling.outer });
  const ownGaps = (did) => display(did)?.gaps || displayRule(did).gaps || null;
  const gapsFor = (did) => ({ ...sharedGaps(), ...(ownGaps(did) || {}) });
  const peekFor = (did) => displayRule(did).peek || D().tiling.scrolling.peek;
  const peekText = ([a, b], d) => (a === b ? `${a}% on each side` : d?.portrait ? `${a}% above, ${b}% below` : `${a}% on the left, ${b}% on the right`);
  const chord = (cell) => D().tiling.keys[cell] || null;
  const builtIn = (cell) => !D().tiling.keys[cell] && BUILT_IN[cell] ? BUILT_IN[cell] : null;
  const keyCount = () => Object.keys(D().tiling.keys).length;
  const conflicts = () => {
    const seen = {}; const out = new Set();
    for (const [cell, k] of Object.entries(D().tiling.keys)) { if (seen[k]) { out.add(cell); out.add(seen[k]); } else seen[k] = cell; }
    return out;
  };
  const cellName = (cell) => {
    if (cell.startsWith('switch:')) return `Switch to ${wsById(cell.slice(7))?.name}`;
    if (cell.startsWith('send:')) return `Send window to ${wsById(cell.slice(5))?.name} and follow`;
    if (cell === 'previous') return 'Previous Workspace';
    if (cell === 'next') return 'Next Workspace';
    if (cell === 'back') return 'Back to the last Workspace';
    const c = cell.slice(4);
    if (SINGLE_NAME[c]) return SINGLE_NAME[c];
    const [v, d] = c.split(' ');
    return `${cap(v)} ${d}`;
  };
  const cellDoes = (cell) => cellName(cell).replace(/^([A-Z])/, (m) => m.toLowerCase());
  const look = () => D().bar.presets.find((p) => p.name === D().bar.preset) || D().bar.presets[0];
  const hookFailed = () => Object.values(D().hooks.results).filter((r) => r && !r.ok).length;
  const hookCount = () => HOOKS.filter(([f]) => D().hooks[f].trim()).length;
  const windowsTiled = () => D().workspaces.length ? D().workspaces.reduce((n, w) => n + w.windows.length, 0) : 2;
  const focusChoice = () => {
    const f = D().focus; const same = (l) => LOOK_KEYS.every((k) => l[k] === f[k]);
    const p = FOCUS_PRESETS.find(([, , , l]) => same(l));
    if (p) return { kind: 'preset', id: p[0], name: p[1], hint: p[2] };
    const saved = f.presets.find(same);
    if (saved) return { kind: 'saved', name: saved.name, hint: 'Your own preset.' };
    return { kind: 'custom', name: 'Custom', hint: 'Your own changes. Save them to keep them as a preset.' };
  };

  // ---------------------------------------------------------------- registries and controls
  let CB = {}; let cbn = 0; let DD = {}; let MENUS = {};
  const cb = (fn) => { const id = `c${++cbn}`; CB[id] = fn; return id; };
  const attr = (o) => Object.entries(o).filter(([, v]) => v !== false && v != null).map(([k, v]) => (v === true ? k : `${k}="${esc(v)}"`)).join(' ');

  function seg(label, value, options, onPick, { size = 'sm', full = false, k = label, disabled = '' } = {}) {
    return `<div class="seg ${size}${full ? ' full' : ''}" role="group" aria-label="${esc(label)}">${options.map(([v, t, dis]) =>
      `<button type="button" ${attr({ 'aria-pressed': String(v === value), 'data-k': `${k}:${v}`, 'data-cb': cb(() => onPick(v)), disabled: !!(dis || disabled), title: dis || disabled || null })}>${t}</button>`).join('')}</div>`;
  }
  function sw(label, checked, onChange, { k = `sw:${label}`, disabled = false } = {}) {
    return `<button type="button" class="sw" role="switch" ${attr({ 'aria-checked': String(!!checked), 'aria-label': label, 'data-k': k, 'data-cb': cb(() => onChange(!checked)), disabled })}></button>`;
  }
  function dd(label, value, options, onPick, { k = `dd:${label}`, cls = '', disabled = false, placeholder = 'Choose…' } = {}) {
    DD[k] = { options, onPick, value, label };
    const cur = options.find((o) => o.v === value);
    return `<button type="button" class="dropdown ${cls}" aria-haspopup="listbox" aria-expanded="false" ${attr({ 'aria-label': `${label}: ${cur ? cur.t : placeholder}`, 'data-dd': k, 'data-k': k, disabled })}>${cur && cur.sw ? `<span class="dropdown-swatch" style="background:${cur.sw}"></span>` : ''}<span class="${cur ? '' : 'placeholder'}">${esc(cur ? cur.t : placeholder)}</span>${cur && cur.d ? `<small>${esc(cur.d)}</small>` : ''}${ic('down')}</button>`;
  }
  function menu(label, text, items, { k = `menu:${label}`, cls = 'btn', align = 'end', disabled = false } = {}) {
    MENUS[k] = { items, align };
    return `<button type="button" class="${cls}" aria-haspopup="menu" aria-expanded="false" ${attr({ 'aria-label': label, 'data-menu': k, 'data-k': k, disabled })}>${text}</button>`;
  }
  function num(label, value, onInput, { k = `num:${label}`, unit = 'pt', placeholder = null, hide = false, own = false, max = 5000, disabled = false, aria = null } = {}) {
    const id = `n-${k.replace(/[^a-z0-9]+/gi, '-')}`;
    return `<span class="ws-number${own ? ' own' : ''}"><label for="${id}" class="${hide ? 'ws-hidden' : ''}">${esc(label)}</label><input id="${id}" type="number" inputmode="numeric" min="0" max="${max}" step="1" ${attr({ value: value ?? '', placeholder, 'data-k': k, 'aria-label': aria, 'data-in': cb((v) => onInput(v === '' ? null : Math.max(0, Math.min(max, Math.round(+v))))), disabled })}>${unit ? `<span class="ws-unit" aria-hidden="true">${unit}</span>` : ''}</span>`;
  }
  const scope = (kind, text, extra = '') => `<span class="scope ${kind}">${kind === 'all' ? ic('globe') : kind === 'display' ? ic('display') : `<i class="scope-plate" style="background:${extra}"></i>`}${esc(text)}</span>`;
  const kc = (k, cls = 'xs') => `<kbd class="kc ${cls}">${esc(k)}</kbd>`;

  // ---------------------------------------------------------------- saving, toasts
  let saveTimer = 0;
  function saved() {
    S.ui.saving = true;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => { S.ui.saving = false; const el = $('#wp-saved'); if (el) el.outerHTML = savedStatus(); }, 450);
  }
  const savedStatus = () => `<span id="wp-saved" class="wp-saved" role="status">${S.ui.saving ? '<span class="spin" aria-hidden="true"></span>Saving…' : `${ic('check')}Saved`}</span>`;
  function toast(text, { undo, warn } = {}) {
    const host = $('#toasts');
    const el = document.createElement('div');
    el.className = 'toast';
    el.innerHTML = `<i class="${warn ? 'warn' : ''}"></i><span>${esc(text)}</span>`;
    if (undo) {
      const b = document.createElement('button'); b.type = 'button'; b.textContent = 'Undo';
      b.addEventListener('click', () => { undo(); el.remove(); renderAll(); });
      el.append(b);
    }
    host.append(el);
    setTimeout(() => el.remove(), 6000);
  }

  // ---------------------------------------------------------------- routing
  const PAGES = ['displays', 'layout', 'bar', 'focus', 'keys', 'rules', 'events'];
  const DIALOG_PARENT = { scrolling: 'layout', 'bar-look': 'bar', zones: 'layout', 'new-workspace': 'displays', 'add-rule': 'rules', 'suggested-keys': 'keys', restore: 'displays' };
  function parseHash() {
    const raw = decodeURIComponent(location.hash.slice(1));
    const [path, query = ''] = raw.split('?');
    const q = Object.fromEntries(query.split('&').filter(Boolean).map((p) => p.split('=')));
    return { path: path || 'displays', q };
  }
  function applyHash() {
    const { path, q } = parseHash();
    if (q.theme && q.theme !== S.theme) { S.theme = q.theme === 'light' ? 'light' : 'dark'; }
    if (q.scenario && q.scenario !== S.scenario && ['one', 'three', 'problems', 'paused', 'first'].includes(q.scenario)) loadScenario(q.scenario);
    S.dialog = null;
    let page = path;
    const m = /^(workspace|remove|rename)-(.+)$/.exec(path);
    if (m) {
      const w = wsById(m[2]) || D().workspaces.find((x) => x.name.toLowerCase() === m[2]);
      if (w) {
        S.route = { page: 'workspace', ws: w.id };
        if (m[1] !== 'workspace') S.dialog = { kind: m[1], ws: w.id, name: w.name, confirm: false, target: D().workspaces.find((x) => x !== w)?.id || '' };
      } else S.route = { page: 'displays' };
    } else if (path.startsWith('display-')) {
      S.route = { page: 'displays', display: path.slice(8) };
    } else if (DIALOG_PARENT[path]) {
      S.route = { page: DIALOG_PARENT[path] };
      openDialog(path, { display: q.display, section: q.section }, null, true);
    } else {
      page = PAGES.includes(path) ? path : 'displays';
      S.route = { page, display: q.display || null };
    }
    if (q.display) S.route.display = q.display;
    renderAll(true);
  }
  function routeHash() {
    const r = S.route;
    let p = r.page === 'workspace' ? `workspace-${r.ws}` : r.page === 'displays' && r.display ? `display-${r.display}` : r.page;
    if (S.dialog) {
      const k = S.dialog.kind;
      if (k === 'remove' || k === 'rename') p = `${k}-${S.dialog.ws}`;
      else if (DIALOG_PARENT[k]) p = k;
    }
    const q = [];
    if (S.scenario !== 'one') q.push(`scenario=${S.scenario}`);
    if (S.theme !== 'dark') q.push(`theme=${S.theme}`);
    return `#${p}${q.length ? `?${q.join('&')}` : ''}`;
  }
  function syncHash() { const h = routeHash(); if (location.hash !== h) history.replaceState(null, '', h); }
  function go(page, opts = {}) {
    S.route = { page, ws: opts.ws || null, display: opts.display || null };
    S.flash = opts.flash || null;
    S.ui.recording = null; S.ui.clash = null; S.ui.adding = null; S.ui.clearing = false;
    renderAll(true);
    $('#main').scrollTop = 0;
    if (opts.focusMain !== false) requestAnimationFrame(() => {
      if (S.flash) { const t = document.getElementById(S.flash); if (t) { t.scrollIntoView({ block: 'center', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }); t.focus({ preventScroll: true }); return; } }
      $('#main h1')?.focus({ preventScroll: true });
    });
    setTimeout(() => { S.flash = null; }, 0);
  }
  function loadScenario(name) {
    S.scenario = name;
    S.data = scenario(name);
    S.ui = freshUi();
    if (S.route.page === 'workspace' && !wsById(S.route.ws)) S.route = { page: 'displays' };
  }

  // ---------------------------------------------------------------- display drawing (percent based, so it scales with its box)
  function workArea(d, barOn) {
    const barPt = barOn ? (d.notched ? 38 : 34) : 0;
    return { barPt, w: d.w, h: d.h - barPt };
  }
  // Scrolling, in display points: one group per stop, the focused one centred. Same rules as ../../scrolling-layout.
  function scrollFrames(d, { W, H, g, peek, count, at = 0, beside = false, set = D().tiling.scrolling }) {
    const up = d.portrait; const size = up ? H : W; const gap = up ? g.vertical : g.horizontal;
    const [ea, eb] = up ? [g.top, g.bottom] : [g.left, g.right];
    const area = { x: g.left, y: g.top, w: W - g.left - g.right, h: H - g.top - g.bottom };
    const [pa, pb] = peek.map((v) => (v / 100) * size); const fill = count === 1 && set.single === 'fill';
    const has = [!fill && pa > ea + 8, !fill && pb > eb + 8];
    const start = has[0] ? pa + gap : ea; const end = size - (has[1] ? pb + gap : eb); const len = end - start;
    return Array.from({ length: count }, (_, i) => {
      let n = i - at; if (set.ends === 'wrap' && count > 2) { if (n > count / 2) n -= count; if (n < -(count - 1) / 2) n += count; }
      const before = n < 0; const far = Math.abs(n); const room = before ? pa - ea : pb - eb;
      let from = start; let l = len; let hidden = far > 1 || (far === 1 && !has[before ? 0 : 1]);
      if (far === 1 && !hidden) {
        if (set.sides === 'fit') { from = before ? ea : end + gap; l = room; }
        else if (!before && beside && !up && set.shared === 'narrow') { l = Math.max(room, Math.min(420, len)); from = size - eb - l; }
        else if (!before && beside && !up) from = size - eb - len;
        else if (before && (up || set.sides === 'leading')) from = ea;
        else from = before ? start - len - gap : end + gap;
      }
      return { ...(up ? { x: area.x, y: from, w: area.w, h: l } : { x: from, y: area.y, w: l, h: area.h }), n, hidden };
    });
  }
  const besideRight = (d) => { const all = D().displays; const i = all.indexOf(d); return i >= 0 && i < all.length - 1; };
  function splitMain(f, kind, g) {
    const halfW = (f.w - g.horizontal) / 2; const halfH = (f.h - g.vertical) / 2; const big = (f.w - g.horizontal) * 0.64;
    if (kind === 'top-and-bottom') return [{ ...f, h: halfH }, { ...f, y: f.y + halfH + g.vertical, h: halfH }];
    if (kind === 'halves') return [{ ...f, w: halfW }, { ...f, x: f.x + halfW + g.horizontal, w: halfW }];
    if (kind === 'main-and-two') return [{ ...f, w: big }, { ...f, x: f.x + big + g.horizontal, w: f.w - big - g.horizontal, h: halfH }, { ...f, x: f.x + big + g.horizontal, y: f.y + halfH + g.vertical, w: f.w - big - g.horizontal, h: halfH }];
    return [f];
  }
  function windowFrames(d, w, layout, count, barOn) {
    const g = gapsFor(d.id); const { w: W, h: H } = workArea(d, barOn);
    const ax = g.left; const ay = g.top; const aw = W - g.left - g.right; const ah = H - g.top - g.bottom;
    const frames = [];
    if (layout === 'zones') {
      const z = wsZones(w, d.id); const cols = z.cols; const portrait = d.portrait;
      const n = cols.length - 1;
      for (let i = 0; i < n; i++) {
        const a = cols[i]; const b = cols[i + 1];
        const gi = (portrait ? g.vertical : g.horizontal) / 2;
        if (portrait) frames.push({ x: ax, y: ay + a * ah + (i ? gi : 0), w: aw, h: (b - a) * ah - (i ? gi : 0) - (i < n - 1 ? gi : 0), zone: i + 1 });
        else frames.push({ x: ax + a * aw + (i ? gi : 0), y: ay, w: (b - a) * aw - (i ? gi : 0) - (i < n - 1 ? gi : 0), h: ah, zone: i + 1 });
      }
      return frames;
    }
    if (count <= 0) return frames;
    if (layout === 'scrolling') {
      const per = MAIN_FITS[D().tiling.scrolling.zones]; const stops = Math.ceil(count / per); const at = stops > 2 ? 1 : 0;
      const all = scrollFrames(d, { W, H, g, peek: peekFor(d.id), count: stops, at, beside: besideRight(d) });
      const out = all.map((f, i) => ({ f, i })).filter(({ f }) => !f.hidden && f.n).sort((a, b) => a.f.n - b.f.n).map(({ f }) => ({ ...f, idx: f.n < 0 ? per : per + 1 }));
      splitMain(all[at], D().tiling.scrolling.zones, g).slice(0, count).reverse().forEach((f, i, a) => out.push({ ...f, idx: a.length - 1 - i }));
      return out;
    }
    if (layout === 'accordion') {
      const off = D().tiling.accordion; const shown = Math.min(count, 4);
      for (let i = shown - 1; i >= 0; i--) frames.push({ x: ax + i * off, y: ay, w: aw - (shown - 1) * off, h: ah, idx: i });
      return frames;
    }
    const shown = Math.min(count, 4);
    if (shown === 1) return [{ x: ax, y: ay, w: aw, h: ah, idx: 0 }];
    const gh = g.horizontal; const gv = g.vertical;
    if (d.portrait) {
      const top = (ah - gv) / 2; frames.push({ x: ax, y: ay, w: aw, h: top, idx: 0 });
      const rest = shown - 1; const each = (aw - gh * (rest - 1)) / rest;
      for (let i = 0; i < rest; i++) frames.push({ x: ax + i * (each + gh), y: ay + top + gv, w: each, h: top, idx: i + 1 });
      return frames;
    }
    const left = (aw - gh) / 2; frames.push({ x: ax, y: ay, w: left, h: ah, idx: 0 });
    const rest = shown - 1; const each = (ah - gv * (rest - 1)) / rest;
    for (let i = 0; i < rest; i++) frames.push({ x: ax + left + gh, y: ay + i * (each + gv), w: left, h: each, idx: i + 1 });
    return frames;
  }
  // opts: { w: shown workspace, parts: map buttons, mini, focusOn, barOn, numbersFor }
  function drawScreen(d, opts = {}) {
    const barOn = opts.barOn ?? (D().bar.enabled && !opts.mini);
    const { barPt } = workArea(d, barOn);
    const w = opts.w;
    const layout = wsLayout(w, d.id);
    const apps = w ? w.windows : (D().workspaces.length ? [] : ['Safari', 'Ghostty']);
    const frames = windowFrames(d, w, layout, apps.length, barOn);
    const X = (v) => pct((v / d.w) * 100); const Yp = (v) => pct((v / (d.h - barPt)) * 100);
    const paused = D().paused;
    let out = '';
    if (barOn) {
      const conf = D().bar.displays[d.id] || D().bar.displays.builtin;
      const on = conf.widgets.filter((x) => x.enabled).map((x) => x.id);
      const nums = wsOn(d.id);
      const shownId = w?.id;
      const chip = (id, text) => `<span class="dd-read">${text}</span>`;
      const left = on.filter((id) => id === 'frontApp' || id === 'ai').map((id) => chip(id, id === 'ai' ? 'AI' : 'App', WIDGET_NAME[id])).join('');
      const right = on.filter((id) => !['frontApp', 'ai', 'workspaces'].includes(id)).map((id) => chip(id, { cpu: 'CPU', memory: 'MEM', battery: '100%', volume: 'VOL', clock: '09:41' }[id], WIDGET_NAME[id])).join('');
      const numbers = on.includes('workspaces') && nums.length ? `<span class="dd-nums">${numsMarkup(nums, shownId, d.notched)}</span>` : '';
      out += `<div class="dd-bar" style="height:${pct((barPt / d.h) * 100)}">${opts.parts ? `<button type="button" class="map-part dd-bar-body" data-k="mapb-${d.id}" data-cb="${cb(() => selectDisplay(d.id, 'dsp-bar'))}" aria-label="${esc(`Workspace bar on ${d.name}`)}" title="${esc(`Workspace bar on ${d.name}`)}"></button>` : ''}<span class="dd-side">${left}</span>${numbers}<span class="dd-side r">${right}</span></div>`;
    } else if (opts.parts && !D().bar.enabled) {
      out += `<div class="dd-bar off" style="height:${pct((34 / d.h) * 100)}"><button type="button" class="map-part dd-bar-body" data-k="mapb-${d.id}" data-cb="${cb(() => selectDisplay(d.id, 'dsp-bar'))}" aria-label="Workspace bar is off" title="Workspace bar is off"></button></div>`;
    }
    out += `<div class="dd-area" style="top:${pct((barPt / d.h) * 100)}">`;

    if (layout === 'zones') {
      frames.forEach((f, i) => {
        const app = apps[i];
        const extra = i === 0 && apps.length > frames.length ? apps.length - frames.length : 0;
        const style = `left:${X(f.x)};top:${Yp(f.y)};width:${X(f.w)};height:${Yp(f.h)}`;
        if (!app) { out += `<span class="dd-zone" style="${style}"><b>${f.zone}</b></span>`; return; }
        out += winEl(d, { ...f, idx: i }, app, extra, style, i === 0 && opts.focusOn, paused, opts);
      });
    } else {
      frames.forEach((f, i) => {
        const app = apps[f.idx];
        const extra = i === frames.length - 1 && apps.length > frames.length ? apps.length - frames.length : 0;
        const style = `left:${X(f.x)};top:${Yp(f.y)};width:${X(f.w)};height:${Yp(f.h)}`;
        out += winEl(d, f, app, extra, style, f.idx === 0 && opts.focusOn, paused, opts);
      });
      if (!apps.length && !opts.mini) out += `<span class="dd-empty">${w ? `No windows on ${esc(w.name)}` : 'No windows'}</span>`;
    }
    out += '</div>';
    return out;
  }
  function numsMarkup(nums, shownId, notched) {
    const one = (x) => `<i class="${x.id === shownId ? 'on' : ''}">${wsIndex(x) + 1}</i>`;
    if (!notched) return nums.map(one).join('');
    const half = Math.ceil(nums.length / 2);
    return `${nums.slice(0, half).map(one).join('')}<b class="dd-cam"></b>${nums.slice(half).map(one).join('')}`;
  }
  function winEl(d, f, app, extra, style, focus, paused, opts) {
    const title = opts.mini ? '' : `<span class="dd-app">${esc(app)}${extra ? ` +${extra}` : ''}</span>`;
    const cls = `dd-win${focus ? ' focus' : ''}${focus && paused ? ' paused' : ''}`;


    return `<span class="${cls}" style="${style}">${title}</span>`;
  }
  function drawDisplay(d, opts = {}) {
    const ratio = `${d.w} / ${d.h}`;
    return `<div class="dd${d.builtIn ? ' laptop' : ''}${d.portrait ? ' portrait' : ''}${opts.mini ? ' mini' : ''}" style="aspect-ratio:${ratio}${opts.maxH ? `;width:min(100%, ${Math.round(opts.maxH * d.w / d.h)}px)` : ''}">
      ${opts.parts ? `<button type="button" class="map-part dd-bezel" data-k="mapd-${d.id}" aria-pressed="${!!opts.pressed}" data-cb="${cb(() => selectDisplay(d.id))}" aria-label="${esc(`${d.name}${d.main ? ', main display' : ''}`)}" title="${esc(d.name)}"></button>` : '<span class="dd-bezel"></span>'}
      <div class="dd-screen">${d.notched && !opts.mini ? '<span class="dd-notch"></span>' : ''}${drawScreen(d, opts)}</div>
    </div>${opts.mini ? '' : d.builtIn ? '<span class="dd-base" aria-hidden="true"></span>' : '<span class="dd-stand" aria-hidden="true"><i></i><b></b></span>'}`;
  }

  // ---------------------------------------------------------------- bar preview
  function barPreview(values, { d = mainDisplay(), layout = 'auto', widgets = null, cls = '', current = 0, tall = false } = {}) {
    const v = values;
    const conf = D().bar.displays[d.id] || D().bar.displays.builtin;
    const on = (widgets || conf.widgets).filter((x) => x.enabled).map((x) => x.id);
    const notched = !!d.notched;
    const lay = layout === 'auto' ? 'capsules' : layout;
    const nums = (wsOn(d.id).length ? wsOn(d.id) : D().workspaces).slice(0, 9);
    const n = nums.length ? nums.map((w) => wsIndex(w) + 1) : [1, 2, 3];
    const cur = Math.max(0, nums.findIndex((w) => w.id === (activeOn(d.id)?.id)));
    const item = (id) => `<span class="bp-item k-${id}">${({
      frontApp: `${ic('app')}Ghostty`, ai: '<i class="bp-ring"></i>62%', cpu: '<b>CPU</b>12%', memory: '<b>MEM</b>48%',
      battery: '<i class="bp-batt"></i>100%', volume: '<b>VOL</b>60', clock: 'Fri 11 Dec 09:41',
    })[id] || ''}</span>`;
    const left = on.filter((id) => id === 'frontApp' || id === 'ai');
    const right = on.filter((id) => !['frontApp', 'ai', 'workspaces'].includes(id));
    const group = (ids, side) => {
      if (!ids.length) return '';
      if (v.group === 'separate' || v.group === 'tabs') return ids.map((id) => `<span class="bp-cap k-${id}">${item(id)}</span>`).join('');
      return `<span class="bp-cap${v.group === 'tray' ? ' tray' : ''}${v.dividers ? ' div' : ''}">${ids.map(item).join('')}</span>`;
    };
    const showNums = on.includes('workspaces');
    const slots = (from, to) => n.slice(from, to).map((x, i) => `<i class="${i + from === cur ? 'on' : ''}">${x}</i>`).join('');
    const numbers = showNums ? `<span class="bp-nums">${slots(0, n.length)}</span>` : '';
    const atNotch = showNums && (v.wsPlace === 'notch' || (v.wsPlace === 'auto' && notched));
    const half = Math.ceil(n.length / 2);
    const cam = notched || v.extCam ? '<span class="bp-cam"></span>' : '<span class="bp-cam none"></span>';
    const sleeve = `<span class="bp-sleeve"><span class="bp-nums">${slots(0, half)}</span>${cam}<span class="bp-nums">${slots(half, n.length)}</span></span>`;
    const style = [
      `--capH:${v.capH}px`, `--capR:${v.capR}px`, `--gap:${v.gap}px`, `--capPad:${v.capPad}px`, `--itemGap:${v.itemGap}px`, `--inset:${v.inset}px`,
      `--edge:${v.edge}px`, `--size:${v.size}px`, `--weight:${v.weight}`, `--tracking:${v.tracking}em`, `--blur:${v.blur}px`, `--tint:${v.tint}`,
      `--sat:${v.sat}`, `--rim:${v.rim}`, `--edgeA:${v.edgeA}`, `--shadow:${v.shadow}`, `--spec:${v.spec}`, `--flare:${v.flare}px`, `--sleeveR:${v.sleeveR}px`,
      `--sleevePad:${v.sleevePad}px`, `--camPad:${v.camPad}px`, `--slot:${v.slot}px`, `--slotH:${v.slotH}px`, `--slotR:${v.slotR}px`, `--extH:${v.extH}px`,
      `--speed:${v.speed}`, `--stagger:${v.stagger}ms`,
    ].join(';');
    const classes = `bp ${cls} t-${v.theme} g-${v.group} ink-${v.ink} f-${v.font} n-${v.nums} cur-${v.cur} sl-${v.sleeve} lay-${lay} cap-${v.capAlign} rail-${v.railAlign}${notched ? ' notched' : ' external'}${tall || lay.startsWith('rail') ? ' tall' : ''}${atNotch ? ' ws-notch' : ' ws-left'}${v.extCam ? ' extcam' : ''}`;
    let body;
    if (lay.startsWith('rail')) {
      body = `<div class="bp-rail">${numbers}${[...left, ...right].map((id) => `<span class="bp-cap">${item(id)}</span>`).join('')}</div>${notched ? '<div class="bp-notch"><span class="bp-cam"></span></div>' : ''}`;
    } else if (lay === 'full') {
      body = `<div class="bp-full">${atNotch ? '' : numbers}${left.map(item).join('')}<span class="bp-spacer"></span>${right.map(item).join('')}</div>${atNotch ? `<div class="bp-notch">${sleeve}</div>` : notched ? '<div class="bp-notch"><span class="bp-cam"></span></div>' : ''}`;
    } else {
      const wing = lay === 'centre-wing';
      const mid = atNotch ? `<div class="bp-notch">${sleeve}</div>` : notched ? '<div class="bp-notch"><span class="bp-cam"></span></div>' : '<span></span>';
      body = `<div class="bp-row${wing || v.capAlign === 'notch' ? ' hug' : ''}"><span class="bp-side l">${!atNotch ? numbers : ''}${group(left, 'l')}</span>${mid}<span class="bp-side r">${group(right, 'r')}</span></div>`;
    }
    return `<div class="${classes}" style="${style}" data-live-bar><div class="bp-wall"></div>${body}</div>`;
  }

  // ---------------------------------------------------------------- focus highlight preview
  function focusMark(f, rect, { thumb = false, colorVar = 'var(--c1)', serial = 0 } = {}) {
    if (f.mark === 'none') return '';
    const width = thumb ? Math.min(f.width, 4) : f.width;
    const off = f.placement === 'outside' ? width + 1 : f.placement === 'center' ? width / 2 : 0;
    const r = f.roundness === 'auto' ? (thumb ? 6 : 10) + off : (thumb ? f.roundness / 2 : f.roundness) + (f.placement === 'outside' ? width : 0);
    const color = f.color === 'accent' ? 'var(--accent)' : f.color === 'system' ? '#0a84ff' : f.color === 'desk' ? colorVar : f.color;
    const style = `${markBox(rect, off)};--hl-color:${color};--hl-w:${width}px;--hl-r:${r}px;--hl-o:${f.opacity / 100};--hl-blend:${(f.blend || 0) / 100}`;
    const paused = D().paused ? ' hl-paused' : '';
    const motion = !thumb && f.motion === 'flash' && serial ? ' hl-flash' : !thumb && f.motion === 'glide' ? ' hl-glide' : '';
    const k = thumb ? '' : ' data-mark';
    if (f.mark === 'corners') return `<span class="hl-mark${paused}${motion}"${k} style="${style}"><span class="hl-c tl"></span><span class="hl-c tr"></span><span class="hl-c bl"></span><span class="hl-c br"></span></span>`;
    if (f.mark === 'tag') return `<span class="hl-mark hl-tag${paused}${motion}"${k} style="${style}"><span class="hl-tab"></span></span>`;
    return `<span class="hl-mark hl-${f.mark}${paused}${motion}"${k} style="${style}"></span>`;
  }
  const markBox = (r, off) => `left:calc(${r.x}% - ${off}px);top:calc(${r.y}% - ${off}px);width:calc(${r.w}% + ${off * 2}px);height:calc(${r.h}% + ${off * 2}px)`;
  function focusRects(thumb, moved) {
    const a = thumb ? { x: 14, y: 34, w: 60, h: 52 } : { x: 10, y: 28, w: 52, h: 58 };
    const b = thumb ? { x: 48, y: 11, w: 50, h: 44 } : { x: 44, y: 10, w: 46, h: 52 };
    return moved ? { focused: b, other: a } : { focused: a, other: b };
  }
  function focusScene(f, { thumb = false, moved = false, serial = 0 } = {}) {
    const { focused, other } = focusRects(thumb, moved);
    const box = (r) => `left:${r.x}%;top:${r.y}%;width:${r.w}%;height:${r.h}%`;
    const win = (r, cls, z, extra = '') => `<div class="focus-window${cls}"${extra} style="${box(r)};z-index:${z}"><span class="focus-window-bar"></span><span class="focus-window-text"></span></div>`;
    const enabled = D().focus.enabled || thumb;
    const dim = enabled && f.dimOthers ? `<span class="hl-dimming" data-dim style="--hl-dim:${f.dimOthers / 100};${box(focused)};border-radius:${thumb ? 5 : 8}px;z-index:2"></span>` : '';
    return `${win(other, ' other', 1, ' data-other')}${dim}${win(focused, '', 3, ' data-focused')}${enabled ? `<span class="wp-mark-layer">${focusMark(f, focused, { thumb, serial })}</span>` : ''}`;
  }
  // Moves the mark in place, so Glide can transition and Flash can replay.
  function moveFocusLive() {
    const ui = S.ui; const f = D().focus; const box = $('[data-live-focus]'); if (!box) return;
    ui.focusMoved = !ui.focusMoved; ui.focusSerial++;
    const { focused, other } = focusRects(false, ui.focusMoved);
    const place = (el, r) => { if (el) { el.style.left = `${r.x}%`; el.style.top = `${r.y}%`; el.style.width = `${r.w}%`; el.style.height = `${r.h}%`; } };
    place($('[data-focused]', box), focused); place($('[data-other]', box), other); place($('[data-dim]', box), focused);
    const mark = $('[data-mark]', box);
    if (!mark) return;
    const width = f.width; const off = f.placement === 'outside' ? width + 1 : f.placement === 'center' ? width / 2 : 0;
    if (f.motion === 'flash') { const layer = mark.parentElement; layer.innerHTML = focusMark(f, focused, { serial: ui.focusSerial }); return; }
    mark.style.left = `calc(${focused.x}% - ${off}px)`; mark.style.top = `calc(${focused.y}% - ${off}px)`;
    mark.style.width = `calc(${focused.w}% + ${off * 2}px)`; mark.style.height = `calc(${focused.h}% + ${off * 2}px)`;
  }

  // ---------------------------------------------------------------- spacing preview
  function spacingPreview() {
    const ui = S.ui.preview; const did = ui.display || mainDisplay().id; const d = display(did) || mainDisplay();
    const g = gapsFor(d.id); const layout = ui.layout === 'default' ? displayLayout(d.id) : ui.layout;
    const W = d.w; const H = d.h; const r = W / 160;
    const area = { x: g.left, y: g.top, w: W - g.left - g.right, h: H - g.top - g.bottom };
    let tiles = '';
    if (layout === 'accordion') {
      const off = D().tiling.accordion;
      [0, 1, 2].forEach((i) => {
        const front = String(i + 1) === ui.front;
        tiles += `<rect class="ws-preview-tile ${front ? 'front' : 'back'}" x="${area.x + i * off}" y="${area.y}" width="${area.w - 2 * off}" height="${area.h}" rx="${r}" ${front ? 'data-front' : ''}/>`;
      });
      const order = tiles.split('/>').filter(Boolean).map((t) => `${t}/>`);
      tiles = order.filter((t) => !t.includes('data-front')).join('') + order.filter((t) => t.includes('data-front')).join('');
    } else if (layout === 'scrolling') {
      const all = scrollFrames(d, { W, H, g, peek: peekFor(d.id), count: 3, at: 1, beside: besideRight(d) });
      const rect = (f, cls) => `<rect class="ws-preview-tile ${cls}" x="${f.x}" y="${f.y}" width="${f.w}" height="${f.h}" rx="${r}"/>`;
      tiles = all.filter((f) => f.n && !f.hidden).map((f) => rect(f, 'back')).join('') + splitMain(all[1], D().tiling.scrolling.zones, g).map((f) => rect(f, 'front')).join('');
    } else if (layout === 'zones') {
      const z = displayZones(d.id).cols; const n = z.length - 1;
      for (let i = 0; i < n; i++) {
        const gi = (d.portrait ? g.vertical : g.horizontal) / 2;
        if (d.portrait) tiles += `<rect class="ws-preview-tile" x="${area.x}" y="${area.y + z[i] * area.h + (i ? gi : 0)}" width="${area.w}" height="${(z[i + 1] - z[i]) * area.h - (i ? gi : 0) - (i < n - 1 ? gi : 0)}" rx="${r}"/>`;
        else tiles += `<rect class="ws-preview-tile" x="${area.x + z[i] * area.w + (i ? gi : 0)}" y="${area.y}" width="${(z[i + 1] - z[i]) * area.w - (i ? gi : 0) - (i < n - 1 ? gi : 0)}" height="${area.h}" rx="${r}"/>`;
      }
    } else {
      const col = (area.w - g.horizontal) / 2; const row = (area.h - g.vertical) / 2; const fs = Math.max(W, H) / 30;
      tiles = `<rect class="ws-preview-tile" x="${area.x}" y="${area.y}" width="${col}" height="${area.h}" rx="${r}"/>
        <rect class="ws-preview-tile" x="${area.x + col + g.horizontal}" y="${area.y}" width="${col}" height="${row}" rx="${r}"/>
        <rect class="ws-preview-tile" x="${area.x + col + g.horizontal}" y="${area.y + row + g.vertical}" width="${col}" height="${row}" rx="${r}"/>
        <text x="${area.x + col + g.horizontal / 2}" y="${area.y + area.h / 2}" class="ws-gap-label" text-anchor="middle" dominant-baseline="middle" font-size="${fs}">${g.horizontal}</text>
        <text x="${area.x + col + g.horizontal + col / 2}" y="${area.y + row + g.vertical / 2}" class="ws-gap-label" text-anchor="middle" dominant-baseline="middle" font-size="${fs}">${g.vertical}</text>`;
    }
    return `<div class="ws-preview wp-spacing-preview${d.portrait ? ' portrait' : ''}" role="img" aria-label="${esc(`${d.name}: ${LAYOUT_NAME[layout]}, ${g.horizontal} side by side, ${g.vertical} stacked, ${g.top} top, ${g.bottom} bottom, ${g.left} left, ${g.right} right`)}" data-live-spacing>
      ${['top', 'bottom', 'left', 'right'].map((s) => `<span class="ws-preview-edge ${s}">${g[s]} ${s}</span>`).join('')}
      <svg viewBox="0 0 ${W} ${H}" aria-hidden="true"><rect class="ws-preview-screen" x="0" y="0" width="${W}" height="${H}" rx="${W / 80}"/>${tiles}</svg></div>`;
  }

  // ---------------------------------------------------------------- zone thumbnail
  function zoneThumb(z, { portrait = false, large = false } = {}) {
    const n = z.cols.length - 1;
    const parts = Array.from({ length: n }, (_, i) => {
      const a = z.cols[i] * 100; const b = z.cols[i + 1] * 100;
      return portrait ? `<i style="left:4%;right:4%;top:calc(${a}% + 3%);height:calc(${b - a}% - 6%)"></i>` : `<i style="top:6%;bottom:6%;left:calc(${a}% + 2%);width:calc(${b - a}% - 4%)"></i>`;
    }).join('');
    return `<span class="zone-thumbnail${portrait ? ' portrait' : ''}${large ? ' large' : ''}" aria-hidden="true"><span>${parts}</span></span>`;
  }

  // ---------------------------------------------------------------- toolbar, study strip, management strip
  function renderStudy() {
    const b = (label, on, fn, k) => `<button type="button" aria-pressed="${on}" data-k="${k}" data-study="${fn}">${label}</button>`;
    $('#study').innerHTML = `<span class="st-title"><b>Workspaces page study</b> · Combined, with Scrolling</span>
      <span class="st-group" role="group" aria-label="Theme"><span>Theme</span>${b('Dark', S.theme === 'dark', 'theme:dark', 'st-dark')}${b('Light', S.theme === 'light', 'theme:light', 'st-light')}</span>
      <span class="st-group" role="group" aria-label="Scenario"><span>Scenario</span>${[['one', 'One display'], ['three', 'Three displays'], ['problems', 'Problems'], ['paused', 'Paused'], ['first', 'First run']].map(([v, t]) => b(t, S.scenario === v, `scenario:${v}`, `st-${v}`)).join('')}</span>
      <span class="st-addr" title="This page’s address">${esc(routeHash().split('?')[0])}</span>`;
  }
  function renderToolbar() {
    $('#toolbar').innerHTML = `<div class="tb-left"><span class="logo" role="img" aria-label="Nimble" style="--logo:18px">${MARK}<span class="logo-word" aria-hidden="true">n<span class="logo-i">ı<i></i></span>mble</span></span></div>
      <div class="seg" role="navigation" aria-label="Sections"><button type="button" aria-current="page" aria-pressed="true">Workspaces</button><button type="button" data-cb-static="benches">Benches</button><button type="button" data-cb-static="leaders">Leader Cuts</button></div>
      <div class="tb-right"><div class="tb-status" role="group" aria-label="Your leaders"><span class="tb-label">Leaders</span>
        <button type="button" class="tb-lead" aria-label="Right Command leader" data-cb-static="leaders"><span class="live"></span><kbd class="kc xs">Right ⌘</kbd></button>
        <button type="button" class="tb-lead" aria-label="Hyper leader" data-cb-static="leaders"><span class="live"></span><kbd class="kc xs hyper-keycap">✦ Hyper</kbd></button></div>
        <button type="button" class="gear" aria-label="Settings" data-cb-static="settings">${ic('gear')}</button>
        <button type="button" class="tb-ver" aria-label="Nimble 0.61.2, Edge channel" data-cb-static="updates"><span class="mono">0.61.2</span><span class="chan edge">Edge</span></button></div>`;
  }
  function renderStrip() {
    const d = D(); const el = $('#mgmt');
    const displays = d.displays.length;
    if (!d.managing) {
      el.className = 'ws-strip wp-strip off';
      el.innerHTML = `<div class="wp-strip-text"><strong role="status"><span class="ws-muted" aria-hidden="true">○ </span>Window management is off</strong><span class="ws-muted">${d.workspaces.length ? 'Nothing moves until you turn it on.' : 'With no Workspaces, each display tiles as one group.'}</span></div>
        <div class="ws-actions"><button type="button" class="btn ink" id="mg-on" data-cb="${cb(() => { d.managing = true; d.paused = false; toast('Managing windows'); })}">Turn on</button>${stripMenu()}</div>`;
      return;
    }
    if (d.paused) {
      el.className = 'ws-strip wp-strip paused';
      el.innerHTML = `<div class="wp-strip-text"><strong role="status"><span class="ws-muted" aria-hidden="true">‖ </span>Paused</strong><span class="ws-muted">Windows stay where they are. Workspace and window keys wait until you resume. Events keep running.</span></div>
        <div class="ws-actions"><button type="button" class="btn ink" id="mg-resume" data-cb="${cb(() => { d.paused = false; toast('Managing windows again'); })}">Resume</button>${stripMenu()}</div>`;
      return;
    }
    el.className = 'ws-strip wp-strip';
    el.innerHTML = `<div class="wp-strip-text"><strong role="status"><span class="ws-state" aria-hidden="true">● </span>Managing windows</strong><span class="ws-muted">${plural(displays, 'display')} · ${plural(windowsTiled(), 'window')} tiled</span></div>
      <div class="ws-actions"><button type="button" class="btn" id="mg-pause" data-cb="${cb(() => { d.paused = true; })}">Pause</button>${stripMenu()}</div>`;
  }
  const stripMenu = () => menu('More window management actions', 'More', [
    ...(D().managing ? [{ label: 'Turn off', onSelect: () => { D().managing = false; } }] : []),
    ...(D().managing ? [{ label: 'Restore positions…', onSelect: () => openDialog('restore') }] : []),
    { label: 'Bring all windows back', onSelect: () => toast('All windows are back in view.') },
    { label: 'Show setup guide', sep: true, onSelect: () => { S.ui.guide = true; go('displays'); } },
    { label: 'Open configuration', onSelect: () => toast('Opened tiling.toml in your editor.') },
  ], { k: 'mg-more' });

  // ---------------------------------------------------------------- navigation
  function renderNav() {
    const d = D(); const r = S.route;
    const cur = (page, ws) => (r.page === page && (!ws || r.ws === ws) ? 'aria-current="page"' : '');
    const nv = (page, icon, title, sub, warn = false, extra = '') => `<button type="button" class="nv" id="nv-${page}" data-go="${page}" ${cur(page)} aria-label="${esc(`${title}. ${sub}`)}" title="${esc(title)}">
      <span class="nv-icon">${ic(icon)}${warn ? '<i class="nv-dot" aria-hidden="true"></i>' : ''}</span><span class="nv-text"><strong>${esc(title)}</strong><small class="${warn ? 'ws-warn' : ''}">${esc(sub)}</small></span>${extra}</button>`;
    const away = d.away.length;
    const desk = nv('displays', 'display', 'Displays', away ? `${plural(away, 'display')} not connected` : `${plural(d.displays.length, 'display')} · ${plural(windowsTiled(), 'window')}`, !!away);
    const multi = d.displays.length > 1;
    const rows = d.workspaces.map((w, i) => {
      const { d: on, waiting } = shownOn(w);
      const focused = d.focused === w.id;
      const status = waiting ? `↪ Waiting for ${waiting.name}` : [focused ? '● Focused' : null, multi ? on.name : null, w.windows.length ? plural(w.windows.length, 'window') : 'No windows'].filter(Boolean).join(' · ');
      const key = chord(`switch:${w.id}`);
      return `<li><button type="button" class="nv nv-ws${S.ui.drag && S.ui.drag.over === w.id ? ' drop' : ''}" id="nv-ws-${w.id}" data-go="workspace" data-ws="${w.id}" draggable="true" ${cur('workspace', w.id)}
        aria-label="${esc(`${w.name}, Workspace ${i + 1} of ${d.workspaces.length}. ${status.replace('● ', '')}`)}" aria-description="Drag, or press ⌥ ↑ or ⌥ ↓, to reorder." title="${esc(w.name)}">
        <span class="ws-plate nv-plate" style="background:${plateVar(w, i)}">${i + 1}</span>
        <span class="nv-text"><strong>${esc(w.name)}</strong><small class="${waiting ? 'ws-warn' : ''}">${focused && !waiting ? '<span class="ws-state">●</span> ' : ''}${esc(status.replace('● ', ''))}</small></span>
        ${key ? kc(key, 'xs nv-key') : ''}</button></li>`;
    }).join('');
    const conflictsN = conflicts().size;
    const failed = hookFailed();
    const rules = d.rules.length;
    const t = d.tiling;
    const ownDisplays = Object.keys(t.displays).filter((id) => t.displays[id].layout).length;
    const fc = focusChoice();
    $('#nav').innerHTML = `${desk}
      <div class="nv-h"><span>Workspaces</span>${d.workspaces.length ? `<button type="button" class="icon-btn nv-new" id="nv-new" aria-label="New Workspace" title="New Workspace" data-cb="${cb(() => openDialog('new-workspace'))}">${ic('plus')}</button>` : ''}</div>
      ${d.workspaces.length ? `<ul class="nv-list" aria-label="Workspaces">${rows}</ul>` : `<button type="button" class="nv nv-add" id="nv-add" data-cb="${cb(() => openDialog('new-workspace'))}"><span class="nv-icon">${ic('plus')}</span><span class="nv-text"><strong>New Workspace</strong><small>Name, colour and display</small></span></button>`}
      <div class="nv-h"><span>Everywhere</span></div>
      ${nv('layout', 'tiles', 'Layout and spacing', `${LAYOUT_NAME[t.layout]}${ownDisplays ? ` · ${plural(ownDisplays, 'display')} ${ownDisplays === 1 ? 'differs' : 'differ'}` : t.anim.on ? ' · Animated' : ''}`)}
      ${nv('bar', 'menu', 'Workspace bar', d.bar.enabled ? `On · ${d.bar.preset}` : 'Off')}
      ${nv('focus', 'capture', 'Focus highlight', d.focus.enabled ? fc.name : 'Off')}
      ${nv('keys', 'key', 'Keys', conflictsN ? `${conflictsN} keys conflict` : keyCount() ? `${keyCount()} set` : 'None set', !!conflictsN)}
      ${nv('rules', 'exclude', 'App rules', rules ? plural(rules, 'rule') : 'No rules')}
      ${nv('events', 'play', 'Events', failed ? `${failed} failed` : hookCount() ? `${hookCount()} set` : 'None set', !!failed)}`;
  }

  // ---------------------------------------------------------------- pages
  function head(title, { sub = '', scopeTag = '', tools = '' } = {}) {
    return `<header class="wp-head"><div class="wp-title"><h1 tabindex="-1">${title}</h1>${scopeTag}${sub ? `<span class="wp-sub">${sub}</span>` : ''}</div><div class="wp-head-tools">${tools}${savedStatus()}</div></header>`;
  }

  // The map: every display at one scale. It only selects. Shared by Displays and a Workspace, so it never jumps between them.
  const selectedDisplay = () => display(S.route.display) || (D().focused ? shownOn(wsById(D().focused)).d : mainDisplay());
  function selectDisplay(id, flash = null) {
    if (S.route.page !== 'displays') { go('displays', { display: id, flash }); return; }
    S.route.display = id; S.flash = flash;
    setTimeout(() => {
      if (S.flash) document.getElementById(S.flash)?.scrollIntoView({ block: 'nearest', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
      S.flash = null;
    }, 0);
  }
  function mapStage({ sel, ws = null }) {
    const d = D(); const many = d.displays.length + d.away.length > 1;
    const state = (x) => (!many ? '' : x.id === sel ? ' on' : ' dim');
    const chips = (items, waiting) => items.map((s) => {
      const i = wsIndex(s); const named = s.name !== String(i + 1);
      return `<li ${waiting ? '' : `draggable="true" data-chip="${s.id}"`}><button type="button" class="map-part map-chip" data-k="chip-${waiting ? 'w-' : ''}${s.id}" data-go="workspace" data-ws="${s.id}" aria-pressed="${s === ws && !waiting}" aria-label="${esc(`${named ? `${s.name}, Workspace ${i + 1}` : `Workspace ${i + 1}`}${waiting ? ', waiting' : ''}`)}" title="${esc(s.name)}${many && !waiting ? ' · drag to another display to move it' : ''}"><span class="ws-plate small" style="background:${plateVar(s, i)}">${i + 1}</span>${named ? esc(s.name) : ''}</button></li>`;
    }).join('');
    const shown = d.displays.map((x) => {
      const w = ws && x.id === sel ? ws : activeOn(x.id);
      const lay = wsLayout(w, x.id);
      return `<div class="dk-disp${state(x)}" data-disp="${x.id}" data-w="${x.w}" data-h="${x.h}">
        <div class="dk-draw">${drawDisplay(x, { w, parts: true, pressed: many && x.id === sel && !ws, focusOn: d.focused && w && w.id === d.focused })}</div>
        <div class="dk-label"><strong>${esc(x.name)}</strong>${x.main ? '<span class="map-tag">Main</span>' : ''}<small>${LAYOUT_NAME[lay]}</small></div>
        <ul class="map-shelf" aria-label="${esc(`Workspaces on ${x.name}`)}">${chips(wsOn(x.id)) || '<li class="dk-none">No Workspaces</li>'}</ul></div>`;
    }).join('');
    const ghosts = d.away.map((x) => `<div class="dk-disp away${state(x)}" data-disp="${x.id}" data-w="${x.w * 0.6}" data-h="${x.h * 0.6}">
        <div class="dk-draw"><button type="button" class="dd away map-part" style="aspect-ratio:${x.w} / ${x.h}" data-k="mapd-${x.id}" aria-pressed="${x.id === sel && !ws}" data-cb="${cb(() => selectDisplay(x.id))}" aria-label="${esc(`${x.name}, not connected`)}"><span>Not connected</span></button></div>
        <div class="dk-label"><strong>${esc(x.name)}</strong></div>
        <ul class="map-shelf" aria-label="${esc(`Waiting for ${x.name}`)}">${chips(d.workspaces.filter((w) => w.display === x.id), true)}</ul></div>`).join('');
    return `<section class="dk-board" id="dk-board" aria-label="Your displays"><div class="dk-row" id="dk-row">${shown}${ghosts}</div></section>`;
  }
  let boardObserver = null;
  function layoutStage() {
    const board = $('#dk-board'); boardObserver?.disconnect(); if (!board) return;
    const main = $('#main');
    const fit = () => {
      const row = $('#dk-row'); if (!row) return;
      const items = $$('.dk-disp', row); const n = items.length;
      const gap = Math.max(12, Math.min(52, board.clientWidth * 0.035));
      row.style.gap = `${gap}px`;
      const W = board.clientWidth - 40 - gap * (n - 1);
      const H = Math.max(112, Math.min(330, main.clientHeight * (main.clientHeight < 620 ? 0.24 : 0.3)));
      const sumW = items.reduce((a, el) => a + +el.dataset.w, 0); const maxH = Math.max(...items.map((el) => +el.dataset.h));
      const scale = Math.min(W * (n > 1 ? 0.94 : 0.86) / sumW, H / maxH);
      items.forEach((el) => {
        const w = Math.floor(+el.dataset.w * scale);
        $('.dk-draw', el).style.width = `${w}px`;
        el.style.maxWidth = `${Math.max(w, Math.floor(W / n))}px`;
      });
    };
    fit();
    let last = `${board.clientWidth} ${main.clientHeight}`;
    boardObserver = new ResizeObserver(() => { const now = `${board.clientWidth} ${main.clientHeight}`; if (now !== last) { last = now; fit(); } });
    boardObserver.observe(board); boardObserver.observe(main);
  }
  // Where a layout comes from, in order. The last level that sets one wins.
  // Shown only when one level overrides another; otherwise the picker already says it all.
  function trail(all) {
    const steps = all.filter((s, i) => s.layout || i === all.length - 1);
    if (steps.filter((s) => s.layout).length < 2) return '';
    let won = 0; steps.forEach((s, i) => { if (s.layout) won = i; });
    return `<ol class="wp-trail" aria-label="Where this layout comes from">${steps.map((s, i) => {
      const body = `<span>${esc(s.name)}</span><b>${s.layout ? LAYOUT_NAME[s.layout] : 'Follows'}</b>`;
      return `<li class="${i === won ? 'won' : ''}" ${i === won ? 'aria-current="true"' : ''}>${s.open ? `<button type="button" data-k="trail-${i}" data-cb="${cb(s.open)}" title="${esc(`Open ${s.title || s.name}`)}">${body}</button>` : `<span class="wp-trail-here">${body}</span>`}</li>`;
    }).join('')}</ol>`;
  }
  const defaultStep = () => ({ name: 'Default', title: 'Layout and spacing', layout: D().tiling.layout, open: () => go('layout', { flash: 'lay-default-card' }) });

  // Displays ---------------------------------------------------------------
  const many1 = (d) => d.displays.length + d.away.length === 1;
  function pageDisplays() {
    const d = D(); const x = selectedDisplay(); const away = d.away.includes(x);
    const sub = many1(d) ? '' : `${plural(d.displays.length, 'display')}${d.displays.length > 1 ? ` · ${esc(mainDisplay().name)} is main` : ''}${d.away.length ? ` · ${d.away.length} not connected` : ''}`;
    const tags = `${x.main ? '<span class="map-tag">Main</span>' : ''}${x.builtIn ? '<span class="map-tag">Built-in</span>' : ''}${x.portrait ? '<span class="map-tag">Portrait</span>' : ''}${away ? '<span class="map-tag warn">Not connected</span>' : ''}<small class="ws-muted">${x.w} × ${x.h}</small>`;
    const deck = away ? awayDeck(x) : `<div class="wp-deck">${displayLayoutCard(x)}${displayGapsCard(x)}${displayBarCard(x)}</div>`;
    return `<div class="wp-page wp-displays">${head('Displays', { sub })}
      ${mapStage({ sel: x.id })}
      ${!d.workspaces.length || S.ui.guide ? guideCard() : ''}
      <section class="wp-sel" aria-labelledby="sel-h"><header class="wp-sel-h"><h2 id="sel-h">${esc(x.name)}</h2><span class="wp-tags">${tags}</span>${scope('display', 'Only this display')}</header>${deck}</section></div>`;
  }
  const setRule = (x, fn) => { const t = D().tiling; t.displays[x.id] = t.displays[x.id] || {}; fn(t.displays[x.id]); saved(); };
  function displayLayoutCard(x) {
    const rule = displayRule(x.id); const z = displayZones(x.id); const lay = displayLayout(x.id);
    const overriding = wsOn(x.id).filter((w) => w.layout || w.displayLayouts[x.id]);
    return `<section class="ws-card wp-card" id="dsp-layout" aria-labelledby="dsp-layout-h"><div class="wp-card-h"><h3 id="dsp-layout-h">Layout</h3></div>
      ${layoutPicker(`Layout on ${x.name}`, rule.layout || null, (v) => {
        if (v === 'zones') { setRule(x, (r) => { r.layout = 'zones'; }); openDialog('zones', { display: x.id }); return; }
        setRule(x, (r) => { if (v) r.layout = v; else delete r.layout; });
      }, { inherit: { title: 'Use the default', layout: D().tiling.layout }, k: `lay-${x.id}`, compact: true })}
      ${lay === 'zones' ? `<div class="wp-zone-line">${zoneThumb(z, { portrait: x.portrait })}<span><strong>${esc(z.name)}</strong><small>${rule.zoneLayout ? `Only ${esc(x.name)}` : 'From the default'} · ${plural(z.cols.length - 1, 'zone')}</small></span><button type="button" class="btn sm" id="zones-${x.id}" data-cb="${cb(() => openDialog('zones', { display: x.id }))}">Edit zones…</button></div>` : ''}
      ${lay === 'scrolling' || rule.peek ? `<div class="wp-field"><span>Side windows${lay === 'scrolling' ? '' : ' in Scrolling'}</span><div class="ws-gap-row">${[0, 1].map((i) => { const def = D().tiling.scrolling.peek; const name = (x.portrait ? ['Above', 'Below'] : ['Left', 'Right'])[i];
        return num(name, rule.peek && rule.peek[i] !== def[i] ? rule.peek[i] : null, (v) => setRule(x, (r) => { const next = [...(r.peek || def)]; next[i] = v === null ? def[i] : v; if (next[0] === def[0] && next[1] === def[1]) delete r.peek; else r.peek = next; }), { k: `peek-${x.id}-${i}`, unit: '%', max: 40, placeholder: def[i], own: !!rule.peek && rule.peek[i] !== def[i], aria: `Shown ${name.toLowerCase()} on ${x.name}, percent` }); }).join('')}</div><small class="ws-muted">How much of each shows. Grey numbers are the default.</small></div>` : ''}
      ${overriding.length ? `<p class="wp-inherit">${ic('info')}<span>${overriding.map((w) => `<button type="button" class="ws-link" data-k="ov-${w.id}" data-go="workspace" data-ws="${w.id}">${esc(w.name)}</button> uses ${LAYOUT_NAME[wsLayout(w, x.id)]}`).join(', ')} instead.</span></p>` : ''}
    </section>`;
  }
  const gapsText = (g) => `${g.horizontal === g.vertical ? g.horizontal : `${g.horizontal} and ${g.vertical}`} between · ${g.top === g.bottom && g.left === g.right && g.top === g.left ? g.top : `${g.top}, ${g.right}, ${g.bottom} and ${g.left}`} around the edge`;
  function displayGapsCard(x) {
    const own = ownGaps(x.id); const shared = sharedGaps();
    const field = (key, label) => num(label, own ? own[key] : null, (v) => setRule(x, (r) => { if (!r.gaps && v === null) return; r.gaps = r.gaps || { ...shared }; r.gaps[key] = v === null ? shared[key] : v; }), { k: `g-${x.id}-${key}`, unit: '', placeholder: shared[key], own: own && own[key] !== shared[key], aria: `${x.name} ${label}` });
    return `<section class="ws-card wp-card" id="dsp-gaps" aria-labelledby="dsp-gaps-h"><div class="wp-card-h"><h3 id="dsp-gaps-h">Gaps</h3><div class="ws-toggle"><span aria-hidden="true">Own gaps</span>${sw(`Own gaps for ${x.name}`, !!own, () => setRule(x, (r) => { if (r.gaps) delete r.gaps; else r.gaps = { ...shared }; }), { k: `own-${x.id}` })}</div></div>
      <div class="ws-gap-diagram wp-gap-diagram" role="group" aria-label="${esc(`Gaps on ${x.name}, in points`)}">
        <div class="ws-gap-edge top">${field('top', 'Top')}</div><div class="ws-gap-edge left">${field('left', 'Left')}</div>
        <div class="ws-gap-screen"><span class="ws-gap-tile first" aria-hidden="true"></span><div class="ws-gap-between across">${field('horizontal', 'Side by side')}</div><span class="ws-gap-tile upper" aria-hidden="true"></span><div class="ws-gap-between down">${field('vertical', 'Stacked')}</div><span class="ws-gap-tile lower" aria-hidden="true"></span></div>
        <div class="ws-gap-edge right">${field('right', 'Right')}</div><div class="ws-gap-edge bottom">${field('bottom', 'Bottom')}</div></div>
      <p class="ws-muted" data-live-gapnote>${gapNote(x)}</p></section>`;
  }
  const gapNote = (x) => (ownGaps(x.id) ? `In points. The default is ${gapsText(sharedGaps())}.` : 'In points. Grey numbers are the default; type one to give this display its own.');
  function displayBarCard(x) {
    const b = D().bar; const conf = b.displays[x.id];
    const flash = S.flash === 'dsp-bar' ? ' wp-flash' : '';
    if (!b.enabled) return `<section class="ws-card wp-card${flash}" id="dsp-bar" aria-labelledby="dsp-bar-h"><div class="wp-card-h"><h3 id="dsp-bar-h">Workspace bar</h3></div><p class="ws-muted">Off on every display.</p><div><button type="button" class="btn" id="dsp-bar-go" data-go="bar">Open Workspace bar</button></div></section>`;
    const move = (i, by) => cb(() => { const a = conf.widgets; [a[i], a[i + by]] = [a[i + by], a[i]]; saved(); });
    const rows = conf.widgets.map((w, i) => `<li class="wp-rd${w.enabled ? '' : ' off'}" draggable="true" data-reading="${x.id}|${i}"><span class="ws-act-grip" aria-hidden="true">${GRIP}</span><span>${WIDGET_NAME[w.id]}</span>
      <button type="button" class="icon-btn" data-k="rd-up-${w.id}" aria-label="Move ${WIDGET_NAME[w.id]} earlier" title="Move earlier" ${i === 0 ? 'disabled' : ''} data-cb="${move(i, -1)}">${ic('up')}</button>
      <button type="button" class="icon-btn" data-k="rd-dn-${w.id}" aria-label="Move ${WIDGET_NAME[w.id]} later" title="Move later" ${i === conf.widgets.length - 1 ? 'disabled' : ''} data-cb="${move(i, 1)}">${ic('down')}</button>
      ${sw(`Show ${WIDGET_NAME[w.id]} on ${x.name}`, w.enabled, (v) => { w.enabled = v; saved(); }, { k: `rd-sw-${w.id}` })}</li>`).join('');
    return `<section class="ws-card wp-card wp-dsp-bar${flash}" id="dsp-bar" aria-labelledby="dsp-bar-h"><div class="wp-card-h"><h3 id="dsp-bar-h">Workspace bar</h3>${dd(`Bar layout on ${x.name}`, conf.layout, BAR_LAYOUTS.map(([v, t]) => ({ v, t })), (v) => { conf.layout = v; saved(); }, { k: `barlay-${x.id}`, cls: 'fit' })}</div>
      <div class="wp-look-pv" aria-hidden="true">${barPreview(look().values, { d: x, layout: conf.layout, cls: 'thumb' })}</div>
      <ul class="wp-rds" aria-label="${esc(`Readings on ${x.name}`)}">${rows}</ul></section>`;
  }
  function awayDeck(x) {
    const d = D(); const waiting = d.workspaces.filter((w) => w.display === x.id); const conf = d.bar.displays[x.id]; const main = mainDisplay();
    const kept = [
      x.gaps && `<li class="wp-row-split"><span><strong>Gaps</strong><small class="ws-muted">${gapsText(x.gaps)}</small></span><button type="button" class="btn sm ghost" id="rm-gaps-${x.id}" data-cb="${cb(() => { const was = x.gaps; delete x.gaps; saved(); toast(`Removed the gaps for ${x.name}`, { undo: () => { x.gaps = was; } }); })}">Remove</button></li>`,
      conf && `<li class="wp-row-split"><span><strong>Workspace bar</strong><small class="ws-muted">${BAR_LAYOUTS.find(([v]) => v === conf.layout)[1]} · ${plural(conf.widgets.filter((y) => y.enabled).length, 'reading')}</small></span></li>`,
    ].filter(Boolean).join('');
    return `<div class="wp-deck two">
      ${waiting.length ? `<section class="ws-card wp-card" aria-labelledby="aw-ws-h"><div class="wp-card-h"><h3 id="aw-ws-h">Waiting Workspaces</h3></div>
        <ul class="wp-kept">${waiting.map((w) => `<li class="wp-row-split"><span class="wp-th"><span class="ws-plate small" style="background:${plateVar(w)}">${wsIndex(w) + 1}</span><span><strong>${esc(w.name)}</strong> <small class="ws-muted">on ${esc(main.name)} for now</small></span></span><button type="button" class="btn sm" id="keep-${w.id}" data-cb="${cb(() => { w.display = main.id; saved(); toast(`Moved ${w.name} to ${main.name}`, { undo: () => { w.display = x.id; } }); })}">Keep it there</button></li>`).join('')}</ul></section>` : ''}
      <section class="ws-card wp-card" aria-labelledby="aw-kept-h"><div class="wp-card-h"><h3 id="aw-kept-h">Kept until you plug it in</h3><button type="button" class="btn sm" id="forget-${x.id}" data-cb="${cb(() => openDialog('forget', { display: x.id }))}">Forget ${esc(x.name)}…</button></div>
        <ul class="wp-kept">${kept || '<li class="ws-muted">Nothing.</li>'}</ul></section></div>`;
  }
  // First run, or Show setup guide in More. Each step opens the page that does it.
  function guideCard() {
    const d = D(); const first = d.workspaces[0]; const create = () => openDialog('new-workspace');
    const steps = [
      ['Make a Workspace', !!first, create], ['Give it keys', d.workspaces.some((w) => chord(`switch:${w.id}`)), () => go('keys')],
      ['Choose its display', d.workspaces.some((w) => w.display), first ? () => go('workspace', { ws: first.id }) : create],
      ['Show the bar', d.bar.enabled, () => go('bar')], ['Pick a focus highlight', d.focus.enabled, () => go('focus')],
    ];
    const next = steps.findIndex(([, done]) => !done);
    return `<section class="ws-card wp-card wp-guide" aria-labelledby="guide-h"><div class="wp-card-h"><h2 id="guide-h">${first ? 'Set up your Workspaces' : 'Make your first Workspace'}</h2>${first ? `<button type="button" class="btn sm ghost" id="guide-hide" data-cb="${cb(() => { S.ui.guide = false; })}">Hide</button>` : ''}</div>
      ${first ? '' : '<p class="ws-muted">A Workspace is a group of windows you switch to together, with its own key.</p>'}
      <ol class="wp-steps">${steps.map(([t, done, open], i) => `<li><button type="button" class="${i === next ? 'btn ink' : 'btn'}" data-k="guide-${i}" data-cb="${cb(open)}">${done ? ic('check') : `<span class="wp-step-n">${i + 1}</span>`}${t}</button></li>`).join('')}</ol></section>`;
  }
  // Points from a shared page to the places that set their own value.
  const pointer = (k, lead, name, value, open, cls = '') => `<li><button type="button" class="wp-ptr ${cls}" data-k="ptr-${k}" data-cb="${cb(open)}">${lead}<span><strong>${esc(name)}</strong><small>${esc(value)}</small></span>${ic('chev')}</button></li>`;

  // Workspace ---------------------------------------------------------------
  function pageWorkspace() {
    const d = D(); const w = wsById(S.route.ws); if (!w) return pageDisplays();
    const i = wsIndex(w); const { d: on, waiting } = shownOn(w);
    const focused = d.focused === w.id; const active = d.active[on.id] === w.id;
    const multi = d.displays.length > 1;
    let switchReason = '';
    if (focused) switchReason = `${w.name} is already focused.`;
    else if (d.paused) switchReason = 'Resume window management to switch.';
    else if (!d.managing) switchReason = 'Turn on window management to switch.';
    const status = waiting ? `↪ Waiting for ${waiting.name} · on ${on.name} · ${plural(w.windows.length, 'window')}` : [focused ? 'Focused' : active ? 'Showing' : null, on.name, plural(w.windows.length, 'window')].filter(Boolean).join(' · ');
    const more = menu(`More actions for ${w.name}`, `More ${ic('down')}`, [
      { label: 'Rename…', onSelect: () => openDialog('rename', { ws: w.id }) },
      { label: 'Move up', disabled: i === 0, onSelect: () => reorder(w.id, i - 1) },
      { label: 'Move down', disabled: i === d.workspaces.length - 1, onSelect: () => reorder(w.id, i + 1) },
      { label: 'Remove…', danger: true, sep: true, onSelect: () => openDialog('remove', { ws: w.id }) },
    ], { k: `ws-more-${w.id}` });
    const header = `<header class="wp-head wp-ws-head">
      <span class="ws-plate large" style="background:${plateVar(w, i)}">${i + 1}</span>
      <div class="wp-title"><h1 tabindex="-1"><button type="button" class="ws-title-button" id="ws-rename" aria-label="Rename ${esc(w.name)}" data-cb="${cb(() => openDialog('rename', { ws: w.id }))}">${esc(w.name)}</button></h1>${scope('ws', `Only ${w.name}`, plateVar(w, i))}
        <span class="wp-sub${waiting ? ' ws-warn' : ''}">${focused ? '<span class="ws-state">●</span> ' : ''}${esc(status)}${d.workspaces.length > 1 ? ` · Workspace ${i + 1} of ${d.workspaces.length}` : ''}</span></div>
      <div class="wp-head-tools">${savedStatus()}<span class="ws-action"><button type="button" class="btn" id="ws-switch" ${switchReason ? `disabled aria-describedby="ws-switch-why"` : ''} data-cb="${cb(() => { d.focused = w.id; d.active[on.id] = w.id; toast(`Switched to ${w.name}`); })}">Switch to</button>${switchReason ? `<small class="ws-muted" id="ws-switch-why">${esc(switchReason)}</small>` : ''}</span>${more}</div></header>`;

    // Display
    const dispOptions = [{ v: '', t: 'Main display', d: 'Follows whichever is main' }, ...d.displays.map((x) => ({ v: x.id, t: x.name, d: x.main ? 'Main' : '' })), ...d.away.map((x) => ({ v: x.id, t: x.name, d: 'Not connected' }))];
    const place = `
      <div class="wp-field"><span>Preferred display</span>${dd('Preferred display', w.display, dispOptions, (v) => { w.display = v; saved(); }, { k: `ws-display-${w.id}` })}</div>
      ${waiting ? `<div class="notice warn wp-problem" role="alert">${ic('warn')}<div><strong>${esc(waiting.name)} isn’t connected.</strong> ${esc(w.name)} shows on ${esc(on.name)} until it’s back.
        <div class="wp-fixes"><button type="button" class="btn sm" id="fix-move-${w.id}" data-cb="${cb(() => { const was = w.display; w.display = on.id; saved(); toast(`Moved ${w.name} to ${on.name}`, { undo: () => { w.display = was; } }); })}">Move to ${esc(on.name)}</button>
        <button type="button" class="btn sm ghost" id="fix-forget-${w.id}" data-cb="${cb(() => openDialog('forget', { display: waiting.id }))}">Forget ${esc(waiting.name)}…</button></div></div></div>`
        : ''}`;

    // Layout
    const inherited = displayLayout(on.id);
    const zs = wsZones(w, on.id); const lay = wsLayout(w, on.id);
    const layoutCard = `<section class="ws-card wp-card" aria-labelledby="ws-layout-h" id="ws-layout">
      <div class="wp-card-h"><h2 id="ws-layout-h">Layout</h2></div>
      ${trail([defaultStep(), { name: on.name, layout: displayRule(on.id).layout, open: () => go('displays', { display: on.id }) },
        ...(w.displayLayouts[on.id] ? [{ name: w.name, layout: w.layout }, { name: `${w.name} on ${on.name}`, layout: w.displayLayouts[on.id] }] : [{ name: w.name, layout: w.layout }])])}
      ${layoutPicker(`Layout for ${w.name}`, w.layout, (v) => { if (v === 'zones' && w.layout === 'zones') { openDialog('zones', { ws: w.id, display: on.id }); return; } w.layout = v; saved(); if (v === 'zones') openDialog('zones', { ws: w.id, display: on.id }); }, { inherit: { title: `Follow ${on.name}`, layout: inherited }, k: `ws-lay-${w.id}`, compact: true })}
      ${lay === 'zones' ? `<div class="wp-zone-line">${zoneThumb(zs, { portrait: on.portrait })}<span><strong>${esc(zs.name)}</strong><small>${w.zoneLayout ? `${esc(w.name)}’s own zones` : displayRule(on.id).zoneLayout ? `Zones from ${esc(on.name)}` : 'Default zones'} · ${plural(zs.cols.length - 1, 'zone')}</small></span><button type="button" class="btn sm" id="ws-zones" data-cb="${cb(() => openDialog('zones', { ws: w.id, display: on.id }))}">Zones…</button></div>` : ''}
      ${multi ? `<div class="wp-field wp-inline-field"><span>On ${esc(on.name)}</span>${dd(`Layout for ${w.name} on ${on.name}`, w.displayLayouts[on.id] || '', [{ v: '', t: `Same as ${w.name}`, d: LAYOUT_NAME[w.layout || inherited] }, ...LAYOUTS.map(([v, t]) => ({ v, t }))], (v) => { if (v) w.displayLayouts[on.id] = v; else delete w.displayLayouts[on.id]; saved(); }, { k: `ws-ondisp-${w.id}`, cls: 'fit' })}</div>` : ''}
    </section>`;

    // Colour and keys
    const auto = PLATES[i % 6];
    const colour = `<fieldset class="ws-colours wp-colours"><legend>Colour</legend>
      <button type="button" class="ws-plate auto" aria-label="Auto" aria-pressed="${w.color === null}" title="Auto: ${auto[0]}" data-k="col-auto" style="box-shadow:inset 0 -5px 0 var(--${auto[1]})" data-cb="${cb(() => { w.color = null; saved(); })}">A</button>
      ${PLATES.map(([n, c]) => `<button type="button" class="ws-plate" aria-label="${n}" title="${n}" data-k="col-${c}" aria-pressed="${w.color === c}" style="background:var(--${c})" data-cb="${cb(() => { w.color = c; saved(); })}"></button>`).join('')}
      ${w.color === null ? `<small class="ws-muted ws-auto-note">Auto picks ${auto[0]} from its place in the list.</small>` : ''}</fieldset>`;
    const sw1 = chord(`switch:${w.id}`); const digit = sw1 && /^⌥(\d)$/.test(sw1) ? sw1.slice(1) : '';
    const taken = new Set(d.workspaces.filter((x) => x !== w).map((x) => (chord(`switch:${x.id}`) || '').slice(1)));
    const digits = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'].filter((x) => x === digit || !taken.has(x));
    const otherKeys = Object.entries(d.tiling.keys).filter(([c]) => c.endsWith(`:${w.id}`) && c !== `switch:${w.id}`);
    const keysCard = `<div class="wp-field"><span>Keys</span>${dd('Keys', digit, [{ v: '', t: 'No number keys' }, ...digits.map((x) => ({ v: x, t: `⌥${x} switches`, d: `⌥⇧${x} sends the window` }))], (v) => {
        if (v) { d.tiling.keys[`switch:${w.id}`] = `⌥${v}`; d.tiling.keys[`send:${w.id}`] = `⌥⇧${v}`; } else { delete d.tiling.keys[`switch:${w.id}`]; delete d.tiling.keys[`send:${w.id}`]; }
        saved();
      }, { k: `ws-digit-${w.id}`, cls: 'fit' })}</div>
      <ul class="ws-links wp-links">${otherKeys.map(([c, k]) => `<li>${kc(k)} ${esc(cap(cellDoes(c)))}</li>`).join('')}
      ${w.benches.map((b) => `<li>${ic('bench')} Bench <strong>${esc(b.name)}</strong>${b.landing ? ' · Lands here' : ''}</li>`).join('')}
      <li class="ws-muted">ID <code>${esc(w.id)}</code> · renaming keeps it</li></ul>`;

    const actions = ['enter', 'leave'].map((t) => actionSection(w, t)).join('');
    return `<div class="wp-page wp-workspace">${header}
      ${mapStage({ sel: on.id, ws: w })}
      <div class="wp-deck"><section class="ws-card wp-card" aria-labelledby="ws-det-h"><div class="wp-card-h"><h2 id="ws-det-h">Display, colour and keys</h2></div>${place}${colour}${keysCard}</section>
        ${layoutCard}<div class="wp-col">${actions}</div></div>
      <p class="ws-muted wp-foot">Nimble runs each list from top to bottom, starting with the Workspace you leave. Actions run only while window management is on and unpaused.</p></div>`;
  }
  function layoutPicker(label, value, onPick, { inherit = null, k = label, compact = false } = {}) {
    const opts = LAYOUTS.map(([v, t, text]) => `<label class="ws-choice ws-layout-tile${value === v ? ' on' : ''}"><span class="ws-layout-preview ${v}" aria-hidden="true"><i></i><i></i><i></i></span>
      <input type="radio" name="${esc(k)}" data-k="${esc(`${k}:${v}`)}" ${value === v ? 'checked' : ''} data-cb="${cb(() => onPick(v))}" aria-label="${t}"><strong>${t}</strong>${compact ? '' : `<small>${text}</small>`}</label>`).join('');
    const inh = inherit ? `<label class="ws-choice ws-layout-inherit${value === null ? ' on' : ''}"><input type="radio" name="${esc(k)}" data-k="${esc(`${k}:inherit`)}" ${value === null ? 'checked' : ''} data-cb="${cb(() => onPick(null))}"><span><strong>${esc(inherit.title)} · ${LAYOUT_NAME[inherit.layout]}</strong></span></label>` : '';
    return `<fieldset class="ws-choices ws-layout-options${compact ? ' compact' : ''}" aria-label="${esc(label)}">${inh}${opts}</fieldset>`;
  }
  function actionSection(w, trigger) {
    const ui = S.ui; const items = w[trigger];
    const heading = trigger === 'enter' ? `When you switch to ${w.name}` : `When you leave ${w.name}`;
    const adding = ui.adding && ui.adding.ws === w.id && ui.adding.trigger === trigger ? ui.adding : null;
    const title = (a) => a.command ? 'Run a command' : a.bench ? `Switch to Bench ${a.bench}` : a.app ? `Open ${a.app}` : 'Open a URL';
    const icon = (a) => a.command ? 'cmd' : a.bench ? 'bench' : a.app ? 'app' : 'url';
    const rows = items.map((a, j) => `<li class="ws-act" draggable="true" tabindex="0" data-act-row="${w.id}|${trigger}|${j}" data-k="act-${trigger}-${j}" aria-label="${esc(`${title(a)}, action ${j + 1} of ${items.length}`)}">
      <span class="ws-act-grip" aria-hidden="true">${GRIP}</span><span class="ws-act-icon" aria-hidden="true">${ic(icon(a))}</span>
      <span class="ws-act-body"><strong>${esc(title(a))}</strong>${a.command ? `<small><code>${esc(a.command)}</code></small>` : a.url ? `<small><code>${esc(a.url)}</code></small>` : a.bench ? '<small>Opens anything missing; leaves open windows where they are</small>' : ''}</span>
      <button type="button" class="icon-btn" aria-label="Remove ${esc(title(a))}" data-k="act-rm-${trigger}-${j}" data-cb="${cb(() => { const [gone] = items.splice(j, 1); saved(); toast('Action removed', { undo: () => items.splice(j, 0, gone) }); })}">${ic('x')}</button></li>`).join('');
    const addMenu = adding ? '' : menu('Add action', `${ic('plus')} Add action`, [
      { label: 'Run a command', icon: 'cmd', onSelect: () => { ui.adding = { ws: w.id, trigger, kind: 'command' }; ui.addDraft = ''; ui.addProblem = ''; } },
      { label: 'Switch to a Bench', icon: 'bench', onSelect: () => { ui.adding = { ws: w.id, trigger, kind: 'bench' }; ui.addDraft = 'Coding'; } },
      { label: 'Open an app', icon: 'app', onSelect: () => { ui.adding = { ws: w.id, trigger, kind: 'app' }; ui.addDraft = ''; } },
      { label: 'Open a URL', icon: 'url', onSelect: () => { ui.adding = { ws: w.id, trigger, kind: 'url' }; ui.addDraft = ''; ui.addProblem = ''; } },
    ], { k: `add-${trigger}`, cls: 'btn sm' });
    let adder = '';
    if (adding) {
      const done = cb(() => {
        const v = ui.addDraft.trim();
        if (adding.kind === 'command' && !v) { ui.addProblem = 'Enter a command to run.'; return; }
        if (adding.kind === 'url' && !/^https?:\/\/\S+\.\S+/.test(v)) { ui.addProblem = 'Enter a web address that starts with https://.'; return; }
        items.push(adding.kind === 'command' ? { command: v } : adding.kind === 'bench' ? { bench: v || 'Coding' } : adding.kind === 'app' ? { app: v || 'Slack' } : { url: v });
        ui.adding = null; saved();
      });
      const cancel = cb(() => { ui.adding = null; });
      const field = adding.kind === 'command' ? `<label class="ws-field"><span>Command</span><input type="text" class="mono" id="add-input" data-autofocus placeholder='shortcuts run "Focus: Mail"' value="${esc(ui.addDraft)}" data-in="${cb((v) => { ui.addDraft = v; ui.addProblem = ''; })}" data-enter="${done}"><small class="ws-muted">Runs with sh -c, one at a time, with a 60-second limit.</small></label>`
        : adding.kind === 'url' ? `<label class="ws-field"><span>URL</span><input type="text" class="mono" id="add-input" data-autofocus placeholder="https://example.com" value="${esc(ui.addDraft)}" data-in="${cb((v) => { ui.addDraft = v; ui.addProblem = ''; })}" data-enter="${done}"></label>`
          : adding.kind === 'bench' ? `<div class="ws-field"><span>Bench</span>${dd('Bench', ui.addDraft, [{ v: 'Coding', t: 'Coding' }, { v: 'Morning', t: 'Morning' }, { v: 'Writing', t: 'Writing' }], (v) => { ui.addDraft = v; }, { k: 'add-bench' })}<small class="ws-muted">Opens anything missing; leaves open windows where they are.</small></div>`
            : `<div class="ws-field"><span>App</span><div class="wp-app-pick">${APPS.slice(0, 12).map(([n]) => `<button type="button" class="wp-app${ui.addDraft === n ? ' on' : ''}" data-k="app-${n}" data-cb="${cb(() => { ui.addDraft = n; })}">${appTile(n, 22)}${esc(n)}</button>`).join('')}</div></div>`;
      adder = `<div class="ws-act-adder">${field}${ui.addProblem ? `<p class="ws-act-error" role="alert">${esc(ui.addProblem)}</p>` : ''}<div class="ws-actions"><button type="button" class="btn ink sm" id="add-ok" data-cb="${done}">Add</button><button type="button" class="btn sm ghost" data-cb="${cancel}">Cancel</button></div></div>`;
    }
    return `<section class="ws-card ws-act-sec wp-card" aria-label="${esc(heading)}"><div class="wp-card-h"><h2>${esc(heading)}</h2>${addMenu}</div>
      ${items.length ? `<ol class="ws-act-list">${rows}</ol>` : adding ? '' : '<p class="ws-muted">Nothing runs yet.</p>'}${adder}</section>`;
  }
  const appTile = (name, size = 30) => { const t = (name.charCodeAt(0) + name.length) % 6 + 1; return `<span class="tile t${t}" style="width:${size}px;height:${size}px;font-size:${Math.round(size * 0.4)}px" aria-hidden="true">${esc(name.replace(/[^A-Za-z0-9]/g, '').slice(0, 2))}</span>`; };
  function reorder(id, to) {
    const list_ = D().workspaces; const from = list_.findIndex((w) => w.id === id);
    if (from < 0 || to < 0 || to >= list_.length || from === to) return;
    const [w] = list_.splice(from, 1); list_.splice(to, 0, w);
    saved();
    announce(`${w.name} moved to position ${to + 1} of ${list_.length}.`);
  }
  const announce = (t) => { const a = $('#announce'); if (a) a.textContent = t; };

  // Layout and spacing ---------------------------------------------------------------
  function pageLayout() {
    const d = D(); const t = d.tiling;
    const differ = [
      ...d.displays.filter((x) => displayRule(x.id).layout || ownGaps(x.id) || displayRule(x.id).peek).map((x) => pointer(x.id, `<span class="nv-icon">${ic('display')}</span>`, x.name, [displayRule(x.id).layout && LAYOUT_NAME[displayRule(x.id).layout], ownGaps(x.id) && 'own gaps', displayRule(x.id).peek && 'own side windows'].filter(Boolean).join(' · '), () => go('displays', { display: x.id }))),
      ...d.workspaces.filter((w) => w.layout || Object.keys(w.displayLayouts).length).map((w) => pointer(w.id, `<span class="ws-plate nv-plate" style="background:${plateVar(w)}">${wsIndex(w) + 1}</span>`, w.name, [w.layout && LAYOUT_NAME[w.layout], ...Object.entries(w.displayLayouts).map(([id, l]) => `${LAYOUT_NAME[l]} on ${display(id).name}`)].filter(Boolean).join(' · '), () => go('workspace', { ws: w.id }))),
    ];
    const differCard = `<section class="ws-card wp-card" aria-labelledby="lay-diff-h"><div class="wp-card-h"><h2 id="lay-diff-h">Displays and Workspaces with their own</h2></div>
      ${differ.length ? `<ul class="wp-ptrs">${differ.join('')}</ul>` : '<p class="ws-muted">Every display and Workspace uses these defaults.</p>'}</section>`;
    const z = zonesFor(t.zoneLayout);
    const defaultCard = `<section class="ws-card wp-card" id="lay-default-card" tabindex="-1" aria-labelledby="lay-def-h">
      <div class="wp-card-h"><h2 id="lay-def-h">Default layout</h2></div>
      ${layoutPicker('Default layout', t.layout, (v) => { if (v === 'zones' && t.layout === 'zones') return openDialog('zones', {}); t.layout = v; saved(); }, { k: 'lay-default' })}
      <fieldset class="wp-cycle"><legend>Include when you cycle layouts ${chord('win:cycle-layout') ? kc(chord('win:cycle-layout')) : kc('⌥T')}</legend>${LAYOUTS.map(([v, name]) => { const on = t.cycle.includes(v); const last = on && t.cycle.length === 1;
        return `<label class="wp-check"><input type="checkbox" data-k="cyc-${v}" ${on ? 'checked' : ''} ${last ? 'disabled title="One layout always stays in"' : ''} data-cb="${cb(() => { t.cycle = LAYOUTS.map(([x]) => x).filter((x) => (x === v ? !on : t.cycle.includes(x))); saved(); })}">${name}</label>`; }).join('')}</fieldset>
    </section>`;
    const sc = t.scrolling;
    const scrollCard = `<section class="ws-card wp-card" aria-labelledby="lay-scroll-h">
      <div class="wp-card-h"><h2 id="lay-scroll-h">Scrolling</h2></div>
      <div class="wp-zone-line"><span class="ws-layout-preview scrolling wp-scroll-thumb" aria-hidden="true"><i></i><i></i><i></i></span><span><strong>${peekText(sc.peek)}</strong><small>${SIDES.find(([v]) => v === sc.sides)[1]} · ${MAIN_ZONES.find(([v]) => v === sc.zones)[1]}</small></span><button type="button" class="btn sm" id="lay-edit-scroll" data-cb="${cb(() => openDialog('scrolling', {}))}">Edit scrolling…</button></div>
    </section>`;
    const zonesCard = `<section class="ws-card wp-card" aria-labelledby="lay-zones-h">
      <div class="wp-card-h"><h2 id="lay-zones-h">Zones</h2></div>
      <div class="wp-zone-line">${zoneThumb(z)}<span><strong>${esc(z.name)}</strong><small>${t.layout === 'zones' ? 'Used by every display without its own zones' : 'Used when a display or Workspace switches to Zones'}</small></span><button type="button" class="btn sm" id="lay-edit-zones" data-cb="${cb(() => openDialog('zones', {}))}">Edit zones…</button></div>
      ${t.zoneLayouts.length ? `<div class="zone-layout-saved wp-saved-zones"><h4>Your layouts</h4><ul>${t.zoneLayouts.map((s) => {
        const users = d.displays.filter((x) => displayRule(x.id).zoneLayout === s.id).map((x) => x.name);
        return `<li>${zoneThumb(s)}<div><strong>${esc(s.name)}</strong><small>${users.length ? esc(users.join(' · ')) : 'Unused'}</small></div>
        ${dd(`Use ${s.name} for`, '', [{ v: '*', t: 'Every Workspace' }, ...d.workspaces.map((w) => ({ v: w.id, t: w.name }))], (v) => { if (v === '*') { t.zoneLayout = s.id; } else { const w = wsById(v); w.layout = 'zones'; w.zoneLayout = s.id; } saved(); toast(`Applied zones for ${v === '*' ? 'every Workspace' : wsById(v).name}.`); }, { k: `use-${s.id}`, cls: 'sm', placeholder: 'Use for…' })}
        <button type="button" class="icon-btn" aria-label="Delete ${esc(s.name)}" title="${users.length ? esc(`In use by ${users.join(', ')}`) : 'Delete'}" ${users.length ? 'disabled' : ''} data-cb="${cb(() => { t.zoneLayouts = t.zoneLayouts.filter((x) => x !== s); saved(); })}">${ic('trash')}</button></li>`;
      }).join('')}</ul></div>` : ''}
      <div class="wp-row-field"><span>Hold while dragging</span>${dd('Hold while dragging', t.dragMod, [{ v: 'command', t: 'Command' }, { v: 'shift', t: 'Shift' }, { v: 'control', t: 'Control' }, { v: 'off', t: 'Off' }], (v) => { t.dragMod = v; saved(); }, { k: 'drag-mod', cls: 'fit' })}<small class="ws-muted">Drop a window on a highlighted zone to place it there.</small></div>
    </section>`;
    const anim = `<section class="ws-card wp-card" aria-labelledby="lay-anim-h">
      <div class="wp-card-h"><h2 id="lay-anim-h">Animation</h2></div>
      <div class="ws-toggle">${sw('Animate retiling', t.anim.on, (v) => { t.anim.on = v; saved(); }, { k: 'anim-on' })}<span aria-hidden="true">Animate retiling</span></div>
      ${t.anim.on ? `<div class="wp-two">${num('Duration', t.anim.ms, (v) => { if (v !== null) t.anim.ms = v; }, { k: 'anim-ms', unit: 'ms', max: 1000 })}</div>` : ''}
      <div class="ws-toggle">${sw('Animate scrolling', sc.animate, (v) => { sc.animate = v; saved(); }, { k: 'anim-scroll' })}<span aria-hidden="true">Animate scrolling</span></div>
      ${sc.animate ? `<div class="wp-two">${num('Duration', sc.ms, (v) => { if (v !== null) sc.ms = v; }, { k: 'scroll-ms', unit: 'ms', max: 500, aria: 'Scrolling duration' })}</div>` : ''}
      ${t.anim.on || sc.animate ? `<div class="wp-field"><span>Easing</span>${seg('Easing', t.anim.easing, [['ease-out', 'Ease out'], ['ease-in-out', 'Ease in-out'], ['linear', 'Linear']], (v) => { t.anim.easing = v; saved(); },{ k: 'easing' })}</div>` : ''}
      ${t.anim.on || sc.animate ? '<p class="ws-muted">Workspace switches don’t animate, and nothing animates while macOS is set to Reduce motion.</p>' : ''}
    </section>`;
    const ui = S.ui.preview;
    const pd = display(ui.display) || mainDisplay();
    const spacing = `<section class="ws-card wp-card wp-spacing" aria-labelledby="lay-sp-h">
      <div class="wp-card-h"><h2 id="lay-sp-h">Spacing</h2><span class="wp-card-note">In points</span></div>
      <div class="wp-spacing-grid">
        <div class="wp-spacing-pv">
          <div class="wp-pv-tools">${dd('Preview display', pd.id, d.displays.map((x) => ({ v: x.id, t: x.name, d: ownGaps(x.id) ? 'Own spacing' : '' })), (v) => { ui.display = v; }, { k: 'pv-disp', cls: 'sm' })}
          ${dd('Preview layout', ui.layout, [{ v: 'default', t: 'Display default', d: LAYOUT_NAME[displayLayout(pd.id)] }, ...LAYOUTS.map(([v, t2]) => ({ v, t: t2 }))], (v) => { ui.layout = v; }, { k: 'pv-lay', cls: 'sm' })}</div>
          ${spacingPreview()}
          ${(ui.layout === 'accordion' || (ui.layout === 'default' && displayLayout(pd.id) === 'accordion')) ? `<div class="wp-field"><span>Bring a sample window to the front</span>${seg('Front sample window', ui.front, [['1', 'Window 1'], ['2', 'Window 2'], ['3', 'Window 3']], (v) => { ui.front = v; }, { k: 'pv-front' })}</div>` : ''}
          ${ownGaps(pd.id) ? `<p class="ws-muted">${esc(pd.name)} has its own spacing, shown here. The preview doesn’t move your windows.</p>` : ''}
        </div>
        <div class="wp-spacing-fields">
          <div class="wp-sub-h"><h3>Between windows</h3><div class="ws-toggle">${sw('Same both ways', t.innerLinked, (v) => { t.innerLinked = v; if (v) t.inner.vertical = t.inner.horizontal; saved(); }, { k: 'inner-link' })}<span aria-hidden="true">Same both ways</span></div></div>
          <div class="ws-gap-row">${t.innerLinked ? num('Between windows', t.inner.horizontal, (v) => { if (v !== null) { t.inner.horizontal = v; t.inner.vertical = v; } }, { k: 'in-h', hide: true }) : `${num('Side by side', t.inner.horizontal, (v) => { if (v !== null) t.inner.horizontal = v; }, { k: 'in-h' })}${num('Stacked', t.inner.vertical, (v) => { if (v !== null) t.inner.vertical = v; }, { k: 'in-v' })}`}</div>
          <div class="wp-sub-h"><h3>Around the edge</h3><div class="ws-toggle">${sw('Same on every side', t.outerLinked, (v) => { t.outerLinked = v; if (v) { const x = t.outer.top; Object.assign(t.outer, { bottom: x, left: x, right: x }); } saved(); }, { k: 'outer-link' })}<span aria-hidden="true">Same on every side</span></div></div>
          ${t.outerLinked ? `<div class="ws-gap-row">${num('Around the edge', t.outer.top, (v) => { if (v !== null) Object.assign(t.outer, { top: v, bottom: v, left: v, right: v }); }, { k: 'out-all', hide: true })}</div>`
            : `<div class="ws-edges">${['top', 'left', 'right', 'bottom'].map((s) => `<div class="ws-edge ${s}">${num(cap(s), t.outer[s], (v) => { if (v !== null) t.outer[s] = v; }, { k: `out-${s}` })}</div>`).join('')}<div class="ws-edge screen" aria-hidden="true">Screen</div></div>`}
          <div class="wp-sub-h"><h3>Accordion offset</h3></div>
          <div class="ws-gap-row">${num('Accordion offset', t.accordion, (v) => { if (v !== null) t.accordion = v; }, { k: 'acc', hide: true })}<small class="ws-muted">How much of the windows behind peeks out</small></div>
        </div>
      </div>
    </section>`;
    return `<div class="wp-page wp-layout">${head('Layout and spacing', { scopeTag: scope('all', 'Default for everything'), sub: 'Used by every display and Workspace that doesn’t set its own.' })}
      <div class="wp-layout-grid"><div class="wp-col">${defaultCard}${scrollCard}${zonesCard}</div><div class="wp-col">${spacing}${anim}${differCard}</div></div></div>`;
  }

  // Workspace bar ---------------------------------------------------------------
  function pageBar() {
    const d = D(); const b = d.bar; const l = look();
    const presetCards = b.presets.map((p) => `<button type="button" class="wp-look${p.name === b.preset ? ' on' : ''}" role="radio" aria-checked="${p.name === b.preset}" data-k="look-${p.name}" data-cb="${cb(() => { b.preset = p.name; saved(); })}">
      <span class="wp-look-pv">${barPreview(p.values, { cls: 'thumb' })}</span><span class="wp-look-name">${esc(p.name)}${p.readOnly ? '<span class="badge">Read-only</span>' : ''}</span></button>`).join('');
    const notice = b.notice;
    const styles = [['drop', 'Drop', 'A small tab drops from the notch with the new layout’s name.'], ['bar', 'In the bar', 'The new layout briefly takes the place of the Workspace numbers.'], ['all', 'All layouts', 'All four layouts drop from the notch with the new one marked.']];
    const perDisplay = [...d.displays, ...d.away].map((x) => { const conf = b.displays[x.id];
      return pointer(x.id, `<span class="nv-icon">${ic('display')}</span>`, x.name, `${D().displays.includes(x) ? '' : 'Not connected · '}${BAR_LAYOUTS.find(([v]) => v === conf.layout)[1]} · ${plural(conf.widgets.filter((y) => y.enabled).length, 'reading')}`, () => go('displays', { display: x.id, flash: D().displays.includes(x) ? 'dsp-bar' : null }));
    }).join('');
    const ai = b.ai;
    return `<div class="wp-page wp-bar">${head('Workspace bar', { scopeTag: scope('all', 'Every display') })}
      <section class="wp-bar-hero${b.enabled ? '' : ' off'}" aria-label="Preview">${barPreview(l.values, { tall: false })}${b.enabled ? '' : '<span class="wp-bar-off">The Workspace bar is off</span>'}</section>
      <div class="wp-bar-grid">
        <div class="wp-col">
          <section class="ws-card wp-card" aria-labelledby="bar-on-h"><div class="wp-card-h"><h2 id="bar-on-h">Show the Workspace bar</h2>${sw('Show Workspace bar', b.enabled, (v) => { b.enabled = v; saved(); }, { k: 'bar-on' })}</div>
            <p class="ws-muted">${b.enabled ? 'On every display. Tiled windows leave room for it.' : 'Off. Windows use the full height of each display.'}</p>
            ${b.enabled && !b.menuBarAutoHide ? `<div class="wp-row-split"><span><strong>Hide the macOS menu bar</strong><small class="ws-muted">In System Settings, set <b>Automatically hide and show the menu bar</b> to <b>Always</b>.</small></span><button type="button" class="btn sm" id="open-sys" data-cb="${cb(() => { b.menuBarAutoHide = true; toast('Opened System Settings'); })}">Open System Settings</button></div>` : ''}
          </section>
          ${b.enabled ? `<section class="ws-card wp-card" aria-labelledby="bar-look-h"><div class="wp-card-h"><h2 id="bar-look-h">Look</h2><button type="button" class="btn ink sm" id="edit-look" data-cb="${cb(() => openDialog('bar-look', {}))}">Edit look…</button></div>
            <div class="wp-looks" role="radiogroup" aria-label="Look">${presetCards}</div>
            <p class="ws-muted">${l.readOnly ? 'Default is read-only. Open Edit look to duplicate it and make your own.' : `${esc(l.name)} · ${l.values.theme === 'black' ? 'Black' : 'Glass'} · ${({ grouped: 'Grouped', separate: 'Single', tray: 'Tray', tabs: 'Tabs' })[l.values.group]} capsules · ${cap(l.values.cur)} marks the current Workspace`}</p></section>
          <section class="ws-card wp-card" aria-labelledby="bar-notice-h"><div class="wp-card-h"><h2 id="bar-notice-h">Layout changes</h2>${sw('Show layout changes', notice.enabled, (v) => { notice.enabled = v; saved(); }, { k: 'notice-on' })}</div>
            <p class="ws-muted">Show the new layout at the notch when a Workspace switches layout.</p>
            ${notice.enabled ? `<div class="wp-two"><div class="wp-field"><span>Style</span>${seg('Style', notice.style, styles.map(([v, t]) => [v, t]), (v) => { notice.style = v; saved(); }, { k: 'n-style' })}<small class="ws-muted">${styles.find(([v]) => v === notice.style)[2]}</small></div>
            <div class="wp-field"><span>Stays for</span>${seg('Stays for', String(notice.stay), [['800', '0.8 s'], ['1200', '1.2 s'], ['1800', '1.8 s']], (v) => { notice.stay = +v; saved(); }, { k: 'n-stay' })}</div></div>` : ''}</section>` : ''}
        </div>
        <div class="wp-col">
          ${b.enabled ? `<section class="ws-card wp-card" aria-labelledby="bar-disp-h"><div class="wp-card-h"><h2 id="bar-disp-h">Layout and readings</h2><span class="wp-card-note">Set on each display</span></div><ul class="wp-ptrs">${perDisplay}</ul></section>` : ''}
          <section class="ws-card wp-card" aria-labelledby="bar-ai-h"><div class="wp-card-h"><h2 id="bar-ai-h">AI usage</h2></div>
            <div class="wp-row-split"><span><strong>AI usage display</strong><small class="ws-muted">${ai.display === 'byProvider' ? 'Each account’s mark and its lowest remaining balance.' : 'One ring with the lowest balance across your accounts.'}</small></span>${seg('AI usage display', ai.display, [['lowest', 'Lowest balance'], ['byProvider', 'By provider']], (v) => { ai.display = v; saved(); }, { k: 'ai-disp' })}</div>
            <div class="wp-row-split"><span><strong>Check interval</strong><small class="ws-muted">Only while the AI usage reading is visible.</small></span>${dd('Check interval', String(ai.interval), [1, 2, 5, 10, 15, 30].map((m) => ({ v: String(m), t: plural(m, 'minute') })), (v) => { ai.interval = +v; saved(); }, { k: 'ai-int', cls: 'fit' })}</div>
            <ul class="wp-accounts">${ai.accounts.map((a) => `<li class="wp-row-split"><span><strong>${esc(a.name)}</strong><small class="ws-muted">${a.paused ? 'Paused' : AI_PROVIDERS.find(([id]) => id === a.provider)[1]}</small></span><button type="button" class="btn sm" id="cfg-${a.id}" data-cb="${cb(() => openDialog('account', { id: a.id }))}">Configure</button></li>`).join('')}</ul>
            <div class="wp-row-split"><span class="ws-muted">${ai.accounts.length ? 'Add another subscription, including more than one Codex account.' : 'Add the accounts you want Nimble to check.'}</span><button type="button" class="btn sm" id="add-account" data-cb="${cb(() => openDialog('add-account', {}))}">Add account</button></div>
          </section>
        </div>
      </div></div>`;
  }

  // Focus highlight ---------------------------------------------------------------
  function pageFocus() {
    const f = D().focus; const ui = S.ui; const c = focusChoice();
    const set = (o) => { Object.assign(f, o); saved(); };
    const tune = (o) => { Object.assign(f, o); f.custom = null; saved(); };
    const card = (id, name, hint, lk, badge, del) => {
      const on = (c.kind === 'preset' && c.id === id) || (c.kind === 'saved' && c.name === name) || (c.kind === 'custom' && id === 'custom');
      return `<div class="focus-preset" ${on ? 'data-checked' : ''}><button type="button" role="radio" aria-checked="${on}" aria-label="${esc(name)}" title="${esc(hint)}" data-k="fp-${esc(id)}" data-cb="${cb(() => { Object.assign(f, lk); })}">
        <div class="focus-thumb" aria-hidden="true">${focusScene({ ...f, ...lk }, { thumb: true })}</div><span class="name"><span>${esc(name)}</span>${badge ? `<span class="badge">${badge}</span>` : ''}</span></button>
        ${on ? ic('check', 'focus-preset-check') : ''}${del ? `<button type="button" class="focus-preset-delete" aria-label="Delete ${esc(name)}" data-cb="${del}">${ic('trash')}</button>` : ''}</div>`;
    };
    const presets = FOCUS_PRESETS.map(([id, n, h, lk]) => card(id, n, h, lk, id === 'frame' ? 'Default' : '')).join('')
      + f.presets.map((p) => card(`saved-${p.name}`, p.name, 'Your own preset.', p, '', cb(() => { f.presets = f.presets.filter((x) => x !== p); toast(`Deleted ${p.name}`); }))).join('')
      + (c.kind === 'custom' ? card('custom', 'Custom', c.hint, Object.fromEntries(LOOK_KEYS.map((k) => [k, f[k]]))) : '');
    const range = (label, key, min, max, unit, onv = (v) => tune({ [key]: v })) => `<span class="focus-range"><input type="range" aria-label="${label}" min="${min}" max="${max}" step="1" value="${f[key]}" data-k="r-${key}" style="--p:${((f[key] - min) / (max - min)) * 100}%" data-in="${cb((v, el) => { onv(+v); el.style.setProperty('--p', `${((+v - min) / (max - min)) * 100}%`); el.nextElementSibling.textContent = `${v}${unit}`; })}"><output class="mono">${f[key]}${unit}</output></span>`;
    const row = (title, control, hint = '') => `<div class="focus-row"><b>${title}</b><div class="focus-control">${control}</div>${hint ? `<p>${hint}</p>` : ''}</div>`;
    const shown = f.mark !== 'none';
    const colourChoice = ['accent', 'system', 'desk'].includes(f.color) ? f.color : 'custom';
        return `<div class="wp-page wp-focus">${head('Focus highlight', { scopeTag: scope('all', 'Every window') })}
      <div class="wp-focus-grid">
        <div class="wp-col wp-sticky">
          <section class="focus-card" aria-label="Preview"><div class="focus-preview-box"><div class="focus-preview wp-focus-pv" data-live-focus>${focusScene(f, { moved: ui.focusMoved })}</div>
            <button type="button" class="btn sm focus-move" id="move-focus" data-cb="${cb(() => { moveFocusLive(); return 'keep'; })}">${ic('play')}Move focus</button></div>
            <div class="focus-now"><p><span>Showing <b>${esc(c.name)}</b></span><span class="hint">${esc(c.hint)}</span></p>
            ${c.kind === 'custom' && !ui.naming ? `<button type="button" class="btn sm" id="save-preset" data-cb="${cb(() => { ui.naming = true; ui.presetName = ''; })}">${ic('plus')}Save as preset</button>` : ''}</div>
            ${ui.naming ? `<div class="focus-save"><input type="text" aria-label="Preset name" placeholder="Name this preset" id="preset-name" data-autofocus value="${esc(ui.presetName)}" data-in="${cb((v) => { ui.presetName = v; })}" data-enter="${cb(() => { const n = ui.presetName.trim(); if (!n) return; f.presets.push({ name: n, ...Object.fromEntries(LOOK_KEYS.map((k) => [k, f[k]])) }); ui.naming = false; toast(`Saved ${n}`); })}"><button type="button" class="btn sm ink" data-cb="${cb(() => { const n = ui.presetName.trim(); if (!n) return; f.presets.push({ name: n, ...Object.fromEntries(LOOK_KEYS.map((k) => [k, f[k]])) }); ui.naming = false; toast(`Saved ${n}`); })}">Save</button><button type="button" class="btn sm ghost" data-cb="${cb(() => { ui.naming = false; })}">Cancel</button></div>` : ''}
          </section>
        </div>
        <div class="wp-col">
          <section class="focus-card"><div class="focus-switch"><div><b>Highlight the focused window</b><p>${f.enabled ? 'Marks the window you’re typing into.' : 'Off. Turn it on to mark the window you’re typing into.'}</p></div>${sw('Highlight the focused window', f.enabled, (v) => set({ enabled: v }), { k: 'focus-on' })}</div></section>
          <section class="ws-card wp-card" aria-labelledby="fp-h"><div class="wp-card-h"><h2 id="fp-h">Presets</h2></div><div class="focus-presets" role="radiogroup" aria-label="Presets">${presets}</div>
            <p class="focus-note">Changing a part below keeps your changes under Custom, so trying a preset never loses them.</p></section>
          <div class="wp-focus-parts">
            <section class="ws-card wp-card" aria-labelledby="fs-h"><div class="wp-card-h"><h2 id="fs-h">Shape</h2></div>
              ${row('Style', seg('Style', f.mark, [['frame', 'Frame'], ['aura', 'Aura'], ['corners', 'Corners'], ['tag', 'Tag'], ['none', 'None']], (v) => tune({ mark: v }), { full: true, k: 'f-mark' }))}
              ${shown ? `${row('Width', range('Width', 'width', 1, 12, ' px'))}
              ${row('Roundness', `<span class="focus-round"><label class="focus-inline">${sw('Match the window’s corners', f.roundness === 'auto', (v) => tune({ roundness: v ? 'auto' : 16 }), { k: 'f-round-auto' })}<span aria-hidden="true">Match window</span></label>${f.roundness !== 'auto' ? range('Roundness', 'roundness', 0, 24, ' px') : ''}</span>`)}
              ${row('Placement', seg('Placement', f.placement, [['outside', 'Outside'], ['center', 'On the edge'], ['inside', 'Inside']], (v) => tune({ placement: v }), { full: true, k: 'f-place' }))}` : '<p class="focus-note">No mark: only dimming under Effects shows which window has focus.</p>'}
            </section>
            ${shown ? `<section class="ws-card wp-card" aria-labelledby="fc-h"><div class="wp-card-h"><h2 id="fc-h">Colour</h2></div>
              ${row('Colour', `<span class="focus-color">${seg('Colour', colourChoice, [['accent', 'Accent'], ['system', 'System'], ['desk', 'Workspace'], ['custom', 'Custom']], (v) => tune({ color: v === 'custom' ? '#e0b25c' : v }), { full: true, k: 'f-col' })}${colourChoice === 'custom' ? `<input type="color" aria-label="Custom colour" value="${esc(f.color)}" data-k="f-col-pick" data-in="${cb((v) => tune({ color: v }))}">` : ''}</span>`, colourChoice === 'desk' ? 'Uses the Workspace colour. Windows without a Workspace use the accent.' : '')}
              ${row('Opacity', range('Opacity', 'opacity', 10, 100, '%'))}
              ${f.mark === 'aura' || f.mark === 'frame' ? row('Blend', range('Blend', 'blend', 0, 100, '%')) : ''}
            </section>` : ''}
            <section class="ws-card wp-card" aria-labelledby="fe-h"><div class="wp-card-h"><h2 id="fe-h">Effects</h2></div>
              ${row('Dim others', `<span class="focus-round">${sw('Dim others', f.dimOthers > 0, (v) => tune({ dimOthers: v ? 30 : 0 }), { k: 'f-dim' })}${f.dimOthers > 0 ? range('Dim other windows', 'dimOthers', 5, 60, '%') : ''}</span>`)}
              ${shown ? row('Motion', seg('Motion', f.motion, [['jump', 'Jump'], ['glide', 'Glide'], ['flash', 'Flash']], (v) => { tune({ motion: v }); setTimeout(moveFocusLive, 60); }, { full: true, k: 'f-motion' }), 'Use Move focus under the preview to see it.') : ''}
            </section>
            <section class="ws-card wp-card" aria-labelledby="fw-h"><div class="wp-card-h"><h2 id="fw-h">When it shows</h2></div>
              <div class="focus-toggle"><div><b>Signals</b><p>Amber while a leader menu is open, dashed while window management is paused.</p></div>${sw('Signals', f.signals, (v) => set({ signals: v }), { k: 'f-sig' })}</div>
              <div class="focus-toggle"><div><b>Full screen</b><p>No mark over a full-screen window.</p></div>${sw('Hide in full screen', f.hideFull, (v) => set({ hideFull: v }), { k: 'f-full' })}</div>
              <div class="focus-toggle"><div><b>While moving</b><p>Hide the mark while a window is dragged or resized.</p></div>${sw('Hide while moving', f.hideMoving, (v) => set({ hideMoving: v }), { k: 'f-move' })}</div>
              <div class="focus-toggle focus-wide"><b>Skip these apps</b><p>One per line: a bundle ID, program name or window class.</p><textarea aria-label="Skip these apps" rows="2" data-k="f-ignore" data-in="${cb((v) => { f.ignore = v.split('\n').map((x) => x.trim()).filter(Boolean); })}">${esc(f.ignore.join('\n'))}</textarea></div>
            </section>
          </div>
        </div>
      </div></div>`;
  }

  // Keys ---------------------------------------------------------------
  function chordParts(cell) {
    const ui = S.ui; const k = chord(cell); const bi = builtIn(cell); const shownKey = k || bi;
    const rec = ui.recording === cell; const bad = conflicts().has(cell);
    const label = rec ? ui.held || 'Press keys…' : shownKey || '—';
    let inline = '';
    if (ui.clash && ui.clash.cell === cell) {
      inline = `<div class="ws-clash" role="alert"><p>${esc(ui.clash.chord)} already ${esc(cellDoes(ui.clash.other))}.</p>
        <button type="button" class="btn sm" data-k="clash-use" data-cb="${cb(() => { delete D().tiling.keys[ui.clash.other]; D().tiling.keys[cell] = ui.clash.chord; ui.clash = null; saved(); })}">Use it here</button>
        <button type="button" class="btn sm ghost" data-cb="${cb(() => { ui.clash = null; })}">${k ? `Keep ${esc(k)}` : 'Cancel'}</button></div>`;
    } else if (ui.keyNote && ui.keyNote.cell === cell) inline = `<p class="ws-clash" role="alert">${ic('lock')} ${esc(ui.keyNote.text)}</p>`;
    else if (bad) {
      const other = [...conflicts()].find((c) => c !== cell && chord(c) === k);
      inline = `<div class="ws-clash wp-conflict" role="alert">${ic('warn')}<span>Also set for ${esc(cellName(other))}.${cell.endsWith('shrink') ? ' This one doesn’t work.' : ''}</span>${cell.endsWith('shrink') ? `<button type="button" class="btn sm" data-k="fix-${cell}" data-cb="${cb(() => { ui.recording = cell; ui.held = ''; })}">Record a new key</button><button type="button" class="btn sm ghost" data-k="fixc-${cell}" data-cb="${cb(() => { delete D().tiling.keys[cell]; saved(); })}">Clear it</button>` : ''}</div>`;
    }
    return [`<span class="ws-chord"><button type="button" class="kc sm${rec ? ' listening' : ''}${shownKey ? '' : ' empty'}${bad ? ' bad' : ''}${bi && !k ? ' builtin' : ''}" data-k="kc-${esc(cell)}" data-rec="${esc(cell)}"
      aria-label="${esc(rec ? `${cellName(cell)}: listening. Press keys, Esc cancels, Backspace clears.` : `${cellName(cell)}: ${shownKey || 'No key'}. Press to record a new key.`)}">${esc(label)}</button>${bi && !k ? '<small class="ws-muted">Built in</small>' : ''}</span>`, inline];
  }
  const chordButton = (cell) => chordParts(cell).join('');
  function pageKeys() {
    const d = D(); const ui = S.ui; const t = d.tiling;
    const bound = d.workspaces.reduce((n, w) => n + !!chord(`switch:${w.id}`) + !!chord(`send:${w.id}`), 0) + ['previous', 'next', 'back'].filter((c) => chord(c)).length;
    const digitOf = (w) => /^⌥([1-9])$/.exec(chord(`switch:${w.id}`) || '')?.[1];
    const outOfOrder = d.workspaces.some((w, i) => digitOf(w) && digitOf(w) !== String(i + 1));
    const matchDigits = cb(() => {
      const moving = d.workspaces.filter(digitOf); moving.forEach((w) => { delete t.keys[`switch:${w.id}`]; delete t.keys[`send:${w.id}`]; });
      const used = new Set(Object.values(t.keys)); const left = [];
      moving.forEach((w) => { const n = wsIndex(w) + 1; if (n > 9 || used.has(`⌥${n}`) || used.has(`⌥⇧${n}`)) { left.push(w.name); return; } t.keys[`switch:${w.id}`] = `⌥${n}`; t.keys[`send:${w.id}`] = `⌥⇧${n}`; });
      saved(); toast(left.length ? `Matched the digit keys. ${list(left)} had no free digit.` : 'Digit keys match the order.', { warn: !!left.length });
    });
    const tools = `${outOfOrder ? `<button type="button" class="btn" id="match-digits" data-cb="${matchDigits}">Match digit keys to the order</button>` : ''}<button type="button" class="btn" id="suggest-all" data-cb="${cb(() => openDialog('suggested-keys', { scope: 'all' }))}">Use the suggested keys…</button>
      <button type="button" class="btn ghost" id="clear-keys" ${bound ? '' : 'disabled'} data-cb="${cb(() => { ui.clearing = true; })}">Clear Workspace keys</button>`;
    const wsTable = d.workspaces.length ? `<div class="ws-key-table"><table><thead><tr><th scope="col">Workspace</th><th scope="col">Switch to it</th><th scope="col">Send window and follow</th></tr></thead><tbody>
      ${d.workspaces.map((w, i) => `<tr><th scope="row"><span class="wp-th"><span class="ws-plate small" style="background:${plateVar(w, i)}">${i + 1}</span>${esc(w.name)}</span></th><td>${chordButton(`switch:${w.id}`)}</td><td>${chordButton(`send:${w.id}`)}</td></tr>`).join('')}</tbody></table></div>`
      : '<p class="ws-muted">Add a Workspace to give it keys.</p>';
    const wrapDisabled = !chord('previous') && !chord('next') ? 'Set a Previous or Next key first.' : '';
    const last = d.workspaces[d.workspaces.length - 1];
    const step = `<div class="ws-step-keys">${['previous', 'next', 'back'].map((c) => `<div class="ws-step"><span>${cap(c)}</span>${chordButton(c)}${c === 'back' ? '<small class="ws-muted">Last Workspace you were on</small>' : '<span></span>'}</div>`).join('')}</div>
      <div class="wp-row-split"><span><strong>At the ends</strong><small class="ws-muted">${wrapDisabled || (t.wrap === 'stop' ? `${chord('next') || 'Next'} on ${last ? esc(last.name) : 'the last Workspace'} does nothing` : `${chord('next') || 'Next'} on ${last ? esc(last.name) : 'the last'} goes to ${d.workspaces[0] ? esc(d.workspaces[0].name) : 'the first'}`)}</small></span>${seg('At the ends', t.wrap, [['stop', 'Stop', wrapDisabled], ['wrap', 'Wrap around', wrapDisabled]], (v) => { t.wrap = v; saved(); }, { k: 'wrap' })}</div>`;
    const grid = `<div class="ws-key-table ws-direction-table"><table><thead><tr><th scope="col"><span class="ws-hidden">Action</span></th>${DIRS.map(([, n]) => `<th scope="col">${n}</th>`).join('')}</tr></thead><tbody>
      ${VERBS.map(([v, n, h]) => `<tr><th scope="row">${n}<small class="ws-muted">${h}</small></th>${DIRS.map(([dir]) => `<td>${chordButton(`win:${v} ${dir}`)}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;
    const singles = `<div class="wp-singles">${SINGLES.map(([c, n, h]) => { const [btn, inline] = chordParts(`win:${c}`); return `<div class="ws-step wp-single"><span>${n}</span>${btn}<small class="ws-muted">${h}</small>${inline}</div>`; }).join('')}</div>`;
    return `<div class="wp-page wp-keys">${head('Keys', { scopeTag: scope('all', 'Everywhere'), tools })}
      ${d.paused ? '<p class="notice warn">' + ic('warn') + '<span>Paused: these keys wait until you resume.</span></p>' : ''}
      ${ui.clearing ? `<section class="confirm" role="alert"><p>Remove all ${bound} Workspace keys? Window keys stay.</p><button type="button" class="btn danger" id="clear-ok" data-cb="${cb(() => { for (const c of Object.keys(t.keys)) if (!c.startsWith('win:')) delete t.keys[c]; ui.clearing = false; saved(); })}">Clear all keys</button><button type="button" class="btn ghost" data-cb="${cb(() => { ui.clearing = false; })}">Cancel</button></section>` : ''}
      <p class="wp-sub wp-keys-how">Choose a key, then press the keys you want. Esc cancels; Backspace clears.</p>
      <div class="wp-keys-grid">
        <div class="wp-col"><section class="ws-card wp-card" aria-labelledby="k-ws-h"><div class="wp-card-h"><h2 id="k-ws-h">Workspaces</h2></div>${wsTable}</section>
          <section class="ws-card wp-card" aria-labelledby="k-step-h"><div class="wp-card-h"><h2 id="k-step-h">Step through Workspaces</h2><span class="wp-card-note">In list order, on the focused display</span></div>${step}</section></div>
        <div class="wp-col"><section class="ws-card wp-card" aria-labelledby="k-win-h" id="k-windows"><div class="wp-card-h"><h2 id="k-win-h" tabindex="-1">Windows</h2><button type="button" class="btn sm" id="suggest-win" data-cb="${cb(() => openDialog('suggested-keys', { scope: 'window' }))}">Use suggested window keys…</button></div>${grid}${singles}</section></div>
      </div></div>`;
  }

  // App rules ---------------------------------------------------------------
  function pageRules() {
    const d = D(); const ui = S.ui;
    const rows = d.rules.filter((r) => (ui.ruleFilter === 'all' || r.kind === ui.ruleFilter) && (!ui.ruleText || `${r.label} ${r.ids.join(' ')}`.toLowerCase().includes(ui.ruleText.toLowerCase())));
    const counts = { all: d.rules.length, float: d.rules.filter((r) => r.kind === 'float').length, exclude: d.rules.filter((r) => r.kind === 'exclude').length };
    const add = `<button type="button" class="btn ink" id="add-rule" data-cb="${cb(() => openDialog('add-rule', {}))}">${ic('plus')}Add rule</button>`;
    const overlay = `<section class="ar-overlay" aria-label="Overlay app">${d.overlay ? appTile(d.overlay) : '<span class="ar-overlay-empty" aria-hidden="true"></span>'}
      <div><strong>${d.overlay ? `${esc(d.overlay)} follows focus` : 'No overlay app'}</strong><small>${d.overlay ? 'Shows over whichever Workspace you’re in, on any display, and never takes focus.' : 'An overlay app shows over whichever Workspace you’re in and never takes focus, such as a dictation app.'}</small></div>
      <span class="ws-actions"><button type="button" class="btn sm" id="overlay-pick" aria-expanded="${ui.overlayPick}" data-cb="${cb(() => { ui.overlayPick = !ui.overlayPick; })}">${d.overlay ? 'Change app' : 'Choose app'}</button>${d.overlay ? `<button type="button" class="btn sm" data-cb="${cb(() => { d.overlay = ''; saved(); })}">Turn off</button>` : ''}</span>
      ${ui.overlayPick ? `<div class="ar-overlay-pick"><div class="wp-app-pick">${APPS.map(([n]) => `<button type="button" class="wp-app" data-k="ov-${n}" data-cb="${cb(() => { d.overlay = n; ui.overlayPick = false; saved(); })}">${appTile(n, 22)}${esc(n)}</button>`).join('')}</div></div>` : ''}</section>`;
    const listHtml = d.rules.length === 0 ? `<div class="ws-card ar-empty wp-card"><div class="wp-card-h"><h2>No app rules yet</h2>${add}</div><p>Every app uses its Workspace’s layout.</p></div>`
      : rows.length === 0 ? `<div class="ws-card ar-empty"><p>No rules match.</p><button type="button" class="btn" data-cb="${cb(() => { ui.ruleText = ''; ui.ruleFilter = 'all'; })}">Clear filter</button></div>`
        : `<ul class="ar-list" aria-label="App rules">${rows.map((r) => {
          const open = ui.ruleOpen === r.id;
          return `<li class="ar-row ${r.kind}"><div class="ar-line">${appTile(r.label)}<span class="ar-name"><strong>${esc(r.label)}</strong><small class="mono">${esc(r.ids.join(' · '))}</small></span>
            <button type="button" class="ar-rule" id="rule-${r.id}" aria-expanded="${open}" aria-label="${esc(`${r.label}: ${RULE[r.kind][1]}. Change rule`)}" data-cb="${cb(() => { ui.ruleOpen = open ? null : r.id; ui.ruleDraft = r.kind; })}">${ic(r.kind)}${RULE[r.kind][1]}${ic('chev', 'ar-down')}</button></div>
            ${open ? ruleEditor(r) : ''}</li>`;
        }).join('')}</ul>`;
    return `<div class="wp-page wp-rules">${head('App rules', { scopeTag: scope('all', 'Every Workspace'), tools: d.rules.length ? add : '' })}
      <div class="wp-rules-grid"><div class="wp-col">
        ${d.rules.length ? `<div class="ar-filters"><label class="search ar-search">${ic('search')}<input type="search" aria-label="Filter rules" placeholder="Filter rules" value="${esc(ui.ruleText)}" data-k="rule-filter" data-in="${cb((v) => { ui.ruleText = v; })}" data-rr="1"></label>
          ${seg('Show rules', ui.ruleFilter, [['all', `All ${counts.all}`], ['float', `Floats ${counts.float}`], ['exclude', `Excluded ${counts.exclude}`]], (v) => { ui.ruleFilter = v; }, { k: 'rule-show' })}</div>` : ''}
        ${listHtml}
        <p class="ws-muted ar-foot">Rules match this Mac’s bundle IDs or app names.</p></div>
        <div class="wp-col">${overlay}</div></div></div>`;
  }
  function ruleEditor(r) {
    const ui = S.ui; const choice = ui.ruleDraft || r.kind;
    return `<div class="ar-editor"><fieldset class="ar-choices"><legend>Rule for ${esc(r.label)}</legend>
      ${['layout', 'float', 'exclude'].map((o) => `<label class="ar-choice${choice === o ? ' on' : ''}"><input type="radio" name="rule-${r.id}" data-k="rc-${o}" ${choice === o ? 'checked' : ''} data-cb="${cb(() => { ui.ruleDraft = o; })}">${ic(o === 'layout' ? 'tiles' : o)}<span><strong>${RULE[o][0]}</strong><small>${o === 'layout' ? 'Removes the rule. Tiles or Accordion, like any app.' : RULE[o][2]}</small></span></label>`).join('')}</fieldset>
      <div class="ar-editor-foot"><button type="button" class="btn ghost" data-cb="${cb(() => { ui.ruleOpen = null; })}">Cancel</button><button type="button" class="btn ink" ${choice === r.kind ? 'disabled' : ''} data-cb="${cb(() => {
        if (choice === 'layout') { D().rules = D().rules.filter((x) => x !== r); toast(`Removed the rule for ${r.label}. It uses the Workspace layout.`); } else { r.kind = choice; toast(`${r.label}: ${RULE[choice][1]}.`); }
        ui.ruleOpen = null; saved();
      })}">${choice === 'layout' ? 'Remove rule' : 'Save'}</button></div>
      <div class="ar-ids"><h4>IDs this rule covers</h4><ul>${r.ids.map((id) => `<li><code>${esc(id)}</code>${r.ids.length > 1 ? `<button type="button" class="link-btn" data-cb="${cb(() => { r.ids = r.ids.filter((x) => x !== id); saved(); })}">Remove</button>` : ''}</li>`).join('')}</ul>
      <div class="ar-manual"><label class="ws-field"><span>Add another ID to ${esc(r.label)}, such as a helper app</span><input type="text" class="mono" data-k="rule-id-${r.id}" value="${esc(ui.ruleId || '')}" data-in="${cb((v) => { ui.ruleId = v; })}"></label><button type="button" class="btn" data-cb="${cb(() => { const v = (ui.ruleId || '').trim(); if (v && !r.ids.includes(v)) { r.ids.push(v); ui.ruleId = ''; saved(); } })}">Add ID</button></div></div></div>`;
  }

  // Events ---------------------------------------------------------------
  function pageEvents() {
    const d = D(); const ui = S.ui; const h = d.hooks;
    const cards = HOOKS.map(([field, title, ph]) => {
      const draft = ui.hookDraft[field] ?? h[field]; const res = h.results[field];
      const status = ui.hookRunning === field ? '<span class="ws-muted"><span class="spin"></span> Running…</span>' : !res ? '<span class="ws-muted">Not run yet</span>' : res.ok ? `<span class="ws-ok">${ic('check')} Ran ${esc(res.ago)} · exit ${res.code}</span>` : `<span class="ws-warn">${ic('warn')} Failed · exit ${res.code}</span>`;
      const commit = () => { h[field] = (ui.hookDraft[field] ?? h[field]).trim(); delete ui.hookDraft[field]; saved(); };
      return `<section class="ws-card ws-hook wp-card${res && !res.ok ? ' bad' : ''}" aria-labelledby="hk-${field}"><header class="ws-hook-head"><h2 id="hk-${field}">${title}</h2><span role="status">${status}</span></header>
        <label class="ws-field" for="cmd-${field}"><span>Command</span></label>
        <textarea id="cmd-${field}" class="ws-command" rows="2" spellcheck="false" placeholder="${esc(ph)}" data-in="${cb((v) => { ui.hookDraft[field] = v; })}" data-blur="${cb(commit)}">${esc(draft)}</textarea>
        <div class="ws-chips" role="group" aria-label="Insert a variable">${HOOK_VARS.map((v) => `<button type="button" class="ws-chip" data-k="chip-${field}-${v}" aria-label="Insert $${v}" data-cb="${cb(() => { ui.hookDraft[field] = `${(ui.hookDraft[field] ?? h[field]).trimEnd()} $${v}`.trim(); })}">$${v}</button>`).join('')}</div>
        ${res && !res.ok ? `<div class="notice bad">${ic('warn')}<div><pre class="ws-hook-error">${esc(res.message)}</pre><p>Check the command runs in Terminal, then run it again.</p></div></div>` : ''}
        <div class="ws-actions"><button type="button" class="btn ghost" ${draft ? '' : 'disabled'} data-cb="${cb(() => { ui.hookDraft[field] = ''; h[field] = ''; delete h.results[field]; saved(); })}">Clear</button>
        <button type="button" class="btn" id="run-${field}" ${draft.trim() ? '' : 'disabled'} data-cb="${cb(() => { commit(); ui.hookRunning = field; setTimeout(() => { ui.hookRunning = null; h.results[field] = { ok: true, code: 0, ago: 'just now' }; renderAll(); }, 700); })}">Run now</button></div></section>`;
    }).join('');
    const actions = d.workspaces.filter((w) => w.enter.length || w.leave.length);
    return `<div class="wp-page wp-events">${head('Events', { scopeTag: scope('all', 'Everywhere') })}
      <p class="wp-sub wp-keys-how">Run your own command when something changes, for example to update SketchyBar. They run while Nimble manages windows, paused or not.</p>
      <div class="wp-events-grid">${cards}</div>
      <section class="ws-card wp-card" aria-labelledby="ev-ws-h"><div class="wp-card-h"><h2 id="ev-ws-h">Workspace actions</h2><span class="wp-card-note">Set on each Workspace</span></div>
        ${actions.length ? `<ul class="wp-ev-list">${actions.map((w) => `<li><button type="button" class="nv-mini" data-go="workspace" data-ws="${w.id}"><span class="ws-plate small" style="background:${plateVar(w)}">${wsIndex(w) + 1}</span><strong>${esc(w.name)}</strong></button>
          <span class="ws-muted">${[w.enter.length && `${plural(w.enter.length, 'action')} when you switch to it`, w.leave.length && `${plural(w.leave.length, 'action')} when you leave`].filter(Boolean).join(' · ')}</span></li>`).join('')}</ul>` : `<p class="ws-muted">No Workspace runs actions yet. Add them on a Workspace, under <strong>When you switch to</strong> and <strong>When you leave</strong>.</p>`}
      </section>
      <p class="ws-muted wp-foot"><code>NIMBLE_FOCUSED_BUNDLE_ID</code> holds the bundle ID of the focused app. Commands run with <code>sh -c</code>, one at a time, and stop after 60 seconds. Nimble makes no network request for them; only your command can.</p></div>`;
  }

  // ---------------------------------------------------------------- dialogs
  let opener = null;
  function openDialog(kind, opts = {}, from = document.activeElement, quiet = false) {
    const d = D();
    if (!quiet) opener = from && (from.id ? `#${from.id}` : from.dataset?.k ? `[data-k="${CSS.escape(from.dataset.k)}"]` : null);
    if (kind === 'rename' || kind === 'remove') { const w = wsById(opts.ws); opts.name = w.name; opts.confirm = false; opts.target = d.workspaces.find((x) => x !== w)?.id || ''; }
    if (kind === 'new-workspace') {
      const free = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'].filter((x) => !Object.values(d.tiling.keys).includes(`⌥${x}`));
      Object.assign(opts, { name: '', color: null, display: '', digit: free[0] || null, position: d.workspaces.length, step: null });
    }
    if (kind === 'zones') {
      const did = opts.display || (opts.ws ? shownOn(wsById(opts.ws)).d.id : mainDisplay().id);
      const z = opts.ws ? wsZones(wsById(opts.ws), did) : opts.display ? displayZones(did) : zonesFor(d.tiling.zoneLayout);
      Object.assign(opts, { display: did, draft: clone(z.cols), base: clone(z.cols), name: z.name, selected: 0, history: [] });
    }
    if (kind === 'add-rule') Object.assign(opts, { picked: null, choice: null, search: '', manual: false });
    if (kind === 'bar-look') { opts.section = opts.section || 'layout'; opts.external = false; }
    S.dialog = { kind, ...opts };
    if (!quiet) renderAll();
  }
  function closeDialog() {
    S.dialog = null;
    renderAll();
    const back = opener && $(opener);
    (back || $('#main h1'))?.focus({ preventScroll: true });
    opener = null;
  }
  function dialog(title, body, { eyebrow = '', cls = '', foot = '', headTools = '', below = '' } = {}) {
    return `<div class="dlg-layer"><div class="dlg-scrim" data-cb="${cb(() => closeDialog())}"></div>
      <div class="dlg ${cls}" role="dialog" aria-modal="true" aria-labelledby="dlg-title" tabindex="-1">
        <header class="dlg-head"><div>${eyebrow ? `<p class="eyebrow">${esc(eyebrow)}</p>` : ''}<h2 id="dlg-title">${title}</h2></div>${headTools}<button type="button" class="icon-btn" aria-label="Close" data-k="dlg-close" data-cb="${cb(() => closeDialog())}">${ic('x')}</button></header>
        ${below}${body}${foot ? `<footer class="dlg-foot">${foot}</footer>` : ''}</div></div>`;
  }
  function renderDialog() {
    const g = S.dialog; if (!g) return '';
    const fn = { scrolling: dlgScrolling, 'bar-look': dlgLook, zones: dlgZones, 'new-workspace': dlgNew, rename: dlgRename, remove: dlgRemove, 'add-rule': dlgAddRule, 'suggested-keys': dlgSuggest, restore: dlgRestore, forget: dlgForget, 'add-account': dlgAddAccount, account: dlgAccount }[g.kind];
    return fn ? fn(g) : '';
  }
  function dlgLook(g) {
    const b = D().bar; const p = look(); const v = p.values; const ro = !!p.readOnly;
    const nav = LOOK_SECTIONS.map((s) => `<button type="button" class="sn" data-k="lk-nav-${s.id}" aria-current="${g.section === s.id}" data-cb="${cb(() => { g.section = s.id; setTimeout(() => $(`#lk-${s.id}`)?.scrollIntoView({ block: 'start' }), 0); })}">${s.title}</button>`).join('');
    const field = (f) => {
      if (f.kind === 'slider') {
        const id = `lk-${f.key}`; const val = v[f.key];
        const digits = f.step >= 1 ? 0 : f.step >= 0.1 ? 1 : f.step >= 0.01 ? 2 : 3;
        return `<div class="set-row"><div><b><label for="${id}">${f.label}</label></b></div><div class="row-actions bar-preset-slider"><input id="${id}" type="range" min="${f.min}" max="${f.max}" step="${f.step}" value="${val}" ${ro ? 'disabled' : ''} style="--p:${((val - f.min) / (f.max - f.min)) * 100}%" data-in="${cb((x, el) => { v[f.key] = +x; el.style.setProperty('--p', `${((x - f.min) / (f.max - f.min)) * 100}%`); el.nextElementSibling.textContent = `${(+x).toFixed(digits)}${f.unit ? ` ${f.unit}` : ''}`; })}"><output for="${id}">${(+val).toFixed(digits)}${f.unit ? ` ${f.unit}` : ''}</output></div></div>`;
      }
      if (f.kind === 'choice') return `<div class="set-row"><div><b>${f.label}</b></div>${seg(f.label, v[f.key], f.options.map(([a, t]) => [a, t, ro ? 'Duplicate Default to change it.' : '']), (x) => { v[f.key] = x; saved(); }, { k: `lk-${f.key}` })}</div>`;
      return `<div class="set-row"><div><b>${f.label}</b><p>${f.description}</p></div>${sw(f.label, v[f.key], (x) => { v[f.key] = x; saved(); }, { k: `lk-${f.key}`, disabled: ro })}</div>`;
    };
    const sections = LOOK_SECTIONS.map((s) => `<section class="wp-lk-sec" id="lk-${s.id}" aria-labelledby="lk-${s.id}-h"><h3 id="lk-${s.id}-h">${s.title}</h3><div class="set-group wp-lk-fields">${s.fields.map(field).join('')}</div></section>`).join('');
    const names = b.presets.map((x) => x.name);
    const copyName = (n) => { let c = `${n} copy`; let i = 2; while (names.includes(c)) c = `${n} copy ${i++}`; return c; };
    const dup = cb(() => { const n = copyName(p.name); b.presets.push({ name: n, values: clone(p.values) }); b.preset = n; saved(); toast(`Duplicated as ${n}`); });
    const tools = `<div class="wp-lk-tools">${g.renaming ? `<input type="text" aria-label="Preset name" id="lk-rename" data-autofocus value="${esc(g.renameText)}" data-in="${cb((x) => { g.renameText = x; })}" data-enter="${cb(() => { const n = g.renameText.trim(); if (n && !names.includes(n)) { p.name = n; b.preset = n; saved(); } g.renaming = false; })}">`
      : dd('Preset', b.preset, b.presets.map((x) => ({ v: x.name, t: x.name, d: x.readOnly ? 'Read-only' : '' })), (x) => { b.preset = x; saved(); }, { k: 'lk-preset', cls: 'fit' })}
      <button type="button" class="btn sm" id="lk-dup" data-cb="${dup}">Duplicate</button>
      <button type="button" class="btn sm" id="lk-ren" ${ro ? 'disabled' : ''} data-cb="${cb(() => { g.renaming = true; g.renameText = p.name; })}">Rename</button>
      <button type="button" class="btn sm" id="lk-del" ${ro ? 'disabled' : ''} data-cb="${cb(() => { const gone = p; b.presets = b.presets.filter((x) => x !== p); b.preset = b.presets[0].name; saved(); toast(`Deleted ${gone.name}`, { undo: () => { b.presets.push(gone); b.preset = gone.name; } }); })}">Delete</button></div>`;
    if (g.play) setTimeout(() => { g.play = 0; }, 0);
    const below = `<div class="wp-lk-preview">${barPreview(v, { d: g.external ? { id: 'ext', notched: false } : mainDisplay(), cls: `big${g.play ? ' play-intro' : ''}` })}
      <div class="wp-lk-pv-tools">${seg('Preview on', g.external ? 'ext' : 'notch', [['notch', 'Notched display'], ['ext', 'External display']], (x) => { g.external = x === 'ext'; }, { k: 'lk-pv' })}
      <button type="button" class="btn sm ghost" id="lk-play" data-cb="${cb(() => { g.play = (g.play || 0) + 1; })}">${ic('play')}Play opening</button></div>
      ${ro ? `<p class="notice info wp-lk-ro">${ic('lock')}<span>Default is read-only. <button type="button" class="ws-link" data-cb="${dup}">Duplicate it</button> to make your own.</span></p>` : ''}</div>`;
    return dialog('Edit look', `<div class="wp-lk-body"><nav class="wp-lk-nav set-nav" aria-label="Look sections">${nav}</nav><div class="wp-lk-scroll" data-scroll="lk">${sections}</div></div>`,
      { eyebrow: 'Workspace bar', cls: 'wp-big wp-look-dlg', headTools: tools, below, foot: `<span class="why">Changes show on every bar as you make them.</span><button type="button" class="btn ink" data-cb="${cb(() => closeDialog())}">Done</button>` });
  }
  // The dialog's sample display. Its windows keep their elements, so a step scrolls them.
  const SAMPLE = ['Editor', 'Browser', 'Terminal', 'Mail', 'Notes', 'Chat', 'Calendar', 'Music', 'Photos'];
  function scrollScene() {
    const d = mainDisplay(); const set = D().tiling.scrolling; const ui = S.ui.scroll; const { w: W, h: H, barPt } = workArea(d, D().bar.enabled); const g = gapsFor(d.id);
    const per = MAIN_FITS[set.zones]; const count = ui.one ? 1 : 5; const at = ui.one ? 0 : ui.at;
    const stops = scrollFrames(d, { W, H, g, peek: set.peek, count, at, beside: ui.beside });
    return { d, barPt, set, wins: stops.flatMap((f, i) => splitMain(f, f.n && (set.sides === 'fit' || (ui.beside && f.n > 0)) ? 'whole' : set.zones, g).map((q, k) => ({ ...q, n: f.n, hidden: f.hidden, main: !f.n && !k, app: SAMPLE[(i * per + k) % SAMPLE.length] }))) ,
      css: (f) => `left:${pct((f.x / W) * 100)};top:${pct((f.y / H) * 100)};width:${pct((f.w / W) * 100)};height:${pct((f.h / H) * 100)};z-index:${20 - Math.abs(f.n)};opacity:${f.hidden ? 0 : 1}` };
  }
  function scrollPreview() {
    const { d, barPt, set, wins, css } = scrollScene(); const ui = S.ui.scroll; const ms = set.animate ? set.ms : 0;
    return `<div class="wp-sc-desk" data-live-scroll style="--sc-ms:${ms}ms"><div class="dd wp-sc-dd" style="aspect-ratio:${d.w} / ${d.h}"><span class="dd-bezel"></span><div class="dd-screen"><div class="dd-bar" style="height:${pct((barPt / d.h) * 100)}"></div><div class="dd-area" style="top:${pct((barPt / d.h) * 100)}">${wins.map((f) => `<span class="dd-win${f.main ? ' focus' : ''}" style="${css(f)}"><span class="dd-app">${f.app}</span><em></em></span>`).join('')}</div></div></div>${ui.beside ? '<span class="wp-sc-next">Another display</span>' : ''}</div>`;
  }
  function moveScrollLive(by) {
    const ui = S.ui.scroll; const n = 5; const wrap = D().tiling.scrolling.ends === 'wrap';
    ui.at = wrap ? (ui.at + by + n) % n : Math.max(0, Math.min(n - 1, ui.at + by));
    const { wins, css } = scrollScene();
    $$('[data-live-scroll] .dd-win').forEach((el, i) => { el.style.cssText = css(wins[i]); el.classList.toggle('focus', wins[i].main); });
    $('[data-k="sc-prev"]').disabled = !wrap && ui.at === 0; $('[data-k="sc-next"]').disabled = !wrap && ui.at === n - 1;
  }
  function dlgScrolling() {
    const set = D().tiling.scrolling; const ui = S.ui.scroll; const wrap = set.ends === 'wrap'; const own = D().displays.filter((x) => displayRule(x.id).peek);
    const put = (key) => (v) => { set[key] = v; saved(); };
    const slider = (label, i) => `<div class="set-row"><div><b><label for="sc-p${i}">${label}</label></b></div><div class="row-actions bar-preset-slider"><input id="sc-p${i}" data-k="sc-p${i}" type="range" min="0" max="40" step="1" value="${set.peek[i]}" style="--p:${set.peek[i] * 2.5}%" data-in="${cb((x, el) => { set.peek = set.linked ? [+x, +x] : set.peek.map((v, k) => (k === i ? +x : v)); el.style.setProperty('--p', `${x * 2.5}%`); el.nextElementSibling.textContent = `${x}%`; })}"><output for="sc-p${i}">${set.peek[i]}%</output></div></div>`;
    const row = (label, text, control, cls = '') => `<div class="set-row ${cls}"><div><b>${label}</b>${text ? `<p>${text}</p>` : ''}</div>${control}</div>`;
    const below = `<div class="wp-lk-preview">${scrollPreview()}<div class="wp-lk-pv-tools">${seg('Preview with', ui.one ? 'one' : ui.beside ? 'beside' : 'alone', [['alone', 'One display'], ['beside', 'Another on the right'], ['one', 'Only one window']], (x) => { ui.beside = x === 'beside'; ui.one = x === 'one'; }, { k: 'sc-pv' })}
      <span class="wp-sc-step"><button type="button" class="btn sm" data-k="sc-prev" ${ui.one || (!wrap && ui.at === 0) ? 'disabled' : ''} data-scroll-by="-1">Previous</button><button type="button" class="btn sm" data-k="sc-next" ${ui.one || (!wrap && ui.at === 4) ? 'disabled' : ''} data-scroll-by="1">Next window</button></span></div></div>`;
    const body = `<div class="wp-lk-scroll wp-sc-fields" data-scroll="sc">
      <section class="wp-lk-sec" aria-labelledby="sc-sides-h"><h3 id="sc-sides-h">Side windows</h3><div class="set-group">
        ${set.linked ? slider('Show on each side', 0) : slider(mainDisplay().portrait ? 'Show above' : 'Show on the left', 0) + slider(mainDisplay().portrait ? 'Show below' : 'Show on the right', 1)}
        ${row('Same on both sides', set.linked || set.peek[0] === set.peek[1] ? '' : 'The main window sits off centre.', sw('Same on both sides', set.linked, (v) => { set.linked = v; if (v) set.peek = [set.peek[0], set.peek[0]]; saved(); }, { k: 'sc-link' }))}
        ${row('How they sit', SIDES.find(([v]) => v === set.sides)[2], seg('How they sit', set.sides, SIDES.map(([v, t]) => [v, t]), put('sides'), { k: 'sc-sides' }))}
        ${set.sides === 'fit' ? '' : row('With a display on the right', set.shared === 'narrow' ? 'The right window narrows, so it stays on its own display. In portrait, this is the display below.' : 'The right window tucks behind and shows its right side. In portrait, this is the display below.', seg('With a display on the right', set.shared, [['narrow', 'Narrow it'], ['tuck', 'Tuck it behind']], put('shared'), { k: 'sc-shared' }))}</div>
        ${own.length ? `<p class="ws-muted">${own.map((x) => `<button type="button" class="ws-link" data-k="sc-own-${x.id}" data-cb="${cb(() => { S.dialog = null; go('displays', { display: x.id, flash: 'dsp-layout' }); })}">${esc(x.name)}</button> shows ${peekText(displayRule(x.id).peek, x)}`).join('. ')}.</p>` : ''}</section>
      <section class="wp-lk-sec" aria-labelledby="sc-main-h"><h3 id="sc-main-h">Main area</h3><div class="set-group">
        ${row('Zones', 'New windows fill free zones first.', seg('Zones in the main area', set.zones, MAIN_ZONES, put('zones'), { k: 'sc-zones' }))}
        ${row('Only one window', '', seg('Only one window', set.single, [['centre', 'Keep centred'], ['fill', 'Fill the display']], put('single'), { k: 'sc-single' }))}
        ${row('First and last window', '', seg('First and last window', set.ends, [['space', 'Leave space'], ['wrap', 'Wrap around']], put('ends'), { k: 'sc-ends' }))}</div>
        <p class="ws-muted">Gaps and animation are on Layout and spacing.</p></section></div>`;
    return dialog('Edit scrolling', body, { eyebrow: 'Layout and spacing', cls: 'wp-big wp-look-dlg wp-sc-dlg', below, foot: `<span class="why">Changes show on every Workspace using Scrolling as you make them.</span><button type="button" class="btn ink" data-cb="${cb(() => closeDialog())}">Done</button>` });
  }
  function dlgZones(g) {
    const x = display(g.display) || mainDisplay(); const w = g.ws ? wsById(g.ws) : null;
    const scopeText = w ? `${w.name} on every display` : g.display && D().tiling.displays[g.display] ? `Every Workspace on ${x.name}` : 'Every Workspace and display';
    const cols = g.draft; const n = cols.length - 1;
    const regions = Array.from({ length: n }, (_, i) => {
      const a = cols[i] * 100; const b = cols[i + 1] * 100;
      const style = x.portrait ? `left:1%;right:1%;top:calc(${a}% + 0.6%);height:calc(${b - a}% - 1.2%)` : `top:1.2%;bottom:1.2%;left:calc(${a}% + 0.5%);width:calc(${b - a}% - 1%)`;
      return `<div class="zone-region${g.selected === i ? ' selected' : ''}" style="${style}"><button type="button" class="zone-badge" data-k="zr-${i}" aria-pressed="${g.selected === i}" data-cb="${cb(() => { g.selected = i; })}"><strong>${i + 1}</strong><span>${Math.round((cols[i + 1] - cols[i]) * (x.portrait ? x.h : x.w))} pt</span></button></div>`;
    }).join('');
    const changed = JSON.stringify(cols) !== JSON.stringify(g.base);
    const presets = Object.entries(ZONE_PRESETS).map(([id, z]) => `<label class="zone-preset"><input type="radio" name="zone-start" data-k="zp-${id}" ${JSON.stringify(z.cols) === JSON.stringify(cols) ? 'checked' : ''} data-cb="${cb(() => { g.history.push(clone(g.draft)); g.draft = clone(z.cols); g.selected = 0; })}">${zoneThumb(z, { portrait: x.portrait })}${z.name}</label>`).join('');
    const split = cb(() => { const i = g.selected; const a = cols[i]; const b = cols[i + 1]; g.history.push(clone(cols)); cols.splice(i + 1, 0, (a + b) / 2); });
    const merge = cb(() => { const i = g.selected; if (n < 2) return; g.history.push(clone(cols)); cols.splice(i + 1 < cols.length - 1 ? i + 1 : i, 1); g.selected = Math.min(i, cols.length - 2); });
    const sel = g.selected;
    const body = `<div class="zone-state"><p><strong>${esc(scopeText)}</strong> · ${esc(g.name)}</p></div><div class="zone-editor-body">
      <div class="zone-editor-main"><div class="zone-start"><span class="zone-caption">Start from</span><div class="zone-presets">${presets}</div></div>
        <div class="zone-stage"><div class="zone-stage-head"><span class="zone-display-name"><strong>${esc(x.name)}</strong><small>${x.w} × ${x.h}</small></span></div>
          <div class="zone-bezel" style="width:min(100%, ${Math.round(380 * x.w / x.h) + 14}px)"><div class="zone-canvas wp-zone-canvas" style="aspect-ratio:${x.w} / ${x.h};width:100%">${regions}</div></div></div>
        <p class="zone-area-note">Drag the dividers on your real display with <strong>Edit on ${esc(x.name)}</strong>.</p></div>
      <aside class="zone-inspector"><div class="zone-selection"><header><h3>Zone ${sel + 1}</h3><p>${Math.round((cols[sel + 1] - cols[sel]) * 100)}% of the ${x.portrait ? 'height' : 'width'}</p></header>
        <div class="zone-split-buttons"><button type="button" class="btn" data-k="z-split" data-cb="${split}">Split in two</button><button type="button" class="btn" data-k="z-merge" ${n < 2 ? 'disabled' : ''} data-cb="${merge}">Merge with the next</button></div>
        <div class="zone-selection-actions"><span>${plural(n, 'zone')}</span></div>
        <button type="button" class="btn" id="z-overlay" data-cb="${cb(() => toast(`Editing on ${x.name} opens over the display itself.`))}">Edit on ${esc(x.name)}</button></div></aside></div>`;
    const tools = `<span class="zone-history"><button type="button" class="icon-btn" aria-label="Undo" title="Undo" ${g.history.length ? '' : 'disabled'} data-k="z-undo" data-cb="${cb(() => { g.draft = g.history.pop(); g.selected = 0; })}">${ic('undo')}</button><button type="button" class="icon-btn" aria-label="Redo" title="Redo" disabled>${ic('redo')}</button></span>`;
    const apply = cb(() => {
      const t = D().tiling; const id = `own-${Date.now()}`;
      const preset = Object.entries(ZONE_PRESETS).find(([, z]) => JSON.stringify(z.cols) === JSON.stringify(cols));
      const zid = preset ? preset[0] : id;
      if (!preset) t.zoneLayouts.push({ id, name: `${x.name} zones`, cols: clone(cols) });
      if (w) { w.zoneLayout = zid; w.layout = 'zones'; } else if (g.display && t.displays[g.display]) t.displays[g.display].zoneLayout = zid; else t.zoneLayout = zid;
      saved(); toast(`Applied zones for ${w ? w.name : g.display && t.displays[g.display] ? x.name : 'every Workspace'}.`); closeDialog();
    });
    return dialog(`Zones · ${esc(w ? w.name : x.name)}`, body, { cls: 'zone-dialog', headTools: tools, foot: `<button type="button" class="btn ghost" data-cb="${cb(() => closeDialog())}">Cancel</button><button type="button" class="btn ink" id="z-apply" ${changed ? '' : 'disabled'} data-cb="${apply}">Apply</button>` });
  }
  function dlgNew(g) {
    const d = D(); const names = d.workspaces.map((w) => w.name.toLowerCase());
    const trimmed = g.name.trim(); const dup = names.includes(trimmed.toLowerCase());
    const free = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'].filter((x) => !Object.values(d.tiling.keys).includes(`⌥${x}`));
    const ok = trimmed && !dup;
    const create = cb(() => {
      if (!ok) return;
      if (g.step !== null && g.step < 2) { g.step++; return; }
      const id = `w${Date.now()}`;
      d.workspaces.splice(g.position, 0, { id, name: trimmed, color: g.color, display: g.display, layout: null, displayLayouts: {}, zoneLayout: null, windows: [], enter: [], leave: [], benches: [] });
      if (g.digit) { d.tiling.keys[`switch:${id}`] = `⌥${g.digit}`; d.tiling.keys[`send:${id}`] = `⌥⇧${g.digit}`; }
      if (!d.focused) d.focused = id;
      S.dialog = null; saved(); toast(`Created ${trimmed}`); go('workspace', { ws: id });
    });
    const st = g.step;
    const nameField = `<label class="ws-field"><span>Name</span><input type="text" id="new-name" data-autofocus value="${esc(g.name)}" aria-invalid="${dup}" data-in="${cb((v) => { g.name = v; })}" data-rr="1" data-enter="${create}">${dup ? `<span role="alert">${esc(trimmed)} already uses that name. Names ignore case.</span>` : ''}</label>
      ${!trimmed ? `<div class="ws-suggest" role="group" aria-label="Suggested names">${SUGGEST_NAMES.filter((s) => !names.includes(s.toLowerCase())).slice(0, 4).map((s) => `<button type="button" class="btn sm ghost" data-k="sg-${s}" data-cb="${cb(() => { g.name = s; })}">${s}</button>`).join('')}</div>` : ''}`;
    const colour = `<fieldset class="ws-colours"><legend>Colour</legend><button type="button" class="ws-plate auto" aria-label="Auto" aria-pressed="${g.color === null}" data-k="nc-auto" data-cb="${cb(() => { g.color = null; })}">A</button>${PLATES.map(([n, c]) => `<button type="button" class="ws-plate" aria-label="${n}" aria-pressed="${g.color === c}" data-k="nc-${c}" style="background:var(--${c})" data-cb="${cb(() => { g.color = c; })}"></button>`).join('')}</fieldset>`;
    const disp = `<div class="ws-field"><span>Display</span>${dd('Display', g.display, [{ v: '', t: 'Main display', d: 'Follows whichever is main' }, ...d.displays.map((x) => ({ v: x.id, t: x.name, d: x.main ? 'Main' : '' }))], (v) => { g.display = v; }, { k: 'new-disp' })}</div>`;
    const keys = `<fieldset class="ws-key-digits"><legend>Keys</legend><div class="ws-digits">${['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'].map((x) => `<button type="button" class="kc" data-k="nd-${x}" aria-pressed="${g.digit === x}" ${free.includes(x) ? '' : 'disabled title="In use"'} aria-label="${free.includes(x) ? x : `${x}, in use`}" data-cb="${cb(() => { g.digit = x; })}">${x}</button>`).join('')}</div>
      <p class="ws-muted">${g.digit ? `⌥${g.digit} switches to it; ⌥⇧${g.digit} sends the front window there.` : 'No keys for now. Add them later in Keys.'}</p>
      <label class="wp-check"><input type="checkbox" data-k="nd-none" ${g.digit ? '' : 'checked'} data-cb="${cb(() => { g.digit = g.digit ? null : free[0] || null; })}"> No keys for now</label></fieldset>`;
    const placeIt = d.workspaces.length ? `<div class="ws-field"><span>Place it</span>${dd('Place it', String(g.position), [{ v: String(d.workspaces.length), t: 'At the end' }, { v: '0', t: 'At the start' }, ...d.workspaces.slice(0, -1).map((w, i) => ({ v: String(i + 1), t: `After ${w.name}` }))], (v) => { g.position = +v; }, { k: 'new-pos' })}</div>` : '';
    const body = st === null ? `${nameField}${colour}${disp}${keys}${placeIt}` : st === 0 ? `<p class="ws-muted" aria-live="polite">Step 1 of 3 · Name</p>${nameField}${colour}` : st === 1 ? `<p class="ws-muted" aria-live="polite">Step 2 of 3 · Display and place</p>${disp}${placeIt}` : `<p class="ws-muted" aria-live="polite">Step 3 of 3 · Keys</p>${keys}`;
    const foot = `<button type="button" class="btn ghost" data-cb="${cb(() => closeDialog())}">Cancel</button>
      ${st === null ? `<button type="button" class="btn" data-k="new-steps" data-cb="${cb(() => { g.step = 0; })}">Step by step…</button>` : st === 0 ? `<button type="button" class="btn" data-cb="${cb(() => { g.step = null; })}">All on one page</button>` : `<button type="button" class="btn" data-cb="${cb(() => { g.step--; })}">Back</button>`}
      <button type="button" class="btn ink" id="new-create" ${ok ? '' : 'disabled'} data-cb="${create}">${st !== null && st < 2 ? 'Next' : 'Create'}</button>`;
    return dialog('New Workspace', `<form class="dlg-body ws-form" onsubmit="return false">${body}</form>`, { cls: 'ws-dialogue', foot });
  }
  function dlgRename(g) {
    const w = wsById(g.ws); const trimmed = g.name.trim();
    const dup = D().workspaces.some((x) => x !== w && x.name.toLowerCase() === trimmed.toLowerCase());
    const ok = trimmed && !dup && trimmed !== w.name;
    const go2 = cb(() => { if (!ok) return; if (!g.confirm) { g.confirm = true; return; } const was = w.name; w.name = trimmed; S.dialog = null; saved(); toast(`Renamed ${was} to ${trimmed}`); renderAll(); $('#ws-rename')?.focus(); });
    const body = g.confirm ? `<h3>${esc(w.name)} → ${esc(trimmed)}</h3><p>Workspace links, its display and window history move to the new name together.</p><ul class="ws-links">${Object.entries(D().tiling.keys).filter(([c]) => c.endsWith(`:${w.id}`)).map(([c, k]) => `<li>${kc(k)} ${esc(cap(cellDoes(c)))}</li>`).join('')}${w.benches.map((b) => `<li>Bench <strong>${esc(b.name)}</strong>${b.landing ? ' · Lands here' : ''}</li>`).join('')}</ul>`
      : `<label class="ws-field"><span>Name</span><input type="text" id="rn-name" data-autofocus value="${esc(g.name)}" aria-invalid="${dup}" data-in="${cb((v) => { g.name = v; })}" data-rr="1" data-enter="${go2}">${dup ? `<span role="alert">${esc(trimmed)} is taken. Names ignore case.</span>` : ''}</label>`;
    return dialog('Rename Workspace', `<form class="dlg-body ws-form" onsubmit="return false">${body}</form>`, { cls: 'ws-dialogue', foot: `<button type="button" class="btn ghost" data-cb="${cb(() => closeDialog())}">Cancel</button><button type="button" class="btn ink" id="rn-ok" ${ok ? '' : 'disabled'} data-cb="${go2}">${g.confirm ? 'Rename' : 'Continue'}</button>` });
  }
  function dlgRemove(g) {
    const d = D(); const w = wsById(g.ws); const target = wsById(g.target);
    const rm = cb(() => {
      const i = wsIndex(w); const keys = Object.entries(d.tiling.keys).filter(([c]) => c.endsWith(`:${w.id}`));
      d.workspaces.splice(i, 1); keys.forEach(([c]) => delete d.tiling.keys[c]);
      if (target) target.windows.push(...w.windows);
      if (d.focused === w.id) d.focused = target?.id || null;
      for (const k of Object.keys(d.active)) if (d.active[k] === w.id) d.active[k] = target?.id || null;
      S.dialog = null; saved();
      toast(`Removed ${w.name}.${target ? ` Its windows moved to ${target.name}.` : ''}`, { undo: () => { d.workspaces.splice(i, 0, w); keys.forEach(([c, k]) => { d.tiling.keys[c] = k; }); if (target) target.windows.splice(target.windows.length - w.windows.length); } });
      go(target ? 'workspace' : 'displays', { ws: target?.id });
    });
    const body = `<h3>Remove ${esc(w.name)}?</h3>${d.workspaces.length > 1 ? `<div class="ws-field"><span>Move its windows and Bench targets to</span>${dd('Move its windows and Bench targets to', g.target, d.workspaces.filter((x) => x !== w).map((x) => ({ v: x.id, t: x.name })), (v) => { g.target = v; }, { k: 'rm-target' })}</div>` : '<p>Windows stay on their displays. With management on, each display tiles as one group.</p>'}
      <ol class="ws-links"><li>Parked windows come back first.</li><li>${target ? `Windows and Bench targets move to ${esc(target.name)}.` : 'Bench targets are cleared.'} Its keys and display are removed.</li></ol>`;
    return dialog('Remove Workspace', `<div class="dlg-body ws-form">${body}</div>`, { cls: 'ws-dialogue', foot: `<button type="button" class="btn ghost" data-autofocus data-cb="${cb(() => closeDialog())}">Cancel</button><button type="button" class="btn ink wp-danger" id="rm-ok" data-cb="${rm}">Remove ${esc(w.name)}</button>` });
  }
  function dlgAddRule(g) {
    const d = D();
    if (!g.picked) {
      const q = g.search.toLowerCase();
      const apps = APPS.filter(([n, id]) => !q || n.toLowerCase().includes(q) || id.includes(q));
      const ruled = (n) => d.rules.find((r) => r.label === n);
      const pick = (n, id) => { const r = ruled(n); if (r) { S.dialog = null; S.ui.ruleOpen = r.id; S.ui.ruleDraft = r.kind; announce(`${n} already has a rule: ${RULE[r.kind][1]}. Change it here.`); return; } g.picked = { label: n, ids: [id] }; g.choice = null; };
      const body = `<div class="dlg-body ar-add"><section class="ar-last" aria-label="The app you used last">${appTile('Figma', 32)}<span class="ar-name"><strong>Figma</strong><small>The app you used last · <span class="mono">com.figma.Desktop</span>${ruled('Figma') ? ` · ${RULE[ruled('Figma').kind][1]}` : ''}</small></span><button type="button" class="btn ink" id="ar-last" data-cb="${cb(() => pick('Figma', 'com.figma.Desktop'))}">Choose Figma</button></section>
        <h3>Or search installed apps</h3><label class="search ar-search wp-ar-search">${ic('search')}<input type="search" aria-label="Search installed apps" placeholder="Search installed apps" id="ar-search" value="${esc(g.search)}" data-in="${cb((v) => { g.search = v; })}" data-rr="1"></label>
        <ul class="wp-app-list" data-scroll="ar">${apps.map(([n, id]) => `<li><button type="button" class="wp-app-row" data-k="ar-${n}" data-cb="${cb(() => pick(n, id))}">${appTile(n, 26)}<span><strong>${esc(n)}</strong><small class="mono">${esc(id)}</small></span>${ruled(n) ? `<em>${RULE[ruled(n).kind][1]}</em>` : ''}</button></li>`).join('') || '<li class="ws-muted">No apps match.</li>'}</ul>
        <button type="button" class="link-btn" aria-expanded="${g.manual}" data-k="ar-manual" data-cb="${cb(() => { g.manual = !g.manual; })}">Can’t find it? Enter its bundle ID or name</button>
        ${g.manual ? `<div class="ar-manual"><label class="ws-field"><span>ID or name</span><input type="text" class="mono" id="ar-id" value="${esc(g.manualText || '')}" data-in="${cb((v) => { g.manualText = v; })}"></label><button type="button" class="btn" data-cb="${cb(() => { const v = (g.manualText || '').trim(); if (v) { g.picked = { label: v.split('.').pop(), ids: [v] }; } })}">Choose</button></div>` : ''}</div>`;
      return dialog('Add rule', body, { eyebrow: 'App rules', cls: 'ar-dialog wp-mid', foot: `<button type="button" class="btn ghost" data-cb="${cb(() => closeDialog())}">Cancel</button>` });
    }
    const p = g.picked;
    const body = `<div class="dlg-body ar-add"><p class="ws-muted mono">${esc(p.ids.join(' · '))}</p><fieldset class="ar-cards"><legend>What should Nimble do with ${esc(p.label)}?</legend>
      ${['float', 'exclude'].map((o) => `<label class="ar-card${g.choice === o ? ' on' : ''}"><input type="radio" name="ar-choice" data-k="ac-${o}" ${o === 'float' ? 'data-autofocus' : ''} ${g.choice === o ? 'checked' : ''} data-cb="${cb(() => { g.choice = o; })}">${ic(o)}<span><strong>${RULE[o][0]}</strong><small>${o === 'float' ? 'Stays in its Workspace, where you put it.' : 'Nimble never moves, sizes or hides it.'}</small></span></label>`).join('')}</fieldset>
      <details class="disclosure ar-means"><summary>${ic('chev')}<span>What each rule means</span></summary><div class="disclosure-body"><table><thead><tr><th scope="col"><span class="ws-hidden">Effect</span></th>${['layout', 'float', 'exclude'].map((o) => `<th scope="col" class="${g.choice === o ? 'on' : ''}">${RULE[o][0]}</th>`).join('')}</tr></thead>
      <tbody>${CONSEQUENCES.map(([label, ...cells]) => `<tr><th scope="row">${label}</th>${cells.map(([word, yes], j) => `<td class="${yes ? 'yes' : 'no'}${g.choice === ['layout', 'float', 'exclude'][j] ? ' on' : ''}">${ic(yes ? 'check' : 'x')}${word}</td>`).join('')}</tr>`).join('')}</tbody></table>
      <p class="ws-muted">Exclude from management takes priority over Float on its Workspace and saved Bench placements.</p></div></details></div>`;
    const add = cb(() => { if (!g.choice) return; d.rules.push({ id: `r${Date.now()}`, label: p.label, ids: p.ids, kind: g.choice }); toast(`${p.label}: ${RULE[g.choice][1]}.`); saved(); closeDialog(); });
    return dialog(`Rule for ${esc(p.label)}`, body, { eyebrow: 'Add rule', cls: 'ar-dialog wp-mid', foot: `<span class="ws-muted ar-applies">Applies within a second.${d.paused ? ' No window moves until you resume.' : ''}</span><button type="button" class="btn" data-cb="${cb(() => { g.picked = null; })}">Back</button><button type="button" class="btn ghost" data-cb="${cb(() => closeDialog())}">Cancel</button><button type="button" class="btn ink" id="ar-add" ${g.choice ? '' : 'disabled'} data-cb="${add}">Add rule</button>` });
  }
  function suggestions(scopeName) {
    const d = D(); const used = new Set(Object.values(d.tiling.keys)); const plan = [];
    const want = (cell, k) => { if (chord(cell)) return; plan.push({ cell, chord: k, skipped: used.has(k) ? `In use by ${cellName(Object.entries(d.tiling.keys).find(([, v]) => v === k)[0])}` : '' }); used.add(k); };
    if (scopeName === 'all') {
      d.workspaces.forEach((w, i) => { if (i < 10) { want(`switch:${w.id}`, `⌥${(i + 1) % 10}`); want(`send:${w.id}`, `⌥⇧${(i + 1) % 10}`); } });
      want('previous', '⌥['); want('next', '⌥]'); want('back', '⌥B');
    }
    const letters = { left: 'H', down: 'J', up: 'K', right: 'L' };
    for (const [dir] of DIRS) { want(`win:focus ${dir}`, `⌥${letters[dir]}`); want(`win:move ${dir}`, `⌥⇧${letters[dir]}`); want(`win:join ${dir}`, `⌃⌥${letters[dir]}`); }
    Object.entries({ previous: '⌥,', next: '⌥.', 'resize shrink': '⌥-', 'resize grow': '⌥=', balance: '⌥0', 'toggle-float': '⌥F', 'toggle-layout': '⌥A', 'toggle-fullscreen': '⌥⇧F' }).forEach(([c, k]) => want(`win:${c}`, k));
    return plan;
  }
  function dlgSuggest(g) {
    const plan = suggestions(g.scope); const adding = plan.filter((p) => !p.skipped);
    const table = (title, rows) => rows.length ? `<section class="ws-plan" aria-label="${title}"><h3>${title}</h3><table><tbody>${rows.map((p) => `<tr class="${p.skipped ? 'skipped' : ''}"><th scope="row">${esc(cellName(p.cell))}</th><td>${kc(p.chord)}</td><td>${p.skipped ? `<small class="ws-muted">Skipped. ${esc(p.skipped)}</small>` : ''}</td></tr>`).join('')}</tbody></table></section>` : '';
    const add = cb(() => { adding.forEach((p) => { D().tiling.keys[p.cell] = p.chord; }); saved(); toast(`Added ${plural(adding.length, 'key')}`); closeDialog(); });
    return dialog(g.scope === 'window' ? 'Suggested window keys' : 'Suggested keys', `<div class="dlg-body" data-scroll="sg"><p>${adding.length ? 'Fills the keys you haven’t set. Keys you’ve set stay as they are.' : 'There’s nothing to add: every suggested key is set or taken.'}</p>${table('Workspaces', plan.filter((p) => !p.cell.startsWith('win:')))}${table('Windows', plan.filter((p) => p.cell.startsWith('win:')))}</div>`,
      { cls: 'ws-plan-dialog', foot: `<button type="button" class="btn ghost" data-cb="${cb(() => closeDialog())}">Cancel</button>${adding.length ? `<button type="button" class="btn ink" data-autofocus id="sg-add" data-cb="${add}">Add ${plural(adding.length, 'key')}</button>` : ''}` });
  }
  function dlgRestore() {
    return dialog('Restore positions?', '<div class="dlg-body"><p>Nimble puts each window back where it was before it first tiled it, then turns management off.</p></div>', { cls: 'ws-dialogue', foot: `<button type="button" class="btn ghost" data-cb="${cb(() => closeDialog())}">Cancel</button><button type="button" class="btn ink" data-autofocus data-cb="${cb(() => { D().managing = false; closeDialog(); toast('Restored positions. Window management is off.'); })}">Restore and turn off</button>` });
  }
  function dlgForget(g) {
    const d = D(); const x = display(g.display); const waiting = d.workspaces.filter((w) => w.display === x.id);
    const parts = [x.gaps && 'its own gaps', d.bar.displays[x.id] && 'its bar layout and readings'].filter(Boolean);
    const forget = cb(() => { d.away = d.away.filter((y) => y !== x); waiting.forEach((w) => { w.display = ''; }); S.dialog = null; saved(); toast(`Forgot ${x.name}`); renderAll(); });
    return dialog(`Forget ${esc(x.name)}?`, `<div class="dlg-body"><p>Nimble forgets ${esc(list(parts))}.${waiting.length ? ` ${esc(list(waiting.map((w) => w.name)))} ${waiting.length === 1 ? 'moves' : 'move'} to the main display.` : ''}</p></div>`, { cls: 'ws-dialogue', foot: `<button type="button" class="btn ghost" data-autofocus data-cb="${cb(() => closeDialog())}">Cancel</button><button type="button" class="btn ink wp-danger" data-cb="${forget}">Forget</button>` });
  }
  function dlgAddAccount() {
    const ai = D().bar.ai;
    const body = `<div class="dlg-body"><ul class="ai-account-kinds" aria-label="Integrations">${AI_PROVIDERS.filter(([id]) => id === 'codex' || !ai.accounts.some((a) => a.provider === id)).map(([id, n, login]) => `<li><button type="button" class="btn" data-k="acc-${id}" data-cb="${cb(() => { ai.accounts.push({ id: `a${Date.now()}`, provider: id, name: n }); saved(); toast(`Tracking ${n}`); closeDialog(); })}">${n}</button><span class="ws-muted">Uses your ${login} sign-in.</span></li>`).join('')}</ul></div>`;
    return dialog('Add account', body, { cls: 'ws-dialogue', eyebrow: 'AI usage' });
  }
  function dlgAccount(g) {
    const ai = D().bar.ai; const a = ai.accounts.find((x) => x.id === g.id);
    const body = `<div class="dlg-body"><label class="ws-field"><span>Nickname</span><input type="text" id="acc-name" data-autofocus value="${esc(a.name)}" data-in="${cb((v) => { a.name = v || 'Claude'; })}"></label>
      <div class="wp-row-split"><span><strong>Pause checks</strong><small class="ws-muted">Keeps the account, without checking it.</small></span>${sw('Pause checks', !!a.paused, (v) => { a.paused = v; saved(); }, { k: 'acc-pause' })}</div>
      <p class="ws-muted">Uses your ${esc(AI_PROVIDERS.find(([id]) => id === a.provider)[2])} sign-in.</p></div>`;
    return dialog(`Configure ${esc(a.name)}`, body, { cls: 'ws-dialogue', eyebrow: 'AI usage', foot: `<button type="button" class="btn ghost wp-danger-text" data-cb="${cb(() => { ai.accounts = ai.accounts.filter((x) => x !== a); saved(); toast(`Stopped tracking ${a.name}.`, { undo: () => ai.accounts.push(a) }); closeDialog(); })}">Stop tracking</button><button type="button" class="btn ink" data-cb="${cb(() => { saved(); closeDialog(); })}">Done</button>` });
  }

  // ---------------------------------------------------------------- render
  function focusSnap() {
    const a = document.activeElement;
    if (!a || a === document.body) return null;
    const key = a.id ? `#${CSS.escape(a.id)}` : a.dataset && a.dataset.k ? `[data-k="${CSS.escape(a.dataset.k)}"]` : null;
    return key ? { key, s: a.selectionStart, e: a.selectionEnd, inDialog: !!a.closest('.dlg') } : null;
  }
  function renderAll(pageChanged = false) {
    const snap = focusSnap();
    const scrolls = Object.fromEntries($$('[data-scroll]').map((el) => [el.dataset.scroll, el.scrollTop]));
    const hadDialog = !!$('#dlg-root .dlg');
    CB = {}; DD = {}; MENUS = {}; cbn = 0;
    closeFloat();
    document.documentElement.dataset.theme = S.theme;
    renderStudy(); renderStrip(); renderNav();
    const page = { displays: pageDisplays, workspace: pageWorkspace, layout: pageLayout, bar: pageBar, focus: pageFocus, keys: pageKeys, rules: pageRules, events: pageEvents }[S.route.page] || pageDisplays;
    $('#main').innerHTML = page();
    $('#main').setAttribute('aria-label', S.route.page === 'workspace' ? `Workspace ${wsById(S.route.ws)?.name || ''}` : $('#main h1')?.textContent || 'Workspaces');
    $('#dlg-root').innerHTML = renderDialog();
    const dlg = $('#dlg-root .dlg');
    $('#frame-inert').inert = !!dlg;
    layoutStage();
    for (const [k, v] of Object.entries(scrolls)) { const el = $(`[data-scroll="${k}"]`); if (el) el.scrollTop = v; }
    syncHash();
    if (dlg && !hadDialog && S.dialog.kind === 'bar-look' && S.dialog.section !== 'layout') setTimeout(() => $(`#lk-${S.dialog.section}`)?.scrollIntoView({ block: 'start' }), 0);
    if (dlg && !hadDialog) {
      const first = $('[data-autofocus]', dlg) || $('.dlg-body input, .dlg-body button:not([disabled]), .dlg-head button', dlg);
      (first || dlg).focus({ preventScroll: false });
      return;
    }
    if (snap) {
      const el = $(snap.key);
      if (el) { el.focus({ preventScroll: true }); try { if (snap.s != null && el.setSelectionRange) el.setSelectionRange(snap.s, snap.e); } catch (e) { /* not a text field */ } }
      else if (dlg && snap.inDialog) { (($('[data-autofocus]', dlg)) || dlg).focus(); }
    } else if (dlg) dlg.focus();
    if (!pageChanged) return;
    const af = $('#main [data-autofocus]'); if (af) af.focus();
  }
  function refreshLive() {
    $$('[data-live-bar]').forEach((el) => {
      const big = el.classList.contains('big'); const thumb = el.classList.contains('thumb'); if (thumb) return;
      const g = S.dialog;
      if (g && g.kind === 'bar-look' && el.closest('.wp-lk-preview')) el.outerHTML = barPreview(look().values, { d: g.external ? { id: 'ext', notched: false } : mainDisplay(), cls: 'big' });
      else if (!big) el.outerHTML = barPreview(look().values, {});
    });
    $$('[data-live-gapnote]').forEach((el) => { const x = selectedDisplay(); el.textContent = gapNote(x); $(`[data-k="own-${x.id}"]`)?.setAttribute('aria-checked', String(!!ownGaps(x.id))); });
    if ($('#dk-board')) $$('.dk-disp:not(.away)').forEach((el) => {
      const x = display(el.dataset.disp); const w = S.route.page === 'workspace' && shownOn(wsById(S.route.ws)).d === x ? wsById(S.route.ws) : activeOn(x.id);
      $('.dd-screen', el).innerHTML = `${x.notched ? '<span class="dd-notch"></span>' : ''}${drawScreen(x, { w, parts: true, focusOn: D().focused && w && w.id === D().focused })}`;
    });
    $$('[data-live-scroll]').forEach((el) => { el.outerHTML = scrollPreview(); });
    $$('[data-live-spacing]').forEach((el) => { el.outerHTML = spacingPreview(); });
    $$('[data-live-focus]').forEach((el) => { el.innerHTML = focusScene(D().focus, { moved: S.ui.focusMoved }); });
  }

  // ---------------------------------------------------------------- floating lists: dropdowns and menus
  let floatEl = null; let floatFor = null;
  function closeFloat(returnFocus = false) {
    if (floatEl) { floatEl.remove(); floatEl = null; }
    if (floatFor) { floatFor.setAttribute('aria-expanded', 'false'); if (returnFocus) floatFor.focus(); floatFor = null; }
  }
  function placeFloat(el, anchor, align = 'start') {
    const r = anchor.getBoundingClientRect(); const app = $('#app').getBoundingClientRect();
    el.style.minWidth = `${Math.max(r.width, 160)}px`;
    document.querySelector('#app').append(el);
    const h = el.offsetHeight; const w = el.offsetWidth;
    let top = r.bottom + 4; if (top + h > window.innerHeight - 8) top = Math.max(app.top + 8, r.top - h - 4);
    let left = align === 'end' ? r.right - w : r.left; left = Math.max(8, Math.min(left, window.innerWidth - w - 8));
    el.style.top = `${top}px`; el.style.left = `${left}px`;
    el.style.maxHeight = `${Math.max(160, window.innerHeight - top - 12)}px`;
  }
  function openDropdown(btn) {
    const k = btn.dataset.dd; const spec = DD[k]; if (!spec) return;
    closeFloat(); floatFor = btn; btn.setAttribute('aria-expanded', 'true');
    const el = document.createElement('div'); el.className = 'dropdown-list wp-float'; el.setAttribute('role', 'listbox'); el.setAttribute('aria-label', spec.label); el.tabIndex = -1;
    el.innerHTML = spec.options.map((o, i) => `<div role="option" id="ddo-${i}" aria-selected="${o.v === spec.value}" data-i="${i}" class="${o.v === spec.value ? 'active' : ''}">${ic('check')}${o.sw ? `<span class="dropdown-swatch" style="background:${o.sw}"></span>` : ''}<span>${esc(o.t)}</span>${o.d ? `<small>${esc(o.d)}</small>` : ''}</div>`).join('');
    floatEl = el; placeFloat(el, btn);
    let active = Math.max(0, spec.options.findIndex((o) => o.v === spec.value));
    const mark = () => { $$('[role="option"]', el).forEach((o, i) => o.classList.toggle('active', i === active)); el.setAttribute('aria-activedescendant', `ddo-${active}`); $(`#ddo-${active}`, el)?.scrollIntoView({ block: 'nearest' }); };
    mark(); el.focus();
    const pick = (i) => { const o = spec.options[i]; closeFloat(); spec.onPick(o.v); saved(); renderAll(); $(`[data-k="${CSS.escape(k)}"]`)?.focus(); };
    el.addEventListener('click', (e) => { const o = e.target.closest('[role="option"]'); if (o) pick(+o.dataset.i); });
    el.addEventListener('mousemove', (e) => { const o = e.target.closest('[role="option"]'); if (o && +o.dataset.i !== active) { active = +o.dataset.i; mark(); } });
    el.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowDown') { active = Math.min(spec.options.length - 1, active + 1); mark(); e.preventDefault(); }
      else if (e.key === 'ArrowUp') { active = Math.max(0, active - 1); mark(); e.preventDefault(); }
      else if (e.key === 'Home') { active = 0; mark(); e.preventDefault(); } else if (e.key === 'End') { active = spec.options.length - 1; mark(); e.preventDefault(); }
      else if (e.key === 'Enter' || e.key === ' ') { pick(active); e.preventDefault(); }
      else if (e.key === 'Escape' || e.key === 'Tab') { e.preventDefault(); e.stopPropagation(); closeFloat(true); }
    });
  }
  function openMenu(btn) {
    const k = btn.dataset.menu; const spec = MENUS[k]; if (!spec) return;
    closeFloat(); floatFor = btn; btn.setAttribute('aria-expanded', 'true');
    const el = document.createElement('div'); el.className = 'pop wp-float'; el.setAttribute('role', 'menu');
    el.innerHTML = spec.items.map((it, i) => `${it.sep ? '<hr>' : ''}<button type="button" role="menuitem" data-i="${i}" class="${it.danger ? 'danger' : ''}" ${it.disabled ? 'disabled' : ''}>${it.icon ? ic(it.icon) : ''}${esc(it.label)}${it.detail ? `<small>${esc(it.detail)}</small>` : ''}</button>`).join('');
    floatEl = el; placeFloat(el, btn, spec.align);
    const items = $$('button:not([disabled])', el); items[0]?.focus();
    el.addEventListener('click', (e) => { const b = e.target.closest('button[data-i]'); if (!b) return; const it = spec.items[+b.dataset.i]; closeFloat(true); it.onSelect(); renderAll(); if (!S.dialog) $(`[data-k="${CSS.escape(k)}"]`)?.focus(); const af = $('#main [data-autofocus]'); if (af) af.focus(); });
    el.addEventListener('keydown', (e) => {
      const i = items.indexOf(document.activeElement);
      if (e.key === 'ArrowDown') { items[(i + 1) % items.length].focus(); e.preventDefault(); }
      else if (e.key === 'ArrowUp') { items[(i - 1 + items.length) % items.length].focus(); e.preventDefault(); }
      else if (e.key === 'Escape' || e.key === 'Tab') { e.preventDefault(); e.stopPropagation(); closeFloat(true); }
    });
  }

  // ---------------------------------------------------------------- key recording
  const CODE_KEYS = { BracketLeft: '[', BracketRight: ']', Backquote: '`', Comma: ',', Period: '.', Minus: '-', Equal: '=', Slash: '/', Semicolon: ';', Quote: "'", Backslash: '\\', Space: 'Space', Tab: '⇥', Enter: '↩', ArrowLeft: '←', ArrowRight: '→', ArrowUp: '↑', ArrowDown: '↓' };
  let recTimer = 0;
  function startRecording(cell) { S.ui.recording = cell; S.ui.held = ''; S.ui.clash = null; S.ui.keyNote = null; armRecTimer(); renderAll(); }
  function armRecTimer() { clearTimeout(recTimer); recTimer = setTimeout(() => { if (!S.ui.recording) return; S.ui.keyNote = { cell: S.ui.recording, text: 'Stopped listening. Choose the key again to record one.' }; S.ui.recording = null; renderAll(); }, 14000); }
  function onRecordKey(e) {
    const cell = S.ui.recording; if (!cell) return false;
    e.preventDefault(); e.stopPropagation(); if (e.repeat) return true;
    if (e.key === 'Escape') { S.ui.recording = null; renderAll(); return true; }
    const mods = `${e.ctrlKey ? '⌃' : ''}${e.altKey ? '⌥' : ''}${e.shiftKey ? '⇧' : ''}${e.metaKey ? '⌘' : ''}`;
    if ((e.key === 'Backspace' || e.key === 'Delete') && !mods) { delete D().tiling.keys[cell]; S.ui.recording = null; saved(); renderAll(); return true; }
    let key = null;
    if (/^Key[A-Z]$/.test(e.code)) key = e.code.slice(3); else if (/^Digit\d$/.test(e.code)) key = e.code.slice(5); else if (/^F\d+$/.test(e.code)) key = e.code; else key = CODE_KEYS[e.code] || null;
    if (!key) { S.ui.held = mods ? `${mods}…` : ''; armRecTimer(); renderAll(); return true; }
    if (!mods && !/^F\d+$/.test(key)) { S.ui.held = 'Add ⌃, ⌥, ⇧ or ⌘'; armRecTimer(); renderAll(); return true; }
    const k = `${mods}${key}`;
    S.ui.recording = null;
    if (k === '⌘Q' || k === '⌘⇥' || k === '⌘Space') { S.ui.keyNote = { cell, text: `${k} belongs to macOS. Choose another key.` }; renderAll(); return true; }
    const other = Object.entries(D().tiling.keys).find(([c, v]) => v === k && c !== cell);
    if (other) { S.ui.clash = { cell, chord: k, other: other[0] }; renderAll(); return true; }
    D().tiling.keys[cell] = k; saved(); renderAll();
    return true;
  }

  // ---------------------------------------------------------------- events
  function onClick(e) {
    const t = e.target;
    if (floatEl && !floatEl.contains(t) && !(floatFor && floatFor.contains(t))) closeFloat();
    const study = t.closest('[data-study]');
    if (study) {
      const [k, v] = study.dataset.study.split(':');
      if (k === 'theme') S.theme = v; else { loadScenario(v); S.dialog = null; }
      renderAll(true); return;
    }
    const stat = t.closest('[data-cb-static]');
    if (stat) { toast(stat.dataset.cbStatic === 'benches' ? 'Benches isn’t part of this study.' : stat.dataset.cbStatic === 'leaders' ? 'Leader Cuts isn’t part of this study.' : stat.dataset.cbStatic === 'settings' ? 'Settings isn’t part of this study.' : 'Nimble 0.61.2 is up to date.'); return; }
    const rec = t.closest('[data-rec]');
    if (rec) { const cell = rec.dataset.rec; if (S.ui.recording === cell) { S.ui.recording = null; renderAll(); } else startRecording(cell); return; }
    if (S.ui.recording && !t.closest('[data-rec]')) { S.ui.recording = null; renderAll(); }
    const ddb = t.closest('[data-dd]'); if (ddb) { if (floatFor === ddb) closeFloat(); else openDropdown(ddb); return; }
    const mb = t.closest('[data-menu]'); if (mb) { if (floatFor === mb) closeFloat(); else openMenu(mb); return; }
    const goEl = t.closest('[data-go]');
    if (goEl) { e.preventDefault(); if (S.dialog) S.dialog = null; go(goEl.dataset.go, { ws: goEl.dataset.ws }); return; }
    const c = t.closest('[data-cb]');
    if (c && CB[c.dataset.cb]) {
      if (c.tagName === 'INPUT' && c.type === 'radio') { /* change handles radios */ }
      const r = CB[c.dataset.cb](c, e);
      if (r !== 'keep' && c.isConnected !== false) renderAll();
    }
  }
  function onInput(e) {
    const el = e.target; const id = el.dataset && el.dataset.in; if (!id || !CB[id]) return;
    CB[id](el.value, el);
    if (el.dataset.rr) renderAll(); else refreshLive();
  }
  function onChange(e) {
    const el = e.target;
    // No full render here: a change fires on blur, and replacing the page then would swallow the click that caused the blur.
    if (el.dataset && el.dataset.in && el.type !== 'text' && el.type !== 'search' && el.tagName !== 'TEXTAREA') { saved(); refreshLive(); }
    if (el.tagName === 'TEXTAREA' && el.dataset.blur && CB[el.dataset.blur]) CB[el.dataset.blur](el);
  }
  function onKey(e) {
    if (S.ui.recording && onRecordKey(e)) return;
    const el = e.target;
    if (e.key === 'Enter' && el.dataset && el.dataset.enter && CB[el.dataset.enter]) { e.preventDefault(); CB[el.dataset.enter](el); renderAll(); return; }
    if (e.key === 'Enter' && el.tagName === 'TEXTAREA' && !e.shiftKey && el.dataset.blur) { e.preventDefault(); CB[el.dataset.blur](el); renderAll(); return; }
    if (e.key === 'Escape') {
      if (floatEl) { e.preventDefault(); closeFloat(true); return; }
      if (S.dialog) { e.preventDefault(); closeDialog(); return; }
      if (S.ui.adding) { S.ui.adding = null; renderAll(); return; }
      if (S.ui.ruleOpen) { const id = S.ui.ruleOpen; S.ui.ruleOpen = null; renderAll(); $(`#rule-${id}`)?.focus(); return; }
    }
    if (e.key === 'Tab' && S.dialog) {
      const dlg = $('#dlg-root .dlg'); if (!dlg) return;
      const items = $$('button:not([disabled]), [href], input:not([disabled]), select, textarea, [tabindex]:not([tabindex="-1"])', dlg).filter((x) => x.offsetParent !== null);
      if (!items.length) return;
      const first = items[0]; const last = items[items.length - 1];
      if (e.shiftKey && (document.activeElement === first || document.activeElement === dlg)) { e.preventDefault(); last.focus(); }
      else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
    }
    // Reorder Workspaces from the keyboard.
    if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
      const row = el.closest && el.closest('.nv-ws');
      if (row) { e.preventDefault(); const id = row.dataset.ws; const i = D().workspaces.findIndex((w) => w.id === id); reorder(id, i + (e.key === 'ArrowUp' ? -1 : 1)); renderAll(); $(`#nv-ws-${id}`)?.focus(); return; }
      const act = el.closest && el.closest('[data-act-row]');
      if (act) { e.preventDefault(); const [wid, trig, j] = act.dataset.actRow.split('|'); const items = wsById(wid)[trig]; const to = +j + (e.key === 'ArrowUp' ? -1 : 1); if (to >= 0 && to < items.length) { const [a] = items.splice(+j, 1); items.splice(to, 0, a); saved(); announce(`Action moved to position ${to + 1}.`); renderAll(); $(`[data-k="act-${trig}-${to}"]`)?.focus(); } return; }
    }
  }
  // drag and drop
  function onDragStart(e) {
    const ws = e.target.closest && e.target.closest('.nv-ws');
    const chip = e.target.closest && e.target.closest('[data-chip]');
    const act = e.target.closest && e.target.closest('[data-act-row]');
    const rd = e.target.closest && e.target.closest('[data-reading]');
    if (ws) S.ui.drag = { type: 'ws', id: ws.dataset.ws };
    else if (chip) S.ui.drag = { type: 'chip', id: chip.dataset.chip };
    else if (act) S.ui.drag = { type: 'act', key: act.dataset.actRow };
    else if (rd) S.ui.drag = { type: 'rd', key: rd.dataset.reading };
    else return;
    e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', 'nimble');
  }
  function dropTarget(e) {
    const g = S.ui.drag; if (!g) return null;
    if (g.type === 'ws') return e.target.closest('.nv-ws');
    if (g.type === 'chip') return e.target.closest('.dk-disp:not(.away) .map-shelf, .dk-disp:not(.away) .dk-draw');
    if (g.type === 'act') return e.target.closest('[data-act-row]');
    if (g.type === 'rd') return e.target.closest('[data-reading]');
    return null;
  }
  function onDragOver(e) {
    const t = dropTarget(e); if (!t) return;
    e.preventDefault();
    $$('.drop').forEach((x) => { if (x !== t) x.classList.remove('drop'); });
    t.classList.add('drop');
  }
  function onDrop(e) {
    const t = dropTarget(e); const g = S.ui.drag; S.ui.drag = null; $$('.drop').forEach((x) => x.classList.remove('drop'));
    if (!t || !g) return; e.preventDefault();
    if (g.type === 'ws') { const to = D().workspaces.findIndex((w) => w.id === t.dataset.ws); reorder(g.id, to); }
    if (g.type === 'chip') {
      const did = t.closest('.dk-disp').dataset.disp; const w = wsById(g.id); if (!w || shownOn(w).d.id === did) return;
      const was = w.display; const from = shownOn(w).d.name; w.display = did; saved();
      toast(`Moved ${w.name} to ${display(did).name}`, { undo: () => { w.display = was; } }); announce(`Moved ${w.name} from ${from} to ${display(did).name}.`);
    }
    if (g.type === 'act') {
      const [wid, trig, from] = g.key.split('|'); const [wid2, trig2, to] = t.dataset.actRow.split('|');
      if (wid === wid2 && trig === trig2 && from !== to) { const items = wsById(wid)[trig]; const [a] = items.splice(+from, 1); items.splice(+to, 0, a); saved(); }
    }
    if (g.type === 'rd') {
      const [did, from] = g.key.split('|'); const [did2, to] = t.dataset.reading.split('|');
      if (did === did2 && from !== to) { const a = D().bar.displays[did].widgets; const [x] = a.splice(+from, 1); a.splice(+to, 0, x); saved(); }
    }
    renderAll();
  }

  // ---------------------------------------------------------------- start
  function start() {
    loadScenario('one');
    renderToolbar();
    document.addEventListener('click', (e) => { const b = e.target.closest('[data-scroll-by]'); if (b) moveScrollLive(+b.dataset.scrollBy); });
    document.addEventListener('click', onClick);
    document.addEventListener('input', onInput);
    document.addEventListener('change', onChange);
    document.addEventListener('keydown', onKey, true);
    document.addEventListener('dragstart', onDragStart);
    document.addEventListener('dragover', onDragOver);
    document.addEventListener('drop', onDrop);
    document.addEventListener('dragend', () => { S.ui.drag = null; $$('.drop').forEach((x) => x.classList.remove('drop')); });
    window.addEventListener('hashchange', () => { if (location.hash !== routeHash()) applyHash(); });
    window.addEventListener('resize', () => closeFloat());
    document.addEventListener('scroll', (e) => {
      const box = e.target; if (!(box instanceof Element) || !box.matches('.wp-lk-scroll') || !S.dialog) return;
      const top = box.getBoundingClientRect().top + 40;
      let cur = LOOK_SECTIONS[0].id;
      for (const sct of LOOK_SECTIONS) { const el = document.getElementById(`lk-${sct.id}`); if (el && el.getBoundingClientRect().top <= top) cur = sct.id; }
      if (box.scrollTop + box.clientHeight >= box.scrollHeight - 4) cur = LOOK_SECTIONS[LOOK_SECTIONS.length - 1].id;
      if (S.dialog.section !== cur) { S.dialog.section = cur; $$('.wp-lk-nav .sn').forEach((b) => b.setAttribute('aria-current', String(b.dataset.k === `lk-nav-${cur}`))); }
    }, true);
    const narrow = matchMedia('(max-width: 859px)');
    narrow.addEventListener('change', () => renderAll());
    applyHash();
  }
  start();
})();
