/* Monolith and Ember, refined: renderers and interactions. No dependencies. */
(() => {
"use strict";

const REDUCED = matchMedia("(prefers-reduced-motion: reduce)");
const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

/* ---------- colour ---------- */
const hex2rgb = (h) => { h = h.replace("#", ""); return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)); };
const rgb2hex = (r) => "#" + r.map((v) => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, "0")).join("");
const mix = (a, b, t) => { const x = hex2rgb(a), y = hex2rgb(b); return rgb2hex(x.map((v, i) => v + (y[i] - v) * t)); };

function palette(t, name, appearance) {
  const base = PALETTES[t][THEME_META[t].base][appearance] || PALETTES[t][THEME_META[t].base].dark;
  const own = PALETTES[t][name][appearance] || PALETTES[t][name].dark;
  const p = { ...base, line: undefined, track: undefined, fill: undefined, ...own };
  if (!own.onAccent) p.onAccent = lum(p.accent) > 0.36 ? "#0b0c10" : "#ffffff";
  if (!own.pace) p.pace = p.ink;
  return p;
}
function lum(h) { const [r, g, b] = hex2rgb(h).map((v) => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; }
/* The focus colour: Monolith's is its accent; Ember's is its accent eased toward its ink, so it glows rather than shouts. */
function focusColour(t, name, appearance) {
  const p = palette(t, name, appearance);
  return t === "m" ? p.accent : mix(p.accent, p.ink, appearance === "dark" ? 0.34 : 0.18);
}
function focusOpacity(t, name, appearance) { return FOCUS_OPACITY[t][name][appearance === "dark" ? 0 : 1]; }
function themeVars(t, name, appearance, op) {
  const p = palette(t, name, appearance);
  const v = {
    "--surface": p.surface, "--panel": p.panel, "--accent": p.accent, "--on-accent": p.onAccent, "--ink": p.ink, "--ink2": p.inkMuted,
    "--segment": p.segment, "--segment-hi": p.segmentHigh, "--ok": p.ok, "--warn": p.warn, "--bad": p.bad, "--pace": p.pace,
    "--sleeve-acc": appearance === "dark" ? p.accent : "#ecedef", "--sleeve-on": appearance === "dark" ? p.onAccent : "#0b0c10",
    "--focus": focusColour(t, name, appearance), "--focus-op": String((op ?? focusOpacity(t, name, appearance)) / 100),
  };
  if (p.line) v["--line"] = p.line;
  if (p.track) v["--track"] = p.track;
  if (p.fill) v["--fill"] = p.fill;
  return Object.entries(v).map(([k, x]) => `${k}:${x}`).join(";");
}

/* ---------- icons (16 grid) ---------- */
const I = {
  chip: '<rect x="4" y="4" width="8" height="8" rx="1.5"/><path d="M6.5 1.8v2M9.5 1.8v2M6.5 12.2v2M9.5 12.2v2M1.8 6.5h2M1.8 9.5h2M12.2 6.5h2M12.2 9.5h2"/>',
  mem: '<rect x="1.8" y="4.5" width="12.4" height="6.5" rx="1"/><path d="M4.5 11v2M8 11v2M11.5 11v2M5 7v1.5M8 7v1.5M11 7v1.5"/>',
  vol0: '<path d="M2.5 6.2h2.4L8.5 3.3v9.4L4.9 9.8H2.5z"/>',
  vol: '<path d="M2.5 6.2h2.4L8.5 3.3v9.4L4.9 9.8H2.5z"/><path d="M10.8 6.1a2.6 2.6 0 0 1 0 3.8"/><path d="M12.6 4.3a5.1 5.1 0 0 1 0 7.4"/>',
  mute: '<path d="M2.5 6.2h2.4L8.5 3.3v9.4L4.9 9.8H2.5z"/><path d="M11 6.3l3.4 3.4M14.4 6.3L11 9.7"/>',
  cup: '<path d="M3 5.5h7.8v3.6a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3z"/><path d="M10.8 6.6h.9a1.8 1.8 0 0 1 0 3.6h-.9"/><path d="M5.5 1.8v1.6M8.2 1.8v1.6"/>',
  warn: '<path d="M8 2.4l6.1 10.8H1.9z"/><path d="M8 6.6v3"/><circle class="f" cx="8" cy="11.4" r=".85"/>',
  tilesoff: '<rect x="2" y="2.5" width="5" height="5" rx="1"/><rect x="9" y="2.5" width="5" height="5" rx="1"/><rect x="2" y="9" width="5" height="5" rx="1"/><path d="M9.5 9.5l4 4M13.5 9.5l-4 4"/>',
  refresh: '<path d="M13 8a5 5 0 1 1-1.5-3.6"/><path d="M13.2 2.6v2.6h-2.6"/>',
  pin: '<path d="M9.8 2.2l4 4-1.6.6-2.6 2.6.3 3-1 1L2.6 7.1l1-1 3 .3 2.6-2.6z"/><path d="M5.2 10.8L2.2 13.8"/>',
  laptop: '<rect x="3" y="3.5" width="10" height="7" rx="1"/><path d="M1.5 12.5h13"/>',
  phones: '<path d="M2.8 11V8.5a5.2 5.2 0 0 1 10.4 0V11"/><rect x="2" y="9.5" width="3" height="4" rx="1"/><rect x="11" y="9.5" width="3" height="4" rx="1"/>',
  display: '<rect x="1.8" y="2.5" width="12.4" height="8.5" rx="1"/><path d="M6 13.5h4M8 11v2.5"/>',
  check: '<path d="M3.2 8.4l3 3 6.6-6.8"/>',
  left: '<path d="M10 3.5L5.5 8l4.5 4.5"/>', right: '<path d="M6 3.5l4.5 4.5L6 12.5"/>',
  claude: '<path d="M8 2v3.2M8 10.8V14M2 8h3.2M10.8 8H14M3.8 3.8l2.3 2.3M9.9 9.9l2.3 2.3M12.2 3.8L9.9 6.1M6.1 9.9l-2.3 2.3"/>',
  codex: '<path d="M8 1.9l5.3 3v6.2L8 14.1l-5.3-3V4.9z"/><path d="M5.6 6.6L7.4 8 5.6 9.4M8.6 9.6h2"/>',
  copilot: '<path d="M2.4 9.2c0-2.6 1.5-4.4 5.6-4.4s5.6 1.8 5.6 4.4c0 2.1-2.4 3.6-5.6 3.6S2.4 11.3 2.4 9.2z"/><path d="M6 8.6v1.2M10 8.6v1.2"/><path d="M5.2 4.9L4.6 3M10.8 4.9l.6-1.9"/>',
  antigravity: '<path d="M2.4 13.2L8 2.8l5.6 10.4"/><path d="M5.3 10.3c1.8-1.2 3.6-1.2 5.4 0"/>',
};
const icon = (name, cls = "") => `<svg class="ic ${cls}" viewBox="0 0 16 16" aria-hidden="true">${I[name]}</svg>`;
const batIcon = (level, power) => {
  const w = Math.max(1, Math.round(9.6 * level / 100));
  const bolt = power === "charging" ? '<path class="f" d="M8.4 5.1L6 8.4h1.8l-.6 2.6 2.5-3.4H7.9z" style="fill:var(--surface,#000);stroke:var(--surface,#000);stroke-width:.9"/><path class="f" d="M8.4 5.1L6 8.4h1.8l-.6 2.6 2.5-3.4H7.9z"/>' : "";
  return `<svg class="ic" viewBox="0 0 18 16" style="width:19px" aria-hidden="true"><rect x="1" y="4.2" width="13.6" height="7.6" rx="2.2"/><path d="M16.2 6.6v2.8" /><rect class="f" x="2.8" y="6" width="${w}" height="4" rx="1"/>${bolt}</svg>`;
};
/* The AI rings shipped in #380, refined: Monolith a smooth ring, Ember ten cells on the bar's slant.
   The pip marks the even-pace point when an account runs behind it. */
function aiRing(t, pct, { pace = null, behind = false, small = false } = {}) {
  const V = small ? 16 : 24, c = V / 2, r = small ? 6 : 10, sw = t === "e" ? (small ? 2.4 : 2.6) : (small ? 2 : 2.1);
  let arcs;
  if (t === "e") {
    const n = small ? 8 : 10, cell = 100 / n, gap = small ? 2.6 : 2.2, on = pct == null ? 0 : Math.max(pct > 0 ? 1 : 0, Math.round(pct / 100 * n));
    arcs = Array.from({ length: n }, (_, i) => `<circle class="${i < on ? "ar" : "tr"}" cx="${c}" cy="${c}" r="${r}" pathLength="100" stroke-dasharray="${cell - gap} ${100 - cell + gap}" stroke-dashoffset="${-(i * cell + gap / 2)}" transform="rotate(-90 ${c} ${c})"/>`).join("");
  } else {
    arcs = `<circle class="tr" cx="${c}" cy="${c}" r="${r}"/>` + (pct == null || pct === 0 ? "" : `<circle class="ar" cx="${c}" cy="${c}" r="${r}" pathLength="100" stroke-dasharray="${pct} 100" transform="rotate(-90 ${c} ${c})"/>`);
  }
  let pip = "";
  if (behind && pace != null) {
    const a = pace / 100 * 2 * Math.PI, x = c + r * Math.sin(a), y = c - r * Math.cos(a);
    pip = t === "e" ? `<rect class="pip" x="${x - 1.9}" y="${y - 1.9}" width="3.8" height="3.8" transform="rotate(45 ${x} ${y})"/>` : `<circle class="pip" cx="${x}" cy="${y}" r="${small ? 2 : 2.5}"/>`;
  }
  return `<svg class="ring${small ? " sm" : ""}" viewBox="0 0 ${V} ${V}" aria-hidden="true" style="stroke-width:${sw}">${arcs}${pip}</svg>`;
}
const appIcon = (app) => { const [bg, fg] = APP_TINT[app] || APP_TINT.Nimble; return `<i class="appicon" style="background:${bg};color:${fg}">${esc(app.slice(0, 1))}</i>`; };
const tone = (left) => left < 10 ? "bad" : left < 30 ? "warn" : "ok";
const val = (n, w = 2, unit = "%") => `<span class="v w${w}">${n}<u>${unit}</u></span>`;

/* ---------- capsules ---------- */
const KEYS = { ai: "A", battery: "B", cpu: "P", memory: "M", volume: "S", clock: "D", overview: "W" };
const CODES = Object.fromEntries(Object.entries(KEYS).map(([k, v]) => ["Key" + v, k]));
const kh = (k) => `<span class="kh" aria-hidden="true">${KEYS[k]}</span>`;

function aiItems() {
  return AI.accounts.map((a) => {
    const lim = (a.limits || a.groups[0].limits)[0];
    return { prov: a.prov, name: a.name.split(" · ")[0], left: lim.left, pace: lim.pace, behind: lim.pace > lim.left, stale: !!a.stale, limit: lim.n, reset: lim.reset };
  });
}
const shortReset = (r) => r.replace(/ (h|d|min)\b/g, (_, u) => (u === "min" ? "m" : u));
const shortLimit = (n) => n.replace(/^Session 5 h$/, "5 h");
function aiReading(t, s) {
  const items = s.aiItems || aiItems();
  const label = "AI usage: Claude 58% left, 12% behind pace, runs out at 11:20; Codex 100% left; Copilot 94% left; Antigravity 90% left, 22 min old";
  if ((s.aiMode || "provider") === "lowest") {
    const low = s.aiLowest ? { name: "Claude", limit: "Session 5 h", reset: "2 h 10 min", pace: null, behind: false, ...s.aiLowest } : items.reduce((m, x) => (x.left < m.left ? x : m), items[0]);
    const hint = low.reset ? `<small class="hint">${shortLimit(low.limit)} · ${shortReset(low.reset)}</small>` : "";
    return `<button class="rd ai lowest" data-peek="ai" aria-label="${label}" title="Lowest balance">${kh("ai")}<span class="ai-i" data-tone="${low.left == null ? "none" : tone(low.left)}"${low.stale ? " data-stale" : ""}${low.state ? ` data-state="${low.state}"` : ""}>${aiRing(t, low.left, { pace: low.pace, behind: low.behind, small: true })}${low.left == null ? "" : `<span class="nm2">${esc(low.name || "")}</span>`}${low.behind ? '<b class="behind" aria-hidden="true">↘</b>' : ""}${low.left == null ? '<span class="v">AI —</span>' : val(low.left)}${low.left == null ? "" : hint}</span></button>`;
  }
  return `<button class="rd ai" data-peek="ai" aria-label="${label}">${kh("ai")}${items.map((x) => `<span class="ai-i" data-tone="${x.left == null ? "none" : tone(x.left)}"${x.stale ? ' data-stale title="Checked 22 min ago"' : ""}${x.state ? ` data-state="${x.state}"` : ""}${x.behind ? " data-behind" : ""}><span class="emb">${aiRing(t, x.left, x)}${icon(x.prov)}</span>${x.left == null ? '<span class="v w2">—</span>' : val(x.left, x.left === 100 ? 3 : 2)}</span>`).join("")}</button>`;
}
const R = {
  cpu: (t, s) => { const n = s.cpu ?? CPU.now; const load = n == null ? "" : n >= 90 ? "very" : n >= 70 ? "high" : ""; return `<button class="rd cpu" data-peek="cpu" data-load="${load}" aria-label="${n == null ? "CPU unavailable" : `CPU: ${n}%`}">${kh("cpu")}${icon("chip")}${n == null ? '<span class="v w2">—</span>' : val(n)}</button>`; },
  memory: (t, s) => `<button class="rd mem" data-peek="memory" aria-label="Memory: ${MEMORY.pct}% used">${kh("memory")}${icon("mem")}${s.narrow ? "" : val(s.mem ?? MEMORY.pct)}</button>`,
  battery: (t, s) => { const b = s.bat || { level: 84, power: "battery" }; return `<button class="rd bat" data-peek="battery" data-power="${b.power}" aria-label="Battery ${b.level}%">${kh("battery")}${batIcon(b.level, b.power)}${val(b.level, b.level === 100 ? 3 : 2)}</button>`; },
  volume: (t, s) => { const m = s.muted; const lv = s.vol ?? SOUND.level; return `<button class="rd vol" data-peek="volume" ${m ? "data-muted" : ""} aria-label="Volume ${lv}%${m ? ", muted" : ""}">${kh("volume")}${icon(m ? "mute" : lv === 0 ? "vol0" : "vol")}${val(lv)}</button>`; },
  clock: (t, s) => `<button class="rd clk" data-peek="clock" aria-label="Monday 14 December, 09:41">${kh("clock")}${s.narrow ? "" : '<span class="d">Mon 14 Dec</span>'}<span class="t">09:41</span></button>`,
  cup: () => `<button class="rd cup" aria-label="Let the display sleep" title="Display is kept awake. Click to let it sleep.">${icon("cup")}</button>`,
  ai: aiReading,
};
function capsHTML(t, s, ids, side) {
  const groups = []; let prev;
  const KIND = { frontApp: "app", ai: "ai", cpu: "system", memory: "system", cup: "device", battery: "device", volume: "device", clock: "clock" };
  for (const id of ids) { const k = KIND[id]; if (k === prev && k !== "app") groups[groups.length - 1].push(id); else groups.push([id]); prev = k; }
  return groups.map((g) => {
    if (g[0] === "frontApp") {
      if (!s.front) return "";
      return `<div class="cap app" data-kind="app" title="${esc(s.front)}">${appIcon(s.front)}${s.narrow ? "" : `<span class="nm">${esc(s.front)}</span>`}</div>`;
    }
    return `<div class="cap" data-kind="${KIND[g[0]]}">${g.map((id) => R[id](t, s)).join("")}</div>`;
  }).join("") + (side === "end" && s.error ? `<div class="cap err" role="alert" title="${esc(s.error)}">${icon("warn")}${s.errorIcon ? "" : `<span class="msg">${esc(s.error)}</span>`}</div>` : "");
}

/* ---------- Workspaces ---------- */
function slotStates(cur, other, list = WORKSPACES) {
  return list.map((w) => ({ name: w.name, n: w.windows.length, s: w.name === cur ? "current" : w.name === other ? "elsewhere" : w.windows.length ? "occupied" : "empty" }));
}
function slotHTML(x) {
  const pos = x.s === "current" ? "Current on this display. " : x.s === "elsewhere" ? "Showing on another display. " : "";
  const tip = `Workspace ${x.name} · ${pos}${x.n} ${x.n === 1 ? "window" : "windows"}`;
  return `<button class="slot" data-ws="${x.name}" data-s="${x.s}" ${x.s === "current" ? 'data-peek="overview" aria-current="true" aria-haspopup="dialog"' : 'data-peek="overview"'} aria-label="Workspace ${x.name}" title="${tip}">${x.s === "current" ? kh("overview") : ""}<span>${x.name}</span>${x.s === "occupied" ? '<i class="dot" aria-hidden="true"></i>' : ""}</button>`;
}
function limitSlots(slots) {
  if (slots.length <= 10) return { shown: slots, more: 0 };
  const first = slots.filter((x) => x.s === "current" || x.s === "elsewhere");
  const rest = slots.filter((x) => !first.includes(x));
  const shown = [...first, ...rest].slice(0, 9).sort((a, b) => Number(a.name) - Number(b.name));
  return { shown, more: slots.length - 9 };
}
const moreHTML = (n) => `<button class="slot more" data-peek="overview" aria-haspopup="dialog" aria-label="${n} more Workspaces">+${n}</button>`;

/* ---------- geometry ---------- */
function geometry(t, c) {
  const D = DISPLAYS[c.display];
  const hw = !!D.notch;
  const top = c.edge === "top";
  let mode = "centre";
  if (hw && top && c.notch !== "off") mode = "split";
  else if (c.notch === "on") mode = "split";
  else if (hw && top && c.notch === "off") mode = "beside";
  const drawn = mode === "split" && !(hw && top);
  const cam = { w: 185, h: 32 };
  const row = t === "m" ? 32 : (mode === "split" || (hw && top)) ? 32 : 28;
  return { D, hw, top, mode, drawn, cam, row, W: D.w, H: D.h };
}

function barHTML(t, c, s) {
  const g = geometry(t, c);
  const { W, cam, row, mode } = g;
  const camL = W / 2 - cam.w / 2, camR = W / 2 + cam.w / 2;
  const all = s.slots;
  const { shown, more } = limitSlots(all);
  const items = shown.map(slotHTML);
  if (more) items.push(moreHTML(more));
  const managing = s.managing !== false;
  const off = `<span class="slot" role="img" aria-label="Window management is off. Turn it on from Workspaces in Nimble." title="Window management is off. Turn it on from Workspaces in Nimble." style="width:30px">${icon("tilesoff")}</span>`;
  let ws = "";
  if (mode === "split") {
    const half = Math.ceil(items.length / 2);
    const L = managing ? items.slice(0, half) : [off], Rr = managing ? items.slice(half) : [];
    if (t === "m") {
      const n = Math.max(L.length, Rr.length);
      const side = 8 + n * 26 + Math.max(0, n - 1) * 2 + 6;
      ws = `<div class="sleeve" style="left:${camL - side}px;width:${cam.w + 2 * side}px"></div>`
        + `<nav class="wsg" aria-label="Workspaces, left of the camera" style="right:${W - (camL - 8)}px">${L.join("")}</nav>`
        + `<nav class="wsg" aria-label="Workspaces, right of the camera" style="left:${camR + 8}px">${Rr.join("")}</nav>`;
    } else {
      const capW = cam.w + 14;
      ws = `<div class="ecap" style="left:${W / 2 - capW / 2}px;width:${capW}px"></div>`
        + `<nav class="wsg" aria-label="Workspaces, left of the camera" style="right:${W - (W / 2 - capW / 2 - 8)}px">${L.join("")}</nav>`
        + (Rr.length ? `<nav class="wsg" aria-label="Workspaces, right of the camera" style="left:${W / 2 + capW / 2 + 8}px">${Rr.join("")}</nav>` : "");
    }
  } else if (mode === "beside") {
    const body = managing ? items.join("") : off;
    ws = t === "m" ? `<nav class="wscap cap" aria-label="Workspaces" style="right:${W - (camL - 10)}px">${body}</nav>`
      : `<nav class="wsg" aria-label="Workspaces" style="right:${W - (camL - 10)}px">${body}</nav>`;
  } else {
    const body = managing ? items.join("") : off;
    ws = t === "m" ? `<nav class="wstab" aria-label="Workspaces" style="left:50%;transform:translateX(-50%)">${body}</nav>`
      : `<nav class="wsg" aria-label="Workspaces" style="left:50%;transform:translateX(-50%)">${body}</nav>`;
  }
  const start = ["frontApp", ...(s.aiOn === false ? [] : ["ai"])];
  const end = [...(s.sys ? ["cpu", "memory"] : []), ...(s.awake ? ["cup"] : []), "battery", "volume", "clock"];
  return `<div class="bar" data-edge="${c.edge}" data-row="${row}" style="--row:${row}px" data-mode="${mode}">`
    + `<div class="zone start">${capsHTML(t, s, start, "start")}</div>`
    + ws
    + `<div class="zone end">${capsHTML(t, s, end, "end")}</div></div>`;
}

/* ---------- wallpaper ---------- */
let wpId = 0;
function wallpaper(t, p, appearance, W, H) {
  const id = "w" + (++wpId);
  const dark = appearance === "dark";
  if (t === "m") {
    const bg1 = dark ? mix(p.surface, "#000000", 0.25) : "#ebe8e2", bg2 = dark ? "#050607" : "#c9c4ba";
    const glow = dark ? mix(p.accent, "#000000", 0.55) : "#ffffff";
    const slab = dark ? "#0c0d10" : "#ddd8cf", lit = dark ? mix(p.accent, "#ffffff", 0.3) : "#fbfaf7", shade = dark ? "#000000" : "#a39d92";
    const slabs = [[0.18, 0.22, 0.14, 0.86], [0.58, 0.12, 0.11, 0.96], [0.79, 0.34, 0.08, 0.74]];
    return `<svg viewBox="0 0 1600 1000" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><defs>
<linearGradient id="${id}b" x1="0" y1="0" x2="0.4" y2="1"><stop offset="0" stop-color="${bg1}"/><stop offset="1" stop-color="${bg2}"/></linearGradient>
<radialGradient id="${id}g" cx=".66" cy=".18" r=".75"><stop offset="0" stop-color="${glow}" stop-opacity="${dark ? 0.55 : 0.9}"/><stop offset="1" stop-color="${glow}" stop-opacity="0"/></radialGradient>
<linearGradient id="${id}s" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="${lit}" stop-opacity="${dark ? 0.22 : 0.9}"/><stop offset=".08" stop-color="${slab}"/><stop offset="1" stop-color="${shade}" stop-opacity="${dark ? 1 : 0.5}"/></linearGradient>
<linearGradient id="${id}f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${shade}" stop-opacity="0"/><stop offset="1" stop-color="${shade}" stop-opacity="${dark ? 0.8 : 0.25}"/></linearGradient>
<filter id="${id}n"><feTurbulence type="fractalNoise" baseFrequency=".9" numOctaves="2" stitchTiles="stitch"/><feColorMatrix values="0 0 0 0 .5  0 0 0 0 .5  0 0 0 0 .5  0 0 0 ${dark ? 0.05 : 0.07} 0"/></filter></defs>
<rect width="1600" height="1000" fill="url(#${id}b)"/><rect width="1600" height="1000" fill="url(#${id}g)"/>
${slabs.map(([x, y, w, h]) => { const X = x * 1600, Y = y * 1000, Wd = w * 1600, Hd = h * 1000; return `<path d="M${X} ${Y + 18}L${X + Wd} ${Y}V${Y + Hd}L${X} ${Y + Hd}Z" fill="url(#${id}s)"/><path d="M${X} ${Y + 18}L${X + Wd} ${Y}" stroke="${lit}" stroke-opacity="${dark ? 0.35 : 0.9}" stroke-width="1.5"/><path d="M${X + Wd} ${Y + Hd}L${X + Wd + Wd * 1.6} ${1000}H${X + Wd * 0.2}Z" fill="${shade}" opacity="${dark ? 0.35 : 0.12}"/>`; }).join("")}
<rect y="620" width="1600" height="380" fill="url(#${id}f)"/><rect width="1600" height="1000" filter="url(#${id}n)"/></svg>`;
  }
  const sky1 = dark ? mix(p.surface, "#000000", 0.2) : mix(p.surface, "#ffffff", 0.3), sky2 = dark ? mix(p.accent, p.surface, 0.72) : mix(p.accent, "#ffffff", 0.62);
  const dune = (i) => dark ? mix(p.segment, p.surface, 0.15 + i * 0.22) : mix(p.segment, p.surface, 0.1 + i * 0.25);
  const rim = dark ? p.accent : mix(p.accent, "#ffffff", 0.2);
  const rows = [0.56, 0.66, 0.77, 0.9];
  const paths = rows.map((y, i) => {
    const Y = y * 1000, a = 1600 / (2 + i);
    let d = `M0 ${Y}`;
    for (let x = 0; x < 1700; x += a) { const crest = Y - 70 + i * 6; d += ` L${x + a * 0.62} ${crest} L${x + a * 0.72} ${crest + 4} Q${x + a * 0.86} ${Y + 6} ${x + a} ${Y}`; }
    d += ` V1000 H0Z`;
    let ridge = "";
    for (let x = 0; x < 1700; x += a) { const crest = Y - 70 + i * 6; ridge += `M${x + a * 0.18} ${Y - 4} L${x + a * 0.62} ${crest} `; }
    return `<path d="${d}" fill="${dune(i)}"/><path d="${ridge}" fill="none" stroke="${rim}" stroke-opacity="${dark ? 0.32 - i * 0.06 : 0.5 - i * 0.08}" stroke-width="${1.6 - i * 0.2}"/>`;
  }).join("");
  return `<svg viewBox="0 0 1600 1000" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><defs>
<linearGradient id="${id}k" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${sky1}"/><stop offset=".55" stop-color="${sky2}"/><stop offset="1" stop-color="${sky1}"/></linearGradient>
<radialGradient id="${id}u" cx=".72" cy=".5" r=".22"><stop offset="0" stop-color="${p.accent}" stop-opacity="${dark ? 0.55 : 0.5}"/><stop offset="1" stop-color="${p.accent}" stop-opacity="0"/></radialGradient>
<filter id="${id}n"><feTurbulence type="fractalNoise" baseFrequency=".85" numOctaves="2" stitchTiles="stitch"/><feColorMatrix values="0 0 0 0 .5  0 0 0 0 .4  0 0 0 0 .3  0 0 0 ${dark ? 0.06 : 0.07} 0"/></filter></defs>
<rect width="1600" height="1000" fill="url(#${id}k)"/><rect width="1600" height="1000" fill="url(#${id}u)"/><circle cx="1152" cy="500" r="46" fill="${p.accent}" opacity="${dark ? 0.55 : 0.45}"/>
${paths}<rect width="1600" height="1000" filter="url(#${id}n)"/></svg>`;
}

/* ---------- windows ---------- */
function bodyFor(kind, app) {
  if (kind === "term") return `<p><span class="k3">~/dev/nimble</span> <span class="k2">feat/workspace-bar-redesign</span></p><p>❯ cargo test --manifest-path src-tauri/Cargo.toml</p><p>running 412 tests</p><p>test bar::styles::ember_notch_cap ... <span class="k3">ok</span></p><p>test bar::themes::focus_opacity ... <span class="k3">ok</span></p><p>test result: <span class="k3">ok</span>. 412 passed; 0 failed</p><p>❯ <span style="opacity:.5">▍</span></p>`;
  if (kind === "code") return `<p><span class="k1">export function</span> <span class="k2">BarFace</span>({ state }) {</p><p>&nbsp;&nbsp;<span class="k1">const</span> peek = <span class="k2">usePeek</span>(<span class="k4">140</span>, <span class="k4">280</span>);</p><p>&nbsp;&nbsp;<span class="k1">const</span> notch = display.<span class="k2">notch</span> ?? <span class="k3">"auto"</span>;</p><p>&nbsp;&nbsp;<span class="k1">return</span> &lt;<span class="k2">Bar</span> notch={notch} /&gt;;</p><p>}</p><span class="ln" style="width:62%"></span><span class="ln" style="width:44%"></span><span class="ln" style="width:70%"></span>`;
  if (kind === "web") return `<div class="webhead"><span></span><span></span><span></span></div><div class="cards"><i></i><i></i><i></i></div><span class="ln" style="width:88%"></span><span class="ln" style="width:76%"></span><span class="ln" style="width:81%"></span><span class="ln" style="width:58%"></span>`;
  if (kind === "chat") return `<div class="msgs">${["#e2a8ff", "#8fc8ff", "#ffd479", "#9db4ff"].map((c, i) => `<p><i style="background:${c}"></i><span class="ln" style="width:${[72, 54, 80, 40][i]}%"></span></p>`).join("")}</div>`;
  return `<span class="ln" style="width:42%;height:10px"></span><span class="ln" style="width:88%"></span><span class="ln" style="width:76%"></span><span class="ln" style="width:81%"></span><span class="ln" style="width:58%"></span><span class="ln" style="width:90%"></span><span class="ln" style="width:67%"></span>`;
}
function windowsHTML(t, c, ws, g, light) {
  const top = c.edge === "top" ? g.row + 8 : (g.hw ? 32 : 25) + 8;
  const bot = c.edge === "bottom" ? g.row + 8 : 8;
  const L = 8, AW = g.W - 16, AH = g.H - top - bot, gap = 8;
  let ring = "";
  const wins = ws.windows.map((w, i) => {
    const x = L + w.x * AW + (w.x > 0 ? gap / 2 : 0), y = top + w.y * AH;
    const wd = w.w * AW - (w.x > 0 ? gap / 2 : 0) - (w.x + w.w < 0.999 ? gap / 2 : 0), ht = w.h * AH;
    if (i === 0) ring = `<div class="focusring" style="--win-r:${t === "e" ? 6 : 10}px;left:${x}px;top:${y}px;width:${wd}px;height:${ht}px"></div>`;
    return `<div class="win${i === 0 ? " front" : ""}${light ? " light-win" : ""}" data-kind="${w.kind}" style="left:${x}px;top:${y}px;width:${wd}px;height:${ht}px;--win-r:${t === "e" ? 6 : 10}px"><div class="tb"><span class="tl"><i></i><i></i><i></i></span><b>${esc(w.app)}</b><span>${esc(w.title)}</span></div><div class="body">${bodyFor(w.kind, w.app)}</div></div>`;
  }).join("");
  return wins + ring;
}
function menubarHTML(g) {
  const h = g.hw ? 32 : 25;
  return `<div class="menubar" style="height:${h}px"><b></b><b>Ghostty</b><span>Shell</span><span>Edit</span><span>View</span><span>Window</span>${g.hw ? `<span class="gap" style="width:${g.cam.w + 40}px"></span>` : ""}<span class="r"><span>Mon 14 Dec 09:41</span></span></div>`;
}

/* ---------- panels ---------- */
const PANEL_W = { ai: 400, cpu: 380, memory: 380, battery: 340, volume: 320, clock: 312, overview: 720 };
const TITLES = { ai: "AI usage", cpu: "CPU", memory: "Memory", battery: "Battery", volume: "Sound", clock: "Clock", overview: "Workspaces overview" };
const ORDER = ["ai", "overview", "cpu", "memory", "battery", "volume", "clock"];

function meter(t, left, pace) {
  if (t === "e") {
    const n = 14, on = Math.round(left / 100 * n);
    return `<div class="meter" aria-hidden="true">${Array.from({ length: n }, (_, i) => `<i class="${i < on ? "on" : ""}"></i>`).join("")}${pace != null ? `<span class="pc" style="left:${pace}%"></span>` : ""}</div>`;
  }
  return `<div class="meter" aria-hidden="true"><span class="fl" style="width:${left}%"></span>${pace != null ? `<span class="pc" style="left:${pace}%"></span>` : ""}</div>`;
}
function head(kind, sub, actions = "") {
  return `<div class="ph"><h3 class="pt" tabindex="-1">${TITLES[kind]}</h3><p class="ps">${sub}</p><div class="pa">${actions}<button class="btn pin" data-unpin title="Pinned. Click to unpin, or press Esc.">${icon("pin")}<span class="pinlbl">Pinned</span></button></div></div>`;
}
function keysFoot(kind, order) {
  const i = order.indexOf(kind);
  const prev = order[(i - 1 + order.length) % order.length], next = order[(i + 1) % order.length];
  return `<div class="keys"><span><kbd>←</kbd> ${TITLES[prev]}</span><span><kbd>→</kbd> ${TITLES[next]}</span><span class="sp"><kbd>⌥${KEYS[kind]}</kbd> or <kbd>esc</kbd> closes</span></div>`;
}
function limitRow(t, l) {
  if (l.unlimited) return `<div class="ai-row" aria-label="${l.n}: no limit"><span class="ln" style="grid-column:span 2">${l.n}</span><span class="lf muted">—</span><span class="rt">—</span></div>`;
  const tn = tone(l.left); const behind = l.pace - l.left;
  const aria = `${l.n}: ${l.left}% left${behind > 0 ? `, ${behind}% behind pace` : ""}`;
  return `<div class="ai-row" data-tone="${tn}" aria-label="${aria}"><span class="ln">${l.n}</span>${meter(t, l.left, l.pace)}<span class="lf"><b>${l.left}%</b></span><span class="rt">${l.reset}</span></div>`
    + (l.warn ? `<p class="ai-warn">${icon("warn")}<span>${l.warn[0].toUpperCase() + l.warn.slice(1)}</span></p>` : "");
}
function aiPanel(t, data = AI) {
  if (data === "none") return head("ai", "Checked at an unknown time")
    + `<p style="margin:0 0 6px">Add accounts to check on the <a href="#" style="color:var(--accent)">Workspace bar page</a>.</p><p class="muted" style="margin:0;font-size:11.5px">On Linux: Nimble uses your sign-ins on this computer.</p>`;
  const refresh = data.checking ? `<button class="btn" disabled aria-busy="true"><span class="spin"></span>Checking…</button>` : `<button class="btn">${icon("refresh")}Refresh</button>`;
  return head("ai", data.checked, refresh)
    + `<div class="ai-cols"><span>Limit</span><span></span><span>Left</span><span>Resets in</span></div>`
    + data.accounts.map((a) => `<section class="ai-acct"><div class="ai-ah">${icon(a.prov)}<b>${a.name}</b><span class="tag">${a.plan}</span>${a.stale ? `<span class="tag stale" title="${a.stale}">Stale</span>` : ""}${a.signin ? '<span class="tag need">Needs sign-in</span>' : ""}${a.resets ? `<span class="rs">${a.resets}</span>` : ""}</div>`
      + (a.note ? `<p class="ai-note"><b>${a.note}</b> ${a.next}</p>` : "")
      + (a.none ? `<p class="ai-none">${a.none}</p>` : "")
      + (a.limits || []).map((l) => limitRow(t, l)).join("")
      + (a.groups || []).map((g) => `<p class="ai-grp">${g.g}</p>${g.limits.map((l) => limitRow(t, l)).join("")}`).join("")
      + `</section>`).join("");
}
function gauge(t, level, power) {
  if (t === "e") { const n = 20, on = Math.round(level / 100 * n); return `<div class="bt-gauge" data-power="${power}">${Array.from({ length: n }, (_, i) => `<i class="${i < on ? "on" : ""}"></i>`).join("")}</div>`; }
  return `<div class="bt-gauge" data-power="${power}"><span class="fl" style="width:${level}%"></span></div>`;
}
function mini(t, pct) {
  if (t === "e") { const on = Math.round(pct / 100 * 8); return `<span class="mini">${Array.from({ length: 8 }, (_, i) => `<i class="${i < on ? "on" : ""}"></i>`).join("")}</span>`; }
  return `<span class="mini"><i style="width:${pct}%"></i></span>`;
}
function batteryPanel(t, b = BATTERY, awake = true) {
  const chipTone = b.power === "low" ? "bad" : b.power === "charging" || b.power === "full" ? "ok" : "";
  return head("battery", "Battery", `<span class="chip" data-tone="${chipTone}">${b.chip}</span>`)
    + `<div class="bt-card" data-power="${b.power}"><span class="bt-big" data-power="${b.power}">${b.level}<u>%</u></span><span class="bt-status">${b.status}</span>${gauge(t, b.level, b.power)}</div>`
    + `<div class="sec"><div class="sh"><span>Last 12 hours</span><span class="bt-key"><span><i style="background:var(--ok)"></i>Charging</span><span><i style="background:color-mix(in oklab,var(--ink) 52%,transparent)"></i>On battery</span></span></div>`
    + `<div class="bt-hist" role="img" aria-label="Battery level over the last 12 hours">${b.history.map(([v, s]) => `<i data-s="${s}" style="height:${s === "n" ? 4 : Math.max(6, v)}%"></i>`).join("")}</div><div class="bt-axis"><span>12 h ago</span><span>6 h</span><span>Now</span></div></div>`
    + `<div class="sec"><div class="sh"><span>Health</span></div><dl class="kv">${b.health.map(([k, v, p]) => `<dt>${k}</dt><dd>${p ? mini(t, p) : ""}${v}</dd>`).join("")}</dl></div>`
    + (awake ? `<div class="sec"><div class="awake">${icon("cup")}<b>${b.awake}</b><span>${b.awakeKey} stops</span></div></div>` : "");
}
function chartSVG(values, max, opts = {}) {
  const W = 340, H = 74, n = values.length, x = (i) => i / (n - 1) * W, y = (v) => H - v / max * (H - 6);
  const pts = values.map((v, i) => `${x(i).toFixed(1)},${y(v).toFixed(1)}`).join(" ");
  const avg = values.reduce((a, b) => a + b, 0) / n, pk = Math.max(...values), pi = values.indexOf(pk);
  return `<svg class="chart" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img" aria-label="${opts.label}">
<line class="gd" x1="0" x2="${W}" y1="${y(max)}" y2="${y(max)}"/>${opts.half ? `<line class="gd" x1="0" x2="${W}" y1="${y(max / 2)}" y2="${y(max / 2)}"/>` : ""}
<polygon class="ar" points="0,${H} ${pts} ${W},${H}"/><polyline class="lnp" points="${pts}"/>
${opts.avg ? `<line class="av" x1="0" x2="${W}" y1="${y(avg)}" y2="${y(avg)}"/>` : ""}
<text x="${Math.min(W - 44, x(pi) + 4)}" y="${y(pk) - 4}">peak ${opts.fmt(pk)}</text>${opts.dot ? `<circle cx="${W}" cy="${y(values[n - 1])}" r="3" fill="var(--chart-c)"/>` : ""}</svg>`;
}
function topList(t, rows, fmt) {
  const mx = rows[0][1];
  return `<ol class="toplist">${rows.map(([n, v], i) => { const [bg, fg] = APP_TINT[n] || ["#2a2d33", "#c9ccd3"]; return `<li><span class="rk">${i + 1}</span><span class="tile" style="display:grid;place-items:center;background:${bg};color:${fg};font:700 8px/1 Geist,sans-serif">${n.slice(0, 2)}</span><span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${n}</span><span class="bar-r" style="width:${v / mx * 100}%"></span><span class="vv">${fmt(v)}</span></li>`; }).join("")}</ol>`;
}
function cpuPanel(t) {
  const avg = Math.round(CPU.history.reduce((a, b) => a + b, 0) / CPU.history.length);
  return head("cpu", "Last minute, every 2 s", `<span class="chip">Normal load</span>`)
    + `<div class="hero"><b>${CPU.now}%</b><span>${CPU.cores} cores<br>${CPU.p} performance · ${CPU.e} efficiency</span></div>`
    + chartSVG(CPU.history, 100, { label: "CPU over the last minute", half: true, avg: true, fmt: (v) => v + "%" })
    + `<div class="axis"><span>1 min ago</span><span>now: ${CPU.now}% · average ${avg}%</span></div>`
    + `<div class="sec"><div class="sh"><span>Per-core load</span></div><div class="cores" style="grid-template-columns:repeat(12,minmax(0,1fr))">${CPU.perCore.map((v, i) => `<i title="Core ${i + 1}: ${v}%" ${v > 60 ? "data-hot" : ""} style="height:${Math.max(8, v)}%"></i>`).join("")}</div><div class="cores-lbl"><span>Performance</span><span>Efficiency</span></div></div>`
    + `<div class="sec"><div class="sh"><span>Top apps by CPU</span></div>${topList(t, CPU.top, (v) => v.toFixed(1) + "%")}</div>`
    + `<div class="foot-btn"><button class="btn">Open Activity Monitor ↗</button></div>`;
}
function memoryPanel(t) {
  const cols = ["var(--ink)", "color-mix(in oklab,var(--ink) 62%,transparent)", "color-mix(in oklab,var(--ink) 40%,transparent)", "color-mix(in oklab,var(--ink) 22%,transparent)"];
  const ecols = ["var(--accent)", "var(--rust)", "color-mix(in oklab,var(--accent) 50%,transparent)", "color-mix(in oklab,var(--ink) 25%,transparent)"];
  const c = t === "e" ? ecols : cols;
  return head("memory", "Used out of installed", `<span class="chip">Normal pressure</span>`)
    + `<div class="hero"><b>${MEMORY.used} GB</b><span>of ${MEMORY.installed} GB<br>Swap ${MEMORY.swap}</span></div>`
    + `<div class="stack">${MEMORY.parts.map(([n, v], i) => `<i title="${n}" style="flex:${v};background:${c[i]}"></i>`).join("")}<i style="flex:${MEMORY.installed - MEMORY.used};background:var(--track-x)"></i></div>`
    + `<div class="legend">${MEMORY.parts.map(([n, v], i) => `<span><i style="background:${c[i]}"></i>${n}<b>${v} GB</b></span>`).join("")}</div>`
    + `<div class="sec">${chartSVG(MEMORY.history, MEMORY.installed, { label: "Memory over the last minute", dot: true, fmt: (v) => v.toFixed(1) + " GB" })}<div class="axis"><span>1 min ago</span><span>now</span></div></div>`
    + `<div class="sec"><div class="sh"><span>Top apps by memory</span></div>${topList(t, MEMORY.top, (v) => v.toFixed(1) + " GB")}</div>`
    + `<div class="foot-btn"><button class="btn">Open Activity Monitor ↗</button></div>`;
}
function soundPanel(t, s) {
  const m = s.muted;
  return head("volume", SOUND.output)
    + `<div class="snd-row"><button class="btn" data-mute title="${m ? "Unmute" : "Mute"}" aria-label="${m ? "Unmute" : "Mute"}">${icon(m ? "mute" : "vol")}</button><input type="range" min="0" max="100" value="${s.vol}" aria-label="Volume" data-vol ${m ? 'style="opacity:.45"' : ""}><b style="text-align:right">${s.vol}%</b></div>`
    + `<div class="sec"><div class="sh"><span>Output</span></div><div class="outs">${SOUND.outputs.map(([g, n], i) => `<button ${i === 0 ? 'aria-current="true"' : ""}>${icon(g)}<span>${n}</span>${i === 0 ? icon("check") : "<span></span>"}</button>`).join("")}</div></div>`;
}
function isoWeek(d) { const x = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate())); const day = x.getUTCDay() || 7; x.setUTCDate(x.getUTCDate() + 4 - day); const y0 = new Date(Date.UTC(x.getUTCFullYear(), 0, 1)); return Math.ceil(((x - y0) / 864e5 + 1) / 7); }
function clockPanel(t, s) {
  const today = new Date(2026, 11, 14);
  const m = s.month ?? 0; const first = new Date(2026, 11 + m, 1);
  const start = new Date(first); start.setDate(1 - ((first.getDay() + 6) % 7));
  const names = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
  let cells = `<span class="hd">Wk</span>${names.map((n) => `<span class="hd">${n}</span>`).join("")}`;
  for (let w = 0; w < 6; w++) {
    const d0 = new Date(start); d0.setDate(start.getDate() + w * 7);
    cells += `<span class="wk">${isoWeek(d0)}</span>`;
    for (let i = 0; i < 7; i++) { const d = new Date(d0); d.setDate(d0.getDate() + i); const out = d.getMonth() !== first.getMonth(); const td = d.getTime() === today.getTime(); cells += `<span class="d${out ? " out" : ""}${td ? " today" : ""}">${d.getDate()}</span>`; }
  }
  const label = first.toLocaleString("en-GB", { month: "long", year: "numeric" });
  return `<h3 class="pt" tabindex="-1" style="position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0)">Clock</h3><div class="clk-today"><b>09:41</b><span>Monday 14 December<br>Week 51</span></div>`
    + `<div class="mh"><h4>${label}</h4><button data-cal="today" ${m === 0 ? "disabled" : ""}>Today</button><button data-cal="-1" aria-label="Previous month">${icon("left")}</button><button data-cal="1" aria-label="Next month">${icon("right")}</button></div><div class="cal">${cells}</div>`;
}
function overviewPanel(t, s) {
  const card = (w, cur, other) => {
    const st = w.name === cur ? "Current" : w.name === other ? "Showing" : "";
    const thumbs = w.windows.map((x) => { const [bg, fg] = APP_TINT[x.app]; return `<i title="${x.app}" style="left:${x.x * 100 + 2}%;top:6%;width:${x.w * 100 - 4}%;height:88%;background:${bg};color:${fg}">${x.app.slice(0, 2)}</i>`; }).join("");
    const empty = !w.windows.length;
    return `<button class="ov-card" ${w.name === cur ? "data-cur" : ""} data-ws="${w.name}" aria-label="Workspace ${w.name}, ${w.windows.length} ${w.windows.length === 1 ? "window" : "windows"}${st ? ", " + st : ""}"><div class="ov-thumb">${thumbs}${st || empty ? `<span class="bd${st === "Current" ? "" : " sh"}">${st || "Empty"}</span>` : ""}</div><div class="ov-meta"><b>Workspace ${w.name}</b><span class="n">${w.windows.length} ${w.windows.length === 1 ? "window" : "windows"}</span><span class="k">⌥${w.name}</span></div></button>`;
  };
  const here = s.display, there = here === "mac" ? "ext" : "mac";
  const sec = (d) => `<div class="sec ov-disp"><h4>${DISPLAYS[d].name}</h4><div class="ov-cards">${WORKSPACES.map((w) => card(w, s.cur[d], s.cur[d === "mac" ? "ext" : "mac"])).join("")}</div></div>`;
  return head("overview", "⌥⇧T chooses a layout")
    + `<div class="sec" role="group" aria-label="Layout for Workspace ${s.cur[here]}"><div class="lay"><button aria-pressed="true">Tiles</button><button aria-pressed="false">Accordion</button><button aria-pressed="false">Scrolling</button><button aria-pressed="false">Zones</button><span class="st">Tiles · <a href="#" style="color:inherit">Use default layout</a></span></div></div>`
    + sec(here) + sec(there);
}
function panelBody(kind, t, s) {
  switch (kind) {
    case "ai": return aiPanel(t, s.aiData || AI);
    case "battery": return batteryPanel(t, s.batData || BATTERY, s.awake !== false);
    case "cpu": return cpuPanel(t);
    case "memory": return memoryPanel(t);
    case "volume": return soundPanel(t, s);
    case "clock": return clockPanel(t, s);
    case "overview": return overviewPanel(t, s);
  }
  return "";
}

