/* Leader menus for every theme: the one source the page, the live desktops,
   the state sheets and the spec tables read. Change a value here and the
   page, its motion and the spec all follow. */
(function () {
  'use strict';

  /* ---------- Themes ----------------------------------------------------
     `radius` and `blur` are themes.ts `panel`; `round` is the Leader menu's
     own default Roundness for the theme (the user can still pick 0–28);
     `signature` is the layout the new Style "Match theme" picks. */
  const THEMES = [
    {
      id: 'monolith', name: 'Monolith', material: 'Smoked slab',
      signature: 'list', round: 10, radius: 10, blur: 28, see: 20,
      font: '"Geist", system-ui, sans-serif', mono: '"Geist Mono", ui-monospace, monospace',
      line: 'Smoked glass with obsidian keys: each keycap is the sleeve\u2019s black, in both appearances, and the key you press turns ink, as the current Workspace does. Nothing else is coloured.',
      keys: 'Black keycaps, 5 pt corners; the pressed key inverts to ink.',
      motion: 'Drops 6 pt from the bar, rows rise 3 pt, 12 ms apart. No overshoot anywhere.',
      wallpapers: { dark: 'Obsidian Monolith', light: 'Limestone Gallery' },
    },
    {
      id: 'ember', name: 'Ember', material: 'Forged segments',
      signature: 'strip', round: 6, radius: 6, blur: 0, see: 0,
      font: '"Geist Mono", ui-monospace, monospace', mono: '"Geist Mono", ui-monospace, monospace',
      line: 'One opaque warm block with the bar\u2019s amber hairline along its foot. Keys are forged as -14\u00b0 segments and a slanted amber tab leads the path; amber shows only there and on the key you press.',
      keys: 'Segments slanted at -14\u00b0, 3 pt corners; the pressed key glows amber.',
      motion: 'Slides out along the slant and the keys follow it left to right. Snaps without overshoot.',
      wallpapers: { dark: 'Dusk', light: 'Noon' },
    },
    {
      id: 'halo', name: 'Halo', material: 'Rimlit island',
      signature: 'list', round: 11, radius: 11, blur: 20, see: 22,
      font: '"Geist", system-ui, sans-serif', mono: '"Geist Mono", ui-monospace, monospace',
      line: 'The bar\u2019s glass island and its 1 pt rim in the palette\u2019s two accents. Keys are round with no border; the key you press becomes the gradient pill.',
      keys: 'Round keys; the pressed key is the gradient pill.',
      motion: 'Scales in from .96 as a bright arc swings round the rim and rests at the top left.',
      wallpapers: { dark: 'Rimlight', light: 'Frost' },
    },
    {
      id: 'capsule', name: 'Dynamic Capsule', material: 'Crystal pill',
      signature: 'strip', round: 24, radius: 18, blur: 36, see: 12,
      font: '"Geist", system-ui, sans-serif', mono: '"Geist Mono", ui-monospace, monospace',
      line: 'Crystal, with the bar\u2019s double rim: a white specular line on top, a hairline of the second colour underneath. Keys are recessed discs; the key you press is the glowing Workspace disc.',
      keys: 'Recessed discs; the pressed key is the glowing disc.',
      motion: 'Grows out of the bar\u2019s pill on its spring; the discs pop from the left.',
      wallpapers: { dark: 'Velvet Eclipse', light: 'Porcelain Halo' },
    },
    {
      id: 'overdrive', name: 'Overdrive', material: 'Pit board',
      signature: 'list', round: 0, radius: 0, blur: 0, see: 0,
      font: '"Geist Mono", ui-monospace, monospace', mono: '"Geist Mono", ui-monospace, monospace',
      line: 'A square pit board. The leader\u2019s name rides the accent wedge; keys are slanted chips; one wedge slides to the key under the pointer and fills when you press it.',
      keys: 'Slanted chips with square corners; one wedge that slides.',
      motion: 'Wipes in on the -17\u00b0 slant in 165 ms with no fade; the wedge slides, never fades.',
      wallpapers: { dark: 'Overpass', light: 'Salt flats' },
    },
    {
      id: 'orchid', name: 'Orchid', material: 'Pastel islands',
      signature: 'strip', round: 18, radius: 18, blur: 0, see: 0,
      font: '"Geist", system-ui, sans-serif', mono: '"Space Grotesk", "Geist Mono", monospace',
      line: 'Plump and pastel. The strip is a row of islands with nothing behind them, like the bar; the list is one island. Keys are round, figures in Space Grotesk; the key you press fills with the one solid shape.',
      keys: 'Round lilac keys; the pressed key fills solid.',
      motion: 'The path island appears, then the key islands spread out from it with a small overshoot.',
      wallpapers: { dark: 'Moonrise', light: 'Petal' },
    },
  ];

  /* Two layouts replace the four. List replaces Glass list and Key grid;
     Strip replaces Dock and Ring. */
  const LAYOUTS = [
    { id: 'list', label: 'List', replaces: 'Glass list, Key grid' },
    { id: 'strip', label: 'Strip', replaces: 'Dock, Ring' },
  ];

  /* ---------- Motion -----------------------------------------------------
     Lively per theme. Every duration is in ms at 1x. `stagger` is the delay
     between keys, capped at `staggerMax` so the last key always lands by
     `staggerMax + keyIn` (340 ms at most). Calm and Off are shared. */
  const MOTION = {
    monolith: { open: 200, openEase: 'cubic-bezier(.2,.8,.2,1)', keyIn: 160, keyEase: 'cubic-bezier(.2,.8,.2,1)', stagger: 12, staggerMax: 108, reveal: 180, revealEase: 'cubic-bezier(.2,.8,.2,1)', level: 180, levelEase: 'cubic-bezier(.2,.8,.2,1)', crumb: 160, press: 60, flash: 80, close: 130, closeEase: 'cubic-bezier(.4,0,1,1)', shake: 240, shakeAmp: 4, from: 'Drops 6 pt from the placement edge as it fades in' },
    ember: { open: 180, openEase: 'cubic-bezier(.2,.9,.15,1)', keyIn: 180, keyEase: 'cubic-bezier(.2,.9,.15,1)', stagger: 18, staggerMax: 140, reveal: 160, revealEase: 'cubic-bezier(.2,.9,.15,1)', level: 170, levelEase: 'cubic-bezier(.2,.9,.15,1)', crumb: 150, press: 60, flash: 80, close: 120, closeEase: 'cubic-bezier(.5,0,1,1)', shake: 220, shakeAmp: 4, from: 'Drops 6 pt from its edge; keys slide out along the row' },
    halo: { open: 300, openEase: 'cubic-bezier(.22,1,.36,1)', keyIn: 220, keyEase: 'cubic-bezier(.2,.9,.3,1.12)', stagger: 14, staggerMax: 120, reveal: 220, revealEase: 'cubic-bezier(.22,1,.36,1)', level: 220, levelEase: 'cubic-bezier(.22,1,.36,1)', crumb: 160, press: 60, flash: 80, close: 150, closeEase: 'cubic-bezier(.4,0,.9,.6)', shake: 260, shakeAmp: 3, rim: 320, from: 'Scales .96 → 1 as a bright arc swings 240° round the rim to rest at the top left' },
    capsule: { open: 300, openEase: 'cubic-bezier(.34,1.4,.64,1)', keyIn: 220, keyEase: 'cubic-bezier(.34,1.4,.64,1)', stagger: 16, staggerMax: 120, reveal: 220, revealEase: 'cubic-bezier(.3,1.2,.5,1)', level: 200, levelEase: 'cubic-bezier(.3,1.2,.5,1)', crumb: 160, press: 60, flash: 80, close: 160, closeEase: 'cubic-bezier(.4,0,.1,1)', shake: 260, shakeAmp: 4, from: 'Grows out of the bar’s pill: scale(.94, .6) → 1 on the bar’s spring' },
    overdrive: { open: 165, openEase: 'cubic-bezier(.5,0,.1,1)', keyIn: 0, keyEase: 'linear', stagger: 0, staggerMax: 0, reveal: 165, revealEase: 'cubic-bezier(.5,0,.1,1)', level: 165, levelEase: 'cubic-bezier(.5,0,.1,1)', crumb: 120, press: 50, flash: 90, close: 120, closeEase: 'cubic-bezier(.5,0,.75,0)', shake: 180, shakeAmp: 5, wedge: 165, from: 'Wipes in on the -17° slant, no fade' },
    orchid: { open: 260, openEase: 'cubic-bezier(.3,1.3,.5,1)', keyIn: 220, keyEase: 'cubic-bezier(.3,1.3,.5,1)', stagger: 20, staggerMax: 120, reveal: 220, revealEase: 'cubic-bezier(.3,1.3,.5,1)', level: 220, levelEase: 'cubic-bezier(.3,1.3,.5,1)', crumb: 160, press: 60, flash: 80, close: 160, closeEase: 'cubic-bezier(.5,0,.9,.5)', shake: 280, shakeAmp: 3, from: 'Islands spread from the path island with a small overshoot' },
  };
  const CALM = { open: 120, keyIn: 0, stagger: 0, reveal: 120, level: 120, crumb: 100, press: 0, flash: 0, close: 100, shake: 0 };

  /* The shipped Bench timings (benchProgress.ts), kept. */
  const BENCH = {
    FAST_RUN_MS: 300, SUCCESS_DWELL_MS: 1550, ERROR_DWELL_MS: 4200,
    REDUCED_SUCCESS_DWELL_MS: 1000, REDUCED_ERROR_DWELL_MS: 3200,
    FOLD_OUT_MS: 360, FAST_FLASH_MS: 560, HOVER_LEAVE_CLOSE_MS: 360,
    grow: 360, contentDelay: 108, contentIn: 252,
  };

  /* ---------- Menus -------------------------------------------------------
     A typical root has one key of every kind, so every icon and colour shows. */
  const DEV = [
    { key: 'r', label: 'Repos', kind: 'menu', items: [
      { key: 'n', label: 'nimble', kind: 'folder' },
      { key: 'a', label: 'asylum', kind: 'folder' },
      { key: 'm', label: 'mimony', kind: 'folder' },
    ] },
    { key: 'c', label: 'Zed', kind: 'app' },
    { key: 'l', label: 'Follow the log', kind: 'cmd' },
    { key: 'h', label: 'localhost:1420', kind: 'url' },
    { key: 'x', label: 'Deploy docs', kind: 'cmd', fails: 'Couldn’t run Deploy docs: ./deploy.sh exited with code 126 (permission denied).' },
  ];
  const TYPICAL = [
    { key: 't', label: 'Ghostty', kind: 'app' },
    { key: 'f', label: 'Downloads', kind: 'folder' },
    { key: 'g', label: 'GitHub', kind: 'url' },
    { key: 'b', label: 'Build check', kind: 'cmd' },
    { key: 'w', label: 'Launch Writing', kind: 'launch', bench: 'Writing' },
    { key: 's', label: 'Switch Focus', kind: 'switch', bench: 'Focus' },
    { key: 'p', label: 'Previous Bench', kind: 'back' },
    { key: 'a', label: 'Rearrange windows', kind: 'rearrange' },
    { key: 'e', label: 'Reapply Bench', kind: 'reapply' },
    { key: 'd', label: 'Dev', kind: 'menu', items: DEV },
  ];
  const SHORT = [
    { key: 't', label: 'Ghostty', kind: 'app' },
    { key: 'g', label: 'GitHub', kind: 'url' },
    { key: 'w', label: 'Launch Writing', kind: 'launch', bench: 'Writing' },
  ];
  const OVER_LABELS = {
    a: ['Arc', 'app'], b: ['Bruno', 'app'], c: ['Calendar', 'app'], d: ['Dev', 'menu'], e: ['Excalidraw', 'url'], f: ['Finder', 'app'],
    g: ['GitHub', 'url'], h: ['Home Assistant', 'url'], i: ['Inbox', 'url'], j: ['Journal', 'folder'], k: ['Kagi', 'url'], l: ['Linear', 'app'],
    m: ['Music', 'app'], n: ['Notes', 'app'], o: ['Obsidian', 'app'], p: ['Previous Bench', 'back'], q: ['Quick note', 'cmd'], r: ['Rearrange windows', 'rearrange'],
    s: ['Slack', 'app'], t: ['Ghostty', 'app'], u: ['Updates', 'cmd'], v: ['Vault', 'folder'], w: ['Launch Writing', 'launch'], x: ['Reapply Bench', 'reapply'],
    y: ['YouTube', 'url'], z: ['Zed', 'app'],
    1: ['Switch Mail', 'switch'], 2: ['Switch Focus', 'switch'], 3: ['Switch Review', 'switch'], 4: ['Switch Studio', 'switch'],
    F1: ['Help centre', 'url'], F2: ['Rename window', 'cmd'], Tab: ['Last app', 'app'], Numpad1: ['Timer 25 min', 'cmd'],
  };
  const OVERFLOW = Object.entries(OVER_LABELS).map(([key, [label, kind]]) => ({ key, label, kind, ...(kind === 'menu' ? { items: DEV } : {}), ...(kind === 'launch' ? { bench: 'Writing' } : {}) }));
  const MENUS = { empty: [], short: SHORT, typical: TYPICAL, overflow: OVERFLOW };

  const KIND_NAMES = { app: 'App', folder: 'Folder', url: 'Website', cmd: 'Command', launch: 'Launch', switch: 'Switch', back: 'Previous', rearrange: 'Rearrange', reapply: 'Reapply', menu: 'Menu' };
  const KIND_ICON = { app: 'app', folder: 'folder', url: 'url', cmd: 'cmd', launch: 'launch', switch: 'launch', rearrange: 'rearrange', back: 'back', reapply: 'rearrange', menu: 'menu' };
  /* src/app/icons.tsx paths, 16 grid, stroked. */
  const ICONS = {
    app: '<rect x="2" y="3" width="12" height="10" rx="2"/><path d="M2 6h12"/>',
    folder: '<path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h3l1.5 1.5h4.5A1.5 1.5 0 0 1 14 6v5.5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5z"/>',
    url: '<circle cx="8" cy="8" r="6"/><path d="M2 8h12M8 2c2.2 2.2 2.2 9.8 0 12M8 2c-2.2 2.2-2.2 9.8 0 12"/>',
    cmd: '<rect x="2" y="3" width="12" height="10" rx="2"/><path d="M5 7l2 1.5L5 10M8.5 10.5H11"/>',
    launch: '<path d="M5 3.5v9l7-4.5z"/>',
    rearrange: '<rect x="2" y="3" width="12" height="10" rx="1.5"/><path d="M8 3v10M8 8h6"/>',
    menu: '<path d="M3 4.5h10M3 8h10M3 11.5h6"/>',
    back: '<path d="M10 3.5L5.5 8 10 12.5"/>',
    chev: '<path d="M6 3.5L10.5 8 6 12.5"/>',
    warn: '<path d="M8 2.5l6 10.5H2z"/><path d="M8 7v2.5M8 11.4v.1"/>',
    x: '<path d="M4 4l8 8M12 4l-8 8"/>',
    check: '<path d="M3.5 8.5l3 3 6-7"/>',
  };

  /* menuKeys.ts keyText(), both platforms. */
  const NUMPAD_SIGNS = { NumpadDecimal: '.', NumpadAdd: '+', NumpadSubtract: '−', NumpadMultiply: '×', NumpadDivide: '÷', NumpadEnter: 'Enter', NumpadEqual: '=' };
  const MAC = { Tab: '⇥', Enter: '↩', Delete: '⌦', Home: '↖', End: '↘', PageUp: '⇞', PageDown: '⇟', Escape: 'esc', Backspace: '⌫' };
  const PC = { Insert: 'Ins', Delete: 'Del', PageUp: 'PgUp', PageDown: 'PgDn', Escape: 'Esc', Backspace: '⌫' };
  function keyText(key, platform) {
    if (/^Numpad/.test(key)) {
      const sign = NUMPAD_SIGNS[key] ?? key.slice(6);
      return `Num ${platform === 'mac' && key === 'NumpadEnter' ? '↩' : sign}`;
    }
    const arrows = { ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→' };
    if (arrows[key]) return arrows[key];
    const named = (platform === 'mac' ? MAC : PC)[key];
    if (named) return named;
    return key.length === 1 ? key.toUpperCase() : key;
  }
  const TRIGGER = { mac: 'Tap Right ⌥', pc: 'Tap Right Alt' };

  /* Bench runs the bench stage and the hand-off play. Steps are what
     benchProgress.ts reports as currentKind and currentLabel. */
  const BENCHES = {
    Writing: { colour: 3, glyph: 'diamond', desk: 2, steps: [['app', 'Ghostty'], ['app', 'Zed'], ['url', 'docs.nimble.dev'], ['folder', '~/notes'], ['command', 'npm run dev']] },
    Focus: { colour: 1, glyph: 'ring', desk: 4, steps: [['app', 'Obsidian'], ['app', 'Music'], ['url', 'calendar'], ['folder', '~/focus']] },
  };

  window.LM = { THEMES, LAYOUTS, MOTION, CALM, BENCH, MENUS, TYPICAL, DEV, KIND_NAMES, KIND_ICON, ICONS, keyText, TRIGGER, BENCHES };
})();
