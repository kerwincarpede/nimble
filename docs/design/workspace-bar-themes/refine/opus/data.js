/* Sample data and theme tokens for the refined Monolith and Ember themes.
   Palette variants are palettes.json verbatim; the base palettes are themes.ts. */

const DISPLAYS = {
  mac: { id: "mac", name: "Built-in Retina Display", short: "MacBook Pro 14″", w: 1512, h: 982, notch: { w: 185, h: 32 } },
  ext: { id: "ext", name: "HISENSE", short: "HISENSE 4K", w: 1920, h: 1080, notch: null },
};

/* Six Workspaces; the MacBook shows 1, the HISENSE shows 4. */
const WORKSPACES = [
  { name: "1", windows: [
    { app: "Ghostty", kind: "term", title: "nimble — zsh", x: 0, y: 0, w: 0.5, h: 1 },
    { app: "Zed", kind: "code", title: "BarFace.tsx — nimble", x: 0.5, y: 0, w: 0.5, h: 1 },
  ] },
  { name: "2", windows: [
    { app: "Arc", kind: "web", title: "Workspace bar themes · Nimble", x: 0, y: 0, w: 0.62, h: 1 },
    { app: "Slack", kind: "chat", title: "#nimble", x: 0.62, y: 0, w: 0.38, h: 1 },
  ] },
  { name: "3", windows: [{ app: "Notes", kind: "notes", title: "Bar ideas", x: 0.12, y: 0.04, w: 0.76, h: 0.92 }] },
  { name: "4", windows: [
    { app: "Linear", kind: "web", title: "NIM-371 Workspace bar themes", x: 0.05, y: 0.05, w: 0.55, h: 0.88 },
    { app: "Mail", kind: "notes", title: "Inbox", x: 0.63, y: 0.05, w: 0.32, h: 0.56 },
  ] },
  { name: "5", windows: [] },
  { name: "6", windows: [] },
];

const APP_TINT = {
  Ghostty: ["#2b2f3a", "#9db4ff"], Zed: ["#20303a", "#7fd0ff"], Arc: ["#3a2433", "#ff9ccf"], Slack: ["#33263c", "#e2a8ff"],
  Notes: ["#3a3322", "#ffd479"], Linear: ["#262a42", "#a9b2ff"], Mail: ["#1f3040", "#8fc8ff"], Nimble: ["#23262d", "#c9ccd3"],
};

/* AI usage, from the brief's sample data. `pace` is the share left at even use. */
const AI = {
  checked: "Checked 2 min ago",
  accounts: [
    { prov: "claude", name: "Claude · Personal", plan: "Max 5x", limits: [
      { n: "Session 5 h", left: 58, pace: 70, reset: "2 h 10 min", warn: "12% behind pace · runs out at 11:20, before its 11:51 reset" },
      { n: "Weekly", left: 72, pace: 45, reset: "3 d 4 h" },
      { n: "Weekly · Sonnet", left: 90, pace: 45, reset: "3 d 4 h" },
    ] },
    { prov: "codex", name: "Codex · Work", plan: "Plus", resets: "2 resets available", limits: [
      { n: "Session 5 h", left: 100, pace: 96, reset: "4 h 48 min" },
      { n: "Weekly", left: 81, pace: 73, reset: "5 d 2 h" },
    ] },
    { prov: "copilot", name: "Copilot · Personal", plan: "Individual Pro", limits: [
      { n: "Premium interactions", left: 94, pace: 57, reset: "17 d" },
      { n: "Completions · Unlimited", unlimited: true },
    ] },
    { prov: "antigravity", name: "Antigravity · Personal", plan: "Pro", stale: "Checked 22 min ago", groups: [
      { g: "Gemini models", limits: [{ n: "Gemini 3 Pro", left: 90, pace: 64, reset: "3 h 12 min" }] },
      { g: "Claude models", limits: [{ n: "Claude Sonnet", left: 76, pace: 64, reset: "3 h 12 min" }] },
    ] },
  ],
};