/* ---------- live scene ---------- */
const scenes = [];
let activeScene = null;

class Scene {
  constructor(root, t) {
    this.root = root; this.t = t;
    const meta = THEME_META[t];
    this.c = { display: meta.defaults.display, notch: "auto", edge: "top", palette: meta.defaults.palette, appearance: "dark", ai: "provider", sys: false, awake: false, zoom: innerWidth < 760 ? "1" : "fit" };
    this.c.op = focusOpacity(t, this.c.palette, "dark");
    this.cur = { mac: "1", ext: "4" };
    this.vol = 40; this.muted = false; this.month = 0;
    this.panel = null;
    this.timers = {};
    this.build();
    scenes.push(this);
  }
  get state() {
    const d = this.c.display, other = d === "mac" ? "ext" : "mac";
    const ws = WORKSPACES.find((w) => w.name === this.cur[d]);
    return {
      slots: slotStates(this.cur[d], this.cur[other]), front: ws.windows[0]?.app, aiMode: this.c.ai, sys: this.c.sys, awake: this.c.awake,
      vol: this.vol, muted: this.muted, display: d, cur: this.cur, month: this.month,
    };
  }
  build() {
    const t = this.t;
    const pals = Object.keys(PALETTES[t]);
    const seg = (key, opts) => `<div class="seg" role="group" data-key="${key}">${opts.map(([v, l, extra = ""]) => `<button type="button" data-v="${v}" aria-pressed="${String(this.c[key]) === v}">${extra}${l}</button>`).join("")}</div>`;
    this.root.innerHTML = `<div class="controls">
<div class="ctl"><span>Display</span>${seg("display", [["mac", "MacBook 14″"], ["ext", "HISENSE 4K"]])}</div>
<div class="ctl"><span>Notch</span>${seg("notch", [["auto", "Auto"], ["on", "On"], ["off", "Off"]])}</div>
<div class="ctl"><span>Edge</span>${seg("edge", [["top", "Top"], ["bottom", "Bottom"]])}</div>
<div class="ctl"><span>Palette</span>${seg("palette", pals.map((p) => { const x = palette(t, p, "dark"); return [p, p, `<i class="pal-dot" style="background:linear-gradient(135deg,${x.accent} 0 50%,${x.surface} 50%)"></i>`]; }))}</div>
<div class="ctl"><span>Look</span>${seg("appearance", [["dark", "Dark"], ["light", "Light"]])}</div>
<div class="ctl"><span>AI</span>${seg("ai", [["provider", "By provider"], ["lowest", "Lowest balance"]])}</div>
<div class="ctl"><button class="chipbtn" data-toggle="sys" aria-pressed="false"><i class="tick"></i>CPU + Memory</button><button class="chipbtn" data-toggle="awake" aria-pressed="false"><i class="tick"></i>Display awake</button></div>
<div class="ctl focusctl"><span>Focus opacity</span><input class="range" type="range" min="0" max="100" step="1" aria-label="Focus transparency" data-focus><span class="focusval" data-focusval></span><button class="reco" data-reco>Use recommended</button></div>
<div class="ctl"><span>Zoom</span>${seg("zoom", [["fit", "Fit"], ["1", "1:1"]])}</div>
</div>
<div class="hintbar"><span><b>Point</b> at a reading to peek</span><span><b>Click</b> to pin</span><span><b>Tap</b> a Workspace to switch</span><span><b>Hold</b> <kbd>⌥</kbd> to see the keys: <kbd>⌥A</kbd> AI <kbd>⌥B</kbd> Battery <kbd>⌥P</kbd> CPU <kbd>⌥M</kbd> Memory <kbd>⌥S</kbd> Sound <kbd>⌥D</kbd> Clock <kbd>⌥W</kbd> Workspaces · again closes · <kbd>←</kbd> <kbd>→</kbd> · <kbd>esc</kbd></span><button class="chipbtn leaderbtn" data-leader aria-pressed="false">Show ⌥ keys</button></div>
<div class="stage-wrap"><div class="stage"></div></div><p class="status" aria-live="polite"></p>`;
    this.stageWrap = $(".stage-wrap", this.root); this.stage = $(".stage", this.root); this.status = $(".status", this.root);
    this.root.addEventListener("click", (e) => this.onControl(e));
    $("[data-focus]", this.root).addEventListener("input", (e) => { this.c.op = +e.target.value; this.applyVars(); });
    this.root.addEventListener("pointerenter", () => { activeScene = this; });
    this.root.addEventListener("focusin", () => { activeScene = this; });
    new ResizeObserver(() => this.fit()).observe(this.stageWrap);
    this.render();
  }
  onControl(e) {
    const b = e.target.closest("button"); if (!b || !this.root.contains(b)) return;
    const segEl = b.closest(".seg");
    if (segEl && segEl.closest(".controls")) {
      const key = segEl.dataset.key; this.c[key] = key === "sys" ? b.dataset.v === "true" : b.dataset.v;
      if (key === "palette" || key === "appearance") this.c.op = focusOpacity(this.t, this.c.palette, this.c.appearance === "light" && !PALETTES[this.t][this.c.palette].light ? "dark" : this.c.appearance);
      $$("button", segEl).forEach((x) => x.setAttribute("aria-pressed", String(x === b)));
      this.closePanel(true);
      if (key === "zoom") this.fit(); else this.render();
      return;
    }
    if (b.dataset.toggle) { const k = b.dataset.toggle; this.c[k] = !this.c[k]; b.setAttribute("aria-pressed", String(this.c[k])); this.closePanel(true); this.render(); return; }
    if (b.hasAttribute("data-reco")) { const ap = this.appearance(); this.c.op = focusOpacity(this.t, this.c.palette, ap); this.applyVars(); return; }
    if (b.hasAttribute("data-leader")) { activeScene = this; this.showKeys(!this.armed, true); }
  }
  appearance() { return this.c.appearance === "light" && PALETTES[this.t][this.c.palette].light ? "light" : "dark"; }
  applyVars() {
    const ap = this.appearance();
    this.screen.setAttribute("style", themeVars(this.t, this.c.palette, ap, this.c.op) + `;width:${this.g.W}px;height:${this.g.H}px`);
    const sec = this.root.closest(".theme-section");
    sec.style.setProperty("--focus", focusColour(this.t, this.c.palette, ap)); sec.style.setProperty("--focus-op", String(this.c.op / 100));
    $$(".fz-op", sec).forEach((x) => { x.textContent = `${this.c.palette} · ${this.c.op}%`; });
    $("[data-focus]", this.root).value = this.c.op;
    const reco = focusOpacity(this.t, this.c.palette, ap);
    $("[data-focusval]", this.root).textContent = this.c.op + "%";
    $("[data-reco]", this.root).textContent = this.c.op === reco ? `Recommended ${reco}%` : `Use recommended ${reco}%`;
  }
  render() {
    const t = this.t, c = this.c, g = this.g = geometry(t, c);
    const s = this.state;
    const ws = WORKSPACES.find((w) => w.name === this.cur[c.display]);
    const p = palette(t, c.palette, this.appearance());
    this.stage.innerHTML = `<div class="bezel ${c.display}"><div class="screen ${c.display} t-${t}" data-edge="${c.edge}">
<div class="wall">${wallpaper(t, p, this.appearance(), g.W, g.H)}</div>
${c.edge === "bottom" ? menubarHTML(g) : ""}
<div class="wins">${windowsHTML(t, c, ws, g, this.appearance() === "light")}</div>
${barHTML(t, c, s)}
${g.hw ? `<div class="housing" style="left:${g.W / 2 - 92.5}px;width:185px"><i class="lens"></i></div>` : ""}
<div class="players"></div></div></div>`;
    this.screen = $(".screen", this.stage); this.bar = $(".bar", this.stage); this.layer = $(".players", this.stage);
    this.applyVars();
    this.wire();
    this.fit();
    const mode = g.mode === "split" ? (g.drawn ? "drawn notch, Workspaces split round it" : "split round the camera") : g.mode === "beside" ? "one group beside the camera; nothing behind it" : "one centred group";
    this.status.textContent = `${DISPLAYS[c.display].short} · ${g.W} × ${g.H} · ${c.edge} edge · Notch ${c.notch[0].toUpperCase() + c.notch.slice(1)}: ${mode} · bar row ${g.row} pt`;
  }
  fit() {
    if (!this.g) return;
    const bw = this.g.W + (this.c.display === "mac" ? 24 : 20) + 28;
    const bh = this.g.H + (this.c.display === "mac" ? 12 : 20) + 28;
    this.stageWrap.dataset.zoom = this.c.zoom === "1" ? "1" : "fit";
    if (this.c.zoom === "1") {
      this.scale = 1; this.stage.style.transform = ""; this.stage.style.width = bw + "px"; this.stageWrap.style.height = "";
      if (!this.centred) { this.centred = true; requestAnimationFrame(() => { this.stageWrap.scrollLeft = (bw - this.stageWrap.clientWidth) / 2; }); }
    } else {
      const w = this.stageWrap.clientWidth; this.scale = Math.min(1, w / bw);
      this.stage.style.width = bw + "px"; this.stage.style.transform = `scale(${this.scale})`; this.stageWrap.style.height = bh * this.scale + "px";
      this.centred = false;
    }
  }
  wire() { this.wireBar(); this.screen.addEventListener("click", (e) => { if (this.panel && !e.target.closest(".pnl") && !e.target.closest(".bar")) this.closePanel(); }); }
  wireBar() {
    const bar = this.bar;
    bar.addEventListener("pointerover", (e) => { if (e.pointerType === "touch") return; const tr = e.target.closest("[data-peek]"); if (tr) this.hover(tr); });
    bar.addEventListener("pointerleave", (e) => { if (e.pointerType !== "touch") this.scheduleClose(); });
    bar.addEventListener("pointerdown", (e) => { this.lastPointer = e.pointerType; });
    bar.addEventListener("click", (e) => {
      const slot = e.target.closest(".slot[data-ws]");
      if (slot && slot.dataset.s !== "current") { this.switchTo(slot.dataset.ws); return; }
      const tr = e.target.closest("[data-peek]");
      if (tr) { this.click(tr.dataset.peek, tr, e.detail === 0 ? "key" : "click"); return; }
      if (e.target.closest(".cup")) { this.c.awake = false; $('[data-toggle="awake"]', this.root).setAttribute("aria-pressed", "false"); this.render(); this.say("Display can sleep again."); }
    });
  }
  say(msg) { this.status.textContent = msg; }
  triggerFor(kind) { return kind === "overview" ? $('.slot[data-s="current"]', this.bar) || $(".slot.more", this.bar) : $(`[data-peek="${kind}"]`, this.bar); }
  order() { const seen = []; $$("[data-peek]", this.bar).forEach((el) => { if (!seen.includes(el.dataset.peek)) seen.push(el.dataset.peek); }); return seen; }
  hover(tr) {
    const kind = tr.dataset.peek;
    clearTimeout(this.timers.close); clearTimeout(this.timers.open);
    if (this.panel && this.panel.kind === kind) return;
    const delay = this.panel ? 60 : kind === "overview" ? 450 : 140;
    this.timers.open = setTimeout(() => this.open(kind, { via: this.panel?.via === "key" ? "key" : "hover", mode: this.panel?.mode === "pinned" ? "pinned" : "peek" }), delay);
  }
  scheduleClose() {
    clearTimeout(this.timers.open);
    if (!this.panel || this.panel.mode === "pinned") return;
    clearTimeout(this.timers.close);
    this.timers.close = setTimeout(() => this.closePanel(), 280);
  }
  click(kind, tr, via) {
    clearTimeout(this.timers.open); clearTimeout(this.timers.close);
    if (this.panel && this.panel.kind === kind && this.panel.mode === "pinned") { this.closePanel(); return; }
    this.open(kind, { via, mode: "pinned" });
  }
  open(kind, { via, mode }) {
    const tr = this.triggerFor(kind); if (!tr) return;
    const t = this.t, s = this.state;
    const fresh = !this.panel;
    let el = fresh ? document.createElement("div") : this.panel.el;
    const oldH = fresh ? 0 : el.offsetHeight;
    $$("[data-open]", this.bar).forEach((x) => x.removeAttribute("data-open"));
    if (kind !== "overview") tr.setAttribute("data-open", mode === "pinned" ? "pinned" : "peek");
    el.className = "pnl"; el.dataset.mode = mode; el.dataset.via = via; el.dataset.edge = this.c.edge; el.dataset.kind = kind;
    el.setAttribute("role", "dialog"); el.setAttribute("aria-label", TITLES[kind]);
    const w = Math.min(PANEL_W[kind], this.g.W - 20);
    el.style.width = w + "px";
    el.innerHTML = `<div class="pnl-in${fresh ? "" : " swap"}">${panelBody(kind, t, s)}${keysFoot(kind, this.order())}</div>`;
    if (fresh) { this.layer.appendChild(el); el.addEventListener("pointerenter", () => clearTimeout(this.timers.close)); el.addEventListener("pointerleave", (e) => { if (e.pointerType !== "touch") this.scheduleClose(); }); el.addEventListener("click", (e) => this.panelClick(e)); el.addEventListener("input", (e) => this.panelInput(e)); }
    this.panel = { el, kind, via, mode };
    this.place(el, tr, w, kind);
    if (fresh) { el.classList.add("opening"); el.addEventListener("animationend", () => el.classList.remove("opening"), { once: true }); }
    else if (t === "m" && !REDUCED.matches) {
      const newH = $(".pnl-in", el).offsetHeight; el.style.height = oldH + "px"; el.offsetHeight; el.style.height = newH + "px";
      clearTimeout(this.timers.h); this.timers.h = setTimeout(() => { el.style.height = ""; }, 240);
    }
    if (mode === "pinned" && via !== "hover") { const f = kind === "volume" ? $("[data-vol]", el) : $(".pt", el); f?.focus({ preventScroll: true }); }
    if (this.c.zoom === "1") this.reveal(el);
  }
  place(el, tr, w, kind) {
    const sr = this.screen.getBoundingClientRect(), r = tr.getBoundingClientRect(), k = this.scale || 1;
    let cx = ((r.left + r.right) / 2 - sr.left) / k;
    if (kind === "overview" && this.g.mode === "split") cx = this.g.W / 2;
    const left = Math.max(10, Math.min(this.g.W - 10 - w, cx - w / 2));
    el.style.left = left + "px";
    if (this.c.edge === "top") { el.style.top = this.g.row + 6 + "px"; el.style.bottom = ""; el.style.setProperty("--from-y", "-6px"); }
    else { el.style.bottom = this.g.row + 6 + "px"; el.style.top = ""; el.style.setProperty("--from-y", "6px"); el.style.transformOrigin = "50% 100%"; }
    el.style.transformOrigin = `${cx - left}px ${this.c.edge === "top" ? "0" : "100%"}`;
  }
  reveal(el) {
    requestAnimationFrame(() => {
      const wr = this.stageWrap.getBoundingClientRect(), r = el.getBoundingClientRect();
      if (r.left < wr.left || r.right > wr.right) this.stageWrap.scrollLeft += (r.left + r.right) / 2 - (wr.left + wr.right) / 2;
      if (r.bottom > wr.bottom || r.top < wr.top) this.stageWrap.scrollTop += r.top < wr.top ? r.top - wr.top - 10 : Math.min(r.bottom - wr.bottom + 10, r.top - wr.top - 10);
    });
  }
  closePanel(instant) {
    clearTimeout(this.timers.open); clearTimeout(this.timers.close);
    if (!this.panel) return;
    const { el, via, kind } = this.panel; this.panel = null;
    $$("[data-open]", this.bar).forEach((x) => x.removeAttribute("data-open"));
    if (instant || REDUCED.matches) el.remove();
    else { el.classList.add("closing"); el.addEventListener("animationend", () => el.remove(), { once: true }); setTimeout(() => el.remove(), 300); }
    if (via !== "hover" && document.activeElement && el.contains(document.activeElement)) this.triggerFor(kind)?.focus({ preventScroll: true });
  }
  panelClick(e) {
    if (e.target.closest("[data-unpin]")) { this.closePanel(); return; }
    const cal = e.target.closest("[data-cal]");
    if (cal) { const v = cal.dataset.cal; this.month = v === "today" ? 0 : this.month + Number(v); this.refreshPanel(); return; }
    if (e.target.closest("[data-mute]")) { this.muted = !this.muted; this.refreshPanel(); this.refreshBar(); return; }
    const card = e.target.closest(".ov-card"); if (card) { this.closePanel(true); this.switchTo(card.dataset.ws); }
    if (this.panel && this.panel.mode !== "pinned") { this.panel.mode = "pinned"; this.panel.el.dataset.mode = "pinned"; const tr = $("[data-open]", this.bar); tr && tr.setAttribute("data-open", "pinned"); }
  }
  panelInput(e) { if (e.target.matches("[data-vol]")) { this.vol = +e.target.value; const b = e.target.nextElementSibling; b.textContent = this.vol + "%"; this.refreshBar(); } }
  refreshPanel() { if (!this.panel) return; const { kind, via, mode } = this.panel; const el = this.panel.el; $(".pnl-in", el).innerHTML = panelBody(kind, this.t, this.state) + keysFoot(kind, this.order()); el.dataset.mode = mode; el.dataset.via = via; }
  refreshBar() {
    const open = this.panel && this.panel.kind; const mode = this.panel?.mode;
    const fresh = document.createElement("div"); fresh.innerHTML = barHTML(this.t, this.c, this.state);
    const nb = fresh.firstElementChild; this.bar.replaceWith(nb); this.bar = nb; this.wireBar();
    if (open) { const tr = this.triggerFor(open); if (tr && open !== "overview") tr.setAttribute("data-open", mode === "pinned" ? "pinned" : "peek"); }
  }
  switchTo(name) {
    const d = this.c.display, other = d === "mac" ? "ext" : "mac";
    if (this.cur[d] === name) return;
    const sr = () => this.screen.getBoundingClientRect();
    const k = this.scale || 1;
    const fromEl = $('.slot[data-s="current"]', this.bar); const from = fromEl?.getBoundingClientRect();
    this.fromParentSel = fromEl ? [...fromEl.parentElement.parentElement.children].indexOf(fromEl.parentElement) : -1;
    if (this.cur[other] === name) this.cur[other] = this.cur[d];
    this.cur[d] = name;
    this.closePanel(true);
    this.refreshBar();
    const wins = $(".wins", this.screen); wins.innerHTML = windowsHTML(this.t, this.c, WORKSPACES.find((w) => w.name === name), this.g, this.appearance() === "light");
    wins.classList.remove("enter"); wins.offsetWidth; wins.classList.add("enter");
    wins.style.setProperty("--win-in", this.t === "e" ? "90ms" : "180ms");
    const toEl = $('.slot[data-s="current"]', this.bar);
    this.fromParent = toEl && this.fromParentSel >= 0 ? toEl.parentElement.parentElement.children[this.fromParentSel] : null;
    const wsName = WORKSPACES.find((w) => w.name === name);
    this.say(`Switched to Workspace ${name} · ${wsName.windows.length} ${wsName.windows.length === 1 ? "window" : "windows"}`);
    if (!from || !toEl || REDUCED.matches) return;
    const to = toEl.getBoundingClientRect(), s0 = sr();
    const box = (r) => ({ x: (r.left - s0.left) / k, y: (r.top - s0.top) / k, w: r.width / k, h: r.height / k });
    const a = box(from), b = box(to);
    const parent = from && toEl && this.fromParent === toEl.parentElement ? toEl.parentElement : this.bar;
    const pr = parent.getBoundingClientRect();
    const ghost = document.createElement("div"); ghost.className = "ghostmark"; if (this.t === "e") ghost.innerHTML = "<i></i>";
    Object.assign(ghost.style, { left: (to.left - pr.left) / k + "px", top: (to.top - pr.top) / k + "px", width: b.w + "px", height: b.h + "px" });
    parent.appendChild(ghost);
    toEl.setAttribute("data-arriving", "");
    const dur = this.t === "m" ? 260 : 140, ease = this.t === "m" ? "cubic-bezier(.3,1.25,.5,1)" : "cubic-bezier(.2,.9,.15,1)";
    const anim = ghost.animate([{ transform: `translate(${a.x - b.x}px, ${a.y - b.y}px)` }, { transform: "translate(0,0)" }], { duration: dur, easing: ease });
    anim.onfinish = () => { toEl.removeAttribute("data-arriving"); ghost.remove(); };
  }
  /* Holding ⌥ shows each capsule's key; the button does the same on a touch screen or where ⌥ types characters, and then a plain letter works. */
  showKeys(on, sticky) {
    clearTimeout(this.timers.keys);
    this.armed = !!sticky && on;
    if (on) this.bar.setAttribute("data-keys", ""); else this.bar?.removeAttribute("data-keys");
    $("[data-leader]", this.root)?.setAttribute("aria-pressed", String(!!on && !!sticky));
    if (on && sticky) { this.say("Press A AI, B Battery, P CPU, M Memory, S Sound, D Clock or W Workspaces (⌥ with it on a keyboard)."); this.timers.keys = setTimeout(() => this.showKeys(false), 4000); }
  }
  toggleKey(kind) {
    if (!this.triggerFor(kind)) { this.say(`${TITLES[kind]} is off on this display. Turn on CPU + Memory to try ⌥${KEYS[kind]}.`); return; }
    if (this.panel && this.panel.kind === kind) { this.closePanel(); return; }
    this.open(kind, { via: "key", mode: "pinned" });
  }
  key(e) {
    const kind = CODES[e.code];
    if (kind && (e.altKey || this.armed) && !e.metaKey && !e.ctrlKey) {
      e.preventDefault(); if (this.armed) this.showKeys(false);
      this.toggleKey(kind); return true;
    }
    if (!this.panel) return false;
    if (e.key === "Escape") { e.preventDefault(); this.closePanel(); return true; }
    if ((e.key === "ArrowLeft" || e.key === "ArrowRight") && !(e.target instanceof HTMLInputElement)) {
      e.preventDefault(); const o = this.order(); const i = o.indexOf(this.panel.kind);
      const next = o[(i + (e.key === "ArrowRight" ? 1 : -1) + o.length) % o.length];
      this.open(next, { via: "key", mode: "pinned" }); return true;
    }
    return false;
  }
}

