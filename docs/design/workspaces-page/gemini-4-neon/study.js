(function () {
  "use strict";

  /* =========================================================================
     CONSTANTS & REAL APP DEFINITIONS
     ========================================================================= */

  var PLATES = [
    ["Slate", "#4a7894", "var(--c1)"],
    ["Teal", "#358a76", "var(--c2)"],
    ["Olive", "#6e8442", "var(--c3)"],
    ["Amber", "#b88424", "var(--c4)"],
    ["Coral", "#b45343", "var(--c5)"],
    ["Plum", "#7a69a0", "var(--c6)"],
  ];

  var WIDGET_DEFS = [
    { id: "frontApp", label: "Front app", short: "App", group: "left" },
    { id: "workspaces", label: "Workspaces", short: "1 2 3", group: "centre" },
    { id: "ai", label: "AI usage", short: "AI", group: "left" },
    { id: "cpu", label: "CPU", short: "CPU", group: "right" },
    { id: "memory", label: "Memory", short: "MEM", group: "right" },
    { id: "battery", label: "Battery", short: "100%", group: "right" },
    { id: "volume", label: "Volume", short: "VOL", group: "right" },
    { id: "clock", label: "Clock", short: "09:18", group: "right" },
  ];

  var BAR_LAYOUTS = [
    { value: "auto", label: "Default" },
    { value: "capsules", label: "Capsules" },
    { value: "centre-wing", label: "Centre wing" },
    { value: "full", label: "Full bar" },
    { value: "rail-left", label: "Left rail" },
    { value: "rail-right", label: "Right rail" },
  ];

  var DEFAULT_BAR_PRESET = {
    theme: "glass", group: "grouped", sleeve: "black", ink: "auto",
    blur: 32, tint: 0.2, sat: 1.45, rim: 0.55, edgeA: 0.22, shadow: 0.7, spec: 0.5, pblur: 40, ptint: 0.2,
    capH: 32, capR: 10, gap: 6, capPad: 3, itemGap: 3, inset: 6, edge: 28, dividers: true, panelR: 16,
    flare: 10, sleeveR: 12, sleevePad: 7, camPad: 8, slot: 26, slotH: 22, slotR: 6, cur: "pill", extH: 32, extCam: false,
    font: "geist", size: 13, weight: 500, tracking: 0, nums: "tabular",
    speed: 1.5, bounce: 1, stagger: 40, open: "grow", sweep: true, intro: true,
    railAlign: "centre", wsPlace: "notch", capAlign: "edges",
  };

  var NIGHT_BAR_PRESET = Object.assign({}, DEFAULT_BAR_PRESET, {
    theme: "black", sleeve: "black", ink: "light", tint: 0.85, capH: 30, capR: 9,
  });

  var BAR_PRESET_SECTIONS = [
    {
      id: "layout", title: "Layout",
      fields: [
        { kind: "choice", key: "theme", label: "Theme", options: [["glass", "Glass"], ["black", "Black"]] },
        { kind: "choice", key: "group", label: "Capsules", options: [["grouped", "Grouped"], ["separate", "Single"], ["tray", "Tray"], ["tabs", "Tabs"]] },
        { kind: "choice", key: "capAlign", label: "Capsules sit", options: [["edges", "At the edges"], ["notch", "Beside the notch"]] },
        { kind: "choice", key: "railAlign", label: "Rail sits", options: [["centre", "Centred"], ["top", "Under notch"]] },
        { kind: "switch", key: "dividers", label: "Dividers", description: "Hairlines between readings" },
      ],
    },
    {
      id: "notch", title: "Notch & Workspaces",
      fields: [
        { kind: "choice", key: "wsPlace", label: "Workspaces", options: [["notch", "At notch"], ["auto", "Left if no notch"], ["left", "Left"]] },
        { kind: "choice", key: "sleeve", label: "Notch", options: [["black", "Black"], ["glass", "Glass"], ["split", "Split"]] },
        { kind: "choice", key: "cur", label: "Current", options: [["pill", "Pill"], ["ring", "Ring"], ["bar", "Bar"], ["dot", "Dot"]] },
        { kind: "slider", key: "flare", label: "Top flare", min: 0, max: 18, step: 1, unit: "pt" },
        { kind: "slider", key: "sleeveR", label: "Bottom radius", min: 2, max: 22, step: 1, unit: "pt" },
        { kind: "slider", key: "sleevePad", label: "Side padding", min: 0, max: 24, step: 1, unit: "pt" },
        { kind: "slider", key: "camPad", label: "Camera gap", min: 0, max: 30, step: 1, unit: "pt" },
        { kind: "slider", key: "slot", label: "Slot width", min: 18, max: 36, step: 1, unit: "pt" },
        { kind: "slider", key: "slotH", label: "Slot height", min: 16, max: 30, step: 1, unit: "pt" },
        { kind: "slider", key: "slotR", label: "Slot radius", min: 2, max: 15, step: 0.5, unit: "pt" },
        { kind: "slider", key: "extH", label: "External notch", min: 24, max: 40, step: 1, unit: "pt" },
        { kind: "switch", key: "extCam", label: "External gap", description: "Leave a camera gap in the notch tab" },
      ],
    },
    {
      id: "glass", title: "Glass",
      fields: [
        { kind: "choice", key: "ink", label: "Text", options: [["auto", "Auto"], ["light", "Light"], ["dark", "Dark"]] },
        { kind: "slider", key: "blur", label: "Blur", min: 0, max: 60, step: 1, unit: "px" },
        { kind: "slider", key: "tint", label: "Tint", min: 0, max: 0.95, step: 0.01, unit: "" },
        { kind: "slider", key: "sat", label: "Saturation", min: 1, max: 2.6, step: 0.05, unit: "×" },
        { kind: "slider", key: "rim", label: "Rim light", min: 0, max: 1, step: 0.05, unit: "" },
        { kind: "slider", key: "spec", label: "Highlight", min: 0, max: 1, step: 0.05, unit: "" },
        { kind: "slider", key: "edgeA", label: "Edge", min: 0, max: 1, step: 0.02, unit: "" },
        { kind: "slider", key: "shadow", label: "Shadow", min: 0, max: 1, step: 0.05, unit: "" },
        { kind: "slider", key: "pblur", label: "Panel blur", min: 0, max: 80, step: 1, unit: "px" },
        { kind: "slider", key: "ptint", label: "Panel tint", min: 0.2, max: 1, step: 0.01, unit: "" },
      ],
    },
    {
      id: "shape", title: "Shape",
      fields: [
        { kind: "slider", key: "capH", label: "Height", min: 20, max: 36, step: 1, unit: "pt" },
        { kind: "slider", key: "capR", label: "Radius", min: 0, max: 18, step: 0.5, unit: "pt" },
        { kind: "slider", key: "gap", label: "Gap", min: 0, max: 18, step: 1, unit: "pt" },
        { kind: "slider", key: "capPad", label: "Inner padding", min: 0, max: 10, step: 0.5, unit: "pt" },
        { kind: "slider", key: "itemGap", label: "Item spacing", min: 0, max: 8, step: 0.5, unit: "pt" },
        { kind: "slider", key: "inset", label: "From top", min: 0, max: 12, step: 0.5, unit: "pt" },
        { kind: "slider", key: "edge", label: "From side", min: 0, max: 40, step: 1, unit: "pt" },
        { kind: "slider", key: "panelR", label: "Panel radius", min: 4, max: 26, step: 1, unit: "pt" },
      ],
    },
    {
      id: "type", title: "Type",
      fields: [
        { kind: "choice", key: "font", label: "Face", options: [["geist", "Geist"], ["inter", "Inter"], ["sf", "SF"]] },
        { kind: "slider", key: "size", label: "Size", min: 11, max: 15, step: 0.5, unit: "pt" },
        { kind: "slider", key: "weight", label: "Weight", min: 400, max: 650, step: 10, unit: "" },
        { kind: "slider", key: "tracking", label: "Tracking", min: -0.03, max: 0.03, step: 0.005, unit: "em" },
        { kind: "choice", key: "nums", label: "Figures", options: [["proportional", "Proportional"], ["tabular", "Tabular"]] },
      ],
    },
    {
      id: "motion", title: "Motion",
      fields: [
        { kind: "slider", key: "speed", label: "Speed", min: 0.2, max: 2, step: 0.05, unit: "×" },
        { kind: "slider", key: "bounce", label: "Bounce", min: 0, max: 1, step: 0.05, unit: "" },
        { kind: "slider", key: "stagger", label: "Stagger", min: 0, max: 90, step: 5, unit: "ms" },
        { kind: "choice", key: "open", label: "Panels open", options: [["grow", "From capsule"], ["drop", "Drop"]] },
        { kind: "switch", key: "sweep", label: "Notch sweep", description: "Light runs along the notch on switch" },
        { kind: "switch", key: "intro", label: "Opening", description: "Play when the bar appears" },
      ],
    },
  ];

  var FOCUS_PRESETS = [
    { id: "frame", name: "Frame", hint: "A thin line around the window.", badge: "Default", look: { mark: "frame", color: "accent", blend: 0, width: 2, opacity: 100, roundness: 16, placement: "outside", dimOthers: 0, motion: "jump" } },
    { id: "aura", name: "Aura", hint: "A soft glow that spills past the edge.", look: { mark: "aura", color: "accent", blend: 0, width: 4, opacity: 65, roundness: 16, placement: "outside", dimOthers: 0, motion: "jump" } },
    { id: "spotlight", name: "Spotlight", hint: "A hairline, with every other window dimmed.", look: { mark: "frame", color: "accent", blend: 0, width: 1, opacity: 60, roundness: 16, placement: "outside", dimOthers: 45, motion: "jump" } },
    { id: "corners", name: "Corners", hint: "Brackets at the corners, in the Workspace colour.", look: { mark: "corners", color: "desk", blend: 0, width: 3, opacity: 100, roundness: 16, placement: "outside", dimOthers: 0, motion: "jump" } },
    { id: "tag", name: "Tag", hint: "A thin line with a tab in the Workspace colour.", look: { mark: "tag", color: "desk", blend: 0, width: 2, opacity: 100, roundness: 16, placement: "outside", dimOthers: 0, motion: "jump" } },
    { id: "flash", name: "Flash", hint: "A bold frame that pulses when focus moves.", look: { mark: "frame", color: "accent", blend: 0, width: 5, opacity: 100, roundness: 16, placement: "outside", dimOthers: 0, motion: "flash" } },
  ];

  var ZONE_PRESETS = [
    { id: "whole", name: "Whole display", cols: "1fr", rows: "1fr", zones: [{ id: "z1", col: "1", row: "1", pct: "100%" }] },
    { id: "halves", name: "Halves", cols: "1fr 1fr", rows: "1fr", zones: [{ id: "z1", col: "1", row: "1", pct: "50%" }, { id: "z2", col: "2", row: "1", pct: "50%" }] },
    { id: "thirds", name: "Thirds", cols: "1fr 1fr 1fr", rows: "1fr", zones: [{ id: "z1", col: "1", row: "1", pct: "33%" }, { id: "z2", col: "2", row: "1", pct: "33%" }, { id: "z3", col: "3", row: "1", pct: "33%" }] },
    { id: "main-and-sides", name: "Main and sides", cols: "1fr 2fr 1fr", rows: "1fr", zones: [{ id: "z1", col: "2", row: "1", pct: "50%" }, { id: "z2", col: "1", row: "1", pct: "25%" }, { id: "z3", col: "3", row: "1", pct: "25%" }] },
  ];

  var DIRECTION_VERBS = [
    { verb: "focus", name: "Focus", hint: "Move focus to the neighbouring window" },
    { verb: "move", name: "Move", hint: "Swap with neighbour or move into an empty zone" },
    { verb: "join", name: "Join", hint: "Group the window with its neighbour" },
  ];
  var DIRECTIONS = ["left", "down", "up", "right"];

  var SINGLE_WINDOW_KEYS = [
    { id: "previous", name: "Previous window", hint: "In layout order" },
    { id: "next", name: "Next window", hint: "In layout order" },
    { id: "resize shrink", name: "Shrink", hint: "By 50 points" },
    { id: "resize grow", name: "Grow", hint: "By 50 points" },
    { id: "balance", name: "Even out sizes", hint: "" },
    { id: "toggle-layout", name: "Tiles or Accordion", hint: "For the focused window’s group" },
    { id: "cycle-layout", name: "Cycle Workspace layout", hint: "Switches the whole Workspace through Tiles, Accordion and Zones" },
    { id: "choose-layout", name: "Choose Workspace layout", hint: "Opens Tiles, Accordion and Zones on the Workspace bar" },
    { id: "toggle-float", name: "Float or tile", hint: "Takes it out of the layout, or puts it back" },
    { id: "toggle-fullscreen", name: "Fill the display", hint: "Inside the edge gaps; press again to go back" },
    { id: "flatten", name: "Flatten the layout", hint: "Puts every window back in one row" },
    { id: "close-others", name: "Close other windows", hint: "" },
    { id: "bar-focus", name: "Focus the Workspace bar", hint: "Arrows move, Return switches, Esc leaves" },
    { id: "toggle-display-awake", name: "Keep the display awake", hint: "Press again to let the display sleep" },
    { id: "toggle-nimble", name: "Show or hide Nimble", hint: "Built in on macOS, and works with management off" },
  ];

  var INSTALLED_APPS = [
    { name: "1Password", bundleId: "com.1password.1password" },
    { name: "Arc", bundleId: "company.thebrowser.Browser" },
    { name: "Calculator", bundleId: "com.apple.calculator" },
    { name: "Cursor", bundleId: "com.todesktop.230313mzl4w4u92" },
    { name: "Figma", bundleId: "com.figma.Desktop" },
    { name: "Finder", bundleId: "com.apple.finder" },
    { name: "Ghostty", bundleId: "com.mitchellh.ghostty" },
    { name: "Linear", bundleId: "com.linear" },
    { name: "Screen Studio", bundleId: "com.timpler.screenstudio" },
    { name: "Slack", bundleId: "com.tinyspeck.slackmacgap" },
    { name: "Superwhisper", bundleId: "com.superduper.superwhisper" },
    { name: "System Settings", bundleId: "com.apple.systempreferences" },
  ];

  var HOOK_VARS = ["$NIMBLE_FOCUSED_WORKSPACE", "$NIMBLE_PREVIOUS_WORKSPACE", "$NIMBLE_FOCUSED_APP", "$NIMBLE_FOCUSED_BUNDLE_ID"];

  /* =========================================================================
     ICONS (Nimble 16px stroke 1.5)
     ========================================================================= */

  var ICONS = {
    desktop: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.8" y="2.5" width="12.4" height="8.5" rx="1.5"/><path d="M5.5 13.5h5M8 11v2.5"/></svg>',
    layout: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><rect x="2" y="2.5" width="12" height="11" rx="1.6"/><path d="M7.5 2.5v11M7.5 8h6.5"/></svg>',
    bar: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.8" y="2.5" width="12.4" height="11" rx="1.8"/><path d="M2 6h12M6.2 4.2h3.6"/></svg>',
    focus: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><path d="M2.5 5.5V3.5a1 1 0 0 1 1-1h2M10.5 2.5h2a1 1 0 0 1 1 1v2M13.5 10.5v2a1 1 0 0 1-1 1h-2M5.5 13.5h-2a1 1 0 0 1-1-1v-2"/><rect x="5.2" y="5.2" width="5.6" height="5.6" rx="1"/></svg>',
    key: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.8" y="3.5" width="12.4" height="9" rx="1.8"/><path d="M4.5 6.5h1M7.5 6.5h1M10.5 6.5h1M5 9.5h6"/></svg>',
    rules: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="5.6"/><path d="M4.2 4.2l7.6 7.6"/></svg>',
    events: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><path d="M5 3.2L12.6 8 5 12.8V3.2z"/></svg>',
    plus: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 3.2v9.6M3.2 8h9.6"/></svg>',
    x: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8"/></svg>',
    warn: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2.2l6 10.8H2L8 2.2zM8 6.4v3M8 11.2h.01"/></svg>',
    check: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.2 8.4l3.2 3.2 6.4-7"/></svg>',
    chev: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3.8L10.2 8 6 12.2"/></svg>',
    back: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><path d="M9.8 3.8L5.6 8l4.2 4.2"/></svg>',
    search: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.4"/><path d="M10.3 10.3l3.2 3.2"/></svg>',
    trash: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><path d="M2.8 4.2h10.4M6 4.2V2.8h4v1.4M4.5 4.2l.6 9h5.8l.6-9"/></svg>',
    more: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><circle cx="3.5" cy="8" r="1" fill="currentColor" stroke="none"/><circle cx="8" cy="8" r="1" fill="currentColor" stroke="none"/><circle cx="12.5" cy="8" r="1" fill="currentColor" stroke="none"/></svg>',
    cmd: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><rect x="2" y="3" width="12" height="10" rx="1.6"/><path d="M4.8 6.5L6.8 8 4.8 9.5M8.2 9.5h2.6"/></svg>',
    bench: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><rect x="2.2" y="2.8" width="11.6" height="10.4" rx="1.6"/><path d="M2.2 6.2h11.6M6.8 6.2v7"/></svg>',
    app: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><rect x="2.5" y="2.5" width="11" height="11" rx="2.4"/><path d="M5.5 8h5M8 5.5v5"/></svg>',
    url: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="5.5"/><path d="M2.5 8h11M8 2.5c1.8 2 1.8 9 0 11M8 2.5c-1.8 2-1.8 9 0 11"/></svg>',
    float: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><rect x="2" y="5" width="7.5" height="8" rx="1.4"/><rect x="6.5" y="2.8" width="7.5" height="7" rx="1.4" fill="var(--bg)"/></svg>',
    grip: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><circle cx="6" cy="4.5" r="1" fill="currentColor" stroke="none"/><circle cx="10" cy="4.5" r="1" fill="currentColor" stroke="none"/><circle cx="6" cy="8" r="1" fill="currentColor" stroke="none"/><circle cx="10" cy="8" r="1" fill="currentColor" stroke="none"/><circle cx="6" cy="11.5" r="1" fill="currentColor" stroke="none"/><circle cx="10" cy="11.5" r="1" fill="currentColor" stroke="none"/></svg>',
    info: '<svg class="i" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="5.6"/><path d="M8 7.2v3.6M8 5.2h.01"/></svg>',
  };

  function icon(name) {
    return ICONS[name] || "";
  }

  function esc(str) {
    return String(str == null ? "" : str)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function deepClone(obj) {
    return JSON.parse(JSON.stringify(obj));
  }

  function slugOf(name) {
    return String(name).trim().toLowerCase().replace(/[^a-z0-9]+/g, "-");
  }

  function plateCss(color, index) {
    if (color) return "background:" + color + ";";
    return "background:" + PLATES[index % PLATES.length][2] + ";";
  }

  function defaultWidgets() {
    return WIDGET_DEFS.map(function (w) {
      return { id: w.id, enabled: w.id !== "ai" };
    });
  }

  function buildInitialKeys(wsNames) {
    var direct = {};
    wsNames.forEach(function (name, i) {
      if (i < 9) {
        direct["switch:" + name] = "⌥" + (i + 1);
        direct["send:" + name] = "⌥⇧" + (i + 1);
      }
    });
    // Populate window keys to total 32 keys set for the owner's 6-Workspace setup (12 ws + 20 win = 32)
    direct["previous"] = "⌥,";
    direct["next"] = "⌥.";
    direct["back"] = "⌥Tab";
    direct["win:focus left"] = "⌥H";
    direct["win:focus down"] = "⌥J";
    direct["win:focus up"] = "⌥K";
    direct["win:focus right"] = "⌥L";
    direct["win:move left"] = "⌥⇧H";
    direct["win:move down"] = "⌥⇧J";
    direct["win:move up"] = "⌥⇧K";
    direct["win:move right"] = "⌥⇧L";
    direct["win:previous"] = "⌥[";
    direct["win:next"] = "⌥]";
    direct["win:resize shrink"] = "⌥-";
    direct["win:resize grow"] = "⌥=";
    direct["win:balance"] = "⌥⇧=";
    direct["win:toggle-layout"] = "⌥/";
    direct["win:cycle-layout"] = "⌥T";
    direct["win:toggle-float"] = "⌥⇧Space";
    direct["win:toggle-nimble"] = "⌥`";
    return direct;
  }

  /* =========================================================================
     SCENARIO BUILDERS
     ========================================================================= */

  function createScenario(key) {
    var baseDisplays = [
      {
        id: "retina",
        name: "Built-in Retina Display",
        width: 2056,
        height: 1291,
        primary: true,
        builtIn: true,
        notched: true,
        portrait: false,
        systemBottomInset: 0,
        ownLayout: null,
        ownZonePreset: null,
        ownGaps: null,
        barLayout: "auto",
        widgets: defaultWidgets(),
      },
    ];

    var baseWorkspaces = [
      {
        id: "ws_main",
        name: "Main",
        color: null,
        display: "",
        layout: "accordion",
        zonePreset: null,
        focused: true,
        active: true,
        apps: ["Ghostty", "Cursor", "Arc", "Linear"],
        enter: [],
        leave: [],
        benches: [{ name: "Daily", landing: true, placements: 4 }],
        commands: [],
      },
      {
        id: "ws_dev",
        name: "Dev",
        color: null,
        display: "",
        layout: null,
        zonePreset: null,
        focused: false,
        active: false,
        apps: [],
        enter: [{ kind: "command", command: "open -a Ghostty" }],
        leave: [],
        benches: [],
        commands: [],
      },
      { id: "ws_3", name: "3", color: null, display: "", layout: null, zonePreset: null, focused: false, active: false, apps: [], enter: [], leave: [], benches: [], commands: [] },
      { id: "ws_4", name: "4", color: null, display: "", layout: null, zonePreset: null, focused: false, active: false, apps: [], enter: [], leave: [], benches: [], commands: [] },
      { id: "ws_5", name: "5", color: null, display: "", layout: null, zonePreset: null, focused: false, active: false, apps: [], enter: [], leave: [], benches: [], commands: [] },
      { id: "ws_6", name: "6", color: null, display: "", layout: null, zonePreset: null, focused: false, active: false, apps: [], enter: [], leave: [], benches: [], commands: [] },
    ];

    var state = {
      scenario: key,
      management: {
        enabled: true,
        paused: false,
        recoveryPending: false,
        shortcutError: null,
        refusedKeys: [],
      },
      displays: baseDisplays,
      disconnected: [],
      workspaces: baseWorkspaces,
      benches: ["Daily", "Deep Work", "Design Review"],
      tiling: {
        layout: "tiles",
        zonePreset: "halves",
        customZoneLayouts: [],
        zoneDragModifier: "command",
        animateRetile: true,
        animDuration: 180,
        animEasing: "ease-out",
        accordionOffset: 30,
        innerLinked: true,
        innerH: 8,
        innerV: 8,
        outerLinked: true,
        outerTop: 10,
        outerRight: 10,
        outerBottom: 10,
        outerLeft: 10,
        previewDisplay: "retina",
        previewLayout: "default",
        previewAccordionFront: "2",
      },
      bar: {
        enabled: true,
        menuBarAutoHide: false,
        activePreset: "Night",
        presets: [
          { name: "Default", readOnly: true, values: deepClone(DEFAULT_BAR_PRESET) },
          { name: "Night", readOnly: false, values: deepClone(NIGHT_BAR_PRESET) },
        ],
        layoutNotice: { enabled: true, style: "drop", stayMs: 1200 },
        aiUsage: {
          display: "byProvider",
          intervalMinutes: 15,
          accounts: [
            { id: "acc-claude", provider: "claude", name: "Claude", nickname: "", paused: false, attention: false, profile: null },
            { id: "acc-codex", provider: "codex", name: "Codex", nickname: "Work Codex", paused: false, attention: false, profile: "~/.nimble/codex/work" },
          ],
          removed: null,
        },
        previewWallpaper: "dark",
        previewActiveWs: 0,
      },
      focus: {
        enabled: true,
        mark: "frame",
        color: "accent",
        customColor: "#8297ff",
        blend: 0,
        width: 2,
        opacity: 100,
        roundness: 16,
        placement: "outside",
        dimOthers: 0,
        motion: "jump",
        signals: true,
        hideInFullScreen: true,
        hideWhileMoving: false,
        ignore: [],
        presets: [],
        custom: null,
        previewMoved: false,
        previewFlash: false,
      },
      keys: {
        bindings: buildInitialKeys(baseWorkspaces.map(function (w) { return w.name; })),
        wrapAtEnds: "stop",
        recording: null,
        clash: null,
      },
      rules: {
        overlay: "",
        filter: "all",
        query: "",
        openId: null,
        items: [],
      },
      events: {
        workspaceChanged: { command: "", lastResult: null },
        focusChanged: { command: "", lastResult: null },
      },
      banner: null,
    };

    if (key === "three") {
      state.displays.push(
        {
          id: "lg",
          name: "LG UltraFine",
          width: 2560,
          height: 1440,
          primary: false,
          builtIn: false,
          notched: false,
          portrait: false,
          systemBottomInset: 0,
          ownLayout: "zones",
          ownZonePreset: "thirds",
          ownGaps: null,
          barLayout: "capsules",
          widgets: defaultWidgets(),
        },
        {
          id: "hisense",
          name: "HISENSE",
          width: 1080,
          height: 1920,
          primary: false,
          builtIn: false,
          notched: false,
          portrait: true,
          systemBottomInset: 0,
          ownLayout: "tiles",
          ownZonePreset: null,
          ownGaps: { horizontal: 12, vertical: 12, top: 14, right: 14, bottom: 14, left: 14 },
          barLayout: "centre-wing",
          widgets: defaultWidgets(),
        }
      );
      state.workspaces = [
        { id: "ws_main", name: "Main", color: null, display: "retina", layout: "accordion", zonePreset: null, focused: true, active: true, apps: ["Ghostty", "Cursor", "Arc", "Linear"], enter: [], leave: [], benches: [{ name: "Daily", landing: true, placements: 4 }], commands: [] },
        { id: "ws_dev", name: "Dev", color: null, display: "lg", layout: null, zonePreset: null, focused: false, active: true, apps: ["Ghostty", "Xcode", "Chrome"], enter: [{ kind: "command", command: "open -a Ghostty" }, { kind: "bench", bench: "Deep Work" }], leave: [{ kind: "command", command: "shortcuts run \"Mute Dev\"" }], benches: [{ name: "Deep Work", landing: true, placements: 3 }], commands: [] },
        { id: "ws_3", name: "Design", color: null, display: "lg", layout: "zones", zonePreset: "main-and-sides", focused: false, active: false, apps: ["Figma", "Preview"], enter: [], leave: [], benches: [], commands: [] },
        { id: "ws_4", name: "Chat", color: null, display: "hisense", layout: null, zonePreset: null, focused: false, active: true, apps: ["Slack", "Messages"], enter: [], leave: [], benches: [], commands: [] },
        { id: "ws_5", name: "Notes", color: null, display: "hisense", layout: null, zonePreset: null, focused: false, active: false, apps: ["Obsidian"], enter: [], leave: [], benches: [], commands: [] },
        { id: "ws_6", name: "6", color: null, display: "retina", layout: null, zonePreset: null, focused: false, active: false, apps: [], enter: [], leave: [], benches: [], commands: [] },
      ];
      state.keys.bindings = buildInitialKeys(state.workspaces.map(function (w) { return w.name; }));
      state.tiling.customZoneLayouts = [
        { id: "coding-wide", name: "Coding wide", cols: "2fr 1fr", rows: "1fr 1fr", zones: [{ id: "z1", col: "1", row: "1 / span 2", pct: "66%" }, { id: "z2", col: "2", row: "1", pct: "17%" }, { id: "z3", col: "2", row: "2", pct: "17%" }] },
      ];
      state.rules.overlay = "Superwhisper";
      state.rules.items = [
        { key: "r1", label: "1Password", ids: ["com.1password.1password"], kind: "float" },
        { key: "r2", label: "System Settings", ids: ["com.apple.systempreferences"], kind: "float" },
        { key: "r3", label: "Screen Studio", ids: ["com.timpler.screenstudio"], kind: "exclude" },
      ];
      state.events.workspaceChanged = {
        command: "sketchybar --trigger nimble_workspace_change",
        lastResult: { ok: true, code: 0, text: "Ran 2m ago" },
      };
    } else if (key === "problems") {
      state.management.shortcutError = "Cannot register ⌥1, ⌥2: another app holds them.";
      state.management.refusedKeys = ["⌥1", "⌥2"];
      state.disconnected = [
        {
          id: "studio",
          name: "Studio Display",
          layout: "zones",
          gaps: "12 between · 14 edge",
          zones: true,
          bar: true,
          workspaces: ["4"],
        },
      ];
      state.workspaces[3].display = "studio";
      state.events.workspaceChanged = {
        command: "sketchybar --trigger nimble_workspace_change",
        lastResult: { ok: false, code: 127, text: "Failed", message: "sh: sketchybar: command not found" },
      };
      state.workspaces[1].enter = [{ kind: "command", command: "open -a Ghostty", failed: "Application Ghostty could not be opened (-10814)" }];
    } else if (key === "paused") {
      state.management.paused = true;
    } else if (key === "first-run") {
      state.workspaces = [];
      state.keys.bindings = { "win:cycle-layout": "⌥T", "win:toggle-nimble": "⌥`" };
    }

    return state;
  }

  /* =========================================================================
     APP STATE & ROUTER
     ========================================================================= */

  var state = createScenario("one");
  var route = { page: "desktop", param: null, dialog: null, dialogParam: null };
  var barLookTab = "layout";
  var mapHeightPct = 46;
  var lastTriggerEl = null;
  var dragWsName = null;
  var dragShelfWs = null;
  var openMenus = [];
  var activeZoneDraft = null;
  var wsActionAdder = null; // { trigger: 'enter'|'leave', kind: 'command'|'bench'|'app'|'url' }
  var focusSavingPreset = false;
  var barPresetRenaming = false;
  var overlayPicking = false;
  var addRuleStep = null; // { picked: null | { label, ids }, choice: null | 'float' | 'exclude', query: '', manual: false }
  var newWsForm = null;

  function parseHash() {
    var raw = (window.location.hash || "#desktop").replace(/^#/, "");
    var parts = raw.split("?");
    var path = parts[0] || "desktop";
    var qs = new URLSearchParams(parts[1] || "");

    var reqTheme = qs.get("theme");
    if (reqTheme === "light" || reqTheme === "dark") {
      setTheme(reqTheme, false);
    }
    var reqScenario = qs.get("scenario");
    if (reqScenario && ["one", "three", "problems", "paused", "first-run"].indexOf(reqScenario) >= 0 && reqScenario !== state.scenario) {
      state = createScenario(reqScenario);
      syncStudyPills();
    }

    var segs = path.split("/").filter(Boolean);
    var head = segs[0] || "desktop";
    var sub = segs[1] || null;

    route.dialog = null;
    route.dialogParam = null;

    if (head === "desktop" || head === "") {
      route.page = "desktop"; route.param = null;
    } else if (head === "display") {
      var foundD = state.displays.find(function (d) { return d.id === sub; }) || state.displays[0];
      route.page = "display"; route.param = foundD ? foundD.id : null;
    } else if (head === "disconnected") {
      route.page = "disconnected"; route.param = sub;
    } else if (head === "workspace") {
      var foundW = state.workspaces.find(function (w) { return slugOf(w.name) === slugOf(sub || ""); }) || state.workspaces[0];
      if (foundW) { route.page = "workspace"; route.param = foundW.name; }
      else { route.page = "desktop"; route.param = null; }
    } else if (head === "layout") {
      route.page = "layout"; route.param = null;
    } else if (head === "bar") {
      route.page = "bar"; route.param = null;
    } else if (head === "bar-look") {
      route.page = "bar"; route.param = null;
      route.dialog = "bar-look";
      if (sub) barLookTab = sub;
    } else if (head === "bar-readings") {
      route.page = "bar"; route.param = null;
      route.dialog = "bar-readings";
      route.dialogParam = sub || (state.displays[0] && state.displays[0].id);
    } else if (head === "focus") {
      route.page = "focus"; route.param = null;
    } else if (head === "keys") {
      route.page = "keys"; route.param = null;
    } else if (head === "keys-suggest") {
      route.page = "keys"; route.param = null;
      route.dialog = "keys-suggest";
      route.dialogParam = sub || "all";
    } else if (head === "rules") {
      route.page = "rules"; route.param = null;
    } else if (head === "add-rule") {
      route.page = "rules"; route.param = null;
      route.dialog = "add-rule";
    } else if (head === "events") {
      route.page = "events"; route.param = null;
    } else if (head === "zones") {
      route.page = "layout"; route.param = null;
      route.dialog = "zones";
      route.dialogParam = sub || "global";
    } else if (head === "new-workspace") {
      route.page = "desktop"; route.param = null;
      route.dialog = "new-workspace";
    } else {
      route.page = "desktop"; route.param = null;
    }
  }

  function currentHashString() {
    if (route.dialog === "bar-look") return "#bar-look";
    if (route.dialog === "bar-readings") return "#bar-readings" + (route.dialogParam ? "/" + route.dialogParam : "");
    if (route.dialog === "zones") return "#zones";
    if (route.dialog === "new-workspace") return "#new-workspace";
    if (route.dialog === "keys-suggest") return "#keys-suggest";
    if (route.dialog === "add-rule") return "#add-rule";
    if (route.page === "display" && route.param) return "#display/" + route.param;
    if (route.page === "workspace" && route.param) return "#workspace/" + slugOf(route.param);
    return "#" + route.page;
  }

  function navigate(hashStr) {
    wsActionAdder = null;
    overlayPicking = false;
    state.keys.recording = null;
    state.keys.clash = null;
    var clean = hashStr.charAt(0) === "#" ? hashStr : "#" + hashStr;
    if (window.location.hash !== clean) {
      history.replaceState(null, "", clean);
    }
    parseHash();
    render();
  }

  function openDialog(name, param, triggerEl) {
    lastTriggerEl = triggerEl || document.activeElement;
    route.dialog = name;
    route.dialogParam = param || null;
    if (name === "new-workspace") {
      var free = freeDigits();
      newWsForm = { name: "", color: null, display: (param && param.display) || "", digit: free[0] || null, position: state.workspaces.length, step: null };
    } else if (name === "add-rule") {
      addRuleStep = { picked: null, choice: "float", query: "", manual: false, manualText: "" };
    } else if (name === "zones") {
      var presetId = state.tiling.zonePreset || "halves";
      if (param && param.startsWith("display:")) {
        var d = findDisplay(param.slice(8));
        if (d && d.ownZonePreset) presetId = d.ownZonePreset;
      }
      var base = findZonePreset(presetId);
      activeZoneDraft = {
        scope: param || "global",
        presetId: base.id,
        zones: deepClone(base.zones),
        cols: base.cols,
        rows: base.rows,
        selected: 0,
        spacing: state.tiling.innerH,
      };
    }
    var h = currentHashString();
    if (window.location.hash !== h) history.replaceState(null, "", h);
    renderDialog();
    syncHashReadout();
    focusDialog();
  }

  function closeDialog() {
    route.dialog = null;
    route.dialogParam = null;
    activeZoneDraft = null;
    addRuleStep = null;
    newWsForm = null;
    var h = currentHashString();
    if (window.location.hash !== h) history.replaceState(null, "", h);
    renderDialog();
    syncHashReadout();
    if (lastTriggerEl && typeof lastTriggerEl.focus === "function" && document.body.contains(lastTriggerEl)) {
      lastTriggerEl.focus();
    }
    lastTriggerEl = null;
  }

  /* =========================================================================
     HELPERS & DERIVED DATA
     ========================================================================= */

  function findDisplay(id) {
    return state.displays.find(function (d) { return d.id === id; }) || null;
  }

  function primaryDisplay() {
    return state.displays.find(function (d) { return d.primary; }) || state.displays[0] || null;
  }

  function wsDisplay(ws) {
    if (!ws.display) return { display: primaryDisplay(), fallback: false, wanted: null };
    var found = findDisplay(ws.display);
    if (found) return { display: found, fallback: false, wanted: null };
    var away = state.disconnected.find(function (d) { return d.id === ws.display; });
    return { display: primaryDisplay(), fallback: true, wanted: away ? away.name : ws.display };
  }

  function effectiveDisplayLayout(d) {
    if (!d) return { layout: state.tiling.layout, own: false };
    return d.ownLayout ? { layout: d.ownLayout, own: true } : { layout: state.tiling.layout, own: false };
  }

  function effectiveWorkspaceLayout(ws) {
    var dInfo = wsDisplay(ws);
    var dLay = effectiveDisplayLayout(dInfo.display);
    if (ws.layout) return { layout: ws.layout, source: "workspace", parent: dLay };
    return { layout: dLay.layout, source: dLay.own ? "display" : "global", parent: dLay };
  }

  function layoutTitle(v) {
    if (v === "tiles") return "Tiles";
    if (v === "accordion") return "Accordion";
    if (v === "zones") return "Zones";
    return "Tiles";
  }

  function findZonePreset(id) {
    var all = ZONE_PRESETS.concat(state.tiling.customZoneLayouts || []);
    return all.find(function (z) { return z.id === id; }) || ZONE_PRESETS[1];
  }

  function effectiveGaps(d) {
    var g = {
      horizontal: state.tiling.innerH,
      vertical: state.tiling.innerLinked ? state.tiling.innerH : state.tiling.innerV,
      top: state.tiling.outerTop,
      right: state.tiling.outerLinked ? state.tiling.outerTop : state.tiling.outerRight,
      bottom: state.tiling.outerLinked ? state.tiling.outerTop : state.tiling.outerBottom,
      left: state.tiling.outerLinked ? state.tiling.outerTop : state.tiling.outerLeft,
    };
    if (d && d.ownGaps) {
      ["horizontal", "vertical", "top", "right", "bottom", "left"].forEach(function (k) {
        if (d.ownGaps[k] != null && d.ownGaps[k] !== "") g[k] = Number(d.ownGaps[k]);
      });
    }
    return g;
  }

  function gapSummary(g) {
    var inner = g.horizontal === g.vertical ? g.horizontal + " between" : g.horizontal + "×" + g.vertical + " between";
    var sameOuter = g.top === g.right && g.top === g.bottom && g.top === g.left;
    var outer = sameOuter ? g.top + " edge" : g.top + "/" + g.right + "/" + g.bottom + "/" + g.left + " edge";
    return inner + " · " + outer;
  }

  function totalKeysSet() {
    return Object.keys(state.keys.bindings).filter(function (k) { return !!state.keys.bindings[k]; }).length;
  }

  function freeDigits() {
    var used = new Set();
    Object.values(state.keys.bindings).forEach(function (chord) {
      var m = /^⌥(?:⇧)?(\d)$/.exec(chord || "");
      if (m) used.add(m[1]);
    });
    return ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"].filter(function (d) { return !used.has(d); });
  }

  function getActiveBarPreset() {
    return state.bar.presets.find(function (p) { return p.name === state.bar.activePreset; }) || state.bar.presets[0];
  }

  function realProblems() {
    var list = [];
    if (state.events.workspaceChanged.lastResult && !state.events.workspaceChanged.lastResult.ok) {
      list.push({
        kind: "bad",
        text: "Event failed: When the focused Workspace changes (exit " + state.events.workspaceChanged.lastResult.code + ")",
        actionLabel: "Open Events",
        target: "#events",
      });
    }
    if (state.events.focusChanged.lastResult && !state.events.focusChanged.lastResult.ok) {
      list.push({
        kind: "bad",
        text: "Event failed: When another window takes focus (exit " + state.events.focusChanged.lastResult.code + ")",
        actionLabel: "Open Events",
        target: "#events",
      });
    }
    if (state.management.refusedKeys.length > 0) {
      list.push({
        kind: "warn",
        text: state.management.refusedKeys.length + " keys conflict: another app holds " + state.management.refusedKeys.join(", "),
        actionLabel: "Fix in Keys",
        target: "#keys",
      });
    }
    state.workspaces.forEach(function (w) {
      var info = wsDisplay(w);
      if (info.fallback) {
        list.push({
          kind: "warn",
          text: "Workspace " + w.name + " is waiting for " + info.wanted + " (disconnected)",
          actionLabel: "Open " + w.name,
          target: "#workspace/" + slugOf(w.name),
        });
      }
    });
    return list;
  }

  function showToast(text, tone, undoAction) {
    var root = document.getElementById("toast-root");
    if (!root) return;
    var el = document.createElement("div");
    el.className = "toast";
    el.innerHTML = '<i class="' + esc(tone || "ok") + '"></i><span>' + esc(text) + "</span>" + (undoAction ? '<button type="button">Undo</button>' : "");
    if (undoAction) {
      el.querySelector("button").addEventListener("click", function () {
        undoAction();
        el.remove();
      });
    }
    root.appendChild(el);
    setTimeout(function () { if (el.parentNode) el.remove(); }, 4200);
  }

  function formatVal(val, step, unit) {
    var digits = step >= 1 ? 0 : step >= 0.1 ? 1 : step >= 0.01 ? 2 : 3;
    return Number(val).toFixed(digits) + (unit ? " " + unit : "");
  }

  function focusChoice() {
    var f = state.focus;
    var keys = ["mark", "color", "blend", "width", "opacity", "roundness", "placement", "dimOthers", "motion"];
    for (var i = 0; i < FOCUS_PRESETS.length; i++) {
      var p = FOCUS_PRESETS[i];
      if (keys.every(function (k) { return p.look[k] === f[k]; })) return { kind: "preset", id: p.id, name: p.name, hint: p.hint };
    }
    for (var j = 0; j < f.presets.length; j++) {
      var sp = f.presets[j];
      if (keys.every(function (k) { return sp[k] === f[k]; })) return { kind: "saved", name: sp.name, hint: "Your own preset." };
    }
    return { kind: "custom", name: "Custom", hint: "Your own changes. Save them to keep them as a preset." };
  }

  /* =========================================================================
     RENDER: MANAGEMENT STRIP & BANNERS
     ========================================================================= */

  function renderManagementStrip() {
    var slot = document.getElementById("management-strip-slot");
    var m = state.management;
    var totalWins = state.workspaces.reduce(function (acc, w) { return acc + w.apps.length; }, 0);
    var dispCount = state.displays.length;

    var shape = "on";
    var heading = "Managing windows";
    var meta = dispCount + (dispCount === 1 ? " display" : " displays") + " · " + totalWins + (totalWins === 1 ? " window tiled" : " windows tiled");
    var dotClass = "ws-state";
    var dotChar = "●";

    if (!m.enabled) {
      shape = "off"; heading = "Window management is off"; meta = "Turn on to tile windows and use Workspaces"; dotClass = "ws-muted"; dotChar = "○";
    } else if (m.recoveryPending) {
      shape = "attention"; heading = "Windows need recovery"; meta = "Some windows are still parked from an earlier session"; dotClass = "ws-warn"; dotChar = "▲";
    } else if (m.paused) {
      shape = "attention"; heading = "Window management is paused"; meta = "Windows stay where they are until you resume"; dotClass = "ws-warn"; dotChar = "❚❚";
    } else if (state.workspaces.length === 0) {
      shape = "on"; heading = "Ready to manage windows"; meta = dispCount + (dispCount === 1 ? " display" : " displays") + " · Add a Workspace to start";
    }

    var primaryBtn = "";
    if (!m.enabled) primaryBtn = '<button type="button" class="btn ink sm" data-manage="enable">Turn on</button>';
    else if (m.recoveryPending) primaryBtn = '<button type="button" class="btn ink sm" data-manage="recover">Bring all windows back</button>';
    else if (m.paused) primaryBtn = '<button type="button" class="btn ink sm" data-manage="resume">Resume</button>';
    else primaryBtn = '<button type="button" class="btn sm" data-manage="pause">Pause</button>';

    var keyAlert = m.shortcutError && m.enabled
      ? '<span class="nx-strip-alert">' + icon("warn") + '<span>Another app holds ' + esc(m.refusedKeys.join(", ")) + '.</span> <button type="button" data-nav="#keys">Fix in Keys</button></span>'
      : "";

    slot.innerHTML =
      '<section class="nx-strip ' + shape + '" aria-label="Window management">' +
        '<div class="nx-strip-left">' +
          '<div class="nx-strip-status" role="status">' +
            '<span class="' + dotClass + '" aria-hidden="true">' + dotChar + "</span>" +
            "<strong>" + esc(heading) + "</strong>" +
            '<span class="nx-strip-meta">' + esc(meta) + "</span>" +
          "</div>" +
          keyAlert +
        "</div>" +
        '<div class="nx-strip-actions">' +
          primaryBtn +
          '<div class="menu">' +
            '<button type="button" class="btn sm" data-menu-toggle="manage-more" aria-expanded="false">More</button>' +
            '<div class="pop menu-end" id="menu-manage-more" hidden>' +
              (m.enabled ? '<button type="button" data-manage="disable">Turn off</button>' : "") +
              (m.enabled ? '<button type="button" data-open-dialog="restore-confirm">Restore positions…</button>' : "") +
              '<button type="button" data-manage="recover">Bring all windows back</button>' +
              "<hr />" +
              '<button type="button" data-toast="Opened tiling.toml in your editor">Open configuration</button>' +
            "</div>" +
          "</div>" +
        "</div>" +
      "</section>";
  }

  function renderBanners() {
    var slot = document.getElementById("banner-slot");
    if (!state.banner) { slot.innerHTML = ""; return; }
    var b = state.banner;
    slot.innerHTML =
      '<div class="notice info" role="status">' + icon("info") +
        '<div>' + esc(b.text) + ' ' +
          (b.undo ? '<button type="button" class="btn sm" id="banner-undo-btn">Undo</button> ' : "") +
          '<button type="button" class="btn sm ghost" id="banner-dismiss-btn">Dismiss</button>' +
        "</div>" +
      "</div>";
    var undoBtn = document.getElementById("banner-undo-btn");
    if (undoBtn && b.undo) undoBtn.addEventListener("click", function () { b.undo(); state.banner = null; render(); });
    var disBtn = document.getElementById("banner-dismiss-btn");
    if (disBtn) disBtn.addEventListener("click", function () { state.banner = null; renderBanners(); });
  }

  /* =========================================================================
     RENDER: LEFT NAVIGATION RAIL (Single Navigation, One Home per Setting)
     ========================================================================= */

  function renderNav() {
    var nav = document.getElementById("nx-nav");
    var problems = realProblems();
    var dispOverrides = state.displays.filter(function (d) { return d.ownLayout || d.ownGaps; }).length;
    var failedEvents = (state.events.workspaceChanged.lastResult && !state.events.workspaceChanged.lastResult.ok ? 1 : 0)
      + (state.events.focusChanged.lastResult && !state.events.focusChanged.lastResult.ok ? 1 : 0);
    var setEvents = (state.events.workspaceChanged.command.trim() ? 1 : 0) + (state.events.focusChanged.command.trim() ? 1 : 0);
    var keyConflicts = state.management.refusedKeys.length;
    var waitingCount = state.workspaces.filter(function (w) { return wsDisplay(w).fallback; }).length;

    var desktopCurrent = route.page === "desktop" || route.page === "display" || route.page === "disconnected";
    var desktopSummary = state.displays.length + (state.displays.length === 1 ? " display" : " displays") +
      (state.disconnected.length ? " · " + state.disconnected.length + " away" : "");

    var wsHtml = "";
    if (state.workspaces.length === 0) {
      wsHtml = '<button type="button" class="nx-ws-empty-btn" data-open-dialog="new-workspace">+ Add a Workspace<small>Name, colour and display</small></button>';
    } else {
      wsHtml = '<div class="nx-ws-list" id="ws-listbox" role="listbox" aria-label="Workspaces" tabindex="0">' +
        state.workspaces.map(function (w, i) {
          var isCur = route.page === "workspace" && route.param === w.name;
          var dInfo = wsDisplay(w);
          var switchKey = state.keys.bindings["switch:" + w.name] || "";
          var statusLine = w.focused
            ? '<span class="ws-state">●</span> Focused · ' + esc(dInfo.display ? dInfo.display.name : "Main")
            : dInfo.fallback
              ? '<span class="ws-warn">↪ Waiting · ' + esc(dInfo.wanted) + "</span>"
              : w.active
                ? "Active · " + esc(dInfo.display ? dInfo.display.name : "Main")
                : esc(dInfo.display ? dInfo.display.name : "Main");
          return '<button type="button" class="nx-nav-item' + (dInfo.fallback ? " has-problem" : "") + '" role="option" ' +
            'aria-selected="' + (isCur ? "true" : "false") + '" draggable="true" data-ws-row="' + esc(w.name) + '" data-ws-index="' + i + '" ' +
            'title="' + esc(w.name) + '" data-nav="#workspace/' + slugOf(w.name) + '">' +
            '<span class="ws-plate" style="' + plateCss(w.color, i) + '">' + (i + 1) + "</span>" +
            '<span class="nx-nav-text"><strong>' + esc(w.name) + "</strong><small>" + statusLine + "</small></span>" +
            (switchKey ? '<kbd class="kc xs">' + esc(switchKey) + "</kbd>" : "") +
            "</button>";
        }).join("") +
        "</div>" +
        (state.workspaces.length > 1 ? '<p class="nx-nav-hint">Drag, or ⌥↑ / ⌥↓ to reorder</p>' : "");
    }

    var settings = [
      {
        page: "layout", icon: "layout", title: "Layout & spacing",
        summary: layoutTitle(state.tiling.layout) + (state.tiling.animateRetile ? " · Animated" : "") + (dispOverrides ? " · " + dispOverrides + " own" : ""),
        badge: null,
      },
      {
        page: "bar", icon: "bar", title: "Workspace bar",
        summary: state.bar.enabled ? "On · " + state.bar.activePreset : "Off",
        badge: null,
      },
      {
        page: "focus", icon: "focus", title: "Focus highlight",
        summary: state.focus.enabled ? focusChoice().name : "Off",
        badge: null,
      },
      {
        page: "keys", icon: "key", title: "Keys",
        summary: keyConflicts ? keyConflicts + " conflicts" : totalKeysSet() + " set",
        badge: keyConflicts ? { kind: "warn", text: keyConflicts + "!" } : null,
      },
      {
        page: "rules", icon: "rules", title: "App rules",
        summary: state.rules.items.length ? state.rules.items.length + (state.rules.items.length === 1 ? " rule" : " rules") : "No rules",
        badge: null,
      },
      {
        page: "events", icon: "events", title: "Events",
        summary: failedEvents ? failedEvents + " failed" : setEvents ? setEvents + " set" : "None set",
        badge: failedEvents ? { kind: "bad", text: "Failed" } : null,
      },
    ];

    nav.innerHTML =
      '<div class="nx-nav-section">' +
        '<button type="button" class="nx-nav-item' + (waitingCount ? " has-problem" : "") + '" aria-current="' + (desktopCurrent ? "page" : "false") + '" title="Your desktop" data-nav="#desktop">' +
          icon("desktop") +
          '<span class="nx-nav-text"><strong>Your desktop</strong><small>' + esc(desktopSummary) + "</small></span>" +
          (problems.length ? '<span class="nx-nav-badge ' + (failedEvents ? "bad" : "warn") + '">' + problems.length + "</span>" : "") +
        "</button>" +
      "</div>" +
      '<div class="nx-nav-divider"></div>' +
      '<div class="nx-nav-section">' +
        '<div class="nx-nav-head">' +
          '<h2 class="nx-nav-label">Workspaces <span class="nx-nav-count">' + state.workspaces.length + "</span></h2>" +
          '<button type="button" class="btn ink sm nx-nav-new-btn" data-open-dialog="new-workspace" title="New Workspace">' + icon("plus") + "<span>New</span></button>" +
        "</div>" +
        wsHtml +
      "</div>" +
      '<div class="nx-nav-divider"></div>' +
      '<div class="nx-nav-section">' +
        '<div class="nx-nav-head"><h2 class="nx-nav-label">Settings</h2></div>' +
        settings.map(function (s) {
          var active = route.page === s.page;
          var probClass = s.badge ? (s.badge.kind === "bad" ? " has-problem has-error" : " has-problem") : "";
          return '<button type="button" class="nx-nav-item' + probClass + '" aria-current="' + (active ? "page" : "false") + '" title="' + esc(s.title) + '" data-nav="#' + s.page + '">' +
            icon(s.icon) +
            '<span class="nx-nav-text"><strong>' + esc(s.title) + "</strong><small>" + esc(s.summary) + "</small></span>" +
            (s.badge ? '<span class="nx-nav-badge ' + s.badge.kind + '">' + esc(s.badge.text) + "</span>" : "") +
            "</button>";
        }).join("") +
      "</div>";
  }

  /* =========================================================================
     RENDER: DESKTOP MAP (Spatial Stage — shown ONLY on Desktop, Display, Workspace)
     ========================================================================= */

  function renderMonitor(d, opts) {
    var shelf = state.workspaces.map(function (w, i) { return { w: w, i: i, dInfo: wsDisplay(w) }; })
      .filter(function (entry) { return entry.dInfo.display && entry.dInfo.display.id === d.id; });
    var activeEntry = shelf.find(function (e) { return e.w.focused; }) || shelf.find(function (e) { return e.w.active; }) || shelf[0];
    var chosenEntry = opts.selectedWorkspace ? shelf.find(function (e) { return e.w.name === opts.selectedWorkspace; }) : null;
    var showing = chosenEntry || activeEntry;

    var isSelectedDisplay = opts.selectedDisplay === d.id;
    var isDimmed = (opts.selectedDisplay && !isSelectedDisplay) || (opts.selectedWorkspace && !chosenEntry);

    var mainEl = document.getElementById("nx-main");
    var availW = mainEl ? Math.max(300, mainEl.clientWidth - 64) : Math.max(300, window.innerWidth - 320);
    var shortH = window.innerHeight <= 760;
    var dispN = state.displays.length;

    var wPx, hPx;
    if (dispN === 1) {
      wPx = Math.min(shortH ? 340 : 420, Math.max(220, availW - 24));
      hPx = Math.round(wPx * (d.portrait ? 1.45 : 0.6));
      if (shortH && hPx > 195) { hPx = 195; wPx = Math.round(hPx / 0.6); }
    } else {
      // Fit all displays side by side cleanly down to 700px wide
      var totalUnits = state.displays.reduce(function (sum, x) { return sum + (x.portrait ? 0.56 : x.builtIn ? 1.0 : 1.15); }, 0);
      var gapTotal = (dispN - 1) * 24 + dispN * 14;
      var unitW = Math.min(shortH ? 235 : 275, Math.max(135, Math.floor((availW - gapTotal) / totalUnits)));
      var factor = d.portrait ? 0.56 : d.builtIn ? 1.0 : 1.15;
      wPx = Math.round(unitW * factor);
      hPx = d.portrait ? Math.round(wPx * 1.56) : Math.round(wPx * 0.62);
    }

    var compactBar = wPx < 190;
    var effLay = showing ? effectiveWorkspaceLayout(showing.w).layout : effectiveDisplayLayout(d).layout;
    var apps = showing ? showing.w.apps : [];
    var barPreset = getActiveBarPreset().values;
    var isGlassBar = barPreset.theme === "glass";

    // Build bar HTML
    var barHtml = "";
    if (state.bar.enabled) {
      var enabledMap = {};
      d.widgets.forEach(function (w) { enabledMap[w.id] = w.enabled; });
      var leftIds = compactBar ? ["frontApp"] : ["frontApp", "ai"];
      var rightIds = compactBar ? ["clock"] : wPx < 280 ? ["cpu", "battery", "clock"] : ["cpu", "memory", "battery", "volume", "clock"];
      var leftPills = leftIds.map(function (id) {
        var def = WIDGET_DEFS.find(function (x) { return x.id === id; });
        var off = !enabledMap[id];
        return '<button type="button" class="nx-mon-pill' + (off ? " hidden-r" : "") + '" data-open-dialog="bar-readings" data-dialog-param="' + d.id + '" title="Edit ' + def.label + ' on ' + esc(d.name) + '">' + def.short + "</button>";
      }).join("");
      var rightPills = rightIds.map(function (id) {
        var def = WIDGET_DEFS.find(function (x) { return x.id === id; });
        var off = !enabledMap[id];
        return '<button type="button" class="nx-mon-pill' + (off ? " hidden-r" : "") + '" data-open-dialog="bar-readings" data-dialog-param="' + d.id + '" title="Edit ' + def.label + ' on ' + esc(d.name) + '">' + def.short + "</button>";
      }).join("");
      var nums = shelf.length ? '<button type="button" class="nx-mon-nums' + (d.notched ? " notched" : "") + '" data-open-bar-notch="1" title="Workspace numbers style">' +
        shelf.slice(0, 6).map(function (e) {
          var on = showing && e.w.name === showing.w.name;
          return '<i class="' + (on ? "on" : "") + '">' + (e.i + 1) + "</i>";
        }).join("") + "</button>" : "";
      barHtml =
        '<div class="nx-mon-bar' + (isGlassBar ? " glass" : "") + '" data-nav-bar="1">' +
          '<span class="nx-mon-bar-seg">' + leftPills + "</span>" +
          nums +
          '<span class="nx-mon-bar-seg">' + rightPills + "</span>" +
        "</div>";
    } else {
      barHtml = '<button type="button" class="nx-mon-bar off" data-nav="#bar" title="Workspace bar is off — click to configure">Workspace bar off</button>';
    }

    // Build windows inside screen
    var winsHtml = "";
    var isFocusedScreen = (showing && showing.w.focused && !opts.selectedWorkspace) || (showing && showing.w.focused && chosenEntry);
    var focusStyleAttr = "";
    if (isFocusedScreen && state.focus.enabled) {
      var fc = state.focus.color === "custom" ? state.focus.customColor : state.focus.color === "desk" ? PLATES[0][1] : "var(--accent)";
      focusStyleAttr = state.management.paused ? "" : ' style="border-color:' + fc + ';border-width:' + Math.min(3, Math.max(1.5, state.focus.width)) + 'px;"';
    }

    if (apps.length === 0 && effLay !== "zones") {
      winsHtml = '<span class="nx-mon-empty">' + (showing ? "No windows on " + esc(showing.w.name) : "No Workspaces yet") + "</span>";
    } else if (effLay === "accordion") {
      var shownApps = apps.length ? apps.slice(0, 3).reverse() : ["Cursor", "Ghostty"];
      winsHtml = '<div style="position:relative;width:100%;height:100%;">' +
        shownApps.map(function (app, idx) {
          var isFront = idx === shownApps.length - 1;
          var offX = idx * (compactBar ? 6 : 9);
          var cls = "nx-mon-win" + (isFront && isFocusedScreen ? " focused" + (state.management.paused ? " paused" : "") : "");
          return '<button type="button" class="' + cls + '" data-win-click="' + (isFront && isFocusedScreen ? "focus" : "display:" + d.id) + '" ' +
            'style="position:absolute;left:' + offX + "px;top:0;right:0;bottom:0;z-index:" + (idx + 1) + ";" +
            (isFront && isFocusedScreen && state.focus.enabled && !state.management.paused ? "border-color:" + (state.focus.color === "custom" ? state.focus.customColor : state.focus.color === "desk" ? PLATES[0][1] : "var(--accent)") + ";" : "") + '">' +
            '<span class="nx-mon-win-head"><span class="nx-mon-win-dots"><i></i><i></i><i></i></span><span class="nx-mon-win-title">' + esc(app) + (isFront && apps.length > 3 ? " +" + (apps.length - 3) : "") + "</span></span>" +
            "</button>";
        }).join("") +
        "</div>";
    } else if (effLay === "zones") {
      var zp = findZonePreset((showing && showing.w.zonePreset) || d.ownZonePreset || state.tiling.zonePreset);
      winsHtml = '<div style="display:grid;width:100%;height:100%;gap:5px;grid-template-columns:' + zp.cols + ';grid-template-rows:' + zp.rows + ';">' +
        zp.zones.map(function (z, idx) {
          var app = apps[idx];
          if (app) {
            var isF = idx === 0 && isFocusedScreen;
            return '<button type="button" class="nx-mon-win' + (isF ? " focused" + (state.management.paused ? " paused" : "") : "") + '" data-win-click="' + (isF ? "focus" : "display:" + d.id) + '" style="grid-column:' + z.col + ';grid-row:' + z.row + ';">' +
              '<span class="nx-mon-win-head"><span class="nx-mon-win-dots"><i></i><i></i><i></i></span><span class="nx-mon-win-title">' + esc(app) + "</span></span></button>";
          }
          return '<span class="nx-mon-zone-box" style="grid-column:' + z.col + ';grid-row:' + z.row + ';">' + (idx + 1) + "</span>";
        }).join("") +
        "</div>";
    } else {
      var tApps = apps.length ? apps.slice(0, 3) : ["Window 1", "Window 2"];
      if (d.portrait) {
        winsHtml = '<div style="display:flex;flex-direction:column;gap:5px;width:100%;height:100%;">' +
          tApps.slice(0, 2).map(function (app, idx) {
            var isF = idx === 0 && isFocusedScreen;
            return '<button type="button" class="nx-mon-win' + (isF ? " focused" + (state.management.paused ? " paused" : "") : "") + '" data-win-click="' + (isF ? "focus" : "display:" + d.id) + '" style="flex:1;">' +
              '<span class="nx-mon-win-head"><span class="nx-mon-win-dots"><i></i><i></i><i></i></span><span class="nx-mon-win-title">' + esc(app) + "</span></span></button>";
          }).join("") + "</div>";
      } else {
        winsHtml = '<button type="button" class="nx-mon-win' + (isFocusedScreen ? " focused" + (state.management.paused ? " paused" : "") : "") + '" data-win-click="' + (isFocusedScreen ? "focus" : "display:" + d.id) + '"' + focusStyleAttr + ' style="flex:1.15;">' +
          '<span class="nx-mon-win-head"><span class="nx-mon-win-dots"><i></i><i></i><i></i></span><span class="nx-mon-win-title">' + esc(tApps[0]) + "</span></span></button>" +
          (tApps.length > 1 ? '<div style="flex:1;display:flex;flex-direction:column;gap:5px;">' +
            tApps.slice(1).map(function (app) {
              return '<button type="button" class="nx-mon-win" data-win-click="display:' + d.id + '" style="flex:1;">' +
                '<span class="nx-mon-win-head"><span class="nx-mon-win-dots"><i></i><i></i><i></i></span><span class="nx-mon-win-title">' + esc(app) + "</span></span></button>";
            }).join("") + "</div>" : "");
      }
    }

    var standHtml = d.builtIn
      ? '<div class="nx-laptop-base" aria-hidden="true"></div>'
      : '<div class="nx-stand-neck" aria-hidden="true"></div><div class="nx-stand-foot" aria-hidden="true"></div>';

    var shelfHtml = '<div class="nx-mon-shelf" data-shelf-display="' + d.id + '" aria-label="Workspaces on ' + esc(d.name) + '">' +
      shelf.map(function (e) {
        var numOnly = e.w.name === String(e.i + 1);
        var sel = opts.selectedWorkspace === e.w.name;
        return '<button type="button" class="nx-chip' + (numOnly ? " num-only" : "") + (sel ? " selected" : "") + '" draggable="true" data-chip-ws="' + esc(e.w.name) + '" data-nav="#workspace/' + slugOf(e.w.name) + '" title="' + esc(e.w.name) + ' (drag to move display)">' +
          '<span class="ws-plate" style="' + plateCss(e.w.color, e.i) + '">' + (e.i + 1) + "</span>" +
          (numOnly ? "" : "<span>" + esc(e.w.name) + "</span>") +
          "</button>";
      }).join("") +
      "</div>";

    return (
      '<div class="nx-mon-unit' + (isDimmed ? " dimmed" : "") + '">' +
        '<div class="nx-mon-frame-wrap">' +
          '<div class="nx-mon-bezel' + (isSelectedDisplay ? " selected" : "") + '" data-select-display="' + d.id + '" role="button" tabindex="0" aria-label="Select ' + esc(d.name) + '">' +
            '<div class="nx-mon-screen" style="width:' + wPx + 'px;height:' + hPx + 'px;">' +
              barHtml +
              '<div class="nx-mon-windows" data-select-display="' + d.id + '">' + winsHtml + "</div>" +
            "</div>" +
          "</div>" +
          standHtml +
        "</div>" +
        '<div class="nx-mon-caption">' +
          "<strong>" + esc(d.name) + "</strong>" +
          (d.primary ? '<span class="tag">Main</span>' : "") +
          (d.builtIn ? '<span class="tag">Built-in</span>' : "") +
          (d.portrait ? '<span class="tag">Portrait</span>' : "") +
          "<small>" + d.width + " × " + d.height + "</small>" +
        "</div>" +
        shelfHtml +
      "</div>"
    );
  }

  function renderSpatialWrapper(mapOpts, deckHtml) {
    var main = primaryDisplay();
    var summary = state.displays.length + (state.displays.length === 1 ? " display" : " displays") +
      (main ? " · " + main.name + " is main" : "");
    var mapTitle = mapOpts.title || "Your desktop";

    var rightTools = "";
    if (route.page !== "desktop") {
      rightTools += '<button type="button" class="btn ghost sm" data-nav="#desktop">' + icon("back") + "All displays</button>";
    }
    if (state.disconnected.length > 0 && route.page !== "disconnected") {
      rightTools += '<button type="button" class="btn sm" data-nav="#disconnected">' + state.disconnected.length + " disconnected</button>";
    }

    return (
      '<div class="nx-spatial" style="--map-h:' + mapHeightPct + '%;">' +
        '<section class="nx-map-stage" aria-label="Desktop map">' +
          '<header class="nx-map-topbar">' +
            '<div class="nx-map-title-group">' +
              "<h1>" + esc(mapTitle) + "</h1>" +
              '<span class="nx-map-sub">' + esc(summary) + "</span>" +
            "</div>" +
            '<div class="nx-map-tools">' + rightTools + "</div>" +
          "</header>" +
          '<div class="nx-map-canvas-wrap">' +
            '<div class="nx-displays-row">' +
              state.displays.map(function (d) { return renderMonitor(d, mapOpts); }).join("") +
            "</div>" +
          "</div>" +
          (state.displays.length > 1 && state.workspaces.length > 0
            ? '<p class="nx-map-hint">Drag a Workspace chip onto another display to move it there.</p>'
            : "") +
        "</section>" +
        '<div class="nx-split" id="nx-map-split" role="separator" aria-orientation="horizontal" tabindex="0" title="Drag to resize · double-click to reset"></div>' +
        '<section class="nx-deck" aria-label="Selected scope details">' +
          '<div class="nx-deck-inner">' + deckHtml + "</div>" +
        "</section>" +
      "</div>"
    );
  }

  /* =========================================================================
     VIEW 1: YOUR DESKTOP (Overview Deck replacing "Next actions")
     ========================================================================= */

  function renderDesktopView() {
    var problems = realProblems();
    var deck = "";

    if (state.workspaces.length === 0) {
      deck =
        '<div class="nx-first-run">' +
          "<h2>Create your first Workspace</h2>" +
          "<p>A Workspace groups windows on one display. Give it a name, colour, preferred display and quick keys.</p>" +
          '<button type="button" class="btn ink" data-open-dialog="new-workspace">' + icon("plus") + "New Workspace</button>" +
        "</div>";
      return renderSpatialWrapper({ title: "Your desktop" }, deck);
    }

    if (problems.length > 0) {
      deck += '<div class="nx-problems-bar" role="region" aria-label="Attention needed">' +
        problems.map(function (p) {
          return '<div class="nx-problem-row ' + p.kind + '">' +
            '<span class="nx-problem-left">' + icon("warn") + "<span>" + esc(p.text) + "</span></span>" +
            '<button type="button" class="btn sm" data-nav="' + esc(p.target) + '">' + esc(p.actionLabel) + "</button>" +
          "</div>";
        }).join("") +
        "</div>";
    }

    deck +=
      '<header class="nx-head">' +
        '<div class="nx-head-titles">' +
          '<div class="nx-head-row">' +
            "<h2>Connected displays</h2>" +
            '<span class="nx-scope global">All displays</span>' +
          "</div>" +
        "</div>" +
      "</header>" +
      '<div class="nx-disp-cards">' +
        state.displays.map(function (d) {
          var here = state.workspaces.map(function (w, i) { return { w: w, i: i }; })
            .filter(function (e) { var di = wsDisplay(e.w).display; return di && di.id === d.id; });
          var active = here.find(function (e) { return e.w.focused; }) || here.find(function (e) { return e.w.active; }) || here[0];
          var lay = effectiveDisplayLayout(d);
          var g = effectiveGaps(d);
          var barLabel = !state.bar.enabled ? "Off" : (BAR_LAYOUTS.find(function (b) { return b.value === d.barLayout; }) || BAR_LAYOUTS[0]).label;
          return '<button type="button" class="nx-disp-card" data-nav="#display/' + d.id + '">' +
            '<div class="nx-disp-card-top">' +
              '<div class="nx-disp-card-title">' +
                "<strong>" + esc(d.name) + "</strong>" +
                (d.primary ? '<span class="tag">Main</span>' : "") +
                (d.portrait ? '<span class="tag">Portrait</span>' : "") +
              "</div>" +
              '<span class="ws-muted" style="font-size:12px;">' + here.length + (here.length === 1 ? " Workspace" : " Workspaces") + "</span>" +
            "</div>" +
            (active
              ? '<div style="display:flex;align-items:center;gap:8px;font-size:12.5px;">' +
                  '<span class="ws-plate" style="width:20px;height:20px;border-radius:5px;font-size:11px;display:inline-grid;place-items:center;color:var(--on-plate);' + plateCss(active.w.color, active.i) + '">' + (active.i + 1) + "</span>" +
                  "<strong>" + esc(active.w.name) + "</strong>" +
                  '<span class="ws-muted">' + (active.w.focused ? "Focused" : "Showing") + " · " + active.w.apps.length + (active.w.apps.length === 1 ? " window" : " windows") + "</span>" +
                "</div>"
              : '<span class="ws-muted" style="font-size:12px;">No Workspaces assigned</span>') +
            '<div class="nx-disp-meta-grid">' +
              '<div class="nx-disp-metric"><span>Layout</span><strong>' + layoutTitle(lay.layout) + (lay.own ? " · Own" : " · Global") + "</strong></div>" +
              '<div class="nx-disp-metric"><span>Spacing</span><strong>' + (d.ownGaps ? "Own · " + g.horizontal + "/" + g.top + " pt" : "Shared · " + g.horizontal + "/" + g.top + " pt") + "</strong></div>" +
              '<div class="nx-disp-metric"><span>Bar</span><strong>' + esc(barLabel) + "</strong></div>" +
            "</div>" +
          "</button>";
        }).join("") +
      "</div>";

    if (state.disconnected.length > 0) {
      deck += state.disconnected.map(function (away) {
        return '<div class="nx-disconnected-strip">' +
          '<div class="nx-row-label">' +
            "<strong>" + esc(away.name) + ' <span class="tag warn">Not connected</span></strong>' +
            "<small>" +
              (away.workspaces.length ? away.workspaces.join(", ") + " waiting on " + esc(primaryDisplay().name) + " · " : "") +
              "Saved: " + [away.layout && "layout", away.gaps && "spacing", away.zones && "zones", away.bar && "bar"].filter(Boolean).join(", ") +
            "</small>" +
          "</div>" +
          '<div class="ws-actions">' +
            '<button type="button" class="btn sm" data-open-dialog="zones" data-dialog-param="display:' + away.id + '">Edit zones…</button>' +
            '<button type="button" class="btn sm danger" data-open-dialog="forget-display" data-dialog-param="' + away.id + '">Forget…</button>' +
          "</div>" +
        "</div>";
      }).join("");
    }

    return renderSpatialWrapper({ title: "Your desktop" }, deck);
  }

  /* =========================================================================
     VIEW 2: DISCONNECTED DISPLAYS
     ========================================================================= */

  function renderDisconnectedView() {
    var deck =
      '<header class="nx-head">' +
        '<div class="nx-head-titles">' +
          '<div class="nx-head-row"><h2>Disconnected displays</h2><span class="nx-scope global">Saved settings</span></div>' +
          '<p class="nx-head-sub">Nimble keeps each unplugged display’s settings until you plug it in again or forget it.</p>' +
        "</div>" +
      "</header>";

    if (!state.disconnected.length) {
      deck += '<div class="nx-card"><p class="ws-muted" style="margin:0;">No disconnected displays with saved settings.</p></div>';
    } else {
      deck += '<div class="nx-grid-2">' + state.disconnected.map(function (away) {
        return '<section class="nx-card">' +
          '<div class="nx-card-head"><h3>' + esc(away.name) + '</h3><span class="tag warn">Not connected</span></div>' +
          '<ul class="ws-links" style="margin:0;">' +
            (away.layout ? "<li>Own layout · " + layoutTitle(away.layout) + "</li>" : "") +
            (away.gaps ? "<li>Own spacing · " + esc(away.gaps) + "</li>" : "") +
            (away.zones ? "<li>Own zones and Workspace display overrides</li>" : "") +
            (away.bar ? "<li>Own bar layout and readings</li>" : "") +
            (away.workspaces.length ? "<li>Workspace " + esc(away.workspaces.join(", ")) + " waits on " + esc(primaryDisplay().name) + "</li>" : "") +
          "</ul>" +
          '<div class="ws-actions">' +
            '<button type="button" class="btn sm" data-open-dialog="zones" data-dialog-param="display:' + away.id + '">Edit zones…</button>' +
            '<button type="button" class="btn sm danger" data-open-dialog="forget-display" data-dialog-param="' + away.id + '">Forget…</button>' +
          "</div>" +
        "</section>";
      }).join("") + "</div>";
    }
    return renderSpatialWrapper({ title: "Disconnected displays" }, deck);
  }

  /* =========================================================================
     VIEW 3: ONE DISPLAY (Spatial Map + Display Scope Deck)
     ========================================================================= */

  function layoutSvg(kind) {
    if (kind === "tiles") {
      return '<svg viewBox="0 0 96 40" aria-hidden="true"><rect x="2" y="2" width="44" height="36" rx="4" fill="var(--surface-2)" stroke="var(--line-2)"/><rect x="50" y="2" width="44" height="16" rx="4" fill="var(--surface-2)" stroke="var(--line-2)"/><rect x="50" y="22" width="44" height="16" rx="4" fill="var(--surface-2)" stroke="var(--line-2)"/></svg>';
    }
    if (kind === "accordion") {
      return '<svg viewBox="0 0 96 40" aria-hidden="true"><rect x="2" y="2" width="66" height="36" rx="4" fill="var(--surface-2)" stroke="var(--line-2)"/><rect x="15" y="2" width="66" height="36" rx="4" fill="var(--surface)" stroke="var(--line-2)"/><rect x="28" y="2" width="66" height="36" rx="4" fill="var(--bg)" stroke="var(--accent)"/></svg>';
    }
    return '<svg viewBox="0 0 96 40" aria-hidden="true"><rect x="2" y="2" width="28" height="36" rx="4" fill="none" stroke="var(--line-2)" stroke-dasharray="3 2"/><rect x="34" y="2" width="28" height="36" rx="4" fill="none" stroke="var(--line-2)" stroke-dasharray="3 2"/><rect x="66" y="2" width="28" height="36" rx="4" fill="none" stroke="var(--line-2)" stroke-dasharray="3 2"/></svg>';
  }

  function renderDisplayView() {
    var d = findDisplay(route.param) || primaryDisplay();
    if (!d) return renderDesktopView();
    var lay = effectiveDisplayLayout(d);
    var zp = findZonePreset(d.ownZonePreset || state.tiling.zonePreset);
    var sharedG = effectiveGaps(null);
    var effG = effectiveGaps(d);
    var hasOwnGaps = !!d.ownGaps;
    var ownWs = state.workspaces.map(function (w, i) { return { w: w, i: i }; })
      .filter(function (e) { var di = wsDisplay(e.w).display; return di && di.id === d.id; });
    var overriddenWs = ownWs.filter(function (e) { return !!e.w.layout; });
    var enabledWidgets = d.widgets.filter(function (w) { return w.enabled; }).length;

    var deck =
      '<header class="nx-head">' +
        '<div class="nx-head-titles">' +
          '<div class="nx-head-row">' +
            "<h2>" + esc(d.name) + "</h2>" +
            '<span class="nx-scope display">One display</span>' +
            (d.primary ? '<span class="tag">Main</span>' : "") +
            (d.portrait ? '<span class="tag">Portrait</span>' : "") +
          "</div>" +
          '<div class="nx-inherit-chain">' +
            '<button type="button" class="nx-inherit-btn" data-nav="#layout">Global: ' + layoutTitle(state.tiling.layout) + "</button>" +
            "<span>→</span>" +
            "<span>" + (lay.own ? "Overrides with " + layoutTitle(lay.layout) : "Inherits global layout") + "</span>" +
            (overriddenWs.length ? "<span>· " + overriddenWs.length + " Workspace override" + (overriddenWs.length === 1 ? "" : "s") + "</span>" : "") +
          "</div>" +
        "</div>" +
      "</header>" +

      '<div class="nx-grid-3">' +
        // Card 1: Display Layout & Zones
        '<section class="nx-card">' +
          '<div class="nx-card-head">' +
            "<h3>Layout on this display</h3>" +
            '<span class="nx-inherit-pill' + (lay.own ? " override" : "") + '">' + (lay.own ? "Display override" : "Inherits global") + "</span>" +
          "</div>" +
          '<button type="button" class="nx-inherit-option" role="radio" aria-checked="' + (!lay.own ? "true" : "false") + '" data-disp-layout="' + d.id + '" data-val="">' +
            "<span>Use global default</span><small class=\"ws-muted\">" + layoutTitle(state.tiling.layout) + "</small>" +
          "</button>" +
          '<div class="nx-layout-tiles" role="radiogroup" aria-label="Layout on ' + esc(d.name) + '">' +
            ["tiles", "accordion", "zones"].map(function (kind) {
              var checked = lay.own && lay.layout === kind;
              return '<button type="button" class="nx-layout-tile" role="radio" aria-checked="' + (checked ? "true" : "false") + '" data-disp-layout="' + d.id + '" data-val="' + kind + '">' +
                layoutSvg(kind) + "<strong>" + layoutTitle(kind) + "</strong></button>";
            }).join("") +
          "</div>" +
          '<div class="nx-row" style="padding-top:6px;border-top:1px solid var(--line);">' +
            '<div class="nx-row-label"><strong>Zones: ' + esc(zp.name) + "</strong><small>" + (d.ownZonePreset ? "Only " + esc(d.name) : "From global default") + "</small></div>" +
            '<div class="ws-actions">' +
              '<button type="button" class="btn sm" data-open-dialog="zones" data-dialog-param="display:' + d.id + '">Edit zones…</button>' +
              '<button type="button" class="btn sm ghost" data-toast="Opened live zone overlay on ' + esc(d.name) + '">Edit on display</button>' +
            "</div>" +
          "</div>" +
        "</section>" +

        // Card 2: Display Spacing
        '<section class="nx-card">' +
          '<div class="nx-card-head">' +
            "<h3>Spacing on this display</h3>" +
            '<span class="nx-inherit-pill' + (hasOwnGaps ? " override" : "") + '">' + (hasOwnGaps ? "Display override" : "Shared") + "</span>" +
          "</div>" +
          '<div class="nx-row">' +
            '<span style="font-size:12.5px;font-weight:550;">Own gaps for ' + esc(d.name) + "</span>" +
            '<button type="button" class="sw" role="switch" aria-checked="' + (hasOwnGaps ? "true" : "false") + '" aria-label="Own gaps for ' + esc(d.name) + '" data-disp-own-gaps="' + d.id + '"></button>' +
          "</div>" +
          (hasOwnGaps
            ? '<div style="display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px;">' +
                [["horizontal", "Side by side"], ["vertical", "Stacked"], ["top", "Top"], ["bottom", "Bottom"], ["left", "Left"], ["right", "Right"]].map(function (col) {
                  var v = d.ownGaps[col[0]];
                  return '<div class="nx-field"><label>' + col[1] + '</label>' +
                    '<input type="number" min="0" max="120" value="' + (v != null ? v : "") + '" placeholder="' + sharedG[col[0]] + '" data-disp-gap-field="' + d.id + ':' + col[0] + '" /></div>';
                }).join("") +
              '</div><small class="ws-muted">In points. Blank fields inherit shared spacing.</small>'
            : '<p class="ws-muted" style="margin:0;font-size:12.5px;">Using shared spacing: <strong>' + esc(gapSummary(effG)) + "</strong>.</p>" +
              '<div><button type="button" class="btn sm ghost" data-nav="#layout">Edit shared spacing →</button></div>') +
        "</section>" +

        // Card 3: Display Workspace bar + Workspaces here
        '<section class="nx-card">' +
          '<div class="nx-card-head">' +
            "<h3>Workspace bar here</h3>" +
            '<span class="nx-inherit-pill">' + (state.bar.enabled ? enabledWidgets + " of 8 readings" : "Bar is off") + "</span>" +
          "</div>" +
          (state.bar.enabled
            ? '<div class="nx-field"><label for="disp-bar-layout">Bar layout</label>' +
                '<select id="disp-bar-layout" data-disp-bar-layout="' + d.id + '">' +
                  BAR_LAYOUTS.map(function (bl) {
                    return '<option value="' + bl.value + '"' + (d.barLayout === bl.value ? " selected" : "") + ">" + bl.label + "</option>";
                  }).join("") +
                "</select></div>" +
              '<div><button type="button" class="btn sm" data-open-dialog="bar-readings" data-dialog-param="' + d.id + '">Edit readings on ' + esc(d.name) + "…</button></div>"
            : '<p class="ws-muted" style="margin:0;font-size:12.5px;">The Workspace bar is turned off globally.</p>' +
              '<div><button type="button" class="btn sm" data-nav="#bar">Open Workspace bar →</button></div>') +
          '<div style="padding-top:8px;border-top:1px solid var(--line);display:flex;flex-direction:column;gap:7px;">' +
            '<span style="font-size:12px;font-weight:600;color:var(--ink-2);">Workspaces on ' + esc(d.name) + "</span>" +
            (ownWs.length
              ? '<div style="display:flex;flex-wrap:wrap;gap:5px;">' + ownWs.map(function (e) {
                  return '<button type="button" class="nx-chip" data-nav="#workspace/' + slugOf(e.w.name) + '">' +
                    '<span class="ws-plate" style="' + plateCss(e.w.color, e.i) + '">' + (e.i + 1) + "</span><span>" + esc(e.w.name) + "</span></button>";
                }).join("") + "</div>"
              : '<span class="ws-muted" style="font-size:12px;">None assigned yet.</span>') +
          "</div>" +
        "</section>" +
      "</div>";

    return renderSpatialWrapper({ title: d.name, selectedDisplay: d.id }, deck);
  }

  /* =========================================================================
     VIEW 4: ONE WORKSPACE (Spatial Map + Workspace Scope Deck)
     ========================================================================= */

  function renderWorkspaceView() {
    var idx = state.workspaces.findIndex(function (w) { return w.name === route.param; });
    if (idx < 0) idx = 0;
    var w = state.workspaces[idx];
    if (!w) return renderDesktopView();

    var dInfo = wsDisplay(w);
    var effLay = effectiveWorkspaceLayout(w);
    var switchKey = state.keys.bindings["switch:" + w.name] || "";
    var currentDigit = (/^⌥(\d)$/.exec(switchKey) || [])[1] || "";
    var free = freeDigits();
    var digitOptions = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"].filter(function (dg) { return dg === currentDigit || free.indexOf(dg) >= 0; });

    var switchReason = w.focused ? "Already focused" : state.management.paused ? "Resume management to switch" : state.management.recoveryPending ? "Recover windows first" : "";

    var renderActionList = function (trigger, heading, list) {
      var addingThis = wsActionAdder && wsActionAdder.trigger === trigger;
      return '<div style="display:flex;flex-direction:column;gap:8px;">' +
        '<div class="nx-row">' +
          '<strong style="font-size:12.5px;">' + esc(heading) + "</strong>" +
          '<div class="menu">' +
            '<button type="button" class="btn sm" data-menu-toggle="add-act-' + trigger + '" aria-expanded="false">' + icon("plus") + "Add action</button>" +
            '<div class="pop menu-end" id="menu-add-act-' + trigger + '" hidden>' +
              '<button type="button" data-ws-add-action="' + trigger + ':command">' + icon("cmd") + "Run a command</button>" +
              '<button type="button" data-ws-add-action="' + trigger + ':bench">' + icon("bench") + "Switch to a Bench</button>" +
              '<button type="button" data-ws-add-action="' + trigger + ':app">' + icon("app") + "Open an app</button>" +
              '<button type="button" data-ws-add-action="' + trigger + ':url">' + icon("url") + "Open a URL</button>" +
            "</div>" +
          "</div>" +
        "</div>" +
        (list.length
          ? '<ol class="nx-act-list">' + list.map(function (act, aIdx) {
              var title = act.kind === "command" ? "Run a command"
                : act.kind === "bench" ? "Switch to Bench " + act.bench
                : act.kind === "app" ? "Open " + act.label
                : "Open a URL";
              var detail = act.command || act.url || (act.kind === "bench" ? "Opens anything missing" : act.app || "");
              return '<li class="nx-act-row' + (act.failed ? " bad" : "") + '">' +
                icon(act.kind === "command" ? "cmd" : act.kind) +
                '<div class="nx-act-body"><strong>' + esc(title) + "</strong>" +
                  (detail ? "<small><code>" + esc(detail) + "</code></small>" : "") +
                  (act.failed ? '<small class="ws-warn">' + icon("warn") + " Failed · " + esc(act.failed) + "</small>" : "") +
                "</div>" +
                '<button type="button" class="icon-btn" aria-label="Remove action" data-ws-rm-action="' + trigger + ":" + aIdx + '">' + icon("x") + "</button>" +
              "</li>";
            }).join("") + "</ol>"
          : '<span class="ws-muted" style="font-size:12px;">No actions</span>') +
        (addingThis ? renderActionAdder(trigger, wsActionAdder.kind) : "") +
      "</div>";
    };

    var renderActionAdder = function (trigger, kind) {
      var inputHtml = "";
      if (kind === "command") {
        inputHtml = '<div class="nx-field"><label for="nx-act-input">Command</label><input id="nx-act-input" type="text" class="mono" placeholder="open -a Ghostty" /></div>';
      } else if (kind === "bench") {
        inputHtml = '<div class="nx-field"><label for="nx-act-input">Bench</label><select id="nx-act-input">' +
          state.benches.map(function (b) { return '<option value="' + esc(b) + '">' + esc(b) + "</option>"; }).join("") + "</select></div>";
      } else if (kind === "app") {
        inputHtml = '<div class="nx-field"><label for="nx-act-input">Application</label><select id="nx-act-input">' +
          INSTALLED_APPS.map(function (a) { return '<option value="' + esc(a.bundleId) + '|' + esc(a.name) + '">' + esc(a.name) + "</option>"; }).join("") + "</select></div>";
      } else {
        inputHtml = '<div class="nx-field"><label for="nx-act-input">URL</label><input id="nx-act-input" type="url" class="mono" placeholder="https://linear.app" /></div>';
      }
      return '<div style="padding:10px;border-radius:8px;border:1px solid var(--accent-edge);background:var(--bg);display:flex;flex-direction:column;gap:8px;">' +
        inputHtml +
        '<div class="ws-actions">' +
          '<button type="button" class="btn ink sm" data-ws-save-action="' + trigger + ":" + kind + '">Add</button>' +
          '<button type="button" class="btn ghost sm" data-ws-cancel-action="1">Cancel</button>' +
        "</div></div>";
    };

    var deck =
      '<header class="nx-head">' +
        '<div class="nx-head-left">' +
          '<span class="ws-plate" style="width:36px;height:36px;border-radius:9px;font-size:16px;font-weight:650;display:inline-grid;place-items:center;color:var(--on-plate);' + plateCss(w.color, idx) + '">' + (idx + 1) + "</span>" +
          '<div class="nx-head-titles">' +
            '<div class="nx-head-row">' +
              "<h2>" + esc(w.name) + "</h2>" +
              '<span class="nx-scope workspace">One Workspace</span>' +
              '<span class="ws-muted" style="font-size:12px;">Workspace ' + (idx + 1) + " of " + state.workspaces.length + (w.focused ? " · Focused" : w.active ? " · Active" : "") + "</span>" +
              '<code class="ws-muted" style="font-size:11px;">' + esc(w.id) + "</code>" +
            "</div>" +
            '<div class="nx-inherit-chain">' +
              '<button type="button" class="nx-inherit-btn" data-nav="#layout">Global: ' + layoutTitle(state.tiling.layout) + "</button>" +
              "<span>→</span>" +
              (dInfo.display ? '<button type="button" class="nx-inherit-btn" data-nav="#display/' + dInfo.display.id + '">' + esc(dInfo.display.name) + ": " + (dInfo.display.ownLayout ? layoutTitle(dInfo.display.ownLayout) : "inherits") + "</button><span>→</span>" : "") +
              "<span>" + (w.layout ? "Overrides with " + layoutTitle(w.layout) : "Follows display layout") + "</span>" +
            "</div>" +
          "</div>" +
        "</div>" +
        '<div class="nx-head-actions">' +
          '<button type="button" class="btn sm" ' + (switchReason ? 'disabled title="' + esc(switchReason) + '"' : 'data-ws-switch="' + esc(w.name) + '"') + ">Switch to</button>" +
          '<div class="menu">' +
            '<button type="button" class="btn sm" data-menu-toggle="ws-more" aria-expanded="false">More</button>' +
            '<div class="pop menu-end" id="menu-ws-more" hidden>' +
              '<button type="button" data-open-dialog="rename-workspace" data-dialog-param="' + esc(w.name) + '">Rename…</button>' +
              '<button type="button" data-ws-move="' + idx + ':-1"' + (idx === 0 ? " disabled" : "") + ">Move up</button>" +
              '<button type="button" data-ws-move="' + idx + ':1"' + (idx === state.workspaces.length - 1 ? " disabled" : "") + ">Move down</button>" +
              "<hr />" +
              '<button type="button" class="danger" data-open-dialog="remove-workspace" data-dialog-param="' + esc(w.name) + '">Remove…</button>' +
            "</div>" +
          "</div>" +
        "</div>" +
      "</header>" +

      (dInfo.fallback
        ? '<div class="nx-problem-row warn"><span class="nx-problem-left">' + icon("warn") +
            "<span><strong>" + esc(dInfo.wanted) + "</strong> is disconnected. " + esc(w.name) + " shows on <strong>" + esc(dInfo.display.name) + "</strong> when selected.</span></span>" +
            '<button type="button" class="btn sm" data-nav="#disconnected">Manage disconnected</button></div>'
        : "") +

      '<div class="nx-grid-3">' +
        // Card 1: Display, Colour & Keys
        '<section class="nx-card">' +
          '<div class="nx-card-head"><h3>Display, colour &amp; keys</h3></div>' +
          '<div class="nx-field">' +
            '<label for="ws-pref-display">Preferred display</label>' +
            '<select id="ws-pref-display" data-ws-display="' + esc(w.name) + '">' +
              '<option value=""' + (!w.display ? " selected" : "") + ">Main display (" + esc(primaryDisplay().name) + ")</option>" +
              (dInfo.fallback ? '<option value="' + esc(w.display) + '" selected>' + esc(dInfo.wanted) + " (Not connected)</option>" : "") +
              state.displays.map(function (d) {
                return '<option value="' + d.id + '"' + (w.display === d.id ? " selected" : "") + ">" + esc(d.name) + (d.primary ? " · Main" : "") + "</option>";
              }).join("") +
            "</select>" +
          "</div>" +
          '<div class="nx-field"><span>Colour</span>' +
            '<div class="nx-colour-row">' +
              '<button type="button" class="nx-swatch auto" aria-label="Auto colour" aria-pressed="' + (w.color === null ? "true" : "false") + '" data-ws-color="' + esc(w.name) + ':">A</button>' +
              PLATES.map(function (pl) {
                return '<button type="button" class="nx-swatch" style="background:' + pl[1] + ';" aria-label="' + pl[0] + '" aria-pressed="' + (w.color === pl[1] ? "true" : "false") + '" data-ws-color="' + esc(w.name) + ":" + pl[1] + '"></button>';
              }).join("") +
            "</div>" +
          "</div>" +
          '<div class="nx-field">' +
            '<label for="ws-quick-keys">Number keys</label>' +
            '<select id="ws-quick-keys" data-ws-digit="' + esc(w.name) + '">' +
              '<option value=""' + (!currentDigit ? " selected" : "") + ">No number keys</option>" +
              digitOptions.map(function (dg) {
                return '<option value="' + dg + '"' + (currentDigit === dg ? " selected" : "") + ">⌥" + dg + " switches · ⌥⇧" + dg + " sends window</option>";
              }).join("") +
            "</select>" +
          "</div>" +
          (w.benches.length
            ? '<div style="font-size:12px;color:var(--ink-2);padding-top:4px;border-top:1px solid var(--line);">' +
                w.benches.map(function (b) { return "Bench <strong>" + esc(b.name) + "</strong>" + (b.landing ? " · Lands here" : "") + " · " + b.placements + " placements"; }).join("<br/>") +
              "</div>"
            : "") +
        "</section>" +

        // Card 2: Workspace Layout
        '<section class="nx-card">' +
          '<div class="nx-card-head">' +
            "<h3>Layout for " + esc(w.name) + "</h3>" +
            '<span class="nx-inherit-pill' + (w.layout ? " override" : "") + '">' + (w.layout ? "Workspace override" : "Inherits display") + "</span>" +
          "</div>" +
          '<button type="button" class="nx-inherit-option" role="radio" aria-checked="' + (!w.layout ? "true" : "false") + '" data-ws-layout="' + esc(w.name) + ':">' +
            "<span>Use display default</span><small class=\"ws-muted\">" + layoutTitle(effLay.parent.layout) + "</small>" +
          "</button>" +
          '<div class="nx-layout-tiles" role="radiogroup" aria-label="Layout for ' + esc(w.name) + '">' +
            ["tiles", "accordion", "zones"].map(function (kind) {
              var checked = w.layout === kind;
              return '<button type="button" class="nx-layout-tile" role="radio" aria-checked="' + (checked ? "true" : "false") + '" data-ws-layout="' + esc(w.name) + ":" + kind + '">' +
                layoutSvg(kind) + "<strong>" + layoutTitle(kind) + "</strong></button>";
            }).join("") +
          "</div>" +
          '<div class="nx-row" style="padding-top:6px;border-top:1px solid var(--line);">' +
            '<div class="nx-row-label"><strong>Zones: ' + esc(findZonePreset(w.zonePreset || (dInfo.display && dInfo.display.ownZonePreset) || state.tiling.zonePreset).name) + "</strong><small>" + (w.zonePreset ? "Workspace zones" : "Inherited zones") + "</small></div>" +
            '<button type="button" class="btn sm" data-open-dialog="zones" data-dialog-param="workspace:' + esc(w.name) + '">Zones…</button>' +
          "</div>" +
        "</section>" +

        // Card 3: Workspace actions
        '<section class="nx-card">' +
          '<div class="nx-card-head"><h3>Workspace actions</h3></div>' +
          renderActionList("enter", "When you switch to " + w.name, w.enter) +
          '<div style="height:1px;background:var(--line);"></div>' +
          renderActionList("leave", "When you leave " + w.name, w.leave) +
        "</section>" +
      "</div>";

    return renderSpatialWrapper({ title: w.name, selectedWorkspace: w.name }, deck);
  }

  /* =========================================================================
     VIEW 5: LAYOUT & SPACING (Full-width structured page, NO desktop map)
     ========================================================================= */

  function renderSpacingSvg(d, g, lay) {
    var W = d && d.portrait ? 200 : 320;
    var H = d && d.portrait ? 260 : 184;
    var padX = 8, padY = 8;
    var top = Math.min(34, Math.max(4, Math.round(g.top * 0.8)));
    var bot = Math.min(34, Math.max(4, Math.round(g.bottom * 0.8)));
    var left = Math.min(34, Math.max(4, Math.round(g.left * 0.8)));
    var right = Math.min(34, Math.max(4, Math.round(g.right * 0.8)));
    var gapH = Math.min(30, Math.max(3, Math.round(g.horizontal * 0.7)));
    var gapV = Math.min(30, Math.max(3, Math.round(g.vertical * 0.7)));
    var ax = padX + left, ay = padY + top;
    var aw = Math.max(40, W - padX * 2 - left - right);
    var ah = Math.max(40, H - padY * 2 - top - bot);

    var shapes = "";
    if (lay === "accordion") {
      var off = Math.min(28, Math.max(6, Math.round(state.tiling.accordionOffset * 0.6)));
      var fIdx = Number(state.tiling.previewAccordionFront) - 1;
      [0, 1, 2].forEach(function (i) {
        var isF = i === fIdx;
        var x = ax + i * off;
        var w = Math.max(30, aw - off * 2);
        shapes += '<rect x="' + x + '" y="' + ay + '" width="' + w + '" height="' + ah + '" rx="5" ' +
          'fill="' + (isF ? "var(--accent-soft)" : "var(--surface)") + '" stroke="' + (isF ? "var(--accent)" : "var(--line-2)") + '" stroke-width="' + (isF ? 1.8 : 1) + '"/>';
      });
    } else if (lay === "zones") {
      var colW = (aw - gapH) / 2;
      shapes =
        '<rect x="' + ax + '" y="' + ay + '" width="' + colW + '" height="' + ah + '" rx="5" fill="var(--accent-soft)" stroke="var(--accent-edge)" stroke-dasharray="4 3"/>' +
        '<rect x="' + (ax + colW + gapH) + '" y="' + ay + '" width="' + colW + '" height="' + ah + '" rx="5" fill="var(--accent-soft)" stroke="var(--accent-edge)" stroke-dasharray="4 3"/>';
    } else {
      var cW = (aw - gapH) / 2;
      var rH = (ah - gapV) / 2;
      shapes =
        '<rect x="' + ax + '" y="' + ay + '" width="' + cW + '" height="' + ah + '" rx="5" fill="var(--surface)" stroke="var(--line-2)"/>' +
        '<rect x="' + (ax + cW + gapH) + '" y="' + ay + '" width="' + cW + '" height="' + rH + '" rx="5" fill="var(--surface)" stroke="var(--line-2)"/>' +
        '<rect x="' + (ax + cW + gapH) + '" y="' + (ay + rH + gapV) + '" width="' + cW + '" height="' + rH + '" rx="5" fill="var(--surface)" stroke="var(--line-2)"/>' +
        '<text x="' + (ax + cW + gapH / 2) + '" y="' + (ay + ah / 2) + '" text-anchor="middle" dominant-baseline="middle" fill="var(--accent)" font-family="var(--mono)" font-size="10">' + g.horizontal + "</text>" +
        '<text x="' + (ax + cW + gapH + cW / 2) + '" y="' + (ay + rH + gapV / 2) + '" text-anchor="middle" dominant-baseline="middle" fill="var(--accent)" font-family="var(--mono)" font-size="10">' + g.vertical + "</text>";
    }

    return '<div class="nx-spacing-svg-wrap">' +
      '<span class="nx-edge-tag top">' + g.top + " top</span>" +
      '<span class="nx-edge-tag bottom">' + g.bottom + " bottom</span>" +
      '<span class="nx-edge-tag left">' + g.left + " left</span>" +
      '<span class="nx-edge-tag right">' + g.right + " right</span>" +
      '<svg viewBox="0 0 ' + W + " " + H + '" aria-hidden="true">' +
        '<rect x="1" y="1" width="' + (W - 2) + '" height="' + (H - 2) + '" rx="8" fill="var(--bg)" stroke="var(--line-2)"/>' +
        shapes +
      "</svg></div>";
  }

  function renderLayoutPage() {
    var t = state.tiling;
    var zp = findZonePreset(t.zonePreset);
    var previewD = findDisplay(t.previewDisplay) || primaryDisplay();
    var previewLay = t.previewLayout === "default" ? effectiveDisplayLayout(previewD).layout : t.previewLayout;
    var previewG = effectiveGaps(previewD);
    var sharedG = effectiveGaps(null);
    var floatCount = state.rules.items.filter(function (r) { return r.kind === "float"; }).length;
    var floatKey = state.keys.bindings["win:toggle-float"];

    return '<div class="nx-scroll"><div class="nx-container">' +
      '<header class="nx-head">' +
        '<div class="nx-head-titles">' +
          '<div class="nx-head-row">' +
            "<h1>Layout and spacing</h1>" +
            '<span class="nx-scope global">Global defaults</span>' +
          "</div>" +
          '<p class="nx-head-sub">Applies to every display and Workspace unless it sets its own override.</p>' +
        "</div>" +
      "</header>" +

      // Row 1: Default Layout & Zones + Animation & Floating
      '<div class="nx-grid-asym">' +
        '<section class="nx-card">' +
          '<div class="nx-card-head"><h3>Default layout</h3></div>' +
          '<div class="nx-layout-tiles" role="radiogroup" aria-label="Default layout">' +
            [
              ["tiles", "Tiles", "Share screen side by side"],
              ["accordion", "Accordion", "Overlap with exposed edges"],
              ["zones", "Zones", "Fill numbered areas"],
            ].map(function (item) {
              var on = t.layout === item[0];
              return '<button type="button" class="nx-layout-tile" role="radio" aria-checked="' + (on ? "true" : "false") + '" data-global-layout="' + item[0] + '">' +
                layoutSvg(item[0]) + "<strong>" + item[1] + "</strong><small>" + item[2] + "</small></button>";
            }).join("") +
          "</div>" +
          '<div class="nx-row" style="padding-top:8px;border-top:1px solid var(--line);">' +
            '<div class="nx-row-label"><strong>Default zones · ' + esc(zp.name) + "</strong><small>Used when a display or Workspace switches to Zones</small></div>" +
            '<button type="button" class="btn sm" data-open-dialog="zones" data-dialog-param="global">Edit zones…</button>' +
          "</div>" +
          (t.customZoneLayouts.length
            ? '<div style="display:flex;flex-direction:column;gap:6px;padding-top:4px;">' +
                '<span style="font-size:11.5px;font-weight:600;color:var(--ink-2);">Your saved layouts</span>' +
                t.customZoneLayouts.map(function (cz) {
                  return '<div class="nx-row" style="padding:6px 10px;border:1px solid var(--line);border-radius:8px;background:var(--bg);">' +
                    '<div class="nx-row-label"><strong>' + esc(cz.name) + "</strong><small>" + cz.zones.length + " zones</small></div>" +
                    '<div class="ws-actions">' +
                      '<button type="button" class="btn sm" data-apply-custom-zone="' + cz.id + '">Use as default</button>' +
                      '<button type="button" class="icon-btn" aria-label="Delete ' + esc(cz.name) + '" data-del-custom-zone="' + cz.id + '">' + icon("trash") + "</button>" +
                    "</div></div>";
                }).join("") +
              "</div>"
            : "") +
          '<div class="nx-row" style="padding-top:8px;border-top:1px solid var(--line);">' +
            '<div class="nx-row-label"><strong>Placing windows in zones</strong><small>Hold while dragging onto a highlighted zone</small></div>' +
            '<select style="width:auto;min-width:126px;" aria-label="Hold while dragging" data-tiling-field="zoneDragModifier">' +
              [["command", "Command"], ["shift", "Shift"], ["control", "Control"], ["off", "Off"]].map(function (o) {
                return '<option value="' + o[0] + '"' + (t.zoneDragModifier === o[0] ? " selected" : "") + ">" + o[1] + "</option>";
              }).join("") +
            "</select>" +
          "</div>" +
        "</section>" +

        '<div style="display:flex;flex-direction:column;gap:14px;">' +
          '<section class="nx-card">' +
            '<div class="nx-card-head">' +
              "<h3>Retiling animation</h3>" +
              '<button type="button" class="sw" role="switch" aria-checked="' + (t.animateRetile ? "true" : "false") + '" aria-label="Animate retiling" data-tiling-toggle="animateRetile"></button>' +
            "</div>" +
            (t.animateRetile
              ? '<div class="nx-row"><span style="font-size:12.5px;font-weight:550;">Duration</span>' +
                  '<div class="nx-num-input"><input type="number" min="40" max="600" step="10" value="' + t.animDuration + '" aria-label="Animation duration" data-tiling-num="animDuration" /><span class="nx-num-unit">ms</span></div></div>' +
                '<div class="nx-field"><span>Easing</span>' +
                  '<div class="seg sm full" role="radiogroup" aria-label="Easing">' +
                    [["ease-out", "Ease out"], ["ease-in-out", "Ease in-out"], ["linear", "Linear"]].map(function (e) {
                      var active = t.animEasing === e[0];
                      return '<button type="button" role="radio" aria-checked="' + (active ? "true" : "false") + '" style="' + (active ? "background:var(--seg-on);box-shadow:0 0 0 1px var(--line);" : "") + '" data-tiling-choice="animEasing:' + e[0] + '">' + e[1] + "</button>";
                    }).join("") +
                  "</div></div>" +
                '<small class="ws-muted">Paused automatically when macOS Reduce motion is on.</small>'
              : '<p class="ws-muted" style="margin:0;font-size:12.5px;">Windows snap immediately to their tiles.</p>') +
          "</section>" +

          '<section class="nx-card">' +
            '<div class="nx-card-head"><h3>Floating windows</h3><button type="button" class="btn sm ghost" data-nav="#rules">App rules →</button></div>' +
            '<div class="nx-row" style="font-size:12.5px;">' +
              '<span>Apps set to float: <strong>' + floatCount + "</strong>" + (state.rules.overlay ? " · Overlay: <strong>" + esc(state.rules.overlay) + "</strong>" : "") + "</span>" +
              (floatKey ? '<kbd class="kc sm">' + esc(floatKey) + "</kbd>" : '<button type="button" class="ws-link" data-nav="#keys">Set float key</button>') +
            "</div>" +
          "</section>" +
        "</div>" +
      "</div>" +

      // Row 2: Wide Spacing Studio Card (Preview on left, Controls on right)
      '<section class="nx-card">' +
        '<div class="nx-card-head"><h3>Shared spacing</h3><span class="ws-muted" style="font-size:12px;">In points · applies immediately</span></div>' +
        '<div class="nx-spacing-studio">' +
          '<div class="nx-spacing-preview-box">' +
            '<div class="nx-spacing-controls-bar">' +
              '<div class="nx-field"><label for="sp-prev-disp">Preview display</label>' +
                '<select id="sp-prev-disp" data-tiling-field="previewDisplay">' +
                  state.displays.map(function (d) {
                    return '<option value="' + d.id + '"' + (previewD && previewD.id === d.id ? " selected" : "") + ">" + esc(d.name) + "</option>";
                  }).join("") +
                "</select></div>" +
              '<div class="nx-field"><label for="sp-prev-lay">Preview layout</label>' +
                '<select id="sp-prev-lay" data-tiling-field="previewLayout">' +
                  '<option value="default"' + (t.previewLayout === "default" ? " selected" : "") + ">Display default (" + layoutTitle(effectiveDisplayLayout(previewD).layout) + ")</option>" +
                  '<option value="tiles"' + (t.previewLayout === "tiles" ? " selected" : "") + ">Tiles</option>" +
                  '<option value="accordion"' + (t.previewLayout === "accordion" ? " selected" : "") + ">Accordion</option>" +
                  '<option value="zones"' + (t.previewLayout === "zones" ? " selected" : "") + ">Zones</option>" +
                "</select></div>" +
            "</div>" +
            renderSpacingSvg(previewD, previewG, previewLay) +
            (previewLay === "accordion"
              ? '<div class="nx-row"><span style="font-size:12px;color:var(--ink-2);">Front sample window</span>' +
                  '<div class="seg sm">' + ["1", "2", "3"].map(function (n) {
                    var on = t.previewAccordionFront === n;
                    return '<button type="button" aria-pressed="' + (on ? "true" : "false") + '" style="' + (on ? "background:var(--seg-on);box-shadow:0 0 0 1px var(--line);" : "") + '" data-tiling-choice="previewAccordionFront:' + n + '">Window ' + n + "</button>";
                  }).join("") + "</div></div>"
              : "") +
            '<small class="ws-muted">' + (previewD && previewD.ownGaps ? esc(previewD.name) + " uses its own spacing." : "Showing shared spacing.") + "</small>" +
          "</div>" +

          '<div style="display:flex;flex-direction:column;gap:14px;">' +
            '<div class="nx-row">' +
              '<div class="nx-row-label"><strong>Accordion offset</strong><small>Exposed edge width for stacked windows</small></div>' +
              '<div class="nx-num-input"><input type="number" min="0" max="120" value="' + t.accordionOffset + '" aria-label="Accordion offset" data-tiling-num="accordionOffset" /><span class="nx-num-unit">pt</span></div>' +
            "</div>" +
            '<div style="height:1px;background:var(--line);"></div>' +
            '<div class="nx-row">' +
              '<div class="nx-row-label"><strong>Between windows</strong><small>Same both ways</small></div>' +
              '<button type="button" class="sw" role="switch" aria-checked="' + (t.innerLinked ? "true" : "false") + '" aria-label="Same both ways" data-tiling-toggle="innerLinked"></button>' +
            "</div>" +
            (t.innerLinked
              ? '<div class="nx-row"><span class="ws-muted" style="font-size:12.5px;">Side by side &amp; stacked</span>' +
                  '<div class="nx-num-input"><input type="number" min="0" max="100" value="' + t.innerH + '" aria-label="Between windows" data-tiling-num="innerH" /><span class="nx-num-unit">pt</span></div></div>'
              : '<div class="nx-grid-2">' +
                  '<div class="nx-field"><label>Side by side (pt)</label><input type="number" min="0" max="100" value="' + t.innerH + '" data-tiling-num="innerH" /></div>' +
                  '<div class="nx-field"><label>Stacked (pt)</label><input type="number" min="0" max="100" value="' + t.innerV + '" data-tiling-num="innerV" /></div>' +
                "</div>") +
            '<div style="height:1px;background:var(--line);"></div>' +
            '<div class="nx-row">' +
              '<div class="nx-row-label"><strong>Around the edge</strong><small>Same on every side</small></div>' +
              '<button type="button" class="sw" role="switch" aria-checked="' + (t.outerLinked ? "true" : "false") + '" aria-label="Same on every side" data-tiling-toggle="outerLinked"></button>' +
            "</div>" +
            (t.outerLinked
              ? '<div class="nx-row"><span class="ws-muted" style="font-size:12.5px;">All four edges</span>' +
                  '<div class="nx-num-input"><input type="number" min="0" max="100" value="' + t.outerTop + '" aria-label="Around the edge" data-tiling-num="outerTop" /><span class="nx-num-unit">pt</span></div></div>'
              : '<div class="nx-edges-compass">' +
                  [["outerTop", "Top"], ["outerRight", "Right"], ["outerBottom", "Bottom"], ["outerLeft", "Left"]].map(function (s) {
                    return '<div class="nx-field"><label>' + s[1] + '</label><input type="number" min="0" max="100" value="' + t[s[0]] + '" data-tiling-num="' + s[0] + '" /></div>';
                  }).join("") +
                "</div>") +
          "</div>" +
        "</div>" +
      "</section>" +

      // Row 3: Per-display spacing overrides
      '<section class="nx-card">' +
        '<div class="nx-card-head"><h3>Each display</h3><span class="ws-muted" style="font-size:12px;">Gaps start after system and Workspace bar reservations</span></div>' +
        '<div class="nx-disp-gaps-list">' +
          state.displays.map(function (d) {
            var own = !!d.ownGaps;
            var g = effectiveGaps(d);
            return '<div class="nx-disp-gap-item">' +
              '<div class="nx-row">' +
                '<div class="nx-row-label"><strong>' + esc(d.name) + (d.primary ? ' <span class="tag">Main</span>' : "") + "</strong>" +
                  "<small>" + (own ? "Own spacing" : "Shared spacing · " + gapSummary(g)) + "</small></div>" +
                '<button type="button" class="sw" role="switch" aria-checked="' + (own ? "true" : "false") + '" aria-label="Own spacing for ' + esc(d.name) + '" data-disp-own-gaps="' + d.id + '"></button>' +
              "</div>" +
              (own
                ? '<div class="nx-disp-gap-fields">' +
                    [["horizontal", "Side by side"], ["vertical", "Stacked"], ["top", "Top"], ["bottom", "Bottom"], ["left", "Left"], ["right", "Right"]].map(function (c) {
                      var v = d.ownGaps[c[0]];
                      return '<div class="nx-field"><label>' + c[1] + '</label><input type="number" min="0" max="120" value="' + (v != null ? v : "") + '" placeholder="' + sharedG[c[0]] + '" data-disp-gap-field="' + d.id + ":" + c[0] + '" /></div>';
                    }).join("") +
                  "</div>"
                : "") +
            "</div>";
          }).join("") +
          state.disconnected.filter(function (a) { return !!a.gaps; }).map(function (away) {
            return '<div class="nx-disp-gap-item" style="border-style:dashed;">' +
              '<div class="nx-row">' +
                '<div class="nx-row-label"><strong>' + esc(away.name) + ' <span class="tag warn">Not connected</span></strong><small>' + esc(away.gaps) + "</small></div>" +
                '<button type="button" class="btn ghost sm" data-clear-away-gaps="' + away.id + '">Remove</button>' +
              "</div></div>";
          }).join("") +
        "</div>" +
      "</section>" +

    "</div></div>";
  }

  /* =========================================================================
     VIEW 6: WORKSPACE BAR (Full-width page + Live Bar Preview + 2 Studio Dialogs)
     ========================================================================= */

  function renderLiveBarPreview(displayForBar, presetValues, showTools) {
    var v = presetValues;
    var d = displayForBar || primaryDisplay();
    var enabledMap = {};
    (d ? d.widgets : defaultWidgets()).forEach(function (w) { enabledMap[w.id] = w.enabled; });

    var isBlack = v.theme === "black";
    var bgStyle = isBlack
      ? "background:rgb(10 11 14 / 92%);color:#f1f3f8;border:1px solid rgb(255 255 255 / " + (v.edgeA * 0.8).toFixed(2) + ");"
      : "background:rgb(22 28 42 / " + Math.max(0.2, v.tint).toFixed(2) + ");backdrop-filter:blur(" + Math.min(28, v.blur) + "px) saturate(" + v.sat + ");color:" + (v.ink === "dark" ? "#12151c" : "#f4f6fb") + ";border:1px solid rgb(255 255 255 / " + Math.max(0.14, v.edgeA).toFixed(2) + ");box-shadow:0 4px 14px rgb(0 0 0 / " + (v.shadow * 0.45).toFixed(2) + ");";

    var capCss = "height:" + v.capH + "px;border-radius:" + (v.group === "tray" ? 6 : v.capR) + "px;padding:0 " + v.capPad + "px;gap:" + v.itemGap + "px;font-size:" + v.size + "px;font-weight:" + v.weight + ";letter-spacing:" + v.tracking + "em;" + bgStyle;
    var sleeveBg = v.sleeve === "glass" ? bgStyle : "background:#07080a;color:#f1f3f8;border:1px solid rgb(255 255 255 / 10%);";
    var notchCss = "height:" + Math.max(v.capH, v.extH) + "px;border-radius:0 0 " + v.sleeveR + "px " + v.sleeveR + "px;padding:0 " + (v.sleevePad + 4) + "px;" + sleeveBg;

    var leftItems = [];
    if (enabledMap.frontApp) leftItems.push('<span class="nx-bar-item">Ghostty</span>');
    if (enabledMap.ai) leftItems.push('<span class="nx-bar-item">AI 84%</span>');

    var rightItems = [];
    if (enabledMap.cpu) rightItems.push('<span class="nx-bar-item">CPU 14%</span>');
    if (enabledMap.memory) rightItems.push('<span class="nx-bar-item">MEM 58%</span>');
    if (enabledMap.battery) rightItems.push('<span class="nx-bar-item">100%</span>');
    if (enabledMap.volume) rightItems.push('<span class="nx-bar-item">VOL 62%</span>');
    if (enabledMap.clock) rightItems.push('<span class="nx-bar-item">09:18</span>');

    var sep = v.dividers ? '<span class="nx-bar-divider" aria-hidden="true"></span>' : "";
    var wrapCap = function (items) {
      if (!items.length) return "<span></span>";
      if (v.group === "separate") {
        return '<div style="display:inline-flex;align-items:center;gap:' + v.gap + 'px;">' +
          items.map(function (it) { return '<div class="nx-bar-cap" style="' + capCss + '">' + it + "</div>"; }).join("") + "</div>";
      }
      return '<div class="nx-bar-cap" style="' + capCss + '">' + items.join(sep) + "</div>";
    };

    var wsList = state.workspaces.length ? state.workspaces.slice(0, 6) : [{ name: "1" }, { name: "2" }, { name: "3" }];
    var activeIdx = state.bar.previewActiveWs % wsList.length;
    var slotsHtml = wsList.map(function (w, i) {
      var on = i === activeIdx;
      return '<button type="button" class="nx-bar-slot' + (on ? " active " + v.cur : "") + '" data-bar-preview-ws="' + i + '" ' +
        'style="width:' + v.slot + "px;height:" + v.slotH + "px;border-radius:" + v.slotR + "px;font-size:" + Math.max(11, v.size - 1) + 'px;">' + (i + 1) + "</button>";
    }).join("");

    var centreHtml = enabledMap.workspaces
      ? '<div class="nx-bar-notch-box" style="' + notchCss + '">' + slotsHtml + "</div>"
      : "<span></span>";

    var barPadding = "padding:" + v.inset + "px " + Math.min(28, v.edge) + "px 0;";

    return (
      '<div class="nx-bar-stage' + (state.bar.previewWallpaper === "light" ? " light-wall" : "") + '">' +
        '<div class="nx-bar-live" style="' + barPadding + '">' +
          (v.wsPlace === "left"
            ? '<div style="display:inline-flex;align-items:center;gap:' + v.gap + 'px;">' + centreHtml + wrapCap(leftItems) + "</div><span></span>" + wrapCap(rightItems)
            : wrapCap(leftItems) + centreHtml + wrapCap(rightItems)) +
        "</div>" +
        (showTools
          ? '<div class="nx-bar-stage-foot">' +
              '<span class="nx-bar-chip-label">' + esc(d ? d.name : "Display") + " · " + (isBlack ? "Black" : "Glass") + " · " + esc(v.group) + "</span>" +
              '<button type="button" class="btn sm" style="height:22px;font-size:11px;" data-bar-preview-next="1">Test switch</button>' +
              '<button type="button" class="btn sm" style="height:22px;font-size:11px;" data-bar-preview-wall="1">' + (state.bar.previewWallpaper === "dark" ? "Light wallpaper" : "Dark wallpaper") + "</button>" +
            "</div>"
          : "") +
      "</div>"
    );
  }

  function renderBarPage() {
    var b = state.bar;
    var preset = getActiveBarPreset();
    var ai = b.aiUsage;

    return '<div class="nx-scroll"><div class="nx-container">' +
      '<header class="nx-head">' +
        '<div class="nx-head-titles">' +
          '<div class="nx-head-row">' +
            "<h1>Workspace bar</h1>" +
            '<span class="nx-scope global">All displays</span>' +
          "</div>" +
          '<p class="nx-head-sub">Workspaces and live readings along the top of each display.</p>' +
        "</div>" +
        '<div class="nx-head-actions">' +
          '<label style="display:inline-flex;align-items:center;gap:8px;font-size:13px;font-weight:580;cursor:pointer;">' +
            "<span>Show Workspace bar</span>" +
            '<button type="button" class="sw" role="switch" aria-checked="' + (b.enabled ? "true" : "false") + '" aria-label="Show Workspace bar" data-bar-toggle="enabled"></button>' +
          "</label>" +
        "</div>" +
      "</header>" +

      (!b.menuBarAutoHide && b.enabled
        ? '<div class="notice info">' + icon("info") +
            '<div style="flex:1;display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap;">' +
              "<span><strong>Hide the macOS menu bar</strong> — in System Settings, set <strong>Automatically hide and show the menu bar</strong> to <strong>Always</strong>.</span>" +
              '<button type="button" class="btn sm" data-toast="Opened macOS System Settings → Control Centre">Open System Settings</button>' +
            "</div></div>"
        : "") +

      (b.enabled
        ? renderLiveBarPreview(primaryDisplay(), preset.values, true) +
          '<div class="nx-grid-2">' +
            // Left column: Look preset + Layout changes notice
            '<div style="display:flex;flex-direction:column;gap:14px;">' +
              '<section class="nx-card">' +
                '<div class="nx-card-head">' +
                  "<h3>Look &amp; preset</h3>" +
                  '<button type="button" class="btn ink sm" data-open-dialog="bar-look">Edit look…</button>' +
                "</div>" +
                '<div class="nx-row">' +
                  '<select aria-label="Active bar look preset" style="flex:1;min-width:140px;" data-bar-preset-select="1">' +
                    b.presets.map(function (p) {
                      return '<option value="' + esc(p.name) + '"' + (p.name === b.activePreset ? " selected" : "") + ">" + esc(p.name) + (p.readOnly ? " (Read-only)" : "") + "</option>";
                    }).join("") +
                  "</select>" +
                  '<button type="button" class="btn sm" data-bar-preset-dup="1">Duplicate</button>' +
                "</div>" +
                '<div style="display:flex;flex-wrap:wrap;gap:6px;">' +
                  '<span class="tag">' + (preset.values.theme === "black" ? "Black" : "Glass") + "</span>" +
                  '<span class="tag">Capsules: ' + esc(preset.values.group) + "</span>" +
                  '<span class="tag">Marker: ' + esc(preset.values.cur) + "</span>" +
                  '<span class="tag">' + esc(preset.values.font) + " " + preset.values.size + " pt</span>" +
                "</div>" +
              "</section>" +

              '<section class="nx-card">' +
                '<div class="nx-card-head">' +
                  "<h3>Layout change notice</h3>" +
                  '<button type="button" class="sw" role="switch" aria-checked="' + (b.layoutNotice.enabled ? "true" : "false") + '" aria-label="Show layout changes" data-bar-notice-toggle="1"></button>' +
                "</div>" +
                (b.layoutNotice.enabled
                  ? '<div class="nx-field"><span>Style</span>' +
                      '<div class="seg sm full">' +
                        [["drop", "Drop"], ["bar", "In the bar"], ["all", "All three"]].map(function (st) {
                          var on = b.layoutNotice.style === st[0];
                          return '<button type="button" aria-pressed="' + (on ? "true" : "false") + '" style="' + (on ? "background:var(--seg-on);box-shadow:0 0 0 1px var(--line);" : "") + '" data-bar-notice-style="' + st[0] + '">' + st[1] + "</button>";
                        }).join("") +
                      "</div></div>" +
                    '<div class="nx-row"><span style="font-size:12.5px;font-weight:550;">Stays for</span>' +
                      '<div class="seg sm">' +
                        [[800, "0.8 s"], [1200, "1.2 s"], [1800, "1.8 s"]].map(function (ms) {
                          var on = b.layoutNotice.stayMs === ms[0];
                          return '<button type="button" aria-pressed="' + (on ? "true" : "false") + '" style="' + (on ? "background:var(--seg-on);box-shadow:0 0 0 1px var(--line);" : "") + '" data-bar-notice-stay="' + ms[0] + '">' + ms[1] + "</button>";
                        }).join("") +
                      "</div></div>"
                  : '<p class="ws-muted" style="margin:0;font-size:12.5px;">Hidden when switching between Tiles, Accordion and Zones.</p>') +
              "</section>" +
            "</div>" +

            // Right column: Per-display bar layout & readings + AI usage accounts
            '<div style="display:flex;flex-direction:column;gap:14px;">' +
              '<section class="nx-card">' +
                '<div class="nx-card-head"><h3>Displays &amp; readings</h3></div>' +
                state.displays.map(function (d) {
                  var shown = d.widgets.filter(function (w) { return w.enabled; }).map(function (w) {
                    var def = WIDGET_DEFS.find(function (x) { return x.id === w.id; });
                    return def ? def.short : w.id;
                  });
                  return '<div style="padding:10px 12px;border:1px solid var(--line);border-radius:9px;background:var(--bg);display:flex;flex-direction:column;gap:8px;">' +
                    '<div class="nx-row">' +
                      '<div class="nx-row-label"><strong>' + esc(d.name) + "</strong><small>" + shown.join(" · ") + "</small></div>" +
                      '<div class="ws-actions">' +
                        '<select style="width:auto;height:28px;font-size:12px;" aria-label="Bar layout on ' + esc(d.name) + '" data-disp-bar-layout="' + d.id + '">' +
                          BAR_LAYOUTS.map(function (bl) {
                            return '<option value="' + bl.value + '"' + (d.barLayout === bl.value ? " selected" : "") + ">" + bl.label + "</option>";
                          }).join("") +
                        "</select>" +
                        '<button type="button" class="btn sm" data-open-dialog="bar-readings" data-dialog-param="' + d.id + '">Readings…</button>' +
                      "</div>" +
                    "</div></div>";
                }).join("") +
              "</section>" +

              '<section class="nx-card">' +
                '<div class="nx-card-head">' +
                  "<h3>AI usage</h3>" +
                  '<button type="button" class="btn sm" data-open-dialog="ai-add">' + icon("plus") + "Add account</button>" +
                "</div>" +
                '<div class="nx-row">' +
                  '<span style="font-size:12.5px;font-weight:550;">Display</span>' +
                  '<div class="seg sm">' +
                    [["summary", "One ring"], ["byProvider", "By provider"]].map(function (opt) {
                      var on = ai.display === opt[0];
                      return '<button type="button" aria-pressed="' + (on ? "true" : "false") + '" style="' + (on ? "background:var(--seg-on);box-shadow:0 0 0 1px var(--line);" : "") + '" data-ai-display="' + opt[0] + '">' + opt[1] + "</button>";
                    }).join("") +
                  "</div>" +
                "</div>" +
                '<div class="nx-row">' +
                  '<span style="font-size:12.5px;font-weight:550;">Check interval</span>' +
                  '<select style="width:auto;min-width:124px;height:28px;font-size:12.5px;" aria-label="AI usage check interval" data-ai-interval="1">' +
                    [5, 10, 15, 30, 60].map(function (m) {
                      return '<option value="' + m + '"' + (ai.intervalMinutes === m ? " selected" : "") + ">" + m + " minutes</option>";
                    }).join("") +
                  "</select>" +
                "</div>" +
                '<div style="display:flex;flex-direction:column;gap:6px;">' +
                  ai.accounts.map(function (acc) {
                    return '<div class="nx-row" style="padding:7px 10px;border:1px solid var(--line);border-radius:8px;background:var(--bg);">' +
                      '<div class="nx-row-label"><strong>' + esc(acc.nickname || acc.name) + "</strong><small>" + (acc.paused ? "Paused" : acc.provider === "codex" ? "Signed in through Nimble" : "Uses your Claude Code sign-in") + "</small></div>" +
                      '<button type="button" class="btn sm" data-open-dialog="ai-account" data-dialog-param="' + acc.id + '">Configure</button>' +
                    "</div>";
                  }).join("") +
                "</div>" +
              "</section>" +
            "</div>" +
          "</div>"
        : '<div class="nx-card"><p class="ws-muted" style="margin:0;">The Workspace bar is off. Turn it on above to show Workspaces and readings at the top of each display.</p></div>') +
    "</div></div>";
  }

  /* =========================================================================
     VIEW 7: FOCUS HIGHLIGHT (Full-width 2-Column Live Studio Page)
     ========================================================================= */

  function renderFocusPreview() {
    var f = state.focus;
    var moved = f.previewMoved;
    var rA = { x: 24, y: 36, w: 185, h: 146 };
    var rB = { x: 158, y: 24, w: 185, h: 146 };
    var front = moved ? rB : rA;
    var back = moved ? rA : rB;
    var col = f.color === "custom" ? f.customColor : f.color === "desk" ? "#4a7894" : f.color === "system" ? "#4a90e2" : "#8297ff";
    var rad = f.roundness === "auto" ? 10 : Math.min(18, Math.round(f.roundness * 0.7));
    var op = (f.opacity / 100).toFixed(2);
    var pad = f.placement === "outside" ? -f.width - 1 : f.placement === "inside" ? 2 : -Math.floor(f.width / 2);

    var markHtml = "";
    if (f.enabled && f.mark !== "none") {
      var mLeft = front.x + pad, mTop = front.y + pad, mW = front.w - pad * 2, mH = front.h - pad * 2;
      var styleBase = "left:" + mLeft + "px;top:" + mTop + "px;width:" + mW + "px;height:" + mH + "px;border-radius:" + rad + "px;opacity:" + op + ";";
      if (f.mark === "frame") {
        markHtml = '<div class="nx-focus-mark' + (f.previewFlash ? " flash" : "") + '" style="' + styleBase + "border:" + f.width + "px solid " + col + ';"></div>';
      } else if (f.mark === "aura") {
        markHtml = '<div class="nx-focus-mark' + (f.previewFlash ? " flash" : "") + '" style="' + styleBase + "border:" + Math.max(1, f.width - 1) + "px solid " + col + ";box-shadow:0 0 " + (f.width * 4) + "px " + col + ';"></div>';
      } else if (f.mark === "corners") {
        var b = f.width + "px solid " + col;
        markHtml = '<div class="nx-focus-mark' + (f.previewFlash ? " flash" : "") + '" style="' + styleBase + '">' +
          '<i style="position:absolute;top:0;left:0;width:16px;height:16px;border-top:' + b + ";border-left:" + b + ';border-top-left-radius:' + rad + 'px;"></i>' +
          '<i style="position:absolute;top:0;right:0;width:16px;height:16px;border-top:' + b + ";border-right:" + b + ';border-top-right-radius:' + rad + 'px;"></i>' +
          '<i style="position:absolute;bottom:0;left:0;width:16px;height:16px;border-bottom:' + b + ";border-left:" + b + ';border-bottom-left-radius:' + rad + 'px;"></i>' +
          '<i style="position:absolute;bottom:0;right:0;width:16px;height:16px;border-bottom:' + b + ";border-right:" + b + ';border-bottom-right-radius:' + rad + 'px;"></i>' +
          "</div>";
      } else if (f.mark === "tag") {
        markHtml = '<div class="nx-focus-mark' + (f.previewFlash ? " flash" : "") + '" style="' + styleBase + "border:" + f.width + "px solid " + col + ';">' +
          '<span style="position:absolute;top:-11px;left:12px;height:11px;padding:0 7px;border-radius:4px 4px 0 0;background:' + col + ';color:#fff;font-size:8px;font-family:var(--mono);line-height:11px;">Main</span></div>';
      }
    }

    return '<div class="nx-focus-canvas">' +
      '<div class="nx-fwin" style="left:' + back.x + "px;top:" + back.y + "px;width:" + back.w + "px;height:" + back.h + 'px;z-index:1;">' +
        '<div class="nx-fwin-bar"><i></i><i></i><i></i></div>' +
        '<div class="nx-fwin-lines"><span style="width:65%;"></span><span style="width:82%;"></span><span style="width:48%;"></span></div>' +
        (f.enabled && f.dimOthers > 0 ? '<div class="nx-fwin-dim" style="opacity:' + (f.dimOthers / 100).toFixed(2) + ';"></div>' : "") +
      "</div>" +
      '<div class="nx-fwin" style="left:' + front.x + "px;top:" + front.y + "px;width:" + front.w + "px;height:" + front.h + "px;border-radius:" + rad + 'px;z-index:2;">' +
        '<div class="nx-fwin-bar"><i></i><i></i><i></i></div>' +
        '<div class="nx-fwin-lines"><span style="width:74%;"></span><span style="width:90%;"></span><span style="width:58%;"></span><span style="width:40%;"></span></div>' +
      "</div>" +
      '<div style="position:absolute;inset:0;z-index:3;pointer-events:none;">' + markHtml + "</div>" +
      '<button type="button" class="btn sm" style="position:absolute;right:10px;bottom:10px;z-index:4;" data-focus-move="1">' + icon("events") + "Move focus</button>" +
    "</div>";
  }

  function renderFocusPage() {
    var f = state.focus;
    var ch = focusChoice();
    var hasMark = f.mark !== "none";

    return '<div class="nx-scroll"><div class="nx-container">' +
      '<header class="nx-head">' +
        '<div class="nx-head-titles">' +
          '<div class="nx-head-row"><h1>Focus highlight</h1><span class="nx-scope global">All windows</span></div>' +
          '<p class="nx-head-sub">Marks the window you’re typing into across every Workspace.</p>' +
        "</div>" +
        '<div class="nx-head-actions">' +
          '<label style="display:inline-flex;align-items:center;gap:8px;font-size:13px;font-weight:580;cursor:pointer;">' +
            "<span>Highlight the focused window</span>" +
            '<button type="button" class="sw" role="switch" aria-checked="' + (f.enabled ? "true" : "false") + '" aria-label="Highlight the focused window" data-focus-toggle="enabled"></button>' +
          "</label>" +
        "</div>" +
      "</header>" +

      '<div class="nx-grid-focus">' +
        // Left Sticky Column: Live Preview + Presets Gallery
        '<div class="nx-focus-sticky">' +
          '<section class="nx-card">' +
            renderFocusPreview() +
            '<div class="nx-row">' +
              '<div class="nx-row-label"><strong>Showing ' + esc(ch.name) + "</strong><small>" + esc(ch.hint) + "</small></div>" +
              (ch.kind === "custom" && !focusSavingPreset ? '<button type="button" class="btn sm" data-focus-save-open="1">' + icon("plus") + "Save as preset</button>" : "") +
            "</div>" +
            (focusSavingPreset
              ? '<div class="nx-row"><input type="text" id="focus-preset-name" placeholder="Name this preset" style="flex:1;" />' +
                  '<button type="button" class="btn ink sm" data-focus-save-confirm="1">Save</button>' +
                  '<button type="button" class="btn ghost sm" data-focus-save-cancel="1">Cancel</button></div>'
              : "") +
          "</section>" +

          '<section class="nx-card">' +
            '<div class="nx-card-head"><h3>Presets</h3></div>' +
            '<div class="nx-focus-preset-grid" role="radiogroup" aria-label="Focus highlight presets">' +
              FOCUS_PRESETS.map(function (p) {
                var on = ch.kind === "preset" && ch.id === p.id;
                var borderCol = p.look.color === "desk" ? "#4a7894" : "var(--accent)";
                var thumbInner = p.id === "aura"
                  ? '<div style="position:absolute;inset:10px 14px;border-radius:4px;border:2px solid ' + borderCol + ";box-shadow:0 0 11px " + borderCol + ';background:var(--win);"></div>'
                  : p.id === "spotlight"
                    ? '<div style="position:absolute;inset:0;background:rgb(0 0 0 / 32%);"></div><div style="position:absolute;inset:10px 14px;border-radius:4px;border:1px solid ' + borderCol + ';background:var(--win);"></div>'
                  : p.id === "corners"
                    ? '<div style="position:absolute;inset:10px 14px;border-radius:4px;border:2px dashed ' + borderCol + ';background:var(--win);"></div>'
                  : p.id === "tag"
                    ? '<div style="position:absolute;inset:12px 14px 8px;border-radius:4px;border:1.5px solid ' + borderCol + ';background:var(--win);"><i style="position:absolute;top:-5px;left:5px;width:16px;height:5px;border-radius:2px 2px 0 0;background:' + borderCol + ';"></i></div>'
                  : p.id === "flash"
                    ? '<div style="position:absolute;inset:10px 14px;border-radius:4px;border:3px solid ' + borderCol + ";box-shadow:0 0 0 3px var(--accent-soft)" + ';background:var(--win);"></div>'
                    : '<div style="position:absolute;inset:10px 14px;border-radius:4px;border:1.5px solid ' + borderCol + ';background:var(--win);"></div>';
                return '<button type="button" class="nx-fp-card" role="radio" aria-checked="' + (on ? "true" : "false") + '" data-focus-preset="' + p.id + '">' +
                  '<div class="nx-fp-thumb">' + thumbInner + "</div>" +
                  '<div class="nx-row"><strong>' + esc(p.name) + "</strong>" + (p.badge ? '<span class="badge" style="height:16px;font-size:9px;padding:0 5px;">Default</span>' : "") + "</div>" +
                "</button>";
              }).join("") +
              f.presets.map(function (sp) {
                var on = ch.kind === "saved" && ch.name === sp.name;
                return '<button type="button" class="nx-fp-card" role="radio" aria-checked="' + (on ? "true" : "false") + '" data-focus-saved="' + esc(sp.name) + '">' +
                  '<div class="nx-fp-thumb"><div style="position:absolute;inset:10px 14px;border-radius:4px;border:2px solid var(--accent);background:var(--win);"></div></div>' +
                  '<div class="nx-row"><strong>' + esc(sp.name) + '</strong><span class="tag" data-focus-del-saved="' + esc(sp.name) + '" title="Delete preset">×</span></div>' +
                "</button>";
              }).join("") +
            "</div>" +
          "</section>" +
        "</div>" +

        // Right Column: Shape, Colour, Effects, When it shows
        '<div style="display:flex;flex-direction:column;gap:14px;' + (!f.enabled ? "opacity:0.55;" : "") + '">' +
          '<section class="nx-card">' +
            '<div class="nx-card-head"><h3>Shape</h3></div>' +
            '<div class="nx-row"><span style="font-size:12.5px;font-weight:550;">Style</span>' +
              '<div class="seg sm">' +
                [["frame", "Frame"], ["aura", "Aura"], ["corners", "Corners"], ["tag", "Tag"], ["none", "None"]].map(function (m) {
                  var on = f.mark === m[0];
                  return '<button type="button" aria-pressed="' + (on ? "true" : "false") + '" style="' + (on ? "background:var(--seg-on);box-shadow:0 0 0 1px var(--line);" : "") + '" data-focus-prop="mark:' + m[0] + '">' + m[1] + "</button>";
                }).join("") +
              "</div></div>" +
            (hasMark
              ? '<div class="nx-row"><span style="font-size:12.5px;font-weight:550;">Width</span>' +
                  '<div class="nx-range-row"><input type="range" min="1" max="12" value="' + f.width + '" aria-label="Width" style="--p:' + ((f.width - 1) / 11 * 100) + '%;" data-focus-range="width" /><output>' + f.width + " px</output></div></div>" +
                '<div class="nx-row"><span style="font-size:12.5px;font-weight:550;">Roundness</span>' +
                  '<div style="display:flex;align-items:center;gap:10px;flex-wrap:wrap;">' +
                    '<label style="display:inline-flex;align-items:center;gap:6px;font-size:12px;"><button type="button" class="sw" role="switch" aria-checked="' + (f.roundness === "auto" ? "true" : "false") + '" aria-label="Match window corners" data-focus-round-auto="1"></button>Match window</label>' +
                    (f.roundness !== "auto" ? '<div class="nx-range-row" style="min-width:140px;"><input type="range" min="0" max="24" value="' + f.roundness + '" aria-label="Roundness" style="--p:' + (f.roundness / 24 * 100) + '%;" data-focus-range="roundness" /><output>' + f.roundness + " px</output></div>" : "") +
                  "</div></div>" +
                '<div class="nx-row"><span style="font-size:12.5px;font-weight:550;">Placement</span>' +
                  '<div class="seg sm">' +
                    [["outside", "Outside"], ["center", "On the edge"], ["inside", "Inside"]].map(function (p) {
                      var on = f.placement === p[0];
                      return '<button type="button" aria-pressed="' + (on ? "true" : "false") + '" style="' + (on ? "background:var(--seg-on);box-shadow:0 0 0 1px var(--line);" : "") + '" data-focus-prop="placement:' + p[0] + '">' + p[1] + "</button>";
                    }).join("") +
                  "</div></div>"
              : '<p class="ws-muted" style="margin:0;font-size:12.5px;">No mark: only dimming under Effects shows which window has focus.</p>') +
          "</section>" +

          (hasMark
            ? '<section class="nx-card">' +
                '<div class="nx-card-head"><h3>Colour</h3></div>' +
                '<div class="nx-row"><span style="font-size:12.5px;font-weight:550;">Colour</span>' +
                  '<div style="display:flex;align-items:center;gap:8px;">' +
                    '<div class="seg sm">' +
                      [["accent", "Accent"], ["system", "System"], ["desk", "Workspace"], ["custom", "Custom"]].map(function (c) {
                        var on = f.color === c[0];
                        return '<button type="button" aria-pressed="' + (on ? "true" : "false") + '" style="' + (on ? "background:var(--seg-on);box-shadow:0 0 0 1px var(--line);" : "") + '" data-focus-prop="color:' + c[0] + '">' + c[1] + "</button>";
                      }).join("") +
                    "</div>" +
                    (f.color === "custom" ? '<input type="color" value="' + f.customColor + '" aria-label="Custom colour" data-focus-custom-color="1" style="width:30px;height:28px;border:1px solid var(--line-2);border-radius:6px;background:none;padding:2px;" />' : "") +
                  "</div></div>" +
                '<div class="nx-row"><span style="font-size:12.5px;font-weight:550;">Opacity</span>' +
                  '<div class="nx-range-row"><input type="range" min="10" max="100" value="' + f.opacity + '" aria-label="Opacity" style="--p:' + ((f.opacity - 10) / 90 * 100) + '%;" data-focus-range="opacity" /><output>' + f.opacity + "%</output></div></div>" +
                '<div class="nx-row"><span style="font-size:12.5px;font-weight:550;">Blend</span>' +
                  '<div class="nx-range-row"><input type="range" min="0" max="100" value="' + f.blend + '" aria-label="Blend" style="--p:' + f.blend + '%;" data-focus-range="blend" /><output>' + f.blend + "%</output></div></div>" +
              "</section>"
            : "") +

          '<section class="nx-card">' +
            '<div class="nx-card-head"><h3>Effects</h3></div>' +
            '<div class="nx-row">' +
              '<span style="font-size:12.5px;font-weight:550;">Dim other windows</span>' +
              '<div style="display:flex;align-items:center;gap:10px;">' +
                '<button type="button" class="sw" role="switch" aria-checked="' + (f.dimOthers > 0 ? "true" : "false") + '" aria-label="Dim other windows" data-focus-dim-toggle="1"></button>' +
                (f.dimOthers > 0 ? '<div class="nx-range-row" style="min-width:140px;"><input type="range" min="5" max="60" value="' + f.dimOthers + '" aria-label="Dim amount" style="--p:' + ((f.dimOthers - 5) / 55 * 100) + '%;" data-focus-range="dimOthers" /><output>' + f.dimOthers + "%</output></div>" : "") +
              "</div></div>" +
            (hasMark
              ? '<div class="nx-row"><span style="font-size:12.5px;font-weight:550;">Motion</span>' +
                  '<div class="seg sm">' +
                    [["jump", "Jump"], ["glide", "Glide"], ["flash", "Flash"]].map(function (m) {
                      var on = f.motion === m[0];
                      return '<button type="button" aria-pressed="' + (on ? "true" : "false") + '" style="' + (on ? "background:var(--seg-on);box-shadow:0 0 0 1px var(--line);" : "") + '" data-focus-prop="motion:' + m[0] + '">' + m[1] + "</button>";
                    }).join("") +
                  "</div></div>"
              : "") +
          "</section>" +

          '<section class="nx-card">' +
            '<div class="nx-card-head"><h3>When it shows</h3></div>' +
            '<div class="nx-row"><div class="nx-row-label"><strong>Signals</strong><small>Amber while a leader menu is open, dashed while paused</small></div>' +
              '<button type="button" class="sw" role="switch" aria-checked="' + (f.signals ? "true" : "false") + '" aria-label="Signals" data-focus-toggle="signals"></button></div>' +
            '<div class="nx-row"><div class="nx-row-label"><strong>Hide in full screen</strong><small>No mark over a full-screen window</small></div>' +
              '<button type="button" class="sw" role="switch" aria-checked="' + (f.hideInFullScreen ? "true" : "false") + '" aria-label="Hide in full screen" data-focus-toggle="hideInFullScreen"></button></div>' +
            '<div class="nx-row"><div class="nx-row-label"><strong>Hide while moving</strong><small>Hide while dragging or resizing a window</small></div>' +
              '<button type="button" class="sw" role="switch" aria-checked="' + (f.hideWhileMoving ? "true" : "false") + '" aria-label="Hide while moving" data-focus-toggle="hideWhileMoving"></button></div>' +
            '<div class="nx-field"><label for="focus-skip-apps">Skip these apps</label>' +
              '<textarea id="focus-skip-apps" rows="2" placeholder="One per line: bundle ID or app name" data-focus-ignore="1">' + esc(f.ignore.join("\n")) + "</textarea></div>" +
          "</section>" +
        "</div>" +
      "</div>" +
    "</div></div>";
  }

  /* =========================================================================
     VIEW 8: KEYS (Full-width 2-Column Keyboard Manager, NO desktop map)
     ========================================================================= */

  function renderKeyCap(cellKey, label) {
    var chord = state.keys.bindings[cellKey] || "";
    var recording = state.keys.recording === cellKey;
    var refused = chord && state.management.refusedKeys.indexOf(chord) >= 0;
    var clash = state.keys.clash && state.keys.clash.cellKey === cellKey ? state.keys.clash : null;

    var cls = "kc sm" + (recording ? " listening" : "") + (!chord ? " empty" : "") + (refused ? " bad" : "");
    var html = '<span style="display:inline-flex;flex-direction:column;align-items:flex-start;gap:3px;">' +
      '<button type="button" class="' + cls + '" data-key-cell="' + esc(cellKey) + '" aria-label="' + esc(label) + ": " + (recording ? "Listening" : chord || "No key") + '">' +
        (recording ? "Press keys…" : chord ? esc(chord) : "—") +
      "</button>" +
      (refused ? '<small class="ws-warn" style="font-size:11px;">' + icon("warn") + " Another app holds this key</small>" : "") +
      (clash
        ? '<span style="font-size:11px;color:var(--warn);display:flex;align-items:center;gap:6px;flex-wrap:wrap;">' +
            esc(clash.chord) + " already used by " + esc(clash.owner) + ". " +
            '<button type="button" class="btn sm" style="height:22px;font-size:11px;" data-key-clash-take="1">Use it here</button>' +
            '<button type="button" class="btn ghost sm" style="height:22px;font-size:11px;" data-key-clash-cancel="1">Cancel</button>' +
          "</span>"
        : "") +
    "</span>";
    return html;
  }

  function digitsOutOfOrder() {
    return state.workspaces.some(function (w, i) {
      var sw = state.keys.bindings["switch:" + w.name] || "";
      var m = /^⌥(\d)$/.exec(sw);
      return m && Number(m[1]) !== i + 1;
    });
  }

  function renderKeysPage() {
    var hasWsKeys = state.workspaces.some(function (w) {
      return state.keys.bindings["switch:" + w.name] || state.keys.bindings["send:" + w.name];
    }) || state.keys.bindings.previous || state.keys.bindings.next || state.keys.bindings.back;
    var hasStep = !!(state.keys.bindings.previous || state.keys.bindings.next);

    return '<div class="nx-scroll"><div class="nx-container">' +
      '<header class="nx-head">' +
        '<div class="nx-head-titles">' +
          '<div class="nx-head-row"><h1>Keys</h1><span class="nx-scope global">Global shortcuts</span></div>' +
          '<p class="nx-head-sub">Click a keycap, then press the keys you want. Esc cancels; Backspace clears.</p>' +
        "</div>" +
        '<div class="nx-head-actions">' +
          '<button type="button" class="btn sm" data-open-dialog="keys-suggest" data-dialog-param="all">Use suggested keys…</button>' +
          (digitsOutOfOrder() ? '<button type="button" class="btn sm" data-keys-renumber="1">Match digit keys to order</button>' : "") +
          '<button type="button" class="btn ghost sm" ' + (!hasWsKeys ? "disabled" : 'data-open-dialog="clear-keys-confirm"') + ">Clear Workspace keys</button>" +
        "</div>" +
      "</header>" +

      (state.management.shortcutError
        ? '<div class="nx-problem-row warn"><span class="nx-problem-left">' + icon("warn") +
            "<span>" + esc(state.management.shortcutError) + " Rebind the highlighted keys below to resolve.</span></span></div>"
        : "") +

      '<div class="nx-keys-grid">' +
        // Left Column: Workspace Switch/Send + Step through Workspaces
        '<div style="display:flex;flex-direction:column;gap:14px;">' +
          '<section class="nx-card">' +
            '<div class="nx-card-head"><h3>Workspaces</h3><span class="ws-muted" style="font-size:12px;">' + state.workspaces.length + " Workspaces</span></div>" +
            (state.workspaces.length
              ? '<table class="nx-table">' +
                  '<thead><tr><th>Workspace</th><th>Switch to it</th><th>Send window &amp; follow</th></tr></thead>' +
                  "<tbody>" + state.workspaces.map(function (w, i) {
                    return "<tr>" +
                      '<td><span style="display:inline-flex;align-items:center;gap:8px;"><span class="ws-plate" style="width:20px;height:20px;border-radius:5px;font-size:11px;display:inline-grid;place-items:center;color:var(--on-plate);' + plateCss(w.color, i) + '">' + (i + 1) + "</span><strong>" + esc(w.name) + "</strong></span></td>" +
                      "<td>" + renderKeyCap("switch:" + w.name, "Switch to " + w.name) + "</td>" +
                      "<td>" + renderKeyCap("send:" + w.name, "Send window to " + w.name) + "</td>" +
                    "</tr>";
                  }).join("") + "</tbody></table>"
              : '<p class="ws-muted" style="margin:0;">Add a Workspace to give it keys.</p>') +
          "</section>" +

          '<section class="nx-card">' +
            '<div class="nx-card-head"><h3>Step through Workspaces</h3><span class="ws-muted" style="font-size:12px;">In list order, on focused display</span></div>' +
            '<div class="nx-row"><span>Previous</span>' + renderKeyCap("previous", "Previous Workspace") + "</div>" +
            '<div class="nx-row"><span>Next</span>' + renderKeyCap("next", "Next Workspace") + "</div>" +
            '<div class="nx-row"><div class="nx-row-label"><span>Back</span><small>Last Workspace you were on</small></div>' + renderKeyCap("back", "Back to last Workspace") + "</div>" +
            '<div class="nx-row" style="padding-top:8px;border-top:1px solid var(--line);">' +
              '<div class="nx-row-label"><strong>At the ends</strong><small>' + (hasStep ? "Leader Cuts keep their own setting." : "Set a Previous or Next key first.") + "</small></div>" +
              '<div class="seg sm">' +
                [["stop", "Stop"], ["wrap", "Wrap around"]].map(function (opt) {
                  var on = state.keys.wrapAtEnds === opt[0];
                  return '<button type="button" ' + (!hasStep ? "disabled " : "") + 'aria-pressed="' + (on ? "true" : "false") + '" style="' + (on ? "background:var(--seg-on);box-shadow:0 0 0 1px var(--line);" : "") + '" data-keys-wrap="' + opt[0] + '">' + opt[1] + "</button>";
                }).join("") +
              "</div></div>" +
          "</section>" +
        "</div>" +

        // Right Column: Directional Grid + All 15 Window/Bar/Display Keys
        '<section class="nx-card">' +
          '<div class="nx-card-head">' +
            "<h3>Windows, bar &amp; display</h3>" +
            '<button type="button" class="btn sm" data-open-dialog="keys-suggest" data-dialog-param="window">Use suggested window keys…</button>' +
          "</div>" +
          '<table class="nx-table nx-dir-table">' +
            '<thead><tr><th>Action</th><th>Left</th><th>Down</th><th>Up</th><th>Right</th></tr></thead>' +
            "<tbody>" + DIRECTION_VERBS.map(function (v) {
              return "<tr>" +
                '<td><strong>' + v.name + '</strong><br/><small class="ws-muted" style="font-size:11px;">' + v.hint + "</small></td>" +
                DIRECTIONS.map(function (dir) {
                  return "<td>" + renderKeyCap("win:" + v.verb + " " + dir, v.name + " " + dir) + "</td>";
                }).join("") +
              "</tr>";
            }).join("") + "</tbody></table>" +
          '<div class="nx-single-keys-grid" style="padding-top:6px;">' +
            SINGLE_WINDOW_KEYS.map(function (cmd) {
              return '<div class="nx-single-key-row">' +
                '<div class="nx-single-key-label"><strong>' + esc(cmd.name) + "</strong>" + (cmd.hint ? "<small>" + esc(cmd.hint) + "</small>" : "") + "</div>" +
                renderKeyCap("win:" + cmd.id, cmd.name) +
              "</div>";
            }).join("") +
          "</div>" +
        "</section>" +
      "</div>" +
    "</div></div>";
  }

  /* =========================================================================
     VIEW 9: APP RULES (Full-width page, NO desktop map)
     ========================================================================= */

  function appTileHtml(name) {
    var initials = String(name || "?").trim().split(/\s+/).map(function (w) { return w[0]; }).join("").slice(0, 2).toUpperCase();
    var tint = "t" + ((name.charCodeAt(0) % 6) + 1);
    return '<span class="tile ' + tint + '" style="width:30px;height:30px;font-size:11.5px;">' + esc(initials) + "</span>";
  }

  function renderRulesPage() {
    var r = state.rules;
    var q = r.query.trim().toLowerCase();
    var filtered = r.items.filter(function (item) {
      if (r.filter !== "all" && item.kind !== r.filter) return false;
      if (!q) return true;
      return item.label.toLowerCase().indexOf(q) >= 0 || item.ids.join(" ").toLowerCase().indexOf(q) >= 0;
    });
    var floatCount = r.items.filter(function (i) { return i.kind === "float"; }).length;
    var exclCount = r.items.filter(function (i) { return i.kind === "exclude"; }).length;

    return '<div class="nx-scroll"><div class="nx-container">' +
      '<header class="nx-head">' +
        '<div class="nx-head-titles">' +
          '<div class="nx-head-row"><h1>App rules</h1><span class="nx-scope global">This Mac</span></div>' +
          '<p class="nx-head-sub">Keep an app floating on its Workspace or excluded from window management.</p>' +
        "</div>" +
        '<div class="nx-head-actions">' +
          '<button type="button" class="btn ink sm" data-open-dialog="add-rule">' + icon("plus") + "Add rule</button>" +
        "</div>" +
      "</header>" +

      // Overlay App Card
      '<section class="nx-card">' +
        '<div class="nx-row">' +
          '<div style="display:flex;align-items:center;gap:12px;">' +
            (r.overlay ? appTileHtml(r.overlay) : '<span style="width:30px;height:30px;border-radius:6px;border:1px dashed var(--line-2);display:inline-block;"></span>') +
            '<div class="nx-row-label">' +
              "<strong>" + (r.overlay ? esc(r.overlay) + " follows focus" : "No overlay app") + "</strong>" +
              "<small>" + (r.overlay ? "Shows over whichever Workspace you’re in, on any display, and never takes focus." : "An overlay app shows over whichever Workspace you’re in and never takes focus, such as a dictation app.") + "</small>" +
            "</div>" +
          "</div>" +
          '<div class="ws-actions">' +
            '<button type="button" class="btn sm" data-overlay-toggle="1">' + (r.overlay ? "Change app" : "Choose app") + "</button>" +
            (r.overlay ? '<button type="button" class="btn ghost sm" data-overlay-clear="1">Turn off</button>' : "") +
          "</div>" +
        "</div>" +
        (overlayPicking
          ? '<div class="nx-row" style="padding-top:10px;border-top:1px solid var(--line);">' +
              '<select id="overlay-app-select" style="flex:1;min-width:180px;">' +
                INSTALLED_APPS.map(function (a) { return '<option value="' + esc(a.name) + '"' + (r.overlay === a.name ? " selected" : "") + ">" + esc(a.name) + " (" + esc(a.bundleId) + ")</option>"; }).join("") +
              "</select>" +
              '<button type="button" class="btn ink sm" data-overlay-save="1">Use this app</button>' +
              '<button type="button" class="btn ghost sm" data-overlay-toggle="1">Cancel</button>' +
            "</div>"
          : "") +
      "</section>" +

      // Filter + List
      (r.items.length > 0
        ? '<div class="nx-rules-toolbar">' +
            '<div class="nx-search-wrap">' + icon("search") + '<input type="search" id="rules-search" placeholder="Filter rules…" value="' + esc(r.query) + '" aria-label="Filter rules" /></div>' +
            '<div class="seg sm">' +
              [["all", "All " + r.items.length], ["float", "Floats " + floatCount], ["exclude", "Excluded " + exclCount]].map(function (f) {
                var on = r.filter === f[0];
                return '<button type="button" aria-pressed="' + (on ? "true" : "false") + '" style="' + (on ? "background:var(--seg-on);box-shadow:0 0 0 1px var(--line);" : "") + '" data-rule-filter="' + f[0] + '">' + f[1] + "</button>";
              }).join("") +
            "</div>" +
          "</div>"
        : "") +

      (r.items.length === 0
        ? '<section class="nx-card"><div class="nx-row"><div class="nx-row-label"><strong>No app rules yet</strong><small>Every app uses its Workspace’s layout.</small></div>' +
            '<button type="button" class="btn ink sm" data-open-dialog="add-rule">' + icon("plus") + "Add rule</button></div></section>"
        : filtered.length === 0
          ? '<section class="nx-card"><div class="nx-row"><span>No rules match "' + esc(r.query) + '".</span><button type="button" class="btn sm" data-rule-clear-filter="1">Clear filter</button></div></section>'
          : '<ul class="nx-rule-list">' + filtered.map(function (item) {
              var open = r.openId === item.key;
              return '<li class="nx-rule-item">' +
                '<div class="nx-rule-line">' +
                  appTileHtml(item.label) +
                  '<div class="nx-row-label" style="flex:1;"><strong>' + esc(item.label) + '</strong><small class="mono">' + esc(item.ids.join(" · ")) + "</small></div>" +
                  '<button type="button" class="btn sm" aria-expanded="' + (open ? "true" : "false") + '" data-rule-expand="' + item.key + '">' +
                    icon(item.kind === "float" ? "float" : "rules") +
                    (item.kind === "float" ? "Floats" : "Excluded") +
                  "</button>" +
                "</div>" +
                (open
                  ? '<div class="nx-rule-editor">' +
                      '<div style="display:flex;flex-direction:column;gap:8px;">' +
                        '<strong style="font-size:12px;color:var(--ink-2);">Rule for ' + esc(item.label) + "</strong>" +
                        [["layout", "Use Workspace layout", "Removes the rule"], ["float", "Float on its Workspace", "Stays where you put it; hides with its Workspace"], ["exclude", "Exclude from management", "Skips automatic placement"]].map(function (opt) {
                          var checked = item.kind === opt[0];
                          return '<label style="display:flex;align-items:flex-start;gap:8px;padding:7px 9px;border:1px solid ' + (checked ? "var(--accent)" : "var(--line)") + ';border-radius:8px;background:var(--surface);cursor:pointer;">' +
                            '<input type="radio" name="rule-' + item.key + '" value="' + opt[0] + '"' + (checked ? " checked" : "") + ' data-rule-change="' + item.key + ":" + opt[0] + '" />' +
                            '<span class="nx-row-label"><strong>' + opt[1] + "</strong><small>" + opt[2] + "</small></span></label>";
                        }).join("") +
                      "</div>" +
                      '<div style="display:flex;flex-direction:column;gap:8px;">' +
                        '<strong style="font-size:12px;color:var(--ink-2);">Bundle IDs covered</strong>' +
                        '<div style="display:flex;flex-direction:column;gap:4px;">' +
                          item.ids.map(function (bid) { return '<code class="path" style="padding:4px 8px;">' + esc(bid) + "</code>"; }).join("") +
                        "</div>" +
                        '<div class="nx-row">' +
                          '<input type="text" class="mono" id="add-bid-' + item.key + '" placeholder="com.example.helper" style="flex:1;" />' +
                          '<button type="button" class="btn sm" data-rule-add-bid="' + item.key + '">Add ID</button>' +
                        "</div>" +
                      "</div>" +
                    "</div>"
                  : "") +
              "</li>";
            }).join("") + "</ul>") +

      // Concise 3-column rule reference strip
      '<div class="nx-grid-3" style="margin-top:4px;">' +
        '<div class="nx-card" style="padding:11px 13px;"><strong style="font-size:12.5px;">' + icon("layout") + ' Use Workspace layout</strong><small class="ws-muted">Tiles, Accordion or Zones, like any app.</small></div>' +
        '<div class="nx-card" style="padding:11px 13px;"><strong style="font-size:12.5px;">' + icon("float") + ' Float on its Workspace</strong><small class="ws-muted">Stays where you put it; hides and returns with its Workspace.</small></div>' +
        '<div class="nx-card" style="padding:11px 13px;"><strong style="font-size:12.5px;">' + icon("rules") + ' Exclude from management</strong><small class="ws-muted">Skips automatic placement; you can still send its windows.</small></div>' +
      "</div>" +
    "</div></div>";
  }

  /* =========================================================================
     VIEW 10: EVENTS (Full-width 2-Column page, NO desktop map)
     ========================================================================= */

  function renderEventsPage() {
    var evs = [
      { key: "workspaceChanged", title: "When the focused Workspace changes", ph: "sketchybar --trigger nimble_workspace_change" },
      { key: "focusChanged", title: "When another window takes focus", ph: "sketchybar --trigger nimble_front_app_change" },
    ];

    return '<div class="nx-scroll"><div class="nx-container">' +
      '<header class="nx-head">' +
        '<div class="nx-head-titles">' +
          '<div class="nx-head-row"><h1>Events</h1><span class="nx-scope global">All Workspaces</span></div>' +
          '<p class="nx-head-sub">Run a shell command when focus or the active Workspace changes. Commands run with <code>sh -c</code> with a 60-second limit.</p>' +
        "</div>" +
      "</header>" +

      '<div class="nx-grid-2">' +
        evs.map(function (item) {
          var h = state.events[item.key];
          var res = h.lastResult;
          var badge = !res
            ? '<span class="ws-muted" style="font-size:12px;">Not run yet</span>'
            : res.ok
              ? '<span class="tag ok">' + icon("check") + esc(res.text) + " · exit " + res.code + "</span>"
              : '<span class="tag warn" style="background:var(--bad-soft);color:var(--bad);">' + icon("warn") + "Failed · exit " + res.code + "</span>";
          return '<section class="nx-card">' +
            '<div class="nx-card-head"><h3>' + esc(item.title) + "</h3>" + badge + "</div>" +
            '<div class="nx-field"><label for="ev-' + item.key + '">Command</label>' +
              '<textarea id="ev-' + item.key + '" rows="3" spellcheck="false" placeholder="' + esc(item.ph) + '" data-event-cmd="' + item.key + '">' + esc(h.command) + "</textarea>" +
            "</div>" +
            '<div class="nx-chips-row">' +
              HOOK_VARS.map(function (v) {
                return '<button type="button" class="nx-var-chip" data-event-var="' + item.key + ":" + v + '">' + v + "</button>";
              }).join("") +
            "</div>" +
            (res && !res.ok && res.message
              ? '<div class="notice bad">' + icon("warn") + '<pre class="nx-hook-err">' + esc(res.message) + "</pre></div>"
              : "") +
            '<div class="ws-actions">' +
              '<button type="button" class="btn ghost sm" ' + (!h.command.trim() ? "disabled" : 'data-event-clear="' + item.key + '"') + ">Clear</button>" +
              '<button type="button" class="btn sm" ' + (!h.command.trim() ? "disabled" : 'data-event-run="' + item.key + '"') + ">Run now</button>" +
            "</div>" +
          "</section>";
        }).join("") +
      "</div>" +

      '<section class="nx-card">' +
        '<div class="nx-card-head"><h3>Per-Workspace actions</h3><span class="ws-muted" style="font-size:12px;">Run when switching to or leaving a specific Workspace</span></div>' +
        (state.workspaces.length
          ? '<div style="display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:8px;">' +
              state.workspaces.map(function (w, i) {
                var cnt = w.enter.length + w.leave.length;
                var hasFail = w.enter.concat(w.leave).some(function (a) { return !!a.failed; });
                return '<button type="button" class="nx-row" style="padding:8px 11px;border:1px solid var(--line);border-radius:8px;background:var(--bg);text-align:left;" data-nav="#workspace/' + slugOf(w.name) + '">' +
                  '<span style="display:inline-flex;align-items:center;gap:8px;"><span class="ws-plate" style="width:20px;height:20px;border-radius:5px;font-size:11px;display:inline-grid;place-items:center;color:var(--on-plate);' + plateCss(w.color, i) + '">' + (i + 1) + "</span><strong>" + esc(w.name) + "</strong></span>" +
                  '<span class="' + (hasFail ? "ws-warn" : "ws-muted") + '" style="font-size:12px;">' + (hasFail ? "Failed" : cnt ? cnt + (cnt === 1 ? " action" : " actions") : "No actions") + "</span>" +
                "</button>";
              }).join("") +
            "</div>"
          : '<p class="ws-muted" style="margin:0;">No Workspaces yet.</p>') +
      "</section>" +
    "</div></div>";
  }

  /* =========================================================================
     DIALOGS (Wide Studio Dialogs + Focused Transactional Dialogs)
     ========================================================================= */

  function ensureDialogState() {
    if (route.dialog === "new-workspace" && !newWsForm) {
      var free = freeDigits();
      var dispParam = route.dialogParam && typeof route.dialogParam === "object" ? route.dialogParam.display : "";
      newWsForm = { name: "", color: null, display: dispParam || "", digit: free[0] || null, position: state.workspaces.length, step: null };
    } else if (route.dialog === "add-rule" && !addRuleStep) {
      addRuleStep = { picked: null, choice: "float", query: "", manual: false, manualText: "" };
    } else if (route.dialog === "zones" && !activeZoneDraft) {
      var param = route.dialogParam || "global";
      var presetId = state.tiling.zonePreset || "halves";
      if (typeof param === "string" && param.indexOf("display:") === 0) {
        var d = findDisplay(param.slice(8));
        if (d && d.ownZonePreset) presetId = d.ownZonePreset;
      }
      var base = findZonePreset(presetId);
      activeZoneDraft = {
        scope: param,
        presetId: base.id,
        zones: deepClone(base.zones),
        cols: base.cols,
        rows: base.rows,
        selected: 0,
        spacing: state.tiling.innerH,
      };
    }
  }

  function renderDialog() {
    var root = document.getElementById("dialog-root");
    if (!route.dialog) { root.innerHTML = ""; return; }
    ensureDialogState();

    var html = "";
    if (route.dialog === "bar-look") html = renderBarLookDialog();
    else if (route.dialog === "bar-readings") html = renderBarReadingsDialog();
    else if (route.dialog === "zones") html = renderZonesDialog();
    else if (route.dialog === "new-workspace") html = renderNewWorkspaceDialog();
    else if (route.dialog === "rename-workspace") html = renderRenameWorkspaceDialog();
    else if (route.dialog === "remove-workspace") html = renderRemoveWorkspaceDialog();
    else if (route.dialog === "keys-suggest") html = renderKeysSuggestDialog();
    else if (route.dialog === "add-rule") html = renderAddRuleDialog();
    else if (route.dialog === "ai-add") html = renderAiAddDialog();
    else if (route.dialog === "ai-account") html = renderAiAccountDialog();
    else if (route.dialog === "restore-confirm") html = renderConfirmDialog("Restore positions?", "Nimble puts each window back where it was before it first tiled it, then turns management off.", "Restore and turn off", "confirm-restore", false);
    else if (route.dialog === "clear-keys-confirm") html = renderConfirmDialog("Clear Workspace keys?", "Remove all Workspace switch, send and stepping keys? Window keys stay.", "Clear Workspace keys", "confirm-clear-keys", true);
    else if (route.dialog === "forget-display") {
      var away = state.disconnected.find(function (d) { return d.id === route.dialogParam; });
      if (away) html = renderConfirmDialog("Forget " + away.name + "?", "Nimble forgets saved layout, spacing, zones and bar settings for " + away.name + ". Waiting Workspaces move to the main display.", "Forget", "confirm-forget:" + away.id, true);
    }

    root.innerHTML = html;
  }

  function renderBarLookDialog() {
    var b = state.bar;
    var preset = getActiveBarPreset();
    var ro = preset.readOnly;
    var sec = BAR_PRESET_SECTIONS.find(function (s) { return s.id === barLookTab; }) || BAR_PRESET_SECTIONS[0];

    var fieldsHtml = sec.fields.map(function (f) {
      if (f.kind === "slider") {
        var val = preset.values[f.key];
        var pct = ((val - f.min) / (f.max - f.min)) * 100;
        return '<div class="nx-field-card">' +
          '<div class="nx-field-card-label"><b>' + esc(f.label) + "</b></div>" +
          '<div class="nx-range-row">' +
            '<input type="range" min="' + f.min + '" max="' + f.max + '" step="' + f.step + '" value="' + val + '" style="--p:' + pct + '%;" ' + (ro ? "disabled " : "") + 'data-bar-field="' + f.key + '" aria-label="' + esc(f.label) + '" />' +
            "<output>" + esc(formatVal(val, f.step, f.unit)) + "</output>" +
          "</div></div>";
      }
      if (f.kind === "choice") {
        return '<div class="nx-field-card wide">' +
          '<div class="nx-field-card-label"><b>' + esc(f.label) + "</b></div>" +
          '<div class="seg sm">' +
            f.options.map(function (opt) {
              var on = preset.values[f.key] === opt[0];
              return '<button type="button" ' + (ro ? "disabled " : "") + 'aria-pressed="' + (on ? "true" : "false") + '" style="' + (on ? "background:var(--seg-on);box-shadow:0 0 0 1px var(--line);" : "") + '" data-bar-choice="' + f.key + ":" + opt[0] + '">' + esc(opt[1]) + "</button>";
            }).join("") +
          "</div></div>";
      }
      return '<div class="nx-field-card wide">' +
        '<div class="nx-field-card-label"><b>' + esc(f.label) + "</b><small>" + esc(f.description) + "</small></div>" +
        '<button type="button" class="sw" role="switch" aria-checked="' + (preset.values[f.key] ? "true" : "false") + '" ' + (ro ? "disabled " : "") + 'aria-label="' + esc(f.label) + '" data-bar-switch="' + f.key + '"></button>' +
      "</div>";
    }).join("");

    return (
      '<div class="dlg-layer" data-dialog-layer="1">' +
        '<div class="dlg-scrim" data-close-dialog="1"></div>' +
        '<div class="dlg nx-studio" role="dialog" aria-modal="true" aria-label="Edit Workspace bar look" tabindex="-1">' +
          '<header class="dlg-head">' +
            '<div><p class="eyebrow">Workspace bar</p><h2>Edit look</h2></div>' +
            '<div class="ws-actions" style="margin-left:auto;margin-right:8px;">' +
              (barPresetRenaming
                ? '<input type="text" id="bar-preset-rename-input" value="' + esc(preset.name) + '" style="width:150px;height:28px;font-size:12.5px;" />' +
                  '<button type="button" class="btn ink sm" data-bar-preset-rename-save="1">Save</button>' +
                  '<button type="button" class="btn ghost sm" data-bar-preset-rename-cancel="1">Cancel</button>'
                : '<select aria-label="Preset" style="width:auto;height:28px;font-size:12.5px;" data-bar-preset-select="1">' +
                    b.presets.map(function (p) {
                      return '<option value="' + esc(p.name) + '"' + (p.name === b.activePreset ? " selected" : "") + ">" + esc(p.name) + (p.readOnly ? " (Read-only)" : "") + "</option>";
                    }).join("") +
                  "</select>" +
                  '<button type="button" class="btn sm" data-bar-preset-dup="1">Duplicate</button>' +
                  '<button type="button" class="btn sm" ' + (ro ? "disabled" : 'data-bar-preset-rename="1"') + ">Rename</button>" +
                  '<button type="button" class="btn sm" ' + (ro ? "disabled" : 'data-bar-preset-del="1"') + ">Delete</button>") +
            "</div>" +
            '<button type="button" class="icon-btn" aria-label="Close" data-close-dialog="1">' + icon("x") + "</button>" +
          "</header>" +
          '<div class="nx-studio-preview-bar">' +
            renderLiveBarPreview(primaryDisplay(), preset.values, true) +
            (ro ? '<p class="ws-muted" style="margin:8px 0 0;font-size:12px;">Default is read-only. <button type="button" class="ws-link" data-bar-preset-dup="1">Duplicate it</button> to unlock all 46 controls.</p>' : "") +
          "</div>" +
          '<div class="nx-studio-split">' +
            '<nav class="nx-studio-tabs" role="tablist" aria-label="Look categories">' +
              BAR_PRESET_SECTIONS.map(function (s) {
                var on = s.id === sec.id;
                return '<button type="button" class="nx-studio-tab" role="tab" aria-selected="' + (on ? "true" : "false") + '" data-bar-look-tab="' + s.id + '">' +
                  "<span>" + esc(s.title) + "</span><small>" + s.fields.length + "</small></button>";
              }).join("") +
            "</nav>" +
            '<div class="nx-studio-fields">' +
              '<div class="nx-card-head"><h3>' + esc(sec.title) + '</h3><span class="ws-muted" style="font-size:12px;">Changes save live on every bar</span></div>' +
              '<div class="nx-fields-grid">' + fieldsHtml + "</div>" +
            "</div>" +
          "</div>" +
          '<footer class="dlg-foot">' +
            '<span class="why">Preset: <strong>' + esc(preset.name) + "</strong> · 46 look properties organised in 6 groups</span>" +
            '<button type="button" class="btn ink" data-close-dialog="1">Done</button>' +
          "</footer>" +
        "</div>" +
      "</div>"
    );
  }

  function renderBarReadingsDialog() {
    var d = findDisplay(route.dialogParam) || primaryDisplay();
    var preset = getActiveBarPreset();
    return (
      '<div class="dlg-layer" data-dialog-layer="1">' +
        '<div class="dlg-scrim" data-close-dialog="1"></div>' +
        '<div class="dlg nx-medium" role="dialog" aria-modal="true" aria-label="Readings on ' + esc(d.name) + '" tabindex="-1">' +
          '<header class="dlg-head">' +
            '<div><p class="eyebrow">Workspace bar · One display</p><h2>Readings on ' + esc(d.name) + "</h2></div>" +
            '<button type="button" class="icon-btn" aria-label="Close" data-close-dialog="1">' + icon("x") + "</button>" +
          "</header>" +
          '<div class="nx-studio-preview-bar">' +
            renderLiveBarPreview(d, preset.values, false) +
          "</div>" +
          '<div class="dlg-body">' +
            '<div class="nx-row">' +
              '<div class="nx-row-label"><strong>Bar layout</strong><small>' + (d.notched ? "Capsules by default, with Workspaces beside the camera." : "Capsules by default, with Workspaces in a notch tab.") + "</small></div>" +
              '<select style="width:auto;min-width:138px;" aria-label="Bar layout" data-disp-bar-layout="' + d.id + '">' +
                BAR_LAYOUTS.map(function (bl) {
                  return '<option value="' + bl.value + '"' + (d.barLayout === bl.value ? " selected" : "") + ">" + bl.label + "</option>";
                }).join("") +
              "</select>" +
            "</div>" +
            '<div style="display:flex;flex-direction:column;gap:6px;">' +
              d.widgets.map(function (w, idx) {
                var def = WIDGET_DEFS.find(function (x) { return x.id === w.id; }) || { label: w.id, group: "right" };
                return '<div class="nx-row" style="padding:8px 12px;border:1px solid var(--line);border-radius:9px;background:var(--surface);">' +
                  '<div class="nx-row-label"><strong>' + esc(def.label) + "</strong><small>" + esc(def.group) + " group</small></div>" +
                  '<div class="ws-actions">' +
                    '<button type="button" class="btn sm" ' + (idx === 0 ? "disabled" : 'data-widget-move="' + d.id + ":" + idx + ':-1"') + ">Up</button>" +
                    '<button type="button" class="btn sm" ' + (idx === d.widgets.length - 1 ? "disabled" : 'data-widget-move="' + d.id + ":" + idx + ':1"') + ">Down</button>" +
                    '<button type="button" class="sw" role="switch" aria-checked="' + (w.enabled ? "true" : "false") + '" aria-label="Show ' + esc(def.label) + '" data-widget-toggle="' + d.id + ":" + w.id + '"></button>' +
                  "</div></div>";
              }).join("") +
            "</div>" +
          "</div>" +
          '<footer class="dlg-foot">' +
            '<span class="why">Changes save as you go for ' + esc(d.name) + "</span>" +
            '<button type="button" class="btn ink" data-close-dialog="1">Done</button>' +
          "</footer>" +
        "</div>" +
      "</div>"
    );
  }

  function renderZonesDialog() {
    var z = activeZoneDraft;
    var scopeLabel = z.scope === "global" ? "Global default"
      : z.scope.indexOf("display:") === 0 ? (findDisplay(z.scope.slice(8)) || { name: "Display" }).name
      : z.scope.indexOf("workspace:") === 0 ? "Workspace " + z.scope.slice(10)
      : "Global default";

    return (
      '<div class="dlg-layer" data-dialog-layer="1">' +
        '<div class="dlg-scrim" data-close-dialog="1"></div>' +
        '<div class="dlg nx-studio" role="dialog" aria-modal="true" aria-label="Zone editor" tabindex="-1">' +
          '<header class="dlg-head">' +
            '<div><p class="eyebrow">Zone editor · Draft</p><h2>Zones for ' + esc(scopeLabel) + "</h2></div>" +
            '<button type="button" class="icon-btn" aria-label="Close" data-close-dialog="1">' + icon("x") + "</button>" +
          "</header>" +
          '<div class="nx-zone-studio">' +
            '<aside class="nx-zone-sidebar">' +
              '<div class="nx-field"><span style="font-size:11px;text-transform:uppercase;font-family:var(--mono);color:var(--ink-3);">Presets</span>' +
                ZONE_PRESETS.concat(state.tiling.customZoneLayouts).map(function (p) {
                  var on = z.presetId === p.id;
                  return '<button type="button" class="nx-inherit-option" style="margin-top:4px;" aria-checked="' + (on ? "true" : "false") + '" data-zone-preset="' + p.id + '">' +
                    "<span>" + esc(p.name) + "</span><small class=\"ws-muted\">" + p.zones.length + "</small></button>";
                }).join("") +
              "</div>" +
              '<div class="nx-field"><span style="font-size:11px;text-transform:uppercase;font-family:var(--mono);color:var(--ink-3);">Selected zone</span>' +
                '<div style="display:flex;flex-direction:column;gap:6px;margin-top:4px;">' +
                  '<button type="button" class="btn sm" data-zone-split="1">Split zone</button>' +
                  '<button type="button" class="btn sm" ' + (z.zones.length <= 1 ? "disabled" : 'data-zone-del="1"') + ">Remove zone</button>" +
                "</div>" +
              "</div>" +
              '<div class="nx-field"><label for="zone-gap-draft">Zone spacing (pt)</label>' +
                '<input id="zone-gap-draft" type="number" min="0" max="60" value="' + z.spacing + '" data-zone-gap="1" />' +
              "</div>" +
            "</aside>" +
            '<div class="nx-zone-canvas-area">' +
              '<div class="nx-zone-screen" style="grid-template-columns:' + z.cols + ";grid-template-rows:" + z.rows + ";gap:" + Math.max(4, z.spacing) + 'px;">' +
                z.zones.map(function (cell, i) {
                  return '<button type="button" class="nx-zone-cell' + (z.selected === i ? " selected" : "") + '" style="grid-column:' + cell.col + ";grid-row:" + cell.row + ';" data-zone-select="' + i + '">' +
                    '<span class="nx-zone-num">' + (i + 1) + "</span>" +
                    '<small class="mono ws-muted">' + esc(cell.pct || "") + "</small>" +
                  "</button>";
                }).join("") +
              "</div>" +
              '<p class="ws-muted" style="text-align:center;margin:0;font-size:12px;">Click a zone to select, split or remove. Nothing changes until you click Apply.</p>' +
            "</div>" +
          "</div>" +
          '<footer class="dlg-foot">' +
            '<span class="why">Draft · ' + z.zones.length + (z.zones.length === 1 ? " zone" : " zones") + "</span>" +
            '<button type="button" class="btn ghost" data-close-dialog="1">Cancel</button>' +
            '<button type="button" class="btn ink" data-zone-apply="1">Apply</button>' +
          "</footer>" +
        "</div>" +
      "</div>"
    );
  }

  function renderNewWorkspaceDialog() {
    var f = newWsForm;
    var names = state.workspaces.map(function (w) { return w.name; });
    var trimmed = f.name.trim();
    var dup = names.find(function (n) { return n.toLowerCase() === trimmed.toLowerCase(); });
    var free = freeDigits();
    var suggestions = ["Code", "Web", "Chat", "Mail", "Design", "Docs"].filter(function (s) {
      return !names.some(function (n) { return n.toLowerCase() === s.toLowerCase(); });
    }).slice(0, 4);

    var showName = f.step === null || f.step === 0;
    var showDisp = f.step === null || f.step === 1;
    var showKeys = f.step === null || f.step === 2;
    var isStepping = f.step !== null && f.step < 2;

    return (
      '<div class="dlg-layer" data-dialog-layer="1">' +
        '<div class="dlg-scrim" data-close-dialog="1"></div>' +
        '<div class="dlg nx-compact" role="dialog" aria-modal="true" aria-label="New Workspace" tabindex="-1">' +
          '<header class="dlg-head">' +
            '<div><h2>New Workspace</h2>' + (f.step !== null ? '<p class="ws-muted" style="margin:2px 0 0;font-size:12px;">Step ' + (f.step + 1) + " of 3</p>" : "") + "</div>" +
            '<button type="button" class="icon-btn" aria-label="Close" data-close-dialog="1">' + icon("x") + "</button>" +
          "</header>" +
          '<div class="dlg-body">' +
            (showName
              ? '<div class="nx-field"><label for="new-ws-name">Name</label>' +
                  '<input id="new-ws-name" type="text" value="' + esc(f.name) + '" placeholder="e.g. Code" data-autofocus="1" />' +
                  (dup ? '<small class="ws-warn">' + esc(dup) + " already uses that name.</small>" : "") +
                "</div>" +
                (!trimmed && suggestions.length
                  ? '<div style="display:flex;gap:6px;flex-wrap:wrap;margin-top:-8px;">' +
                      suggestions.map(function (s) { return '<button type="button" class="btn ghost sm" data-newws-suggest="' + s + '">' + s + "</button>"; }).join("") +
                    "</div>"
                  : "") +
                '<div class="nx-field"><span>Colour</span><div class="nx-colour-row">' +
                  '<button type="button" class="nx-swatch auto" aria-pressed="' + (f.color === null ? "true" : "false") + '" data-newws-color="">A</button>' +
                  PLATES.map(function (pl) { return '<button type="button" class="nx-swatch" style="background:' + pl[1] + ';" aria-pressed="' + (f.color === pl[1] ? "true" : "false") + '" data-newws-color="' + pl[1] + '"></button>'; }).join("") +
                "</div></div>"
              : "") +
            (showDisp
              ? '<div class="nx-field"><label for="new-ws-disp">Display</label>' +
                  '<select id="new-ws-disp" data-newws-disp="1">' +
                    '<option value=""' + (!f.display ? " selected" : "") + ">Main display</option>" +
                    state.displays.map(function (d) { return '<option value="' + d.id + '"' + (f.display === d.id ? " selected" : "") + ">" + esc(d.name) + "</option>"; }).join("") +
                  "</select></div>" +
                (names.length
                  ? '<div class="nx-field"><label for="new-ws-pos">Place it</label>' +
                      '<select id="new-ws-pos" data-newws-pos="1">' +
                        '<option value="' + names.length + '"' + (f.position === names.length ? " selected" : "") + ">At the end</option>" +
                        '<option value="0"' + (f.position === 0 ? " selected" : "") + ">At the start</option>" +
                        names.slice(0, -1).map(function (n, i) { return '<option value="' + (i + 1) + '"' + (f.position === i + 1 ? " selected" : "") + ">After " + esc(n) + "</option>"; }).join("") +
                      "</select></div>"
                  : "")
              : "") +
            (showKeys
              ? '<div class="nx-field"><span>Keys</span>' +
                  '<div style="display:flex;gap:5px;flex-wrap:wrap;">' +
                    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"].map(function (dg) {
                      var ok = free.indexOf(dg) >= 0;
                      return '<button type="button" class="kc sm" ' + (!ok ? "disabled " : "") + 'aria-pressed="' + (f.digit === dg ? "true" : "false") + '" style="' + (f.digit === dg ? "border-color:var(--accent);background:var(--accent-soft);" : "") + '" data-newws-digit="' + dg + '">' + dg + "</button>";
                    }).join("") +
                  "</div>" +
                  '<small class="ws-muted">' + (f.digit ? "⌥" + f.digit + " switches to it; ⌥⇧" + f.digit + " sends the front window there." : "No keys for now.") + "</small>" +
                  '<label style="display:inline-flex;align-items:center;gap:6px;font-size:12.5px;"><input type="checkbox" ' + (!f.digit ? "checked " : "") + 'data-newws-nokeys="1" /> No keys for now</label>' +
                "</div>"
              : "") +
          "</div>" +
          '<footer class="dlg-foot">' +
            '<button type="button" class="btn ghost" data-close-dialog="1">Cancel</button>' +
            (f.step === null ? '<button type="button" class="btn" data-newws-step="0">Step by step…</button>' : "") +
            (f.step === 0 ? '<button type="button" class="btn" data-newws-step="all">All on one page</button>' : "") +
            (f.step !== null && f.step > 0 ? '<button type="button" class="btn" data-newws-step="' + (f.step - 1) + '">Back</button>' : "") +
            '<button type="button" class="btn ink" ' + (!trimmed || dup ? "disabled " : "") + 'data-newws-submit="1">' + (isStepping ? "Next" : "Create") + "</button>" +
          "</footer>" +
        "</div>" +
      "</div>"
    );
  }

  function renderRenameWorkspaceDialog() {
    var oldName = route.dialogParam;
    return (
      '<div class="dlg-layer" data-dialog-layer="1">' +
        '<div class="dlg-scrim" data-close-dialog="1"></div>' +
        '<div class="dlg nx-compact" role="dialog" aria-modal="true" aria-label="Rename Workspace" tabindex="-1">' +
          '<header class="dlg-head"><h2>Rename ' + esc(oldName) + '</h2><button type="button" class="icon-btn" aria-label="Close" data-close-dialog="1">' + icon("x") + "</button></header>" +
          '<div class="dlg-body">' +
            '<div class="nx-field"><label for="rename-ws-input">New name</label><input id="rename-ws-input" type="text" value="' + esc(oldName) + '" data-autofocus="1" /></div>' +
            '<p class="ws-muted" style="margin:0;font-size:12.5px;">Keys, Bench links, display preference and window history move to the new name together.</p>' +
          "</div>" +
          '<footer class="dlg-foot">' +
            '<button type="button" class="btn ghost" data-close-dialog="1">Cancel</button>' +
            '<button type="button" class="btn ink" data-rename-submit="' + esc(oldName) + '">Rename</button>' +
          "</footer>" +
        "</div>" +
      "</div>"
    );
  }

  function renderRemoveWorkspaceDialog() {
    var name = route.dialogParam;
    var others = state.workspaces.filter(function (w) { return w.name !== name; });
    return (
      '<div class="dlg-layer" data-dialog-layer="1">' +
        '<div class="dlg-scrim" data-close-dialog="1"></div>' +
        '<div class="dlg nx-compact" role="dialog" aria-modal="true" aria-label="Remove Workspace" tabindex="-1">' +
          '<header class="dlg-head"><h2>Remove ' + esc(name) + '?</h2><button type="button" class="icon-btn" aria-label="Close" data-close-dialog="1">' + icon("x") + "</button></header>" +
          '<div class="dlg-body">' +
            (others.length
              ? '<div class="nx-field"><label for="rm-ws-target">Move its windows and Bench targets to</label>' +
                  '<select id="rm-ws-target">' + others.map(function (o) { return '<option value="' + esc(o.name) + '">' + esc(o.name) + "</option>"; }).join("") + "</select></div>"
              : '<p style="margin:0;">Windows stay on their displays.</p>') +
            '<p class="ws-muted" style="margin:0;font-size:12.5px;">Parked windows come back first. Its keys and display preference are removed.</p>' +
          "</div>" +
          '<footer class="dlg-foot">' +
            '<button type="button" class="btn ghost" data-close-dialog="1">Cancel</button>' +
            '<button type="button" class="btn danger" data-remove-submit="' + esc(name) + '">Remove ' + esc(name) + "</button>" +
          "</footer>" +
        "</div>" +
      "</div>"
    );
  }

  function renderKeysSuggestDialog() {
    var scope = route.dialogParam || "all";
    var missing = [];
    if (scope === "all") {
      state.workspaces.forEach(function (w, i) {
        if (i < 9 && !state.keys.bindings["switch:" + w.name]) missing.push({ key: "switch:" + w.name, label: "Switch to " + w.name, chord: "⌥" + (i + 1) });
        if (i < 9 && !state.keys.bindings["send:" + w.name]) missing.push({ key: "send:" + w.name, label: "Send window to " + w.name, chord: "⌥⇧" + (i + 1) });
      });
    }
    [
      ["win:toggle-fullscreen", "Fill the display", "⌥⇧F"],
      ["win:bar-focus", "Focus the Workspace bar", "⌥B"],
      ["win:toggle-display-awake", "Keep the display awake", "⌥C"],
      ["win:choose-layout", "Choose Workspace layout", "⌥⇧T"],
    ].forEach(function (item) {
      if (!state.keys.bindings[item[0]]) missing.push({ key: item[0], label: item[1], chord: item[2] });
    });

    return (
      '<div class="dlg-layer" data-dialog-layer="1">' +
        '<div class="dlg-scrim" data-close-dialog="1"></div>' +
        '<div class="dlg nx-compact" role="dialog" aria-modal="true" aria-label="Suggested keys" tabindex="-1">' +
          '<header class="dlg-head"><h2>' + (scope === "window" ? "Suggested window keys" : "Suggested keys") + '</h2><button type="button" class="icon-btn" aria-label="Close" data-close-dialog="1">' + icon("x") + "</button></header>" +
          '<div class="dlg-body">' +
            '<p style="margin:0;color:var(--ink-2);">' + (missing.length ? "Fills the keys you haven’t set. Existing keys stay as they are." : "Every suggested key is already set.") + "</p>" +
            (missing.length
              ? '<table class="nx-table"><tbody>' + missing.map(function (m) {
                  return "<tr><td>" + esc(m.label) + '</td><td style="text-align:right;"><kbd class="kc xs">' + esc(m.chord) + "</kbd></td></tr>";
                }).join("") + "</tbody></table>"
              : "") +
          "</div>" +
          '<footer class="dlg-foot">' +
            '<button type="button" class="btn ghost" data-close-dialog="1">Cancel</button>' +
            (missing.length ? '<button type="button" class="btn ink" data-apply-suggested-keys="' + scope + '">Add ' + missing.length + (missing.length === 1 ? " key" : " keys") + "</button>" : "") +
          "</footer>" +
        "</div>" +
      "</div>"
    );
  }

  function renderAddRuleDialog() {
    var st = addRuleStep;
    if (!st.picked) {
      var q = st.query.trim().toLowerCase();
      var matches = INSTALLED_APPS.filter(function (a) { return !q || a.name.toLowerCase().indexOf(q) >= 0 || a.bundleId.toLowerCase().indexOf(q) >= 0; });
      return (
        '<div class="dlg-layer" data-dialog-layer="1">' +
          '<div class="dlg-scrim" data-close-dialog="1"></div>' +
          '<div class="dlg nx-compact" role="dialog" aria-modal="true" aria-label="Add app rule" tabindex="-1">' +
            '<header class="dlg-head"><div><p class="eyebrow">App rules</p><h2>Add rule</h2></div><button type="button" class="icon-btn" aria-label="Close" data-close-dialog="1">' + icon("x") + "</button></header>" +
            '<div class="dlg-body">' +
              '<div class="nx-row" style="padding:10px 12px;border-radius:9px;border:1px solid var(--line);background:var(--surface);">' +
                '<div style="display:flex;align-items:center;gap:10px;">' + appTileHtml("Ghostty") +
                  '<div class="nx-row-label"><strong>Ghostty</strong><small>The app you used last · <span class="mono">com.mitchellh.ghostty</span></small></div></div>' +
                '<button type="button" class="btn ink sm" data-addrule-pick="Ghostty|com.mitchellh.ghostty">Choose</button>' +
              "</div>" +
              '<div class="nx-field"><label for="addrule-search">Search installed apps</label><input id="addrule-search" type="search" placeholder="Filter installed apps…" value="' + esc(st.query) + '" data-autofocus="1" /></div>' +
              '<div style="max-height:200px;overflow-y:auto;display:flex;flex-direction:column;gap:4px;">' +
                matches.map(function (a) {
                  return '<button type="button" class="nx-row" style="padding:7px 10px;border:1px solid var(--line);border-radius:8px;background:var(--bg);text-align:left;" data-addrule-pick="' + esc(a.name + "|" + a.bundleId) + '">' +
                    '<span style="display:inline-flex;align-items:center;gap:9px;">' + appTileHtml(a.name) + "<strong>" + esc(a.name) + "</strong></span>" +
                    '<small class="mono ws-muted">' + esc(a.bundleId) + "</small></button>";
                }).join("") +
              "</div>" +
              '<button type="button" class="link-btn" style="align-self:flex-start;" data-addrule-manual-toggle="1">Can’t find it? Enter its bundle ID or name</button>' +
              (st.manual
                ? '<div class="nx-row"><input type="text" class="mono" id="addrule-manual-input" placeholder="com.example.app" style="flex:1;" /><button type="button" class="btn sm" data-addrule-manual-pick="1">Choose</button></div>'
                : "") +
            "</div>" +
            '<footer class="dlg-foot"><button type="button" class="btn ghost" data-close-dialog="1">Cancel</button></footer>' +
          "</div>" +
        "</div>"
      );
    }

    return (
      '<div class="dlg-layer" data-dialog-layer="1">' +
        '<div class="dlg-scrim" data-close-dialog="1"></div>' +
        '<div class="dlg nx-compact" role="dialog" aria-modal="true" aria-label="Rule for ' + esc(st.picked.label) + '" tabindex="-1">' +
          '<header class="dlg-head"><div><p class="eyebrow">Add rule</p><h2>Rule for ' + esc(st.picked.label) + '</h2></div><button type="button" class="icon-btn" aria-label="Close" data-close-dialog="1">' + icon("x") + "</button></header>" +
          '<div class="dlg-body">' +
            '<code class="path">' + esc(st.picked.ids.join(" · ")) + "</code>" +
            [["float", "Float on its Workspace", "Stays in its Workspace, where you put it."], ["exclude", "Exclude from management", "Nimble never moves, sizes or hides it."]].map(function (opt) {
              var on = st.choice === opt[0];
              return '<label style="display:flex;align-items:flex-start;gap:10px;padding:10px 12px;border:1px solid ' + (on ? "var(--accent)" : "var(--line)") + ";background:" + (on ? "var(--accent-soft)" : "var(--surface)") + ';border-radius:9px;cursor:pointer;">' +
                '<input type="radio" name="addrule-choice" value="' + opt[0] + '"' + (on ? " checked" : "") + ' data-addrule-choice="' + opt[0] + '" />' +
                '<span class="nx-row-label"><strong>' + opt[1] + "</strong><small>" + opt[2] + "</small></span></label>";
            }).join("") +
          "</div>" +
          '<footer class="dlg-foot">' +
            '<button type="button" class="btn" data-addrule-back="1">Back</button>' +
            '<button type="button" class="btn ghost" data-close-dialog="1">Cancel</button>' +
            '<button type="button" class="btn ink" data-addrule-save="1">Add rule</button>' +
          "</footer>" +
        "</div>" +
      "</div>"
    );
  }

  function renderAiAddDialog() {
    var providers = [
      { id: "claude", name: "Claude", desc: "Uses your Claude Code sign-in." },
      { id: "copilot", name: "GitHub Copilot", desc: "Uses your GitHub CLI sign-in." },
      { id: "codex", name: "Codex", desc: "Sign in with ChatGPT in your browser." },
      { id: "antigravity", name: "Antigravity", desc: "Uses your Antigravity CLI sign-in." },
    ];
    return (
      '<div class="dlg-layer" data-dialog-layer="1">' +
        '<div class="dlg-scrim" data-close-dialog="1"></div>' +
        '<div class="dlg nx-compact" role="dialog" aria-modal="true" aria-label="Add AI usage account" tabindex="-1">' +
          '<header class="dlg-head"><div><p class="eyebrow">AI usage</p><h2>Add account</h2></div><button type="button" class="icon-btn" aria-label="Close" data-close-dialog="1">' + icon("x") + "</button></header>" +
          '<div class="dlg-body">' +
            providers.map(function (p) {
              return '<div class="nx-row" style="padding:9px 12px;border:1px solid var(--line);border-radius:9px;background:var(--surface);">' +
                '<div class="nx-row-label"><strong>' + p.name + "</strong><small>" + p.desc + "</small></div>" +
                '<button type="button" class="btn sm" data-ai-add-provider="' + p.id + ':' + p.name + '">Add</button>' +
              "</div>";
            }).join("") +
          "</div>" +
          '<footer class="dlg-foot"><button type="button" class="btn ghost" data-close-dialog="1">Cancel</button></footer>' +
        "</div>" +
      "</div>"
    );
  }

  function renderAiAccountDialog() {
    var acc = state.bar.aiUsage.accounts.find(function (a) { return a.id === route.dialogParam; });
    if (!acc) return "";
    return (
      '<div class="dlg-layer" data-dialog-layer="1">' +
        '<div class="dlg-scrim" data-close-dialog="1"></div>' +
        '<div class="dlg nx-compact" role="dialog" aria-modal="true" aria-label="Configure ' + esc(acc.nickname || acc.name) + '" tabindex="-1">' +
          '<header class="dlg-head"><div><p class="eyebrow">AI usage · ' + esc(acc.name) + "</p><h2>" + esc(acc.nickname || acc.name) + '</h2></div><button type="button" class="icon-btn" aria-label="Close" data-close-dialog="1">' + icon("x") + "</button></header>" +
          '<div class="dlg-body">' +
            '<div class="nx-field"><label for="ai-acc-nick">Name</label><input id="ai-acc-nick" type="text" value="' + esc(acc.nickname || "") + '" placeholder="' + esc(acc.name) + '" /></div>' +
            '<div class="nx-row"><div class="nx-row-label"><strong>Check usage</strong><small>Pause to stop checking without removing</small></div>' +
              '<button type="button" class="sw" role="switch" aria-checked="' + (!acc.paused ? "true" : "false") + '" data-ai-acc-pause="' + acc.id + '"></button></div>' +
            (acc.profile ? '<p class="ws-muted" style="margin:0;font-size:12px;">Profile: <code>' + esc(acc.profile) + "</code></p>" : "") +
          "</div>" +
          '<footer class="dlg-foot">' +
            '<button type="button" class="btn danger" style="margin-right:auto;" data-ai-acc-remove="' + acc.id + '">Remove</button>' +
            '<button type="button" class="btn ink" data-ai-acc-done="' + acc.id + '">Done</button>' +
          "</footer>" +
        "</div>" +
      "</div>"
    );
  }

  function renderConfirmDialog(title, body, primaryLabel, actionAttr, danger) {
    return (
      '<div class="dlg-layer" data-dialog-layer="1">' +
        '<div class="dlg-scrim" data-close-dialog="1"></div>' +
        '<div class="dlg nx-compact" role="dialog" aria-modal="true" aria-label="' + esc(title) + '" tabindex="-1">' +
          '<header class="dlg-head"><h2>' + esc(title) + '</h2><button type="button" class="icon-btn" aria-label="Close" data-close-dialog="1">' + icon("x") + "</button></header>" +
          '<div class="dlg-body"><p style="margin:0;color:var(--ink-2);">' + esc(body) + "</p></div>" +
          '<footer class="dlg-foot">' +
            '<button type="button" class="btn ghost" data-close-dialog="1">Cancel</button>' +
            '<button type="button" class="btn ' + (danger ? "danger" : "ink") + '" data-confirm-action="' + esc(actionAttr) + '">' + esc(primaryLabel) + "</button>" +
          "</footer>" +
        "</div>" +
      "</div>"
    );
  }

  /* =========================================================================
     MASTER RENDER & SYNC
     ========================================================================= */

  function renderMain() {
    var main = document.getElementById("nx-main");
    var html = "";
    if (route.page === "desktop") html = renderDesktopView();
    else if (route.page === "display") html = renderDisplayView();
    else if (route.page === "disconnected") html = renderDisconnectedView();
    else if (route.page === "workspace") html = renderWorkspaceView();
    else if (route.page === "layout") html = renderLayoutPage();
    else if (route.page === "bar") html = renderBarPage();
    else if (route.page === "focus") html = renderFocusPage();
    else if (route.page === "keys") html = renderKeysPage();
    else if (route.page === "rules") html = renderRulesPage();
    else if (route.page === "events") html = renderEventsPage();
    else html = renderDesktopView();

    main.innerHTML = html;
    attachSplitHandle();
  }

  function syncHashReadout() {
    var el = document.getElementById("study-hash-readout");
    if (el) el.textContent = currentHashString();
  }

  function syncStudyPills() {
    var theme = document.documentElement.getAttribute("data-theme") || "dark";
    document.querySelectorAll("[data-theme-choice]").forEach(function (btn) {
      btn.setAttribute("aria-pressed", btn.getAttribute("data-theme-choice") === theme ? "true" : "false");
    });
    document.querySelectorAll("[data-scenario]").forEach(function (btn) {
      btn.setAttribute("aria-pressed", btn.getAttribute("data-scenario") === state.scenario ? "true" : "false");
    });
  }

  function positionTopThumb() {
    var seg = document.getElementById("top-nav-seg");
    var thumb = document.getElementById("top-nav-thumb");
    if (!seg || !thumb) return;
    var active = seg.querySelector('[aria-current="page"]') || seg.querySelector("button");
    if (!active) return;
    thumb.style.width = active.offsetWidth + "px";
    thumb.style.transform = "translateX(" + active.offsetLeft + "px)";
  }

  function focusDialog() {
    requestAnimationFrame(function () {
      var dlg = document.querySelector("#dialog-root .dlg");
      if (!dlg) return;
      var auto = dlg.querySelector("[data-autofocus='1']") || dlg.querySelector("input, select, button");
      (auto || dlg).focus();
    });
  }

  function render() {
    closeAllMenus();
    renderManagementStrip();
    renderBanners();
    renderNav();
    renderMain();
    renderDialog();
    syncHashReadout();
    syncStudyPills();
    requestAnimationFrame(positionTopThumb);
  }

  /* =========================================================================
     INTERACTION HANDLERS
     ========================================================================= */

  function setTheme(theme, persistHash) {
    document.documentElement.setAttribute("data-theme", theme);
    syncStudyPills();
    if (persistHash !== false) positionTopThumb();
  }

  function closeAllMenus() {
    openMenus.forEach(function (id) {
      var pop = document.getElementById("menu-" + id);
      if (pop) pop.hidden = true;
      var btn = document.querySelector('[data-menu-toggle="' + id + '"]');
      if (btn) btn.setAttribute("aria-expanded", "false");
    });
    openMenus = [];
  }

  function attachSplitHandle() {
    var handle = document.getElementById("nx-map-split");
    if (!handle) return;
    handle.addEventListener("dblclick", function () {
      mapHeightPct = 46;
      var sp = document.querySelector(".nx-spatial");
      if (sp) sp.style.setProperty("--map-h", mapHeightPct + "%");
    });
    handle.addEventListener("pointerdown", function (ev) {
      if (ev.button !== 0) return;
      var sp = handle.parentElement;
      if (!sp) return;
      var totalH = sp.clientHeight;
      var startY = ev.clientY;
      var startPct = mapHeightPct;
      handle.setPointerCapture(ev.pointerId);
      var onMove = function (e) {
        var deltaPct = ((e.clientY - startY) / totalH) * 100;
        mapHeightPct = Math.max(24, Math.min(66, Math.round(startPct + deltaPct)));
        sp.style.setProperty("--map-h", mapHeightPct + "%");
      };
      var onUp = function () {
        handle.removeEventListener("pointermove", onMove);
        handle.removeEventListener("pointerup", onUp);
      };
      handle.addEventListener("pointermove", onMove);
      handle.addEventListener("pointerup", onUp);
    });
  }

  function reorderWorkspace(fromIdx, toIdx) {
    if (fromIdx === toIdx || fromIdx < 0 || toIdx < 0 || toIdx >= state.workspaces.length) return;
    var moved = state.workspaces.splice(fromIdx, 1)[0];
    state.workspaces.splice(toIdx, 0, moved);
    render();
    showToast("Moved " + moved.name + " to position " + (toIdx + 1));
  }

  function moveWorkspaceToDisplay(wsName, dispId) {
    var ws = state.workspaces.find(function (w) { return w.name === wsName; });
    var target = findDisplay(dispId);
    if (!ws || !target) return;
    var prevDisplay = ws.display;
    if (wsDisplay(ws).display && wsDisplay(ws).display.id === dispId) return;
    ws.display = dispId;
    state.banner = {
      text: "Moved " + ws.name + " to " + target.name + ".",
      undo: function () { ws.display = prevDisplay; },
    };
    render();
  }

  function handleKeyCapture(event) {
    if (!state.keys.recording) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") {
      state.keys.recording = null;
      render();
      return;
    }
    if (event.key === "Backspace" || event.key === "Delete") {
      delete state.keys.bindings[state.keys.recording];
      state.keys.recording = null;
      render();
      return;
    }
    if (["Shift", "Control", "Alt", "Meta"].indexOf(event.key) >= 0) return;
    var mods = "";
    if (event.ctrlKey) mods += "⌃";
    if (event.altKey) mods += "⌥";
    if (event.shiftKey) mods += "⇧";
    if (event.metaKey) mods += "⌘";
    if (!mods) mods = "⌥"; // friendly demo fallback when user taps a bare key
    var mainK = event.key === " " ? "Space" : event.key.length === 1 ? event.key.toUpperCase() : event.key;
    var chord = mods + mainK;
    var targetCell = state.keys.recording;
    state.keys.recording = null;

    var existingEntry = Object.entries(state.keys.bindings).find(function (e) { return e[0] !== targetCell && e[1] === chord; });
    if (existingEntry) {
      state.keys.clash = { cellKey: targetCell, chord: chord, owner: existingEntry[0].replace(/^(switch|send|win):/, ""), ownerKey: existingEntry[0] };
    } else {
      state.keys.bindings[targetCell] = chord;
      // Clear refused status if user rebound a conflicting key
      state.management.refusedKeys = state.management.refusedKeys.filter(function (k) {
        return Object.values(state.keys.bindings).indexOf(k) >= 0;
      });
      if (!state.management.refusedKeys.length) state.management.shortcutError = null;
      showToast("Saved " + chord);
    }
    render();
  }

  /* Global Click Delegation */
  document.addEventListener("click", function (ev) {
    var t = ev.target;

    // Study bar controls
    var themeBtn = t.closest("[data-theme-choice]");
    if (themeBtn) { setTheme(themeBtn.getAttribute("data-theme-choice")); return; }
    var scenBtn = t.closest("[data-scenario]");
    if (scenBtn) {
      var nextScen = scenBtn.getAttribute("data-scenario");
      state = createScenario(nextScen);
      if (route.page === "workspace" && !state.workspaces.length) route.page = "desktop";
      if (route.page === "display" && !findDisplay(route.param)) route.param = primaryDisplay() && primaryDisplay().id;
      route.dialog = null;
      render();
      return;
    }

    // Top toolbar sections
    var topSec = t.closest("[data-top-section]");
    if (topSec) {
      var val = topSec.getAttribute("data-top-section");
      if (val !== "workspaces") {
        showToast("This prototype focuses on the Workspaces section.", "info");
      } else {
        navigate("#desktop");
      }
      return;
    }

    // Generic toast buttons
    var toastBtn = t.closest("[data-toast]");
    if (toastBtn) {
      closeAllMenus();
      showToast(toastBtn.getAttribute("data-toast"), "info");
      return;
    }

    // Menu toggle
    var menuToggle = t.closest("[data-menu-toggle]");
    if (menuToggle) {
      ev.stopPropagation();
      var mId = menuToggle.getAttribute("data-menu-toggle");
      var pop = document.getElementById("menu-" + mId);
      var wasOpen = pop && !pop.hidden;
      closeAllMenus();
      if (pop && !wasOpen) {
        pop.hidden = false;
        menuToggle.setAttribute("aria-expanded", "true");
        openMenus.push(mId);
      }
      return;
    }
    if (!t.closest(".pop")) closeAllMenus();

    // Close dialog
    if (t.closest("[data-close-dialog]")) { closeDialog(); return; }

    // Open dialog
    var openDlg = t.closest("[data-open-dialog]");
    if (openDlg) {
      ev.stopPropagation();
      openDialog(openDlg.getAttribute("data-open-dialog"), openDlg.getAttribute("data-dialog-param"), openDlg);
      return;
    }

    // Open bar look straight to Notch & Workspaces tab
    if (t.closest("[data-open-bar-notch]")) {
      ev.stopPropagation();
      barLookTab = "notch";
      route.page = "bar";
      openDialog("bar-look", null, t.closest("[data-open-bar-notch]"));
      render();
      return;
    }

    // Window click on Desktop Map
    var winClick = t.closest("[data-win-click]");
    if (winClick) {
      ev.stopPropagation();
      var dest = winClick.getAttribute("data-win-click");
      if (dest === "focus") navigate("#focus");
      else if (dest.indexOf("display:") === 0) navigate("#display/" + dest.slice(8));
      return;
    }

    // Bar strip click on Desktop Map (outside specific pills)
    if (t.closest("[data-nav-bar]") && !t.closest("button")) {
      ev.stopPropagation();
      navigate("#bar");
      return;
    }

    // Display bezel click on Desktop Map
    var selDisp = t.closest("[data-select-display]");
    if (selDisp && !t.closest("button")) {
      navigate("#display/" + selDisp.getAttribute("data-select-display"));
      return;
    }

    // Navigation links
    var navEl = t.closest("[data-nav]");
    if (navEl) {
      navigate(navEl.getAttribute("data-nav"));
      return;
    }

    // Management actions
    var manageBtn = t.closest("[data-manage]");
    if (manageBtn) {
      var act = manageBtn.getAttribute("data-manage");
      if (act === "pause") { state.management.paused = true; showToast("Window management paused"); }
      else if (act === "resume") { state.management.paused = false; showToast("Window management resumed"); }
      else if (act === "disable") { state.management.enabled = false; state.management.paused = false; showToast("Window management turned off"); }
      else if (act === "enable") { state.management.enabled = true; state.management.paused = false; showToast("Window management turned on"); }
      else if (act === "recover") { state.management.recoveryPending = false; showToast("Brought all windows back"); }
      render();
      return;
    }

    // Confirm dialogs
    var conf = t.closest("[data-confirm-action]");
    if (conf) {
      var ca = conf.getAttribute("data-confirm-action");
      if (ca === "confirm-restore") {
        state.management.enabled = false; state.management.paused = false;
        showToast("Window positions restored and management turned off");
      } else if (ca === "confirm-clear-keys") {
        state.workspaces.forEach(function (w) { delete state.keys.bindings["switch:" + w.name]; delete state.keys.bindings["send:" + w.name]; });
        delete state.keys.bindings.previous; delete state.keys.bindings.next; delete state.keys.bindings.back;
        showToast("Cleared Workspace keys");
      } else if (ca.indexOf("confirm-forget:") === 0) {
        var awayId = ca.slice(15);
        state.disconnected = state.disconnected.filter(function (d) { return d.id !== awayId; });
        state.workspaces.forEach(function (w) { if (w.display === awayId) w.display = ""; });
        showToast("Forgot disconnected display");
      }
      closeDialog();
      render();
      return;
    }

    // Display layout choice
    var dispLay = t.closest("[data-disp-layout]");
    if (dispLay) {
      var d = findDisplay(dispLay.getAttribute("data-disp-layout"));
      var v = dispLay.getAttribute("data-val");
      if (d) { d.ownLayout = v || null; render(); }
      return;
    }

    // Display own gaps toggle
    var dispOwnGaps = t.closest("[data-disp-own-gaps]");
    if (dispOwnGaps) {
      var d2 = findDisplay(dispOwnGaps.getAttribute("data-disp-own-gaps"));
      if (d2) {
        if (d2.ownGaps) d2.ownGaps = null;
        else d2.ownGaps = { horizontal: state.tiling.innerH, vertical: state.tiling.innerV, top: state.tiling.outerTop, right: state.tiling.outerRight, bottom: state.tiling.outerBottom, left: state.tiling.outerLeft };
        render();
      }
      return;
    }

    // Clear disconnected display gaps
    var clearAway = t.closest("[data-clear-away-gaps]");
    if (clearAway) {
      var awayD = state.disconnected.find(function (a) { return a.id === clearAway.getAttribute("data-clear-away-gaps"); });
      if (awayD) { awayD.gaps = null; render(); showToast("Removed saved spacing for " + awayD.name); }
      return;
    }

    // Workspace switch / move / color / layout / actions
    var wsSwitch = t.closest("[data-ws-switch]");
    if (wsSwitch) {
      var wn = wsSwitch.getAttribute("data-ws-switch");
      state.workspaces.forEach(function (w) { w.focused = w.name === wn; if (w.name === wn) w.active = true; });
      showToast("Switched to " + wn);
      render();
      return;
    }
    var wsMove = t.closest("[data-ws-move]");
    if (wsMove) {
      var parts = wsMove.getAttribute("data-ws-move").split(":");
      reorderWorkspace(Number(parts[0]), Number(parts[0]) + Number(parts[1]));
      return;
    }
    var wsColor = t.closest("[data-ws-color]");
    if (wsColor) {
      var p2 = wsColor.getAttribute("data-ws-color").split(":");
      var wObj = state.workspaces.find(function (w) { return w.name === p2[0]; });
      if (wObj) { wObj.color = p2[1] || null; render(); }
      return;
    }
    var wsLay = t.closest("[data-ws-layout]");
    if (wsLay) {
      var p3 = wsLay.getAttribute("data-ws-layout").split(":");
      var wObj2 = state.workspaces.find(function (w) { return w.name === p3[0]; });
      if (wObj2) { wObj2.layout = p3[1] || null; render(); }
      return;
    }
    var addAct = t.closest("[data-ws-add-action]");
    if (addAct) {
      var p4 = addAct.getAttribute("data-ws-add-action").split(":");
      wsActionAdder = { trigger: p4[0], kind: p4[1] };
      renderMain();
      var inp = document.getElementById("nx-act-input");
      if (inp) inp.focus();
      return;
    }
    if (t.closest("[data-ws-cancel-action]")) { wsActionAdder = null; renderMain(); return; }
    var saveAct = t.closest("[data-ws-save-action]");
    if (saveAct) {
      var p5 = saveAct.getAttribute("data-ws-save-action").split(":");
      var wObj3 = state.workspaces.find(function (w) { return w.name === route.param; });
      var inp2 = document.getElementById("nx-act-input");
      if (wObj3 && inp2 && inp2.value.trim()) {
        var val2 = inp2.value.trim();
        var rec = p5[1] === "command" ? { kind: "command", command: val2 }
          : p5[1] === "bench" ? { kind: "bench", bench: val2 }
          : p5[1] === "app" ? { kind: "app", app: val2.split("|")[0], label: val2.split("|")[1] || val2 }
          : { kind: "url", url: val2 };
        wObj3[p5[0]].push(rec);
        wsActionAdder = null;
        renderMain();
        showToast("Action added");
      }
      return;
    }
    var rmAct = t.closest("[data-ws-rm-action]");
    if (rmAct) {
      var p6 = rmAct.getAttribute("data-ws-rm-action").split(":");
      var wObj4 = state.workspaces.find(function (w) { return w.name === route.param; });
      if (wObj4) { wObj4[p6[0]].splice(Number(p6[1]), 1); renderMain(); showToast("Action removed"); }
      return;
    }

    // Global layout & tiling
    var gLay = t.closest("[data-global-layout]");
    if (gLay) { state.tiling.layout = gLay.getAttribute("data-global-layout"); render(); return; }
    var tToggle = t.closest("[data-tiling-toggle]");
    if (tToggle) {
      var k = tToggle.getAttribute("data-tiling-toggle");
      state.tiling[k] = !state.tiling[k];
      render();
      return;
    }
    var tChoice = t.closest("[data-tiling-choice]");
    if (tChoice) {
      var pc = tChoice.getAttribute("data-tiling-choice").split(":");
      state.tiling[pc[0]] = pc[1];
      renderMain();
      return;
    }
    var applyCz = t.closest("[data-apply-custom-zone]");
    if (applyCz) { state.tiling.zonePreset = applyCz.getAttribute("data-apply-custom-zone"); render(); showToast("Default zones updated"); return; }
    var delCz = t.closest("[data-del-custom-zone]");
    if (delCz) {
      var idDel = delCz.getAttribute("data-del-custom-zone");
      state.tiling.customZoneLayouts = state.tiling.customZoneLayouts.filter(function (c) { return c.id !== idDel; });
      renderMain();
      showToast("Deleted saved zone layout");
      return;
    }

    // Workspace Bar controls
    if (t.closest("[data-bar-toggle]")) { state.bar.enabled = !state.bar.enabled; render(); return; }
    if (t.closest("[data-bar-preview-next]")) { state.bar.previewActiveWs = (state.bar.previewActiveWs + 1) % Math.max(1, state.workspaces.length || 3); renderMain(); if (route.dialog) renderDialog(); return; }
    if (t.closest("[data-bar-preview-wall]")) { state.bar.previewWallpaper = state.bar.previewWallpaper === "dark" ? "light" : "dark"; renderMain(); if (route.dialog) renderDialog(); return; }
    var prevSlot = t.closest("[data-bar-preview-ws]");
    if (prevSlot) { state.bar.previewActiveWs = Number(prevSlot.getAttribute("data-bar-preview-ws")); renderMain(); if (route.dialog) renderDialog(); return; }
    if (t.closest("[data-bar-notice-toggle]")) { state.bar.layoutNotice.enabled = !state.bar.layoutNotice.enabled; renderMain(); return; }
    var bns = t.closest("[data-bar-notice-style]");
    if (bns) { state.bar.layoutNotice.style = bns.getAttribute("data-bar-notice-style"); renderMain(); return; }
    var bnst = t.closest("[data-bar-notice-stay]");
    if (bnst) { state.bar.layoutNotice.stayMs = Number(bnst.getAttribute("data-bar-notice-stay")); renderMain(); return; }
    var barTab = t.closest("[data-bar-look-tab]");
    if (barTab) { barLookTab = barTab.getAttribute("data-bar-look-tab"); renderDialog(); return; }
    if (t.closest("[data-bar-preset-dup]")) {
      var cur = getActiveBarPreset();
      var copyName = cur.name + " copy";
      var idxCopy = 2;
      while (state.bar.presets.some(function (p) { return p.name === copyName; })) copyName = cur.name + " copy " + (idxCopy++);
      state.bar.presets.push({ name: copyName, readOnly: false, values: deepClone(cur.values) });
      state.bar.activePreset = copyName;
      render();
      showToast("Created preset " + copyName);
      return;
    }
    if (t.closest("[data-bar-preset-rename]")) {
      barPresetRenaming = true; renderDialog();
      var rni = document.getElementById("bar-preset-rename-input");
      if (rni) { rni.focus(); rni.select(); }
      return;
    }
    if (t.closest("[data-bar-preset-rename-cancel]")) { barPresetRenaming = false; renderDialog(); return; }
    if (t.closest("[data-bar-preset-rename-save]")) {
      var rni2 = document.getElementById("bar-preset-rename-input");
      var newPName = rni2 ? rni2.value.trim() : "";
      var curP = getActiveBarPreset();
      if (newPName && !curP.readOnly) {
        curP.name = newPName;
        state.bar.activePreset = newPName;
        showToast("Renamed preset to " + newPName);
      }
      barPresetRenaming = false; render(); return;
    }
    if (t.closest("[data-bar-preset-del]")) {
      var curDel = getActiveBarPreset();
      if (!curDel.readOnly) {
        state.bar.presets = state.bar.presets.filter(function (p) { return p.name !== curDel.name; });
        state.bar.activePreset = state.bar.presets[0].name;
        render();
        showToast("Deleted " + curDel.name);
      }
      return;
    }
    var barChoice = t.closest("[data-bar-choice]");
    if (barChoice) {
      var pbc = barChoice.getAttribute("data-bar-choice").split(":");
      var pr = getActiveBarPreset();
      if (!pr.readOnly) { pr.values[pbc[0]] = pbc[1]; renderDialog(); renderMain(); }
      return;
    }
    var barSw = t.closest("[data-bar-switch]");
    if (barSw) {
      var keySw = barSw.getAttribute("data-bar-switch");
      var pr2 = getActiveBarPreset();
      if (!pr2.readOnly) { pr2.values[keySw] = !pr2.values[keySw]; renderDialog(); renderMain(); }
      return;
    }
    var widTog = t.closest("[data-widget-toggle]");
    if (widTog) {
      var pw = widTog.getAttribute("data-widget-toggle").split(":");
      var wd = findDisplay(pw[0]);
      if (wd) {
        var entry = wd.widgets.find(function (w) { return w.id === pw[1]; });
        if (entry) entry.enabled = !entry.enabled;
        renderDialog(); renderMain();
      }
      return;
    }
    var widMov = t.closest("[data-widget-move]");
    if (widMov) {
      var pm = widMov.getAttribute("data-widget-move").split(":");
      var wd2 = findDisplay(pm[0]);
      var fromI = Number(pm[1]), toI = fromI + Number(pm[2]);
      if (wd2 && toI >= 0 && toI < wd2.widgets.length) {
        var tmp = wd2.widgets[fromI]; wd2.widgets[fromI] = wd2.widgets[toI]; wd2.widgets[toI] = tmp;
        renderDialog(); renderMain();
      }
      return;
    }

    // AI usage
    var aiDisp = t.closest("[data-ai-display]");
    if (aiDisp) { state.bar.aiUsage.display = aiDisp.getAttribute("data-ai-display"); renderMain(); return; }
    var aiAddProv = t.closest("[data-ai-add-provider]");
    if (aiAddProv) {
      var pa = aiAddProv.getAttribute("data-ai-add-provider").split(":");
      state.bar.aiUsage.accounts.push({ id: "acc-" + Date.now(), provider: pa[0], name: pa[1], nickname: "", paused: false, profile: pa[0] === "codex" ? "~/.nimble/codex/personal" : null });
      closeDialog(); renderMain(); showToast("Added " + pa[1]);
      return;
    }
    var aiPause = t.closest("[data-ai-acc-pause]");
    if (aiPause) {
      var ac = state.bar.aiUsage.accounts.find(function (a) { return a.id === aiPause.getAttribute("data-ai-acc-pause"); });
      if (ac) { ac.paused = !ac.paused; renderDialog(); renderMain(); }
      return;
    }
    var aiRm = t.closest("[data-ai-acc-remove]");
    if (aiRm) {
      var rId = aiRm.getAttribute("data-ai-acc-remove");
      state.bar.aiUsage.accounts = state.bar.aiUsage.accounts.filter(function (a) { return a.id !== rId; });
      closeDialog(); renderMain(); showToast("Stopped tracking account");
      return;
    }
    var aiDone = t.closest("[data-ai-acc-done]");
    if (aiDone) {
      var ac2 = state.bar.aiUsage.accounts.find(function (a) { return a.id === aiDone.getAttribute("data-ai-acc-done"); });
      var nickEl = document.getElementById("ai-acc-nick");
      if (ac2 && nickEl) ac2.nickname = nickEl.value.trim();
      closeDialog(); renderMain();
      return;
    }

    // Focus highlight
    var focTog = t.closest("[data-focus-toggle]");
    if (focTog) { state.focus[focTog.getAttribute("data-focus-toggle")] = !state.focus[focTog.getAttribute("data-focus-toggle")]; render(); return; }
    if (t.closest("[data-focus-move]")) {
      state.focus.previewMoved = !state.focus.previewMoved;
      state.focus.previewFlash = state.focus.motion === "flash";
      renderMain();
      return;
    }
    var focDel = t.closest("[data-focus-del-saved]");
    if (focDel) {
      ev.stopPropagation();
      var dn = focDel.getAttribute("data-focus-del-saved");
      state.focus.presets = state.focus.presets.filter(function (p) { return p.name !== dn; });
      renderMain(); showToast("Deleted " + dn);
      return;
    }
    var focPre = t.closest("[data-focus-preset]");
    if (focPre) {
      var fp = FOCUS_PRESETS.find(function (p) { return p.id === focPre.getAttribute("data-focus-preset"); });
      if (fp) { Object.assign(state.focus, fp.look); render(); }
      return;
    }
    var focSav = t.closest("[data-focus-saved]");
    if (focSav) {
      var sp = state.focus.presets.find(function (p) { return p.name === focSav.getAttribute("data-focus-saved"); });
      if (sp) { Object.assign(state.focus, sp); render(); }
      return;
    }
    var focProp = t.closest("[data-focus-prop]");
    if (focProp) {
      var pp = focProp.getAttribute("data-focus-prop").split(":");
      state.focus[pp[0]] = pp[1];
      render();
      return;
    }
    if (t.closest("[data-focus-round-auto]")) { state.focus.roundness = state.focus.roundness === "auto" ? 16 : "auto"; renderMain(); return; }
    if (t.closest("[data-focus-dim-toggle]")) { state.focus.dimOthers = state.focus.dimOthers > 0 ? 0 : 30; renderMain(); return; }
    if (t.closest("[data-focus-save-open]")) { focusSavingPreset = true; renderMain(); var fni = document.getElementById("focus-preset-name"); if (fni) fni.focus(); return; }
    if (t.closest("[data-focus-save-cancel]")) { focusSavingPreset = false; renderMain(); return; }
    if (t.closest("[data-focus-save-confirm]")) {
      var fni2 = document.getElementById("focus-preset-name");
      var nm = fni2 ? fni2.value.trim() : "";
      if (nm) {
        state.focus.presets.push({ name: nm, mark: state.focus.mark, color: state.focus.color, blend: state.focus.blend, width: state.focus.width, opacity: state.focus.opacity, roundness: state.focus.roundness, placement: state.focus.placement, dimOthers: state.focus.dimOthers, motion: state.focus.motion });
        focusSavingPreset = false; render(); showToast("Saved preset " + nm);
      }
      return;
    }

    // Keys page
    var kCell = t.closest("[data-key-cell]");
    if (kCell) {
      var ck = kCell.getAttribute("data-key-cell");
      state.keys.clash = null;
      state.keys.recording = state.keys.recording === ck ? null : ck;
      renderMain();
      return;
    }
    if (t.closest("[data-key-clash-take]") && state.keys.clash) {
      delete state.keys.bindings[state.keys.clash.ownerKey];
      state.keys.bindings[state.keys.clash.cellKey] = state.keys.clash.chord;
      state.keys.clash = null; render(); showToast("Shortcut reassigned"); return;
    }
    if (t.closest("[data-key-clash-cancel]")) { state.keys.clash = null; renderMain(); return; }
    var kWrap = t.closest("[data-keys-wrap]");
    if (kWrap) { state.keys.wrapAtEnds = kWrap.getAttribute("data-keys-wrap"); renderMain(); return; }
    if (t.closest("[data-keys-renumber]")) {
      state.workspaces.forEach(function (w, i) {
        if (i < 9) { state.keys.bindings["switch:" + w.name] = "⌥" + (i + 1); state.keys.bindings["send:" + w.name] = "⌥⇧" + (i + 1); }
      });
      render(); showToast("Matched digit keys to Workspace order"); return;
    }
    var appSug = t.closest("[data-apply-suggested-keys]");
    if (appSug) {
      var sc = appSug.getAttribute("data-apply-suggested-keys");
      if (sc === "all") {
        state.workspaces.forEach(function (w, i) {
          if (i < 9 && !state.keys.bindings["switch:" + w.name]) state.keys.bindings["switch:" + w.name] = "⌥" + (i + 1);
          if (i < 9 && !state.keys.bindings["send:" + w.name]) state.keys.bindings["send:" + w.name] = "⌥⇧" + (i + 1);
        });
      }
      [["win:toggle-fullscreen", "⌥⇧F"], ["win:bar-focus", "⌥B"], ["win:toggle-display-awake", "⌥C"], ["win:choose-layout", "⌥⇧T"]].forEach(function (pair) {
        if (!state.keys.bindings[pair[0]]) state.keys.bindings[pair[0]] = pair[1];
      });
      closeDialog(); render(); showToast("Added suggested keys"); return;
    }

    // App rules
    if (t.closest("[data-overlay-toggle]")) { overlayPicking = !overlayPicking; renderMain(); return; }
    if (t.closest("[data-overlay-clear]")) { state.rules.overlay = ""; overlayPicking = false; renderMain(); showToast("Overlay app turned off"); return; }
    if (t.closest("[data-overlay-save]")) {
      var selOv = document.getElementById("overlay-app-select");
      if (selOv) state.rules.overlay = selOv.value;
      overlayPicking = false; renderMain(); showToast("Overlay app saved"); return;
    }
    var rFilt = t.closest("[data-rule-filter]");
    if (rFilt) { state.rules.filter = rFilt.getAttribute("data-rule-filter"); renderMain(); return; }
    if (t.closest("[data-rule-clear-filter]")) { state.rules.filter = "all"; state.rules.query = ""; renderMain(); return; }
    var rExp = t.closest("[data-rule-expand]");
    if (rExp) {
      var rk = rExp.getAttribute("data-rule-expand");
      state.rules.openId = state.rules.openId === rk ? null : rk;
      renderMain(); return;
    }
    var rAddBid = t.closest("[data-rule-add-bid]");
    if (rAddBid) {
      var rk2 = rAddBid.getAttribute("data-rule-add-bid");
      var inpBid = document.getElementById("add-bid-" + rk2);
      var itemR = state.rules.items.find(function (x) { return x.key === rk2; });
      if (itemR && inpBid && inpBid.value.trim()) {
        itemR.ids.push(inpBid.value.trim());
        renderMain(); showToast("Added bundle ID");
      }
      return;
    }

    // Add Rule Dialog
    var arPick = t.closest("[data-addrule-pick]");
    if (arPick && addRuleStep) {
      var ap = arPick.getAttribute("data-addrule-pick").split("|");
      addRuleStep.picked = { label: ap[0], ids: [ap[1]] };
      renderDialog(); return;
    }
    if (t.closest("[data-addrule-manual-toggle]") && addRuleStep) { addRuleStep.manual = !addRuleStep.manual; renderDialog(); return; }
    if (t.closest("[data-addrule-manual-pick]") && addRuleStep) {
      var mi = document.getElementById("addrule-manual-input");
      if (mi && mi.value.trim()) { addRuleStep.picked = { label: mi.value.trim(), ids: [mi.value.trim()] }; renderDialog(); }
      return;
    }
    if (t.closest("[data-addrule-back]") && addRuleStep) { addRuleStep.picked = null; renderDialog(); return; }
    if (t.closest("[data-addrule-save]") && addRuleStep && addRuleStep.picked) {
      state.rules.items.push({ key: "r-" + Date.now(), label: addRuleStep.picked.label, ids: addRuleStep.picked.ids, kind: addRuleStep.choice || "float" });
      closeDialog(); render(); showToast("Added rule for " + state.rules.items[state.rules.items.length - 1].label);
      return;
    }

    // Events page
    var evVar = t.closest("[data-event-var]");
    if (evVar) {
      var pv = evVar.getAttribute("data-event-var").split(":");
      var ta = document.getElementById("ev-" + pv[0]);
      if (ta) {
        var curVal = state.events[pv[0]].command;
        state.events[pv[0]].command = (curVal ? curVal + " " : "") + pv[1];
        renderMain();
      }
      return;
    }
    var evClr = t.closest("[data-event-clear]");
    if (evClr) {
      var ek = evClr.getAttribute("data-event-clear");
      state.events[ek].command = ""; state.events[ek].lastResult = null;
      render(); showToast("Cleared event command"); return;
    }
    var evRun = t.closest("[data-event-run]");
    if (evRun) {
      var ek2 = evRun.getAttribute("data-event-run");
      state.events[ek2].lastResult = { ok: true, code: 0, text: "Ran just now" };
      render(); showToast("Command ran (exit 0)"); return;
    }

    // Zone Editor Dialog
    var zpBtn = t.closest("[data-zone-preset]");
    if (zpBtn && activeZoneDraft) {
      var base = findZonePreset(zpBtn.getAttribute("data-zone-preset"));
      activeZoneDraft.presetId = base.id;
      activeZoneDraft.cols = base.cols;
      activeZoneDraft.rows = base.rows;
      activeZoneDraft.zones = deepClone(base.zones);
      activeZoneDraft.selected = 0;
      renderDialog(); return;
    }
    var zsBtn = t.closest("[data-zone-select]");
    if (zsBtn && activeZoneDraft) { activeZoneDraft.selected = Number(zsBtn.getAttribute("data-zone-select")); renderDialog(); return; }
    if (t.closest("[data-zone-split]") && activeZoneDraft) {
      var n = activeZoneDraft.zones.length + 1;
      activeZoneDraft.cols = Array(n).fill("1fr").join(" ");
      activeZoneDraft.rows = "1fr";
      activeZoneDraft.zones = Array.from({ length: n }, function (_, i) {
        return { id: "z" + (i + 1), col: String(i + 1), row: "1", pct: Math.round(100 / n) + "%" };
      });
      renderDialog(); return;
    }
    if (t.closest("[data-zone-del]") && activeZoneDraft && activeZoneDraft.zones.length > 1) {
      activeZoneDraft.zones.splice(activeZoneDraft.selected, 1);
      var m = activeZoneDraft.zones.length;
      activeZoneDraft.cols = Array(m).fill("1fr").join(" ");
      activeZoneDraft.zones.forEach(function (z, i) { z.col = String(i + 1); z.pct = Math.round(100 / m) + "%"; });
      activeZoneDraft.selected = Math.max(0, activeZoneDraft.selected - 1);
      renderDialog(); return;
    }
    if (t.closest("[data-zone-apply]") && activeZoneDraft) {
      var prevPreset = state.tiling.zonePreset;
      if (activeZoneDraft.scope === "global") {
        state.tiling.zonePreset = activeZoneDraft.presetId;
      } else if (activeZoneDraft.scope.indexOf("display:") === 0) {
        var dd = findDisplay(activeZoneDraft.scope.slice(8));
        if (dd) { dd.ownZonePreset = activeZoneDraft.presetId; dd.ownLayout = "zones"; }
      } else if (activeZoneDraft.scope.indexOf("workspace:") === 0) {
        var ww = state.workspaces.find(function (x) { return x.name === activeZoneDraft.scope.slice(10); });
        if (ww) { ww.zonePreset = activeZoneDraft.presetId; ww.layout = "zones"; }
      }
      closeDialog();
      render();
      showToast("Applied zones", "ok", function () { state.tiling.zonePreset = prevPreset; render(); });
      return;
    }

    // New / Rename / Remove Workspace Dialogs
    var nwSug = t.closest("[data-newws-suggest]");
    if (nwSug && newWsForm) { newWsForm.name = nwSug.getAttribute("data-newws-suggest"); renderDialog(); return; }
    var nwCol = t.closest("[data-newws-color]");
    if (nwCol && newWsForm) { newWsForm.color = nwCol.getAttribute("data-newws-color") || null; renderDialog(); return; }
    var nwDig = t.closest("[data-newws-digit]");
    if (nwDig && newWsForm) { newWsForm.digit = nwDig.getAttribute("data-newws-digit"); renderDialog(); return; }
    var nwStep = t.closest("[data-newws-step]");
    if (nwStep && newWsForm) {
      var sv = nwStep.getAttribute("data-newws-step");
      newWsForm.step = sv === "all" ? null : Number(sv);
      renderDialog(); return;
    }
    if (t.closest("[data-newws-submit]") && newWsForm) {
      if (newWsForm.step !== null && newWsForm.step < 2) {
        newWsForm.step += 1; renderDialog(); return;
      }
      var nmNew = newWsForm.name.trim();
      if (!nmNew) return;
      var newObj = { id: "ws_" + slugOf(nmNew), name: nmNew, color: newWsForm.color, display: newWsForm.display, layout: null, zonePreset: null, focused: state.workspaces.length === 0, active: state.workspaces.length === 0, apps: [], enter: [], leave: [], benches: [], commands: [] };
      state.workspaces.splice(newWsForm.position, 0, newObj);
      if (newWsForm.digit) {
        state.keys.bindings["switch:" + nmNew] = "⌥" + newWsForm.digit;
        state.keys.bindings["send:" + nmNew] = "⌥⇧" + newWsForm.digit;
      }
      closeDialog();
      navigate("#workspace/" + slugOf(nmNew));
      showToast("Created " + nmNew);
      return;
    }
    var renSub = t.closest("[data-rename-submit]");
    if (renSub) {
      var oldN = renSub.getAttribute("data-rename-submit");
      var inpRen = document.getElementById("rename-ws-input");
      var newN = inpRen ? inpRen.value.trim() : "";
      var targetW = state.workspaces.find(function (w) { return w.name === oldN; });
      if (targetW && newN && newN !== oldN) {
        targetW.name = newN;
        if (state.keys.bindings["switch:" + oldN]) { state.keys.bindings["switch:" + newN] = state.keys.bindings["switch:" + oldN]; delete state.keys.bindings["switch:" + oldN]; }
        if (state.keys.bindings["send:" + oldN]) { state.keys.bindings["send:" + newN] = state.keys.bindings["send:" + oldN]; delete state.keys.bindings["send:" + oldN]; }
        route.param = newN;
        closeDialog(); render(); showToast("Renamed " + oldN + " to " + newN);
      }
      return;
    }
    var rmSub = t.closest("[data-remove-submit]");
    if (rmSub) {
      var rmName = rmSub.getAttribute("data-remove-submit");
      var rmIdx = state.workspaces.findIndex(function (w) { return w.name === rmName; });
      if (rmIdx >= 0) {
        var gone = state.workspaces.splice(rmIdx, 1)[0];
        var swB = state.keys.bindings["switch:" + rmName], snB = state.keys.bindings["send:" + rmName];
        delete state.keys.bindings["switch:" + rmName]; delete state.keys.bindings["send:" + rmName];
        state.banner = {
          text: "Removed " + rmName + ".",
          undo: function () {
            state.workspaces.splice(rmIdx, 0, gone);
            if (swB) state.keys.bindings["switch:" + rmName] = swB;
            if (snB) state.keys.bindings["send:" + rmName] = snB;
          },
        };
        closeDialog();
        navigate("#desktop");
      }
      return;
    }
  });

  /* Input / Change Delegation */
  document.addEventListener("input", function (ev) {
    var t = ev.target;
    if (t.id === "new-ws-name" && newWsForm) {
      newWsForm.name = t.value;
      var btn = document.querySelector("[data-newws-submit]");
      if (btn) btn.disabled = !t.value.trim();
      return;
    }
    if (t.id === "rules-search") { state.rules.query = t.value; renderMain(); var rs = document.getElementById("rules-search"); if (rs) { rs.focus(); rs.setSelectionRange(rs.value.length, rs.value.length); } return; }
    if (t.id === "addrule-search" && addRuleStep) { addRuleStep.query = t.value; renderDialog(); var ars = document.getElementById("addrule-search"); if (ars) { ars.focus(); ars.setSelectionRange(ars.value.length, ars.value.length); } return; }
    if (t.hasAttribute("data-focus-range")) {
      var fk = t.getAttribute("data-focus-range");
      state.focus[fk] = Number(t.value);
      renderMain();
      return;
    }
    if (t.hasAttribute("data-focus-custom-color")) { state.focus.customColor = t.value; renderMain(); return; }
    if (t.hasAttribute("data-focus-ignore")) { state.focus.ignore = t.value.split("\n").map(function (s) { return s.trim(); }).filter(Boolean); return; }
    if (t.hasAttribute("data-bar-field")) {
      var bk = t.getAttribute("data-bar-field");
      var pr = getActiveBarPreset();
      if (!pr.readOnly) {
        pr.values[bk] = Number(t.value);
        var out = t.nextElementSibling;
        var def = BAR_PRESET_SECTIONS.reduce(function (a, s) { return a.concat(s.fields); }, []).find(function (f) { return f.key === bk; });
        if (out && def) out.textContent = formatVal(pr.values[bk], def.step, def.unit);
        var min = Number(t.min), max = Number(t.max);
        t.style.setProperty("--p", ((pr.values[bk] - min) / (max - min) * 100) + "%");
        var pvBar = document.querySelector("#dialog-root .nx-studio-preview-bar");
        if (pvBar) pvBar.innerHTML = renderLiveBarPreview(primaryDisplay(), pr.values, true);
        renderMain();
      }
      return;
    }
    if (t.hasAttribute("data-tiling-num")) {
      var tk = t.getAttribute("data-tiling-num");
      var n = Number(t.value);
      if (Number.isFinite(n)) {
        state.tiling[tk] = n;
        if (tk === "innerH" && state.tiling.innerLinked) state.tiling.innerV = n;
        if (tk === "outerTop" && state.tiling.outerLinked) { state.tiling.outerRight = n; state.tiling.outerBottom = n; state.tiling.outerLeft = n; }
        renderMain();
      }
      return;
    }
    if (t.hasAttribute("data-disp-gap-field")) {
      var pd = t.getAttribute("data-disp-gap-field").split(":");
      var d = findDisplay(pd[0]);
      if (d && d.ownGaps) {
        d.ownGaps[pd[1]] = t.value === "" ? null : Number(t.value);
        renderMain();
      }
      return;
    }
    if (t.hasAttribute("data-event-cmd")) {
      state.events[t.getAttribute("data-event-cmd")].command = t.value;
      return;
    }
    if (t.hasAttribute("data-zone-gap") && activeZoneDraft) {
      activeZoneDraft.spacing = Math.max(0, Number(t.value) || 0);
      renderDialog();
      return;
    }
  });

  document.addEventListener("change", function (ev) {
    var t = ev.target;
    if (t.hasAttribute("data-ws-display")) {
      var w = state.workspaces.find(function (x) { return x.name === t.getAttribute("data-ws-display"); });
      if (w) { w.display = t.value; render(); }
      return;
    }
    if (t.hasAttribute("data-ws-digit")) {
      var wn = t.getAttribute("data-ws-digit");
      if (t.value) { state.keys.bindings["switch:" + wn] = "⌥" + t.value; state.keys.bindings["send:" + wn] = "⌥⇧" + t.value; }
      else { delete state.keys.bindings["switch:" + wn]; delete state.keys.bindings["send:" + wn]; }
      render(); return;
    }
    if (t.hasAttribute("data-disp-bar-layout")) {
      var d = findDisplay(t.getAttribute("data-disp-bar-layout"));
      if (d) { d.barLayout = t.value; render(); }
      return;
    }
    if (t.hasAttribute("data-tiling-field")) { state.tiling[t.getAttribute("data-tiling-field")] = t.value; renderMain(); return; }
    if (t.hasAttribute("data-bar-preset-select")) { state.bar.activePreset = t.value; render(); return; }
    if (t.hasAttribute("data-ai-interval")) { state.bar.aiUsage.intervalMinutes = Number(t.value); return; }
    if (t.hasAttribute("data-rule-change")) {
      var pr = t.getAttribute("data-rule-change").split(":");
      if (pr[1] === "layout") {
        state.rules.items = state.rules.items.filter(function (x) { return x.key !== pr[0]; });
        state.rules.openId = null;
        showToast("Removed rule");
      } else {
        var item = state.rules.items.find(function (x) { return x.key === pr[0]; });
        if (item) item.kind = pr[1];
      }
      render(); return;
    }
    if (t.hasAttribute("data-addrule-choice") && addRuleStep) { addRuleStep.choice = t.value; renderDialog(); return; }
    if (t.hasAttribute("data-newws-disp") && newWsForm) { newWsForm.display = t.value; return; }
    if (t.hasAttribute("data-newws-pos") && newWsForm) { newWsForm.position = Number(t.value); return; }
    if (t.hasAttribute("data-newws-nokeys") && newWsForm) { newWsForm.digit = t.checked ? null : (freeDigits()[0] || null); renderDialog(); return; }
  });

  /* Drag and Drop: Reorder Workspaces in Nav + Move Workspace Chips between Displays */
  document.addEventListener("dragstart", function (ev) {
    var row = ev.target.closest("[data-ws-row]");
    if (row) { dragWsName = row.getAttribute("data-ws-row"); ev.dataTransfer.effectAllowed = "move"; return; }
    var chip = ev.target.closest("[data-chip-ws]");
    if (chip) { dragShelfWs = chip.getAttribute("data-chip-ws"); ev.dataTransfer.effectAllowed = "move"; return; }
  });

  document.addEventListener("dragover", function (ev) {
    if (dragWsName) {
      var row = ev.target.closest("[data-ws-row]");
      if (row) { ev.preventDefault(); document.querySelectorAll(".nx-nav-item.drop").forEach(function (e) { e.classList.remove("drop"); }); row.classList.add("drop"); }
    }
    if (dragShelfWs) {
      var shelf = ev.target.closest("[data-shelf-display]");
      if (shelf) { ev.preventDefault(); document.querySelectorAll(".nx-mon-shelf.drop").forEach(function (e) { e.classList.remove("drop"); }); shelf.classList.add("drop"); }
    }
  });

  document.addEventListener("drop", function (ev) {
    if (dragWsName) {
      var row = ev.target.closest("[data-ws-row]");
      if (row) {
        ev.preventDefault();
        var from = state.workspaces.findIndex(function (w) { return w.name === dragWsName; });
        var to = Number(row.getAttribute("data-ws-index"));
        dragWsName = null;
        reorderWorkspace(from, to);
        return;
      }
    }
    if (dragShelfWs) {
      var shelf = ev.target.closest("[data-shelf-display]");
      if (shelf) {
        ev.preventDefault();
        var dispId = shelf.getAttribute("data-shelf-display");
        var wsName = dragShelfWs;
        dragShelfWs = null;
        moveWorkspaceToDisplay(wsName, dispId);
        return;
      }
    }
  });

  document.addEventListener("dragend", function () {
    dragWsName = null; dragShelfWs = null;
    document.querySelectorAll(".drop").forEach(function (e) { e.classList.remove("drop"); });
  });

  /* Keyboard Support (Esc closes dialogs/menus, Alt+Up/Down reorders Workspaces, Key recording) */
  document.addEventListener("keydown", function (ev) {
    if (state.keys.recording) { handleKeyCapture(ev); return; }

    if (ev.key === "Escape") {
      if (openMenus.length) { closeAllMenus(); return; }
      if (route.dialog) { closeDialog(); return; }
    }

    if (ev.altKey && (ev.key === "ArrowUp" || ev.key === "ArrowDown") && route.page === "workspace") {
      var curIdx = state.workspaces.findIndex(function (w) { return w.name === route.param; });
      if (curIdx >= 0) {
        ev.preventDefault();
        reorderWorkspace(curIdx, curIdx + (ev.key === "ArrowUp" ? -1 : 1));
      }
    }
  });

  window.addEventListener("hashchange", function () { parseHash(); render(); });
  window.addEventListener("resize", function () {
    positionTopThumb();
    if (route.page === "desktop" || route.page === "display" || route.page === "workspace" || route.page === "disconnected") {
      renderMain();
    }
  });

  /* Boot */
  parseHash();
  render();
})();