/* The states the brief asks for, in one panel: 429 wait, under 10%, sign-in, Checking… */
const AI_STATES = {
  checked: "Checked 12 min ago",
  checking: true,
  accounts: [
    { prov: "claude", name: "Claude · Personal", plan: "Max 5x", stale: "Checked 12 min ago",
      note: "Claude is limiting usage checks, so Nimble is waiting.", next: "Next check at 10:52.", limits: [
        { n: "Session 5 h", left: 41, pace: 52, reset: "1 h 30 min", warn: "11% behind pace · runs out at 10:48, before its 11:11 reset" },
        { n: "Weekly", left: 66, pace: 45, reset: "3 d 3 h" },
      ] },
    { prov: "codex", name: "Codex · Work", plan: "Plus", resets: "No resets", limits: [
      { n: "Session 5 h", left: 46, pace: 40, reset: "3 h 02 min" },
      { n: "Weekly", left: 8, pace: 30, reset: "2 d 1 h", warn: "22% behind pace · runs out in 5 h, before its reset" },
    ] },
    { prov: "copilot", name: "Copilot · Personal", plan: "Individual Pro", signin: true,
      none: "No reading. Reconnect Personal on the Workspace bar page to check limits." },
  ],
};

/* Battery: 24 half-hour bars, oldest first. s: b on battery, c charging, l low, n no data. */
const BATTERY = {
  level: 84, power: "battery", status: "On battery · about 5 h 20 min left", chip: "On battery",
  history: [
    [92, "c"], [100, "c"], [100, "c"], [97, "b"], [93, "b"], [88, "b"], [0, "n"], [0, "n"], [84, "b"], [78, "b"], [71, "b"], [64, "b"],
    [57, "b"], [49, "b"], [40, "b"], [31, "b"], [22, "b"], [16, "l"], [28, "c"], [47, "c"], [66, "c"], [83, "c"], [91, "c"], [86, "b"],
  ],
  health: [["Maximum capacity", "92%", 92], ["Cycle count", "214"], ["Condition", "Normal"], ["Temperature", "31 °C"]],
  awake: "Keeping the display awake for 1 h 20 min", awakeKey: "⌥⇧K",
};
const BATTERY_CHARGING = { ...BATTERY, level: 62, power: "charging", status: "Charging · about 1 h 20 min until full", chip: "Charging" };
const BATTERY_LOW = { ...BATTERY, level: 14, power: "low", status: "On battery · about 40 min left", chip: "Low battery" };

const CPU = {
  now: 23, cores: 12, p: 8, e: 4,
  history: [18, 21, 17, 24, 31, 28, 22, 19, 26, 44, 61, 38, 27, 23, 20, 18, 22, 25, 21, 19, 24, 29, 33, 27, 22, 20, 18, 21, 25, 23],
  perCore: [41, 33, 28, 64, 22, 19, 26, 15, 9, 12, 7, 11],
  top: [["Zed", 8.4], ["Ghostty", 5.1], ["Arc", 4.2], ["WindowServer", 3.6], ["Slack", 2.2], ["Nimble", 1.1], ["Spotlight", 0.9], ["Mail", 0.6], ["Notes", 0.4], ["Finder", 0.2]],
};
const MEMORY = {
  used: 11.2, installed: 18, pct: 61, swap: "0.4 of 2 GB",
  parts: [["Apps", 6.9], ["Wired", 2.1], ["Compressed", 0.9], ["Cached files", 1.3]],
  history: [10.1, 10.3, 10.2, 10.6, 10.9, 11.4, 11.8, 11.5, 11.2, 11.0, 11.1, 11.3, 11.6, 11.4, 11.2, 11.1, 11.0, 11.2, 11.4, 11.3, 11.1, 11.0, 11.2, 11.3, 11.2, 11.1, 11.2, 11.3, 11.2, 11.2],
  top: [["Arc", 2.4], ["Zed", 1.6], ["Slack", 1.1], ["WindowServer", 0.9], ["Ghostty", 0.6], ["Mail", 0.5], ["Notes", 0.3], ["Nimble", 0.2], ["Finder", 0.2], ["Spotlight", 0.1]],
};
const SOUND = { output: "MacBook Pro Speakers", level: 40, outputs: [["laptop", "MacBook Pro Speakers"], ["phones", "AirPods Pro"], ["display", "HISENSE"]] };