document.addEventListener("keydown", (e) => {
  if (e.metaKey || e.ctrlKey) return;
  const sc = activeScene || scenes[0]; if (!sc) return;
  if (e.key === "Alt") { if (!sc.armed) sc.showKeys(true); return; }
  if (e.target instanceof HTMLInputElement && e.target.type === "text") return;
  sc.key(e);
});
document.addEventListener("keyup", (e) => { if (e.key === "Alt") scenes.forEach((s) => { if (!s.armed) s.showKeys(false); }); });
addEventListener("blur", () => scenes.forEach((s) => { if (!s.armed) s.showKeys(false); }));
document.addEventListener("click", (e) => { scenes.forEach((s) => { if (s.panel && !s.root.contains(e.target)) s.closePanel(); }); });

/* ---------- static renders: close-ups, sheet, gallery ---------- */
function staticScreen(t, c, s, opts = {}) {
  const g = geometry(t, c);
  const p = palette(t, c.palette, "dark");
  const H = opts.h || g.row + 40;
  const wall = `<div class="wall" style="height:${g.H}px;${c.edge === "bottom" ? `top:auto;bottom:0` : ""}">${wallpaper(t, p, "dark", g.W, g.H)}</div>`;
  return { g, html: `<div class="screen ${c.display} t-${t}" style="${themeVars(t, c.palette, "dark")};width:${g.W}px;height:${H}px;border-radius:0">${wall}${barHTML(t, c, s)}${g.hw && c.edge === "top" ? `<div class="housing" style="left:${g.W / 2 - 92.5}px;width:185px"><i class="lens"></i></div>` : ""}${opts.extra || ""}</div>` };
}
const baseState = (t, d = "mac") => ({ slots: slotStates(d === "mac" ? "1" : "4", d === "mac" ? "4" : "1"), front: d === "mac" ? "Ghostty" : "Linear", aiMode: "provider", vol: 40 });

function closeups(t) {
  const pal = THEME_META[t].defaults.palette;
  const wrap = document.createElement("div");
  const crop = (c, s, label, meta, opts = {}) => {
    const { g, html } = staticScreen(t, c, s, opts);
    return `<div class="crop" data-centre="${opts.centre ?? g.W / 2}">${html}</div><div class="crop-cap"><span><b>${label}</b> ${meta}</span><span class="m">${g.W} × ${g.row} pt · 1:1</span></div>`;
  };
  // 1. The notched MacBook at real size with measurements.
  const c1 = { display: "mac", notch: "auto", edge: "top", palette: pal };
  const g1 = geometry(t, c1);
  const camL = g1.W / 2 - 92.5, camR = g1.W / 2 + 92.5;
  const capW = t === "m" ? 185 : 199, cL = g1.W / 2 - capW / 2, cR = g1.W / 2 + capW / 2;
  const sleeveL = t === "m" ? camL - 96 : cL - 8 - 82;
  const annos = `<div class="anno v lft" style="left:${sleeveL - 14}px;top:0;height:${g1.row}px"><span>row ${g1.row} = notch</span></div>`
    + `<div class="anno h" style="left:${cL}px;top:${g1.row + 8}px;width:${capW}px"><span>${t === "m" ? "camera 185" : "cap 199 = camera + 14"}</span></div>`
    + `<div class="anno h" style="left:${cL - 8}px;top:${g1.row + 24}px;width:8px"><span>8</span></div>`
    + `<div class="anno h" style="left:${cR}px;top:${g1.row + 24}px;width:8px"><span>8</span></div>`
    + `<div class="anno base" style="left:${camL - 330}px;width:${185 + 660}px;top:${Math.round(g1.row / 2 + 4.5)}px"><span>shared baseline</span></div>`;
  wrap.innerHTML = `<div class="rowlabel">Built-in notched MacBook · top edge · real size</div>`
    + crop(c1, baseState(t), "Notch Auto on the MacBook.", t === "m" ? "The obsidian sleeve is the camera housing grown sideways: same black, same 32 pt, 11 pt corners with 8 pt shoulders where it meets the edge." : "The camera becomes one more segment: a black cap on the -14° slant, its sides lit, the Workspace halves 8 pt off each side and parallel to it.", { h: g1.row + 46, extra: annos });
  // 2. Notch modes on both displays.
  let grid = "";
  for (const d of ["mac", "ext"]) {
    grid += `<div class="rowlabel">${DISPLAYS[d].short} · Notch Auto, On, Off</div><div class="grid3">`;
    for (const n of ["auto", "on", "off"]) {
      const c = { display: d, notch: n, edge: "top", palette: pal };
      const g = geometry(t, c);
      const note = g.mode === "split" ? (g.drawn ? "Drawn notch, Workspaces split" : "Split round the camera") : g.mode === "beside" ? "One group beside the camera" : "One centred group, no notch";
      grid += `<div>${crop(c, baseState(t, d), n[0].toUpperCase() + n.slice(1), note, { h: g.row + 24, centre: g.mode === "beside" ? g.W / 2 - 160 : g.W / 2 })}</div>`;
    }
    grid += `</div>`;
  }
  // 3. Bottom edge.
  const cb = { display: "mac", notch: "auto", edge: "bottom", palette: pal };
  const cb2 = { display: "ext", notch: "on", edge: "bottom", palette: pal };
  grid += `<div class="rowlabel">Bottom edge · panels open upward</div>`
    + crop(cb, baseState(t), "MacBook, bottom, Notch Auto.", "No camera at the bottom, so the Workspaces sit as one group; the top strip beside the notch stays the system menu bar.", { h: geometry(t, cb).row + 30 })
    + crop(cb2, baseState(t, "ext"), "HISENSE, bottom, Notch On.", t === "m" ? "On draws the sleeve as a chin rising from the bottom edge, so both displays read the same." : "On draws the cap rising from the bottom edge, so both displays read the same.", { h: geometry(t, cb2).row + 30 });
  wrap.insertAdjacentHTML("beforeend", grid);
  const pd = palette(t, pal, "dark");
  const vars = themeVars(t, pal, "dark").replace(/;--focus:[^;]+/, "").replace(/;--focus-op:[^;]+/, "");
  const r = t === "e" ? 6 : 10;
  const corner = (x, y, w, h, front, app, title) => `<div class="win${front ? " front" : ""}" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;--win-r:${r}px"><div class="tb"><span class="tl"><i></i><i></i><i></i></span><b>${app}</b><span>${title}</span></div><div class="body">${bodyFor(front ? "term" : "code")}</div></div>`;
  wrap.insertAdjacentHTML("beforeend", `<div class="rowlabel">Focus ring · real size · follows the live slider</div>
<div class="crop" data-centre="380"><div class="screen t-${t}" style="${vars};width:max(100%, 760px);height:250px"><div class="wall">${wallpaper(t, pd, "dark", 760, 250)}</div>
${corner(24, 24, 360, 260, true, "Ghostty", "nimble — zsh")}<div class="focusring" style="--win-r:${r}px;left:24px;top:24px;width:360px;height:260px"></div>${corner(392, 24, 360, 260, false, "Zed", "BarFace.tsx")}</div></div>
<div class="crop-cap"><span><b>Focus: <span class="fz-op"></span>.</b> ${t === "m" ? "A 2 pt ring in the theme's focus colour; no glow, so it reads as an edge, not a light." : "A 2 pt ring with a 1 pt dark gap and a faint halo in a softened ember: warm, never a traffic cone."} Drag Focus opacity in the live desktop to change it.</span><span class="m">ring 2 pt · gap ${t === "e" ? 1 : 0}</span></div>`);
  return wrap;
}