/* Base palettes (themes.ts) and palettes.json variants. */
const PALETTES = {
  m: {
    Obsidian: {
      dark: { surface: "#14161b", panel: "#14161b", accent: "#ecedef", onAccent: "#0b0c10", ink: "#ecedef", inkMuted: "#a3a6ad", segment: "#000000", segmentHigh: "#000000", ok: "#5cd6a0", warn: "#f0b470", bad: "#ec7a80" },
      light: { surface: "#ffffff", panel: "#ffffff", accent: "#0e1014", onAccent: "#ffffff", ink: "#0e1014", inkMuted: "#5b5e66", segment: "#000000", segmentHigh: "#000000", ok: "#15804f", warn: "#9c5412", bad: "#b8283e" },
    },
    Lagoon: { dark: { surface: "#0c1924", panel: "#142938", accent: "#65e3cb", ink: "#e5f7fd", inkMuted: "#aabdc6", segment: "#1a393f", segmentHigh: "#234e4f" }, light: { surface: "#e3f2f4", panel: "#f6fdfd", accent: "#006b66", ink: "#102e37", inkMuted: "#50686e", segment: "#bfdcdd", segmentHigh: "#a8cfcf" } },
    Iris: { dark: { surface: "#161329", panel: "#26203e", accent: "#bba3ff", ink: "#f2ecff", inkMuted: "#b9b3c9", segment: "#302a4b", segmentHigh: "#413861" }, light: { surface: "#eee9fc", panel: "#faf8ff", accent: "#6536bf", ink: "#241c41", inkMuted: "#605a76", segment: "#d8ccf2", segmentHigh: "#cabaec" } },
    Glacier: { dark: { surface: "#101929", panel: "#192942", accent: "#86c7ff", ink: "#ebf4ff", inkMuted: "#b0bbca", segment: "#23354b", segmentHigh: "#2f4661" }, light: { surface: "#e2eefb", panel: "#f8fbff", accent: "#145aa5", ink: "#102443", inkMuted: "#516078", segment: "#c1d6ed", segmentHigh: "#acc8e5" } },
    Orchid: { dark: { surface: "#221425", panel: "#362037", accent: "#f1a4d9", ink: "#ffeefa", inkMuted: "#c7b4c3", segment: "#432b42", segmentHigh: "#583954" }, light: { surface: "#f8e8f4", panel: "#fff9fd", accent: "#9b316e", ink: "#35142e", inkMuted: "#6e5468", segment: "#e9cbdf", segmentHigh: "#e0b8d1" } },
    Lichen: { dark: { surface: "#131e19", panel: "#203329", accent: "#b8e48c", ink: "#eff9e9", inkMuted: "#b5c2b3", segment: "#2d3e2b", segmentHigh: "#3e5137" }, light: { surface: "#e6f1df", panel: "#f9fcf5", accent: "#386526", ink: "#1e311b", inkMuted: "#5b6a58", segment: "#cadbc1", segmentHigh: "#b9cdaf" } },
  },
  e: {
    Carbon: {
      dark: { surface: "#08090b", panel: "#111316", accent: "#ffad60", ink: "#faf7f4", inkMuted: "#b2b3bb", segment: "#1b1d21", segmentHigh: "#282b31", line: "#34373e", track: "#30333a", fill: "#1d2025", ok: "#76d7aa", warn: "#ffc270", bad: "#ff817a", pace: "#fff0da" },
      light: null,
    },
    Ember: {
      dark: { surface: "#15100d", panel: "#1d1612", accent: "#f4a259", onAccent: "#15100d", ink: "#f3e6d8", inkMuted: "#b9aa9b", segment: "#34271f", segmentHigh: "#413128", ok: "#8ab17d", warn: "#f4a259", bad: "#e76f51", pace: "#ffe1bf" },
      light: { surface: "#f3e9da", panel: "#f8f0e4", accent: "#e48f3a", onAccent: "#1e140e", ink: "#2a1d14", inkMuted: "#6e6158", segment: "#e6d3ba", segmentHigh: "#dcc5a7", ok: "#4f7a43", warn: "#a8590f", bad: "#c4512f", pace: "#2b1e16" },
    },
    Saffron: { dark: { surface: "#21150d", panel: "#332217", accent: "#ffc15c", ink: "#fff0d6", inkMuted: "#c6b6a1", segment: "#45311a", segmentHigh: "#5b4222" }, light: { surface: "#f7e6c9", panel: "#fff7e8", accent: "#985000", ink: "#38200c", inkMuted: "#705c4a", segment: "#e8cea9", segmentHigh: "#debf95" } },
    Garnet: { dark: { surface: "#231017", panel: "#391b25", accent: "#ff899c", ink: "#ffeaed", inkMuted: "#c8b0b5", segment: "#46232c", segmentHigh: "#5c2f3a" }, light: { surface: "#f8e2e5", panel: "#fff5f4", accent: "#a12546", ink: "#421424", inkMuted: "#77535e", segment: "#eac4cc", segmentHigh: "#e1b1bc" } },
    Copper: { dark: { surface: "#201411", panel: "#37211c", accent: "#ff9b70", ink: "#ffece3", inkMuted: "#c7b3ab", segment: "#442a20", segmentHigh: "#5a372a" }, light: { surface: "#f7e3d8", panel: "#fff7f0", accent: "#a63f18", ink: "#411c11", inkMuted: "#76594f", segment: "#eac9b9", segmentHigh: "#e2b8a6" } },
    Juniper: { dark: { surface: "#0f201e", panel: "#19332f", accent: "#61dfb6", ink: "#e6fff5", inkMuted: "#adc6be", segment: "#1c3f36", segmentHigh: "#245246" }, light: { surface: "#dcefe8", panel: "#f5fdf9", accent: "#006750", ink: "#10372c", inkMuted: "#506e65", segment: "#b9d9d0", segmentHigh: "#a3ccc0" } },
    Damson: { dark: { surface: "#21142a", panel: "#37203e", accent: "#e9a2ff", ink: "#fbeeff", inkMuted: "#c4b4c9", segment: "#412b4c", segmentHigh: "#553961" }, light: { surface: "#f1e3f5", panel: "#fdf6ff", accent: "#823198", ink: "#34173e", inkMuted: "#6c5574", segment: "#dfc7e6", segmentHigh: "#d4b5dd" } },
  },
};

/* Recommended focus opacity per variant and appearance (the colour is derived; see focusColour). */
const FOCUS_OPACITY = {
  m: { Obsidian: [50, 40], Lagoon: [55, 50], Iris: [55, 45], Glacier: [55, 45], Orchid: [50, 45], Lichen: [50, 45] },
  e: { Carbon: [40, 40], Ember: [45, 45], Saffron: [45, 45], Garnet: [45, 45], Copper: [45, 45], Juniper: [50, 45], Damson: [50, 45] },
};

const THEME_META = {
  m: { id: "monolith", name: "Monolith", base: "Obsidian", line: "Obsidian and smoked glass, crisp white ink. Calm enough to forget it is there.",
    defaults: { display: "ext", palette: "Obsidian" } },
  e: { id: "ember", name: "Ember", base: "Ember", line: "Warm, riced and mono: slanted segments on near-black, one hot block for where you are.",
    defaults: { display: "mac", palette: "Carbon" } },
};