function sheet(t) {
  const pal = THEME_META[t].defaults.palette;
  const vars = themeVars(t, pal, "dark");
  const p = palette(t, pal, "dark");
  const plateBg = t === "e" ? `background:${p.surface};box-shadow:inset 0 -1px 0 color-mix(in oklab,${p.accent} 22%,transparent)` : `background:radial-gradient(120% 140% at 70% 0%, ${mix(p.accent, "#000000", 0.78)}, #08090b 70%)`;
  const tile = (html, name, note, wide) => `<div class="tile"${wide ? ' style="grid-column:span 2"' : ""}><div class="plate t-${t}" style="${vars};${plateBg}"><div class="sample bar" data-edge="top" style="position:relative;height:${t === "m" ? 32 : 28}px;--row:${t === "m" ? 32 : 28}px;background:none;box-shadow:none;display:flex;align-items:center;gap:6px;justify-content:center">${html}</div></div><div class="cap-txt"><b>${name}</b><span>${note}</span></div></div>`;
  const cap = (kind, inner) => `<div class="cap" data-kind="${kind}">${inner}</div>`;
  const s0 = { vol: 40 };
  const slots = (list) => t === "m" ? `<div class="cap" style="padding:0 2px">${list}</div>` : `<div class="wsg" style="position:relative;top:0">${list}</div>`;
  const ws = slotStates("1", "4").map(slotHTML).join("");
  const many = Array.from({ length: 12 }, (_, i) => ({ name: String(i + 1), windows: i < 7 ? [{}] : [] }));
  const lim = limitSlots(slotStates("2", "11", many));
  const wsMany = lim.shown.map(slotHTML).join("") + moreHTML(lim.more);
  const ai = (items, mode, lowest) => cap("ai", aiReading(t, { aiItems: items, aiMode: mode, aiLowest: lowest }));
  const base = aiItems();
  const groups = [
    ["Front app", [
      [`<div class="cap app">${appIcon("Ghostty")}<span class="nm">Ghostty</span></div>`, "Front app", "App icon and name; not a button, no panel. 140 pt then an ellipsis."],
      [`<div class="cap app" title="Arc — Workspace bar themes">${appIcon("Arc")}<span class="nm">Arc — Workspace bar themes · Nimble</span></div>`, "Long name", "Truncates at 140 pt; the full name is the tooltip."],
      [`<div class="cap app">${appIcon("Zed")}</div>`, "Narrow display", "Icon only under 1500 pt and on rails."],
    ]],
    ["AI usage", [
      [ai(base, "provider"), "By provider", t === "e" ? "Each account a ten-cell ring round its mark, the % beside it. Claude runs 12% behind pace: the amber diamond sits where even use would be. Stale Antigravity fades to 50%." : "Each account a ring round its mark, the % beside it. Claude runs 12% behind pace: the amber pip sits where even use would be. Stale Antigravity fades to 46%."],
      [ai([{ prov: "claude", left: 24, pace: 40, behind: true }, { prov: "codex", left: 8, pace: 30, behind: true }, { prov: "copilot", left: 94 }], "provider"), "By provider · low", "Under 30% the ring and value turn warn, under 10% bad. Colour only when it matters."],
      [ai([{ prov: "claude", left: 41, state: "waiting" }, { prov: "codex", left: null, state: "signin" }, { prov: "copilot", left: 94, state: "error" }], "provider"), "By provider · 429, sign-in, error", "A 429 wait dots the track and adds ◷; a lost sign-in slashes the mark and shows —; a failed check reads in the bad tone."],
      [ai(base, "lowest"), "Lowest balance", "The lowest account's ring, its name, ↘ when behind pace, its % and when that limit resets."],
      [ai(base, "lowest", { left: 24, pace: 50, behind: true }), "Lowest · warn", "Amber below 30%, with ↘ and the pip when it is also behind pace."],
      [ai(base, "lowest", { name: "Codex", left: 7, limit: "Weekly", reset: "2 d 1 h" }), "Lowest · bad", "Red below 10%."],
      [ai(base, "lowest", { left: 58, stale: true, behind: false }), "Lowest · stale", t === "e" ? "Cells hollow to ink, the whole reading at 50%." : "Arc dashed, the whole reading at 46%."],
      [ai(base, "lowest", { left: null }), "No reading", "An empty ring and “AI —” until the first check lands."],
    ]],
    ["Workspaces", [
      [slots(ws), "Current, occupied, showing elsewhere, empty", t === "m" ? "1 current (inverted ink), 2–3 occupied (dash), 4 on the HISENSE (ring), 5–6 empty (40%)." : "1 current (amber block), 2–3 occupied (amber dash), 4 on the HISENSE (outline), 5–6 empty (38%)."],
      [t === "m"
        ? `<div style="position:relative;display:flex;align-items:center;gap:8px;height:32px;padding:0 6px;background:#000;border-radius:0 0 11px 11px;--wsink:#ecedef;--wsacc:var(--sleeve-acc);--wson:var(--sleeve-on)"><div class="wsg" style="position:static">${slotStates("1", "4").slice(0, 3).map(slotHTML).join("")}</div><i style="width:70px;height:32px;display:grid;place-items:center"><i style="width:7px;height:7px;border-radius:50%;background:#0b0e16;box-shadow:0 0 0 1px #151821"></i></i><div class="wsg" style="position:static">${slotStates("1", "4").slice(3).map(slotHTML).join("")}</div></div>`
        : `<div style="position:relative;display:flex;align-items:center;gap:8px;height:32px;--seg:22px;--row:32px"><div class="wsg" style="position:relative;top:0">${slotStates("1", "4").slice(0, 3).map(slotHTML).join("")}</div><i style="width:84px;height:32px;background:#000;transform:skewX(-14deg);box-shadow:inset 1.5px 0 0 color-mix(in oklab,var(--accent) 50%,transparent),inset -1.5px 0 0 color-mix(in oklab,var(--accent) 50%,transparent)"></i><div class="wsg" style="position:relative;top:0">${slotStates("1", "4").slice(3).map(slotHTML).join("")}</div></div>`,
        t === "m" ? "Split in the sleeve" : "Split round the cap", t === "m" ? "On a notch the sleeve is always black, so the slots keep white ink in both looks (camera shortened here)." : "Halves face the black camera cap, 8 pt off it and parallel (camera shortened here)."],
      [slots(wsMany), "Overflow +N", "Twelve Workspaces: nine slots, current and showing-elsewhere first, then +3 for the Overview."],
      [slots(`<span class="slot" role="img" aria-label="Window management is off." title="Window management is off. Turn it on from Workspaces in Nimble." style="width:30px;color:var(--ink2)">${icon("tilesoff")}</span>`), "Window management off", "Tiles-off icon; the tooltip says how to turn it on. No Overview."],
    ]],
    ["Readings", [
      [cap("system", R.cpu(t, { cpu: 23 }) + R.memory(t, {})), "CPU and Memory", "Grouped; icon, then a 2-digit tabular value with a smaller unit."],
      [cap("system", R.cpu(t, { cpu: 76 }) + R.cpu(t, { cpu: 94 }).replace('data-peek="cpu"', 'data-peek="cpu2"')), "CPU high · very high", "≥ 70% warn, ≥ 90% bad. The value turns, never the icon."],
      [cap("system", R.cpu(t, { cpu: null }) + R.memory(t, { narrow: true })), "CPU unavailable · Memory narrow", "“—” after 4 s with no reading; Memory icon only on narrow displays."],
      [cap("device", R.battery(t, { bat: { level: 84, power: "battery" } })), "Battery · on battery", "Glyph filled to the level; ink."],
      [cap("device", R.battery(t, { bat: { level: 62, power: "charging" } })), "Battery · charging", "Bolt in the glyph, ok tone."],
      [cap("device", R.battery(t, { bat: { level: 14, power: "low" } })), "Battery · low", "≤ 20% and discharging: bad tone, icon and value."],
      [cap("device", R.battery(t, { bat: { level: 100, power: "full" } })), "Battery · full", "Ok tone; the value grows to three digits only here."],
      [cap("device", R.volume(t, s0)), "Volume", "Waves follow the level."],
      [cap("device", R.volume(t, { vol: 40, muted: true })), "Volume · muted", t === "m" ? "Speaker with an X, the kept level struck through, so muted reads in the value too." : "Speaker with an X, value and icon dimmed."],
      [cap("device", R.cup(t) + R.battery(t, {}) + R.volume(t, s0)), "Display awake cup", "Before Battery, in the signal tone. Click lets the display sleep."],
      [cap("clock", R.clock(t, {})), "Clock", t === "e" ? "Date in uppercase amber-ink, time 650." : "Date muted, time 640."],
      [cap("clock", R.clock(t, { narrow: true })), "Clock · narrow", "Time only under 1500 pt, on Pill and rails."],
    ]],
    ["Bar error", [
      [`<div class="cap err" role="alert" title="Window management is off.">${icon("warn")}<span class="msg">Window management is off.</span></div>`, "Error", "Its own capsule at the end of the bar; shows while the failing Workspace is current."],
      [`<div class="cap err" role="alert" title="Turn on the AI usage widget on the Workspace bar page first.">${icon("warn")}<span class="msg">Turn on the AI usage widget on the Workspace bar page first.</span></div>`, "Long error", "Truncates at 220 pt; the full text is the tooltip. Other messages: “The Workspace bar could not take the keyboard.”, “Open the AI usage panel to refresh it.”, “The Workspace bar can only turn display awake off.”"],
      [`<div class="cap err" role="alert" title="The Workspace bar could not take the keyboard.">${icon("warn")}</div>`, "Error on a rail", "Icon only; the message is in the tooltip."],
    ]],
  ];
  const el = document.createElement("div");
  el.innerHTML = `<div class="sheet" data-zoom="1">${groups.map(([g, tiles]) => `<p class="sheet-group">${g}</p>` + tiles.map(([h, n, note]) => tile(h, n, note)).join("")).join("")}</div>`;
  return el;
}

function gallery(t) {
  const pal = THEME_META[t].defaults.palette;
  const el = document.createElement("div"); el.className = "gallery";
  const items = [
    { kind: "ai", mode: "peek", via: "hover", s: {}, label: "AI usage · hover peek", note: "Opens 140 ms after the pointer settles on the AI capsule. No focus move, no pin; leaving closes it after 280 ms." },
    { kind: "battery", mode: "peek", via: "hover", s: {}, label: "Battery · hover peek", note: "Every PANELS.md field: chip, big %, status with estimate, gauge, 12 hours, health, display awake." },
    { kind: "ai", mode: "pinned", via: "key", s: { aiData: AI_STATES }, label: "AI usage · pinned from the keyboard", note: "⌥A. Pinned shows the Pinned tag; the key strip names its neighbours. States: 429 wait, under 10%, needs sign-in, Checking…" },
    { kind: "battery", mode: "pinned", via: "click", s: { batData: BATTERY_CHARGING }, label: "Battery · pinned by a click · charging", note: "A click pins: the capsule keeps its pressed look and the panel stays until Esc, a click outside or the capsule again." },
    { kind: "battery", mode: "peek", via: "hover", s: { batData: BATTERY_LOW }, label: "Battery · low", note: "Red figure, gauge and chip at 20% or less." },
    { kind: "ai", mode: "peek", via: "hover", s: { aiData: "none" }, label: "AI usage · not configured", note: "With no accounts: the link to the Workspace bar page." },
  ];
  el.innerHTML = items.map((x, i) => {
    const w = PANEL_W[x.kind];
    const c = { display: "mac", notch: "auto", edge: "top", palette: pal };
    const s = { ...baseState(t), bat: x.kind === "battery" ? { level: (x.s.batData || BATTERY).level, power: (x.s.batData || BATTERY).power } : undefined, ...x.s };
    const body = panelBody(x.kind, t, { ...s, awake: x.kind === "battery" && i === 1 });
    const stripW = w + 80;
    const p = palette(t, pal, "dark");
    const trig = x.kind === "ai" ? `<div class="cap" data-kind="ai">${aiReading(t, {}).replace('class="rd ai"', `class="rd ai" data-open="${x.mode === "pinned" ? "pinned" : "peek"}"`)}</div>` : `<div class="cap" data-kind="device">${R.battery(t, s).replace('class="rd bat"', `class="rd bat" data-open="${x.mode === "pinned" ? "pinned" : "peek"}"`)}${R.volume(t, { vol: 40 })}</div>`;
    const row = t === "m" ? 32 : 28;
    return `<div class="gal"><div class="gal-stage"><div class="screen t-${t}" style="${themeVars(t, pal, "dark")};width:max(100%, ${stripW}px);padding-bottom:24px;min-height:200px"><div class="wall" style="height:900px">${wallpaper(t, p, "dark", 1512, 982)}</div>
<div class="bar" data-edge="top" style="--row:${row}px;position:relative"><div class="zone" style="left:50%;transform:translateX(-50%)">${trig}</div></div>
<div class="pnl" data-mode="${x.mode}" data-via="${x.via}" data-edge="top" style="position:relative;left:auto;top:6px;margin:0 auto;width:${w}px"><div class="pnl-in">${body}${keysFoot(x.kind, ORDER.filter((k) => k !== "cpu" && k !== "memory"))}</div></div></div></div><p class="gal-cap"><b>${x.label}.</b> ${x.note}</p></div>`;
  }).join("");
  return el;
}

/* ---------- spec ---------- */
function specHTML(t) {
  const name = THEME_META[t].name;
  const pals = Object.keys(PALETTES[t]);
  const sw = (c) => `<span class="swt" style="background:${c}"></span>`;
  const focusRows = pals.map((p) => {
    const d = focusColour(t, p, "dark"), dop = focusOpacity(t, p, "dark");
    const hasLight = !!PALETTES[t][p].light;
    const l = hasLight ? focusColour(t, p, "light") : null, lop = hasLight ? focusOpacity(t, p, "light") : null;
    return `<tr><td>${p}${p === THEME_META[t].defaults.palette ? " ★" : ""}</td><td>${sw(palette(t, p, "dark").accent)}<code>${palette(t, p, "dark").accent}</code></td><td>${sw(d)}<code>${d}</code> · <b>${dop}%</b></td><td>${hasLight ? `${sw(l)}<code>${l}</code> · <b>${lop}%</b>` : "Same as dark (Carbon has one look)"}</td></tr>`;
  }).join("");
  const M = t === "m";
  const geo = M ? [
    ["MacBook · top · Auto, On", "32 (the notch)", "24 at y 4", "Obsidian sleeve round the camera, ceil(n/2) left, 8 clear each side"],
    ["MacBook · top · Off", "32 (never under the notch)", "24 at y 4", "One glass capsule ending 10 left of the camera; nothing behind it"],
    ["MacBook · bottom · Auto, Off", "32", "24 at y 4 from the edge", "Glass tab rising from the edge, centred"],
    ["MacBook · bottom · On", "32", "24", "Sleeve as a chin, 185 drawn notch, split"],
    ["HISENSE · top · Auto, Off", "32", "24 at y 4", "Glass tab hanging from the edge, centred"],
    ["HISENSE · top or bottom · On", "32", "24", "Drawn 185 × 32 notch in the sleeve, split exactly as the MacBook"],
  ] : [
    ["MacBook · top · Auto, On", "32 (the notch)", "22", "Black camera cap (camera + 14) on the slant, halves 8 off it"],
    ["MacBook · top · Off", "32 (never under the notch)", "22", "One segment ending 10 left of the camera; plain strip behind it"],
    ["MacBook · bottom · Auto, Off", "28", "20", "One centred segment"],
    ["MacBook · bottom · On", "32", "22", "Cap rising from the edge, split"],
    ["HISENSE · top or bottom · Auto, Off", "28", "20", "One centred segment"],
    ["HISENSE · top or bottom · On", "32", "22", "Drawn 199 × 32 cap, split exactly as the MacBook"],
  ];
  const tokens = M ? [
    ["Margins", "8 from the screen's sides; capsules 4 from the edge; windows start 8 past the row (40 on a top bar)"],
    ["Radius", "Capsule 8 · reading hover 5 · slot 6 · sleeve and tab 11 with 8 shoulders · panel 12 · chip full"],
    ["Material", "Glass: surface at 80%, blur 28, saturate 1.35, 1 px inner hairline ink 12%, top light ink 7%, shadow 0 6 16 −8 black 55%. Sleeve #000 in both looks. Panel: panel colour at 88%, blur 28, saturate 1.4, shadow 0 22 48 −18 black 70%"],
    ["Type", "Geist 12.5 / 500, tabular figures, −0.005em. Units 0.86 em in ink-muted. Front app 600, clock time 640, current slot 680. Panel title 14 / 640, body 12.5"],
    ["Capsule", "Height 24, inline padding 3; each reading 18 tall, 0 6 padding, 2 apart (12 between glyphs). Icon 16 at 1.5 stroke, 5 to its value. Values reserve 2 digits (3 for Battery 100%). Gap between capsules 6"],
    ["Front app", "Icon 16 (r 4), 7 to the name, padding 5 / 10, name 140 max then ellipsis"],
    ["AI rings", "By provider: 20 pt ring, 1.75 pt stroke, round ends, round an 11 pt mark in ink 80%; arc in the accent (ink on Obsidian) on an 18% ink track; 4 to the value, accounts 10 apart. Behind pace: a 2.5 pt amber pip at the even-pace point with a 1.4 pt surface halo. Lowest: 16 pt ring, name, ↘, %, reset hint. Warn < 30%, bad < 10%, stale 46% with a dashed arc"],
    ["Slots", "26 × 20, pitch 28. Current: accent fill, on-accent 680. Occupied: 7 × 1.5 dash at 55%, 2 above the foot. Showing elsewhere: 1 px ring ink 42%. Empty: ink 40%. +N: ring ink 22%. Hover: ink 12%"],
    ["Hit targets", "Every reading and slot reaches the screen edge (−14 on the edge side) and 3 into its neighbours; never under 28 × 32"],
    ["Key hints", "15 × 15 inverted keycap with the ⌥ letter, 3 below the reading; shown while ⌥ is held (and the capsules' edges brighten)"],
    ["Motion", "Switch: marker glides 260 ms cubic-bezier(.3, 1.25, .5, 1), behind the camera when it crosses. Panel opens 200 ms from 0.965 and −6 on cubic-bezier(.3, 1.15, .4, 1); moves between capsules 220 ms with a 180 ms crossfade and its height easing; closes 140 ms. Hover 120 ms. Windows crossfade 180 ms"],
  ] : [
    ["Margins", "8 from the screen's sides; segments centred in the row; windows start 8 past the row"],
    ["Strip", "Surface, full width, 1 px hairline accent 22% on its inner edge (100% while ⌥ is held)"],
    ["Segments", "Parallelograms skewX(−14°), radius 2, 20 tall (22 at 32 rows), padding 0 9; group foot line 2 px at 80%: system rust (bad), device sage (ok), AI amber (accent); clock segment segment-high"],
    ["Camera cap", "#000 parallelogram, camera width + 14, the row tall, slanted sides lit 1.5 px accent 50%; drawn the same on a display without a camera when Notch is On"],
    ["Type", "Geist Mono 12 / 500, −0.01em. Front app 600, clock time 650, date uppercase accent-62% ink. Panel 12, title 12.5 / 650 lowercase with an 8 × 12 slanted accent tab; section heads 10.5 uppercase +0.06em"],
    ["Capsule", "Readings fill the segment, 0 5 padding, 4 apart; icon 16 at 1.6 square stroke, 6 to value. Hover: slanted accent 18%; pinned 24% with a 1 px accent outline"],
    ["AI rings", "By provider: 18 pt ring of ten cells (2 pt, butt ends, 2.2% gaps) round a 10 pt mark in accent-70% ink; cells accent on a 16% accent track; 4 to the value, accounts 10 apart. Behind pace: a 3.8 pt amber diamond at the even-pace point, outlined in the surface. Lowest: 16 pt ring of eight cells, name, ↘, %, reset hint. Warn < 30%, bad < 10%, stale 50% with ink cells"],
    ["Slots", "24 wide, segment −4 tall, skewed. Current: accent block, on-accent 700. Occupied: 4 × 2 amber dash. Showing elsewhere: 1 px accent 62% outline. Empty: ink 38%. +N: accent text and outline 45%"],
    ["Panels", "Opaque panel colour, radius 4, 1 px ink 9% edge, a 2 px segment-high rule on the bar side (accent when pinned). Meters: 14 slanted cells; gauge 20 cells"],
    ["Key hints", "Accent slanted tag 15 tall with the ⌥ letter, 3 below the reading; the strip's hairline turns full accent while ⌥ is held"],
    ["Motion", "No overshoot anywhere. Switch: the block slides 140 ms cubic-bezier(.2, .9, .15, 1). Panel wipes open along the slant 150 ms on the same curve; between capsules it cuts across with a 90 ms three-step fade; closes in a 90 ms fade. Windows crossfade 90 ms"],
  ];
  const ts = M
    ? `<span class="c">// themes.ts — ThemePalette gains the focus token (palettes.json may set it per variant)</span>
<span class="k">export interface</span> ThemePalette {
  …
  <span class="c">/** The focus highlight round the front window. */</span>
  focus: string;          <span class="c">// NEW — Monolith: the accent</span>
  <span class="c">/** Its opacity, 0–100. The Focus transparency slider starts here. */</span>
  focusOpacity: number;   <span class="c">// NEW</span>
}
<span class="k">export interface</span> Theme {
  …
  bar: { row: <span class="n">32</span>; capsule: <span class="n">24</span>; notchRow: <span class="s">"notch"</span>; notchShape: <span class="s">"sleeve"</span> };  <span class="c">// NEW</span>
  peek: { open: <span class="n">140</span>; overview: <span class="n">450</span>; move: <span class="n">60</span>; grace: <span class="n">280</span> };   <span class="c">// NEW</span>
}
monolith.palettes.dark  = { …, focus: <span class="s">"#ecedef"</span>, focusOpacity: <span class="n">50</span> };
monolith.palettes.light = { …, focus: <span class="s">"#0e1014"</span>, focusOpacity: <span class="n">40</span> };`
    : `<span class="c">// themes.ts — Ember's focus is its accent eased 34% toward its ink</span>
ember.palettes.dark  = { …, focus: <span class="s">"${focusColour("e", "Ember", "dark")}"</span>, focusOpacity: <span class="n">45</span> };
ember.palettes.light = { …, focus: <span class="s">"${focusColour("e", "Ember", "light")}"</span>, focusOpacity: <span class="n">45</span> };
<span class="c">// palettes.json — Carbon</span>
<span class="s">"Carbon"</span>: { <span class="s">"dark"</span>: { …, <span class="s">"focus"</span>: <span class="s">"${focusColour("e", "Carbon", "dark")}"</span>, <span class="s">"focusOpacity"</span>: <span class="n">40</span> } }
ember.bar  = { row: <span class="n">28</span>, segment: <span class="n">20</span>, notchRow: <span class="s">"notch"</span>, notchShape: <span class="s">"cap"</span>, skew: <span class="n">-14</span> };  <span class="c">// NEW</span>
ember.peek = { open: <span class="n">140</span>, overview: <span class="n">450</span>, move: <span class="n">60</span>, grace: <span class="n">280</span> };                  <span class="c">// NEW</span>`;
  const css = M
    ? `.bar-preset[data-skin="monolith"] .bar-preset-zone > .bar-cap {
  height: <span class="n">24px</span>; padding-inline: <span class="n">3px</span>; border-radius: <span class="n">8px</span>;
  background: color-mix(in oklab, var(--theme-surface) <span class="n">80%</span>, transparent);
  box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--bar-ink) <span class="n">12%</span>, transparent),
              inset 0 1px 0 color-mix(in oklab, var(--bar-ink) <span class="n">7%</span>, transparent),
              0 6px 16px -8px rgb(0 0 0 / <span class="n">55%</span>);
}
.bar-preset[data-skin="monolith"] :is(.bar-system-reading, .bar-device-widget, .bar-ai-reading) {
  height: <span class="n">18px</span>; padding-inline: <span class="n">6px</span>; border-radius: <span class="n">5px</span>;
}
.bar-preset[data-skin="monolith"] .bar-unit { font-size: <span class="n">.86em</span>; color: var(--bar-ink-muted); }  <span class="c">/* NEW class */</span>
.bar-theme-sleeve { height: var(--bar-row); border-radius: <span class="n">0 0 11px 11px</span>; }  <span class="c">/* row = notch */</span>
.bar-theme-sleeve .bar-workspace { width: <span class="n">26px</span>; height: <span class="n">20px</span>; border-radius: <span class="n">6px</span>; }`
    : `.bar-preset[data-skin="ember"] .bar-preset-zone > ::before {
  inset-block: calc(<span class="n">50%</span> - var(--ember-seg) / <span class="n">2</span>);   <span class="c">/* 20, or 22 in a 32 row */</span>
  border-radius: <span class="n">2px</span>; transform: skewX(<span class="n">-14deg</span>);
  box-shadow: inset 0 -2px 0 color-mix(in oklab, var(--ember-line) <span class="n">80%</span>, transparent);
}
.bar-preset[data-skin="ember"] .bar-camera-cap {          <span class="c">/* NEW element */</span>
  width: calc(var(--bar-camera-width) + <span class="n">14px</span>); height: var(--bar-row);
  background: #000; transform: skewX(<span class="n">-14deg</span>);
  box-shadow: inset 1.5px 0 0 color-mix(in oklab, var(--bar-accent) <span class="n">50%</span>, transparent),
              inset -1.5px 0 0 color-mix(in oklab, var(--bar-accent) <span class="n">50%</span>, transparent);
}
.bar-preset[data-skin="ember"] .bar-slot[aria-current] { box-shadow: none; }  <span class="c">/* glow removed */</span>`;
  const rs = M
    ? `<span class="k">fn</span> monolith_template(position: Edge) -> Bar {
    Bar {
        edge: position, length: Length::Floating,
        thickness: <span class="k">if</span> side(position) { <span class="n">48</span> } <span class="k">else</span> { <span class="n">24</span> },   <span class="c">// was 30</span>
        margin: <span class="k">if</span> side(position) { <span class="n">8</span> } <span class="k">else</span> { <span class="n">4</span> },       <span class="c">// row 32 = notch</span>
        radius: <span class="k">if</span> side(position) { <span class="n">10</span> } <span class="k">else</span> { <span class="n">8</span> },     <span class="c">// was 9</span>
        ..Bar::default()
    }
}
<span class="c">// monolith_look: slot h(26), slot_h h(20), slot_r h(6), size 1250 (12.5 pt), panel_r h(12)</span>
<span class="c">// NEW per display, settings.toml [bar.displays."Built-in Retina Display"]</span>
<span class="k">pub enum</span> NotchMode { Auto, On, Off }   <span class="c">// notch = "auto" | "on" | "off"</span>`
    : `<span class="k">fn</span> ember_template(position: Edge) -> Bar {
    Bar {
        edge: position, length: Length::Full,
        thickness: <span class="k">if</span> side(position) { <span class="n">44</span> } <span class="k">else</span> { <span class="n">28</span> },  <span class="c">// 32 where a notch is, real or drawn</span>
        margin: <span class="n">0</span>,                                         <span class="c">// was 1: the strip meets the edge</span>
        radius: <span class="n">0</span>, finish: Finish::Segments, ..Bar::default()
    }
}
<span class="c">// ember_look: slot h(24), slot_h h(16), slot_r h(2), panel_r h(4)</span>
<span class="c">// nimble_zone keeps: frontApp, ai start · workspaces centre · the rest end</span>
<span class="c">// NEW: Display.notch: NotchMode; drawn notch = 185 × 32 (Ember cap 199 × 32)</span>`;
  return `<div class="spec">
<div class="card wide"><h4>Bar height by display and notch mode</h4><div class="tbl"><table><thead><tr><th>Display · edge · notch</th><th>Row</th><th>${M ? "Capsule" : "Segment"}</th><th>Workspaces</th></tr></thead><tbody>${geo.map((r) => `<tr>${r.map((x) => `<td>${x}</td>`).join("")}</tr>`).join("")}</tbody></table></div></div>
<div class="card wide"><h4>Tokens</h4><div class="tbl"><table><tbody>${tokens.map(([k, v]) => `<tr><td>${k}</td><td>${v}</td></tr>`).join("")}</tbody></table></div></div>
<div class="card wide"><h4>Focus colour and opacity per palette <span class="newfield">NEW focus · focusOpacity</span></h4><p class="sub" style="margin:0 0 8px;font-size:13px">${M ? "Monolith's focus is its accent: white ink on Obsidian, the variant's hue on the others, at 50–55%. A 2 pt ring, no glow." : "Ember's focus is its accent eased 34% toward its ink (18% on light), at 40–50%: a 2 pt ring with a 1 pt dark gap and a soft 22% halo, so it reads as warmth round the window, not an orange frame."} ★ the owner's setup.</p><div class="tbl"><table><thead><tr><th>Palette</th><th>Accent</th><th>Focus · dark</th><th>Focus · light</th></tr></thead><tbody>${focusRows}</tbody></table></div></div>
<div class="card"><h4>Hover peeks</h4><div class="tbl"><table><tbody>
<tr><td>Open</td><td>140 ms after the pointer settles; Workspaces 450 ms so aiming at a number does not open it</td></tr>
<tr><td>Move</td><td>60 ms to the neighbour's panel, no close in between</td></tr>
<tr><td>Close</td><td>280 ms after leaving bar and panel; not while over the panel</td></tr>
<tr><td>Pin</td><td>Click a capsule, or click inside a peek. Pinned carries along the bar like a menu bar's menus</td></tr>
<tr><td>Peek vs pinned</td><td>${M ? "Peek: hairline edge, focus stays put. Pinned: brighter edge, pin button, capsule keeps a pressed ring; focus moves to the title (Sound: the slider)" : "Peek: segment-high rule. Pinned: accent rule, PINNED tag, capsule outlined; focus moves to the title (Sound: the slider)"}</td></tr>
<tr><td>Keyboard</td><td>⌥A AI usage, ⌥B Battery, ⌥P CPU, ⌥M Memory, ⌥S Sound, ⌥D Clock, ⌥W Workspaces; the same key again closes. ← → neighbour, Esc closes and returns focus. Opens pinned with the key strip</td></tr>
<tr><td>Touch</td><td>No hover; a tap pins</td></tr></tbody></table></div></div>
<div class="card"><h4>Fields Nimble lacks today</h4><div class="tbl"><table><tbody>
<tr><td><code>ThemePalette.focus</code></td><td>Focus colour per theme and variant; highlight's <code>color: "accent"</code> resolves to it</td></tr>
<tr><td><code>ThemePalette.focusOpacity</code></td><td>Default for the Focus transparency slider; today <code>opacity</code> is global and <code>FocusColours::from_bar</code> reads only the accent</td></tr>
<tr><td><code>Display.notch</code></td><td><code>"auto" | "on" | "off"</code>, per display, in the Workspace bar page</td></tr>
<tr><td><code>Theme.bar.notchShape</code></td><td><code>"sleeve"</code> (Monolith) or <code>"cap"</code> (Ember), drawn 185 × 32 on displays with no camera</td></tr>
<tr><td><code>Theme.peek</code></td><td>Open, overview, move and grace timings; the Overview opens on hover</td></tr>
<tr><td><code>.bar-unit</code>, <code>.kh</code></td><td>The smaller unit span, and the ⌥ key hint per capsule, shown while ⌥ is held</td></tr>
<tr><td>Panel <code>data-mode</code></td><td><code>peek</code> or <code>pinned</code>, plus <code>data-via="key"</code> for the key strip</td></tr></tbody></table></div></div>
<div class="card wide"><h4>themes.ts</h4><pre class="code">${ts}</pre></div>
<div class="card wide"><h4>themes.css</h4><pre class="code">${css}</pre></div>
<div class="card wide"><h4>styles.rs</h4><pre class="code">${rs}</pre></div>
</div>`;
}

/* ---------- page assembly ---------- */
const CHANGES = [
  ["Capsules", "both", [
    "<b>One family per theme.</b> Every reading is the same object: a 16 pt icon at one stroke weight (Monolith 1.5 round, Ember 1.6 square), a fixed gap to its value, the unit drawn smaller and muted. The shipped readings mixed icon colours, gaps and weights.",
    "<b>Tabular, reserved widths.</b> Values reserve two digits, so 9% → 10% never shifts the bar; only Battery grows at 100%.",
    "<b>Hit targets to the edge.</b> Each reading and slot reaches the screen edge and 3 pt into its neighbours, so a flick to the top lands. Nothing under 28 × 32.",
    "<b>Colour only as a signal.</b> Warn and bad tint the value (CPU ≥ 70/90%, AI < 30/10%, low battery), never decorate. Monolith's icons are ink, not accent.",
    "<b>Muted reads.</b> A muted Volume keeps its level, struck through (Monolith) or dimmed (Ember), so muted is visible without parsing an icon.",
    "<b>The AI rings stay, refined.</b> Each account is still a ring round its provider mark with the % beside it. Monolith's is a thinner 1.75 pt ring on a lighter track; Ember's becomes ten cells, like its meters. The even-pace pip sits on the ring, outlined so it reads over the arc, and the rings take the theme's accent until 30% and 10%.",
    "<b>Ember lost the glow.</b> The current Workspace is a flat amber block on the slant; the 10 pt glow made it shout.",
  ]],
  ["The notch", "both", [
    "<b>The row is the notch.</b> On the MacBook both themes are exactly 32 pt; the camera sits in the bar, never under it, and every baseline lines up with the Workspace numbers.",
    "<b>Matching gaps.</b> The Workspaces hug the camera 8 pt off each side (Monolith) or 8 pt off the cap (Ember); the halves are ceil(n/2) and the sleeve is symmetric.",
    "<b>The housing belongs.</b> Monolith's sleeve is the camera grown sideways, with the hardware's shoulders; Ember turns it into one more slanted segment with lit edges.",
    "<b>Notch: Auto / On / Off per display.</b> On draws the same shape at 185 × 32 on the HISENSE (or as a chin on a bottom bar), so the desk matches; Off puts the Workspaces beside the camera with nothing behind it.",
  ]],
  ["Focus", "both", [
    "<b>A focus token with opacity.</b> Each theme and variant sets <code>focus</code> and <code>focusOpacity</code>; the Focus transparency slider starts there.",
    "<b>Ember calmed down.</b> Carbon's focus is a pale ember (accent eased toward ink) at 40%, a 2 pt ring with a dark gap and a faint halo, instead of the full orange at 100%.",
  ]],
  ["Hover peeks", "both", [
    "<b>Point, don't click.</b> Readings open after 140 ms; moving along the bar swaps panels in 60 ms; leaving closes after 280 ms. A click pins.",
    "<b>Pinned is visible.</b> A pin button or PINNED tag in the panel and a pressed capsule; pinned panels carry along the bar like menus.",
    "<b>Keyboard.</b> ⌥A, ⌥B, ⌥P, ⌥M, ⌥S, ⌥D and ⌥W open their panels pinned and close them again. Holding ⌥ shows each capsule's letter; the panel's key strip names its ← and → neighbours; Esc returns focus.",
    "<b>Workspaces peek too.</b> The Overview opens after 450 ms on the Workspaces (PANELS said never), long enough that aiming at a number to switch does not trigger it.",
  ]],
  ["Panels", "both", [
    "<b>AI usage shows the warning.</b> “12% behind pace · runs out at 11:20, before its 11:51 reset” sits under its limit, with the pace marker on every meter.",
    "<b>Ember's meters are cells on the slant.</b> AI, battery gauge, history and health bars all use the bar's −14° cells, so a panel reads as the bar opened up.",
    "<b>Monolith keeps colour for signals.</b> Ink meters, inverted ink chips for status, green and red only when charging or low.",
  ]],
];

function changesHTML() {
  return CHANGES.map(([h, , items]) => `<article class="chg"><h3>${h}</h3><ul>${items.map((x) => `<li>${x}</li>`).join("")}</ul></article>`).join("");
}

function themeSection(t) {
  const sec = document.querySelector(`.theme-section[data-t="${t}"]`);
  const meta = THEME_META[t]; const id = `opus-${meta.id}`;
  sec.innerHTML = `<div class="wrap">
<div class="theme-head"><div><div class="theme-tag"><span>${id}</span><span>${t === "m" ? "Minimal" : "Riced"}</span></div><h2>${meta.name}</h2><p>${meta.line}</p></div></div>
<section class="part" id="${id}-live"><header><h3>Live desktop</h3><p>${t === "m" ? "Opens on the HISENSE, as the owner runs it." : "Opens on the MacBook with Carbon, as the owner runs it."} Point at a reading, click to pin, tap a number to switch, or hold <kbd>⌥</kbd> and press a letter.</p></header><div class="live"></div></section>
<section class="part" id="${id}-edges"><header><h3>Close-ups at real size</h3><p>Every crop is 1:1 in points and scrolls sideways on a phone. Yellow marks are measurements, not part of the design.</p></header><div class="closeups"></div></section>
<section class="part" id="${id}-caps"><header><h3>Capsule sheet</h3><div class="sheet-tools"><div class="seg" role="group" data-sheetzoom><button type="button" aria-pressed="true" data-z="1">1×</button><button type="button" aria-pressed="false" data-z="2">2×</button></div></div></header><div class="sheet-host"></div></section>
<section class="part" id="${id}-panels"><header><h3>Panels</h3><p>AI usage and Battery at real size, as hover peeks and pinned. The live desktop opens every panel.</p></header><div class="gal-host"></div></section>
<section class="part" id="${id}-spec"><header><h3>Spec</h3><p>Drop-in values for <code>themes.ts</code>, <code>themes.css</code> and <code>styles.rs</code>, in points.</p></header>${specHTML(t)}</section>
</div>`;
  const scene = new Scene($(".live", sec), t);
  $(".closeups", sec).appendChild(closeups(t));
  scene.applyVars();
  $(".sheet-host", sec).appendChild(sheet(t));
  $(".gal-host", sec).appendChild(gallery(t));
  $("[data-sheetzoom]", sec).addEventListener("click", (e) => { const b = e.target.closest("button"); if (!b) return; $$("button", b.parentElement).forEach((x) => x.setAttribute("aria-pressed", String(x === b))); $(".sheet", sec).dataset.zoom = b.dataset.z; });
  // Static samples are not interactive.
  $$(".closeups [data-peek], .sheet-host [data-peek], .gal-host [data-peek]", sec).forEach((x) => { x.tabIndex = -1; });
}

function centreCrops() {
  $$(".crop").forEach((c) => { const x = Number(c.dataset.centre) || 0; c.scrollLeft = Math.max(0, x - c.clientWidth / 2); });
  $$(".gal-stage").forEach((c) => { c.scrollLeft = 0; });
}

function nav() {
  const links = $$(".navrow [data-nav]"); const subs = $$(".navsub a");
  let current = "opus-monolith";
  const update = () => {
    const y = innerHeight * 0.3;
    let on = "changes";
    for (const l of links) { const el = document.getElementById(l.dataset.nav); if (el && el.getBoundingClientRect().top < y) on = l.dataset.nav; }
    links.forEach((l) => l.setAttribute("aria-current", String(l.dataset.nav === on)));
    if (on !== "changes") current = on;
    subs.forEach((s) => { s.href = `#${current}-${s.dataset.sub}`; });
    $(".navsub").style.opacity = on === "changes" ? ".55" : "1";
  };
  addEventListener("scroll", update, { passive: true }); update();
  const io = new IntersectionObserver((es) => { es.forEach((e) => { if (e.isIntersecting) { const sc = scenes.find((s) => s.root === e.target); if (sc) activeScene = sc; } }); }, { threshold: 0.5 });
  scenes.forEach((s) => io.observe(s.root));
}

$("#changes-list").innerHTML = changesHTML();
themeSection("m");
themeSection("e");
requestAnimationFrame(() => { centreCrops(); });
addEventListener("load", centreCrops);
document.fonts?.ready.then(centreCrops);
nav();
})();
