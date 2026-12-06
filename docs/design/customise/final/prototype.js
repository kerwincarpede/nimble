// The final Customise design as one working page. Fixtures only: nothing is
// saved outside this browser tab and nothing leaves the page. The right pane's
// width and the folded list are remembered in localStorage when it's available.
(() => {
  "use strict";

  const root = document.getElementById("root");
  const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  const store = {
    get(k, d) { try { const v = localStorage.getItem(`nimble-customise-final:${k}`); return v == null ? d : JSON.parse(v); } catch { return d; } },
    set(k, v) { try { localStorage.setItem(`nimble-customise-final:${k}`, JSON.stringify(v)); } catch { /* storage is optional */ } },
  };

  // ---------- fixtures ----------
  const DISPLAYS = [
    { id: "dell", name: "DELL", full: "DELL U2723QE", kind: "portrait", main: false, res: "1440 × 2560", w: 172, h: 300, notch: false, x: 0, seen: "2 Dec" },
    { id: "hisense", name: "HISENSE", full: "HISENSE", kind: "monitor", main: true, res: "2560 × 1440", w: 430, h: 242, notch: false, x: 1, seen: "now" },
    { id: "builtin", name: "Built-in", full: "Built-in Retina Display", kind: "laptop", main: false, res: "1512 × 982", w: 312, h: 203, notch: true, x: 2, seen: "now" },
    { id: "lg", name: "LG", full: "LG UltraFine", kind: "monitor", main: false, res: "3840 × 2160", w: 380, h: 214, notch: false, x: 3, seen: "28 Nov" },
  ];
  // Which displays each scenario has connected. Nimble remembers the rest.
  const CONNECTED = { two: ["hisense", "builtin"], four: ["dell", "hisense", "builtin", "lg"], unplugged: ["builtin"], first: ["hisense", "builtin"], paused: ["hisense", "builtin"] };
  // Sample windows: the map shows configuration, not your real windows.
  const SAMPLE = { monitor: 3, laptop: 2, portrait: 2 };
  const APPS = { Zed: [1, "Z"], Ghostty: [6, "G"], "T3 Code": [2, "T"], Safari: [1, "S"], Mail: [5, "M"], Calendar: [5, "C"], Notes: [4, "N"], Figma: [6, "F"], Slack: [3, "S"], Finder: [1, "F"], Music: [5, "M"], "1Password": [1, "1"], OpenWhispr: [2, "O"] };
  const WIDGETS = {
    frontApp: { label: "Front app", side: "left", ic: "ic-app" },
    ai: { label: "AI usage", side: "left", ic: "ic-sparkle" },
    cpu: { label: "CPU", side: "right", ic: "ic-bar" },
    memory: { label: "Memory", side: "right", ic: "ic-bar" },
    battery: { label: "Battery", side: "right", ic: "ic-power" },
    volume: { label: "Volume", side: "right", ic: "ic-bar" },
    clock: { label: "Clock", side: "right", ic: "ic-clock" },
  };
  const LAYOUTS = [["auto", "Default"], ["capsules", "Capsules"], ["centre-wing", "Centre wing"], ["full", "Full bar"], ["rail-left", "Left rail"], ["rail-right", "Right rail"]];
  const FOCUS_STYLES = [["frame", "Frame"], ["aura", "Aura"], ["spot", "Spotlight"], ["corners", "Corners"], ["tag", "Tag"], ["flash", "Flash"]];
  const MODKEYS = { shift: ["⇧", "Shift"], control: ["⌃", "Control"], command: ["⌘", "Command"] };
  const RULES = { float: "Float", out: "Keep out", ws: "Send to a Workspace" };
  const DIGITS = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];
  // Zone layouts: rectangles as fractions of a display's usable area (inside
  // the bar and the outer gaps). A zone keeps its id through every edit; its
  // number is its place in the list, which is the order new windows fill.
  const Z = (list) => list.map(([x, y, w, h], i) => ({ id: `z${i + 1}`, x, y, w, h }));
  const BUILT_IN = {
    halves: { name: "Halves", builtIn: true, zones: Z([[0, 0, 0.5, 1], [0.5, 0, 0.5, 1]]) },
    thirds: { name: "Thirds", builtIn: true, zones: Z([[0, 0, 1 / 3, 1], [1 / 3, 0, 1 / 3, 1], [2 / 3, 0, 1 / 3, 1]]) },
    "main-sides": { name: "Main and sides", builtIn: true, zones: Z([[0.25, 0, 0.5, 1], [0, 0, 0.25, 1], [0.75, 0, 0.25, 1]]) },
  };
  const zlibFixture = () => ({
    ...structuredClone(BUILT_IN),
    desk: { name: "Desk", zones: Z([[0.22, 0, 0.5, 1], [0, 0, 0.22, 1], [0.72, 0, 0.28, 0.5], [0.72, 0.5, 0.28, 0.5]]) },
    notes: { name: "Document and notes", zones: Z([[0, 0, 0.62, 1], [0.62, 0, 0.38, 1]]) },
  });
  // Each display's size in points, for the sizes the zone editor shows.
  const PT = { dell: [1440, 2560], hisense: [2560, 1440], builtin: [1512, 982], lg: [1920, 1080] };
  const MODES = { tiles: "Tiles", accordion: "Accordion", zones: "Zones" };
  // The windows on each display right now, as fractions of its usable area.
  // On-screen editing draws zones over them; on macOS lines can snap to their
  // edges and zones can be made from them. Read on this Mac only.
  const SCREEN_WINS = {
    hisense: [["Zed", 0.012, 0.02, 0.566, 0.96], ["Safari", 0.598, 0.03, 0.382, 0.5], ["Ghostty", 0.606, 0.556, 0.376, 0.426]],
    builtin: [["Mail", 0.02, 0.03, 0.6, 0.94], ["Calendar", 0.64, 0.1, 0.34, 0.8]],
    dell: [["Figma", 0.03, 0.02, 0.94, 0.55], ["Slack", 0.03, 0.6, 0.94, 0.38]],
    lg: [["Notes", 0.02, 0.02, 0.3, 0.95], ["Safari", 0.34, 0.02, 0.64, 0.95]],
  };

  const workspacesFixture = () => [
    { id: "code", name: "Code", colour: 1, display: "hisense", key: "1", windows: ["Zed", "Ghostty", "T3 Code"], enter: [{ kind: "bench", title: "Switch to Bench Coding", detail: "Opens anything missing", result: "ok", when: "Ran 4 min ago" }], leave: [], benches: ["Coding"] },
    { id: "web", name: "Web", colour: 2, display: "hisense", key: "2", windows: ["Safari"], enter: [], leave: [], benches: [] },
    { id: "chat", name: "Chat", colour: 3, display: "hisense", key: "3", windows: ["Slack"], enter: [], leave: [], benches: [] },
    { id: "design", name: "Design", colour: 6, display: "hisense", key: "4", windows: ["Figma"], enter: [], leave: [], benches: [] },
    { id: "docs", name: "Docs", colour: 4, display: "hisense", key: "5", windows: [], enter: [], leave: [], benches: [] },
    { id: "mail", name: "Mail", colour: 5, display: "builtin", key: "6", windows: ["Mail", "Calendar"], enter: [], leave: [{ kind: "url", title: "Open a URL", detail: "linear.app/inbox", result: "bad", when: "Failed · Couldn’t open the URL" }], benches: [] },
    { id: "notes", name: "Notes", colour: 3, display: "builtin", key: "7", windows: ["Notes"], enter: [], leave: [], benches: [] },
  ];

  function fresh(scenario, keep = {}) {
    const first = scenario === "first";
    return {
      scenario,
      platform: keep.platform ?? "mac",
      narrow: keep.narrow ?? false,
      sel: first ? "guide" : "desktop",
      ws: first ? [] : workspacesFixture().map((w) => (scenario === "four" && w.id === "design" ? { ...w, display: "dell" } : scenario === "four" && w.id === "docs" ? { ...w, display: "lg" } : w)),
      current: { hisense: "code", builtin: "mail", dell: "design", lg: "docs" },
      forgotten: [],
      focusDisplay: scenario === "unplugged" ? "builtin" : "hisense",
      managing: first ? "off" : scenario === "paused" ? "paused" : "on",
      bar: {
        on: !first, look: "Night", looks: ["Default", "Night"], theme: "glass", current: "pill", position: "notch", notch: "black",
        layout: { hisense: "auto", builtin: "auto", dell: "rail-left", lg: "full" },
        widgets: { hisense: ["frontApp", "ai", "cpu", "memory", "clock"], builtin: ["frontApp", "battery", "clock"], dell: ["frontApp", "clock"], lg: ["frontApp", "cpu", "memory", "volume", "clock"] },
        providers: ["Claude", "Codex"], interval: "10",
      },
      look: { capsules: "grouped", sit: "edges", rail: "centred", dividers: true, flare: 6, slot: 18, blur: 24, tint: 30, radius: 10, padding: 8, camgap: 6, size: 13, speed: 1.5, bounce: 30, stagger: 40, opening: true, sweep: true, panels: "capsule" },
      focus: { on: !first, style: "frame", colour: "accent", custom: "#e2557a", width: 2, corners: true, placement: "outside", opacity: 100, dim: false, motion: "glide", signals: true, fullscreen: true, moving: false, skip: "" },
      // Layout and gaps: the defaults, and the displays that have their own.
      // Layout is resolved from four levels: a Workspace on one display, the
      // Workspace, the display, then the defaults. The layout (Tiles, Accordion
      // or Zones) and the zones each take the first level that sets them.
      space: { inner: 8, outer: 12, layout: "tiles", zones: "desk", animate: true, duration: 180, easing: "ease-out", own: { dell: { layout: "accordion", inner: 6, outer: 8 }, lg: { layout: "zones", inner: 10, outer: 16 } } },
      wsl: { docs: { layout: "zones", zones: "notes" }, "docs@hisense": { zones: "desk" }, "docs@lg": { zones: "desk" } },
      zl: zlibFixture(),
      place: { drag: false, mod: "shift", picker: "Z" },
      rules: [{ app: "Calendar", rule: "float" }, { app: "1Password", rule: "out" }, { app: "Slack", rule: "ws", ws: "chat" }],
      events: { workspace: "sketchybar --trigger nimble_workspace_change", window: "" },
      keyView: "switch",
      matchDigits: true,
      guideHidden: false,
      dialog: null, menu: null, toast: null, rec: null,
    };
  }

  let K = 1;
  let S = fresh(new URLSearchParams(location.search).get("scenario") || "two");
  let undo = null;
  let toastTimer = 0;
  let folded = store.get("folded", false);
  let rightWidth = store.get("rw", 352);

  // ---------- derived ----------
  const mac = () => S.platform === "mac";
  const connected = () => DISPLAYS.filter((d) => CONNECTED[S.scenario].includes(d.id));
  const remembered = () => DISPLAYS.filter((d) => !CONNECTED[S.scenario].includes(d.id) && !S.forgotten.includes(d.id));
  const disp = (id) => DISPLAYS.find((d) => d.id === id);
  const isConnected = (id) => connected().some((d) => d.id === id);
  const mainDisplay = () => connected().find((d) => d.main) ?? connected()[0];
  const resolved = (w) => (w.display === "main" ? mainDisplay().id : isConnected(w.display) ? w.display : mainDisplay().id);
  const waiting = (w) => w.display !== "main" && !isConnected(w.display);
  const order = (w) => S.ws.indexOf(w) + 1;
  const wsById = (id) => S.ws.find((w) => w.id === id);
  const plate = (w) => (w.colour === "auto" ? (S.ws.indexOf(w) % 6) + 1 : w.colour);
  const currentWs = (did) => {
    const here = S.ws.filter((w) => resolved(w) === did);
    return here.find((w) => w.id === S.current[did]) ?? here[0] ?? null;
  };
  const focusedWs = () => currentWs(S.focusDisplay);
  const freeDigit = () => DIGITS.find((d) => !S.ws.some((w) => w.key === d)) ?? null;
  const ruleFor = (app) => S.rules.find((r) => r.app === app);
  const spacing = (did) => { const own = S.space.own[did] ?? {}; return { inner: own.inner ?? S.space.inner, outer: own.outer ?? S.space.outer, layout: resolveIn(S, did, mapWs(did)?.id).mode }; };
  const ownGaps = (did) => S.space.own[did]?.inner != null;
  const parse = (sel = S.sel) => { const [kind, a, b] = sel.split(":"); return { kind, a, b }; };
  const displayName = (id) => (id === "main" ? "Main display" : disp(id)?.name ?? id);
  const guideSteps = () => [
    S.ws.length > 0,
    S.ws.some((w) => w.key),
    S.ws.length > 0,
    S.bar.on || !mac(),
    S.focus.on,
  ];
  const guideDone = () => guideSteps().filter(Boolean).length;

  // ---------- small builders ----------
  const ic = (name, cls = "") => `<span class="ic ${name} ${cls}"></span>`;
  const bigic = (name) => `<span class="bigic">${ic(name)}</span>`;
  const hint = (text, plain = false) => `<div class="hintl ${plain ? "plain" : ""}">${ic("ic-info", "sm")}<span>${text}</span></div>`;
  const sw = (on, act, label, extra = "") => `<button type="button" class="sw" role="switch" aria-checked="${on}" aria-label="${esc(label)}" data-act="${act}" ${extra}></button>`;
  const seg = (act, value, options, extra = "") => `<div class="seg" role="radiogroup">${options.map(([v, l]) => `<button type="button" role="radio" aria-checked="${String(v) === String(value)}" data-act="${act}" data-arg="${v}" ${extra}>${l}</button>`).join("")}</div>`;
  const card = (title, body, extra = "") => `<div class="card"><div class="card-head"><h3>${title}</h3>${extra}</div>${body}</div>`;
  const chord = (...keys) => `<span class="chord">${keys.map((k) => `<kbd class="kc xs">${k}</kbd>`).join("")}</span>`;
  const select = (act, value, options, extra = "") => `<select data-act="${act}" ${extra}>${options.map(([v, l]) => `<option value="${esc(v)}" ${String(v) === String(value) ? "selected" : ""}>${esc(l)}</option>`).join("")}</select>`;
  const slider = (act, label, value, min, max, unit = "", extra = "") => `<div class="field"><label>${label}</label><div class="slider"><input type="range" min="${min}" max="${max}" value="${value}" data-act="${act}" aria-label="${esc(label)}" ${extra}><output>${value}${unit}</output></div></div>`;
  const wchip = (w, extra = "") => `<button type="button" class="wchip ${waiting(w) ? "wait" : ""} ${S.sel === `ws:${w.id}` ? "sel" : ""}" data-sel="ws:${w.id}" draggable="true" data-drag="${w.id}" ${extra}><span class="plate c${plate(w)}">${order(w)}</span>${esc(w.name)}${w === focusedWs() && !waiting(w) ? '<span class="mark-focused"></span>' : S.current[resolved(w)] === w.id && currentWs(resolved(w)) === w ? '<span class="mark-active"></span>' : ""}</button>`;
  const appTile = (app, size = 44) => { const [t, l] = APPS[app] ?? [1, app[0]]; return `<span class="tile t${t}" style="width:${size}px;height:${size}px;border-radius:${size > 30 ? 12 : 6}px;display:grid;place-items:center;font:600 ${size > 30 ? 18 : 11}px/1 var(--mono)">${esc(l)}</span>`; };

  // ---------- the bar ----------
  function widgetFace(wid, compact = false) {
    switch (wid) {
      case "frontApp": return compact ? `<span class="appic">Z</span>` : `<span class="appic">Z</span>Zed`;
      case "ai": return `<span class="gl">◔</span>42%`;
      case "cpu": return `<span class="gl">CPU</span>10%`;
      case "memory": return `<span class="gl">MEM</span>62%`;
      case "battery": return `<span class="gl">▮</span>100%`;
      case "volume": return `<span class="gl">♪</span>60%`;
      case "clock": return "08:04";
      default: return wid;
    }
  }
  // A small display gets a compact bar: the front app's icon, the numbers,
  // the clock and a count of the readings it can't fit.
  function barHTML(d, preview = false, dw = 0) {
    const b = S.bar;
    const p = parse();
    const here = S.ws.filter((w) => resolved(w) === d.id);
    const cur = currentWs(d.id);
    // Small displays get a compact bar; very small ones keep only the numbers.
    const compact = !preview && dw > 0 && dw < 300;
    const tiny = compact && dw < 170;
    const left = b.position === "left" || (b.position === "leftIfNoNotch" && !d.notch);
    const nums = here.map((w) => `<i class="${w === cur ? `on ${b.current}` : ""}">${order(w)}</i>`);
    if (!nums.length) nums.push(`<i style="opacity:.5">–</i>`);
    if (!left && d.notch) nums.splice(Math.ceil(nums.length / 2), 0, `<b class="cam" ${compact ? 'style="width:22px"' : ""}></b>`);
    const btn = (cls, sel, label, inner) => preview
      ? `<span class="${cls}">${inner}</span>`
      : `<button type="button" class="${cls} hitp ${S.sel === sel ? "is-sel" : ""}" data-sel="${sel}" data-label="${esc(label)}" aria-label="${esc(label)}">${inner}</button>`;
    const notch = btn(`fnotch ${left ? "left" : b.notch}`, `part:${d.id}:workspaces`, "Workspace numbers", nums.join(""));
    const all = b.widgets[d.id] ?? [];
    let shown = all;
    if (tiny) shown = [];
    else if (compact) shown = all.filter((w) => w === "frontApp" || w === "clock");
    const hidden = all.length - shown.length;
    const caps = (side) => shown.filter((w) => WIDGETS[w].side === side).map((w) => btn("fcapb", `part:${d.id}:${w}`, `${WIDGETS[w].label} on the bar`, widgetFace(w, compact))).join("");
    const more = hidden && !tiny && !d.notch ? btn("fcapb", `bar:${d.id}`, `${hidden} more readings`, `+${hidden}`) : "";
    const hit = preview ? "" : `<button type="button" class="fbar-hit hitp ${p.kind === "bar" && p.a === d.id ? "is-sel" : ""}" data-sel="bar:${d.id}" data-label="Workspace bar on ${esc(d.name)}" aria-label="Workspace bar on ${esc(d.name)}"></button>`;
    return `<div class="fbar ${b.theme}">${hit}<div class="grp">${caps("left")}${left ? notch : ""}</div>${left ? "" : notch}<div class="grp">${more}${caps("right")}</div></div>`;
  }
  // With the bar off, its place stays on the map so you can turn it back on.
  const barOffHTML = (d) => `<button type="button" class="fbar-off hitp ${parse().kind === "bar" && parse().a === d.id ? "is-sel" : ""}" data-sel="bar:${d.id}" data-label="Workspace bar · off" aria-label="Workspace bar is off. Select to turn it on.">Workspace bar is off</button>`;

  // ---------- the map ----------
  // ---------- zones: resolving and geometry ----------
  const EPS = 0.001;
  const MINF = 0.08;
  const SNAPS = [[1 / 4, "1/4"], [1 / 3, "1/3"], [1 / 2, "1/2"], [2 / 3, "2/3"], [3 / 4, "3/4"]];
  const near = (a, b) => Math.abs(a - b) < EPS;
  const T = (z) => ({ ...z, x: z.y, y: z.x, w: z.h, h: z.w });
  // On a portrait display a layout turns, so columns become rows.
  const isTurned = (d) => d?.kind === "portrait";
  const layoutOf = (lib, id) => lib[id] ?? lib.halves;
  const viewZones = (lib, id, d) => { const zs = layoutOf(lib, id).zones; return isTurned(d) ? zs.map(T) : zs.map((z) => ({ ...z })); };
  function placeZones(zs, x0, y0, w, h, g) {
    return zs.map((z) => {
      const l = z.x > EPS ? g / 2 : 0, r = z.x + z.w < 1 - EPS ? g / 2 : 0, t = z.y > EPS ? g / 2 : 0, b = z.y + z.h < 1 - EPS ? g / 2 : 0;
      return { id: z.id, x: x0 + z.x * w + l, y: y0 + z.y * h + t, w: z.w * w - l - r, h: z.h * h - t - b };
    });
  }
  const scopeLabel = (key) => {
    if (key === "default") return "Default";
    if (key.startsWith("display:")) return disp(key.slice(8))?.name ?? key;
    const [wid, did] = key.split("@");
    return did ? `${wsById(wid)?.name ?? wid} on ${disp(did)?.name ?? did}` : wsById(wid)?.name ?? wid;
  };
  const scopeGet = (src, key) => (key === "default" ? src.space : key.startsWith("display:") ? src.space.own[key.slice(8)] : src.wsl[key]);
  function scopeSet(src, key, field, value) {
    if (key === "default") { if (value != null) src.space[field] = value; return; }
    const bag = key.startsWith("display:") ? src.space.own : src.wsl;
    const k = key.startsWith("display:") ? key.slice(8) : key;
    if (value == null) { if (bag[k]) { delete bag[k][field]; if (!Object.keys(bag[k]).length) delete bag[k]; } }
    else (bag[k] ??= {})[field] = value;
  }
  // The four levels, most specific first.
  function chainFor(src, did, wid) {
    const w = wid ? wsById(wid) : null;
    return [
      w && { key: `${wid}@${did}`, sub: "This Workspace on this display" },
      w && { key: wid, sub: "This Workspace on any display" },
      { key: `display:${did}`, sub: "Every Workspace on this display" },
      { key: "default", sub: "Everywhere else" },
    ].filter(Boolean).map((c) => ({ ...c, label: scopeLabel(c.key), v: scopeGet(src, c.key) }));
  }
  function resolveIn(src, did, wid, from = 0) {
    const chain = chainFor(src, did, wid);
    const rest = chain.slice(from);
    const modeAt = rest.find((c) => c.v?.layout);
    const zonesAt = rest.find((c) => c.v?.zones);
    return { chain, mode: modeAt.v.layout, modeAt, zones: zonesAt.v.zones, zonesAt };
  }
  // The places that name a zone layout.
  function usersOf(src, id) {
    const out = [];
    if (src.space.zones === id) out.push("default");
    Object.entries(src.space.own).forEach(([k, v]) => { if (v.zones === id && !S.forgotten.includes(k)) out.push(`display:${k}`); });
    Object.entries(src.wsl).forEach(([k, v]) => { if (v.zones === id && wsById(k.split("@")[0])) out.push(k); });
    return out;
  }
  // A display shows the layout of its current Workspace, or of the selected
  // Workspace when that one lives there.
  function mapWs(did) {
    const p = parse();
    if (p.kind === "ws") { const w = wsById(p.a); if (w && resolved(w) === did) return w; }
    return currentWs(did);
  }
  const zThumb = (lib, id, d, cls = "") => `<span class="zth ${cls}" aria-hidden="true">${viewZones(lib, id, d).map((z, i) => `<i style="left:calc(${z.x * 100}% + 2px);top:calc(${z.y * 100}% + 2px);width:calc(${z.w * 100}% - 4px);height:calc(${z.h * 100}% - 4px)">${cls.includes("big") ? i + 1 : ""}</i>`).join("")}</span>`;
  function rects(n, W, H, top, o, g, layout) {
    if (!n) return [];
    const x0 = o, y0 = top + o, w = W - 2 * o, h = H - top - 2 * o;
    if (layout === "accordion") { const off = 12; return h > w ? Array.from({ length: n }, (_, i) => ({ x: x0, y: y0 + i * off, w, h: h - (n - 1) * off })) : Array.from({ length: n }, (_, i) => ({ x: x0 + i * off, y: y0, w: w - (n - 1) * off, h })); }
    if (n === 1) return [{ x: x0, y: y0, w, h }];
    if (h > w) { const rh = (h - g * (n - 1)) / n; return Array.from({ length: n }, (_, i) => ({ x: x0, y: y0 + i * (rh + g), w, h: rh })); }
    const lw = (w - g) / 2, rest = n - 1, rh = (h - g * (rest - 1)) / rest;
    return [{ x: x0, y: y0, w: lw, h }, ...Array.from({ length: rest }, (_, i) => ({ x: x0 + lw + g, y: y0 + i * (rh + g), w: lw, h: rh }))];
  }
  const lines = `<div class="ln"><i></i><i></i><i></i><i></i><i></i></div>`;
  const dispIcon = (d) => (d.kind === "laptop" ? "ic-laptop" : "ic-display");
  function displayHTML(d) {
    const p = parse();
    const first = S.ws.length === 0;
    const dw = Math.round(d.w * K), dh = Math.round(d.h * K);
    const W = dw - 14, H = dh - 14;
    const top = mac() ? (S.bar.on ? 22 : 18) : 0;
    const sp = spacing(d.id);
    const o = Math.max(2, sp.outer * 0.55), g = Math.max(2, sp.inner * 0.55);
    const cur = currentWs(d.id);
    const shown = mapWs(d.id);
    const rz = resolveIn(S, d.id, shown?.id);
    const zones = !first && rz.mode === "zones" ? placeZones(viewZones(S.zl, rz.zones, d), o, top + o, W - 2 * o, H - top - 2 * o, g) : null;
    let n = first || cur ? SAMPLE[d.kind] : 0;
    let r;
    if (first) r = Array.from({ length: n }, (_, i) => ({ x: 14 + i * 30 * K, y: top + 14 + i * 18 * K, w: W * 0.55, h: (H - top) * 0.5 }));
    // Windows fill zones in number order; the last zone stays empty to show
    // that a zone keeps its place.
    else if (zones) { n = Math.min(n, Math.max(1, zones.length - 1)); r = zones.slice(0, n); }
    else r = rects(n, W, H, top, o, g, sp.layout);
    const focusHere = !first && d.id === S.focusDisplay && n > 0;
    const layoutSel = (p.kind === "layout" && (!p.a || p.a === d.id));
    let wins = zones ? zones.map((z, i) => `<span class="fzone ${i >= n ? "kept" : ""}" style="left:${z.x}px;top:${z.y}px;width:${z.w}px;height:${z.h}px">${i + 1}</span>`).join("") : "";
    r.forEach((rc, i) => {
      const isFocus = focusHere && i === 0;
      const sel = first ? "guide" : isFocus ? "focus" : `layout:${d.id}`;
      const label = first ? "A window that isn’t in a Workspace yet" : isFocus ? "Focus highlight" : `Layout on ${d.name}`;
      const z = sp.layout === "accordion" ? `z-index:${2 + n - i};` : "";
      wins += `<button type="button" class="fwin hitp ${first ? "loose" : ""} ${S.sel === sel && isFocus ? "is-sel" : ""}" data-sel="${sel}" data-label="${esc(label)}" aria-label="${esc(label)}" style="left:${rc.x}px;top:${rc.y}px;width:${rc.w}px;height:${rc.h}px;${z}"><span class="tb"><i></i><i></i><i></i></span>${lines}</button>`;
    });
    let fx = "";
    if (focusHere && S.focus.on) {
      const f = r[0];
      const fc = S.focus.colour === "workspace" ? `var(--c${plate(cur)})` : S.focus.colour === "custom" ? S.focus.custom : "var(--accent)";
      const look = S.managing === "paused" ? "look-dashed" : `look-${S.focus.style}`;
      fx = `<div class="fx ${look}" style="left:${f.x - 1}px;top:${f.y - 1}px;width:${f.w + 2}px;height:${f.h + 2}px;--fc:${fc};${sp.layout === "accordion" ? `z-index:${3 + n}` : ""}"></div>`;
    }
    const empty = !n ? `<div class="fempty">No Workspaces on this display</div>` : "";
    const preview = shown && cur && shown !== cur ? `<span class="fprev">${esc(shown.name)}’s layout</span>` : "";
    const gaps = first ? "" : `<button type="button" class="fgaps hitp ${layoutSel ? "show" : ""}" data-sel="layout:${d.id}" data-label="Layout and spacing on ${esc(d.name)}" aria-label="Layout and spacing on ${esc(d.name)}"></button>`;
    const shelf = S.ws.filter((w) => resolved(w) === d.id).map((w) => wchip(w)).join("");
    const isSel = p.kind === "display" && p.a === d.id;
    const base = d.kind === "laptop" ? `<div class="fd-base"></div>` : `<div class="fd-stand"></div><div class="fd-foot"></div>`;
    const bar = !mac() ? "" : S.bar.on ? barHTML(d, false, dw) : barOffHTML(d);
    return `<div class="fd ${d.kind} ${isSel ? "is-sel" : ""}" style="--w:${dw}px;--h:${dh}px">
      <div class="fd-unit"><div class="fd-screen"><button type="button" class="fd-bezel" data-sel="display:${d.id}" data-label="${esc(d.full)}" aria-label="${esc(d.full)} display"></button>
        <div class="fd-in">${gaps}${wins}${fx}${empty}${preview}${bar}</div></div>${base}</div>
      <button type="button" class="fd-cap" data-sel="display:${d.id}">${ic(dispIcon(d), "sm")}<b>${esc(d.name)}</b>${d.main ? '<span class="tag">Main</span>' : ""}${d.notch && dw >= 250 ? '<span class="tag">Notch</span>' : ""}${dw >= 250 ? `<span class="faint small">${d.res}</span>` : ""}</button>
      <div class="shelf" data-shelf="${d.id}" aria-label="Workspaces on ${esc(d.name)}">${shelf}<button type="button" class="wchip add" data-act="new" data-arg="display:${d.id}" aria-label="New Workspace on ${esc(d.name)}">${ic("ic-plus", "sm")}${S.ws.length ? "" : "New Workspace"}</button></div>
    </div>`;
  }
  // Displays that aren't connected keep their settings. They sit in a row
  // under the map, with the Workspaces that wait for them.
  function rememberedHTML() {
    const list = remembered();
    if (!list.length) return "";
    return `<div class="fremem" data-shelfless><span class="faint small">${ic("ic-unplug", "sm")} Not connected · settings kept</span>${list.map((d) => {
      const n = S.ws.filter((w) => w.display === d.id).length;
      return `<button type="button" class="rchip ${S.sel === `display:${d.id}` ? "sel" : ""}" data-sel="display:${d.id}" data-label="${esc(d.full)} · not connected">${ic(dispIcon(d), "sm")}<b>${esc(d.name)}</b><span class="faint small">${n ? `${n} ${n === 1 ? "Workspace waits" : "Workspaces wait"}` : `Last connected ${d.seen}`}</span></button>`;
    }).join("")}</div>`;
  }
  function mapHTML() {
    return `<div class="fmap">${[...connected()].sort((a, b) => a.x - b.x).map(displayHTML).join("")}</div>${rememberedHTML()}`;
  }
  function keysHTML() {
    if (!mac()) return `<div class="fkeys"><div class="fkeys-head"><h3>Keys</h3></div><p class="faint small">Workspace keys work on macOS, where Nimble manages windows.</p></div>`;
    const send = S.keyView === "send";
    const p = parse();
    const caps = DIGITS.map((dg) => {
      const w = S.ws.find((x) => x.key === dg);
      if (!w) return `<button type="button" class="kb empty" data-act="new" data-arg="key:${dg}" data-label="Free · make a Workspace with ${dg}"><span class="cap">${dg}</span><small>Free</small></button>`;
      return `<button type="button" class="kb ${S.sel === `ws:${w.id}` ? "sel" : ""}" data-sel="ws:${w.id}" style="--pc:var(--c${plate(w)})" data-label="${send ? "Send window and follow to" : "Switch to"} ${esc(w.name)}"><span class="cap">${dg}</span><small>${esc(w.name)}</small></button>`;
    }).join("");
    const mods = send ? `<div class="kb mod held"><span class="cap">⌥</span><small>Option</small></div><div class="kb mod held"><span class="cap">⇧</span><small>Shift</small></div>` : `<div class="kb mod held"><span class="cap">⌥</span><small>Option</small></div>`;
    return `<div class="fkeys ${p.kind === "keys" ? "is-sel" : ""}"><div class="fkeys-head"><h3>Keys</h3>${seg("keyview", S.keyView, [["switch", "Switch"], ["send", "Send and follow"]])}</div><div class="kstrip">${mods}<span class="kplus">+</span>${caps}</div></div>`;
  }

  // ---------- the toolbar, strip and list ----------
  function toolbarHTML() {
    return `<div class="titlebar"><span class="lights"><i></i><i></i><i></i></span><span style="margin:0 auto;padding-right:50px">Nimble</span></div>
    <header class="toolbar"><div class="logo"><svg viewBox="0 0 120 120" role="img" aria-label="Nimble"><rect x="14" y="16" width="42" height="88" rx="11" fill="currentColor"></rect><rect x="64" y="64" width="42" height="40" rx="11" fill="currentColor" opacity="0.34"></rect><rect x="64" y="16" width="42" height="40" rx="11" fill="var(--accent)" transform="translate(6 -7) rotate(-13 85 36)"></rect></svg><span aria-hidden="true">nimble</span></div>
      <nav class="seg" aria-label="Sections"><button type="button" aria-current="page">Workspaces</button><button type="button" data-act="open-benches">Benches</button><button type="button">Leader Cuts</button></nav>
      <div class="tb-right"><span class="tb-status"><span>Leaders</span><span class="live"></span><kbd class="kc xs">Right ⌘</kbd></span><button type="button" class="gear" aria-label="Settings">${ic("ic-gear")}</button><span class="tb-ver"><span class="mono">0.39.0</span><span class="chan">Edge</span></span></div></header>`;
  }
  function stripHTML() {
    if (!mac()) return `<div class="mgr"><div class="mgr-state"><span class="live off"></span><b>Window management is available on macOS</b><span class="why">Workspaces, the bar and Workspace keys need macOS. The focus highlight works here.</span></div></div>`;
    const away = remembered().filter((d) => S.ws.some((w) => w.display === d.id));
    const more = `<button type="button" class="btn sm" data-act="menu" data-arg="mgr">More ${ic("ic-down", "sm")}</button>`;
    if (S.managing === "off") return `<div class="mgr"><div class="mgr-state"><span class="live off"></span><b>Window management is off</b><span class="why">Turn it on to tile windows into Workspaces.</span></div><div class="mgr-acts"><button type="button" class="btn sm ink" data-act="manage" data-arg="on">Turn on</button>${more}</div></div>`;
    if (S.managing === "paused") return `<div class="mgr warn"><div class="mgr-state"><span class="live pause"></span><b>Paused</b><span class="why">Windows stay where they are and keys don’t switch. The focus highlight is dashed.</span></div><div class="mgr-acts"><button type="button" class="btn sm" data-act="manage" data-arg="on">${ic("ic-play", "sm")}Resume</button>${more}</div></div>`;
    const count = `${connected().length} ${connected().length === 1 ? "display" : "displays"}`;
    const why = away.length ? `${count} · ${away.map((d) => esc(d.name)).join(" and ")} ${away.length === 1 ? "isn’t" : "aren’t"} connected, so ${away.length === 1 ? "its" : "their"} Workspaces are on ${esc(mainDisplay().name)}` : `${count} · 9 windows tiled`;
    return `<div class="mgr"><div class="mgr-state"><span class="live"></span><b>Managing windows</b><span class="why">${why}</span></div><div class="mgr-acts"><button type="button" class="btn sm" data-act="manage" data-arg="paused">${ic("ic-pause", "sm")}Pause</button>${more}</div></div>`;
  }
  function railHTML() {
    const p = parse();
    const rows = S.ws.map((w) => {
      const f = w === focusedWs();
      const active = !f && currentWs(resolved(w)) === w;
      const state = waiting(w) ? `Waiting · on ${esc(disp(resolved(w)).name)}` : f ? `<span class="state focused"><span class="mark-focused"></span>Focused · ${esc(disp(resolved(w)).name)}</span>` : active ? `<span class="mark-active" style="display:inline-block;margin-right:4px"></span>Active · ${esc(disp(resolved(w)).name)}` : esc(displayName(w.display));
      return `<li><div class="wkr ${S.sel === `ws:${w.id}` ? "sel" : ""}" role="option" aria-selected="${S.sel === `ws:${w.id}`}" tabindex="0" draggable="true" data-drag="${w.id}" data-row="${w.id}" data-sel="ws:${w.id}" title="${esc(w.name)}">${ic("ic-grip", "grip")}<span class="plate c${plate(w)}">${order(w)}</span><span class="wkr-txt"><b>${esc(w.name)}</b><small>${state}</small></span><span class="wkr-end">${w.key && mac() ? `<kbd class="kc xs">⌥${w.key}</kbd>` : ""}</span></div></li>`;
    }).join("");
    const nav = (sel, icon, title, sub) => `<li><div class="navr ${p.kind === sel ? "sel" : ""}" role="button" tabindex="0" data-sel="${sel}" title="${title}"><span class="navic">${ic(icon)}</span><span><b>${title}</b><small>${sub}</small></span>${ic("ic-chev", "sm faint")}</div></li>`;
    const keyCount = S.ws.filter((w) => w.key).length * 2 + 17;
    const guide = guideDone() < 5 && S.guideHidden ? `<button type="button" class="guide-chip" data-sel="guide" style="border:0;cursor:pointer">Setup ${guideDone()} of 5<span class="meter" style="--p:${guideDone() * 20}%"><i></i></span></button>` : "";
    return `<aside class="rail" aria-label="Workspaces and behaviour">
      <div class="lp-head"><h1>Workspaces</h1><div class="row" style="gap:4px;flex-wrap:nowrap"><button type="button" class="btn ink sm new-btn" data-act="new" aria-label="New Workspace">${ic("ic-plus", "sm")}<span class="lbl">New</span></button><button type="button" class="icon-btn" data-act="fold" aria-label="${folded ? "Show the list" : "Fold the list"}">${ic(folded ? "ic-chev" : "ic-chevback")}</button></div></div>
      <div class="lp-sub"><span>${S.ws.length ? `${S.ws.length} Workspaces` : "No Workspaces yet"}</span></div>${guide}
      ${S.ws.length ? `<ul class="wkl" role="listbox" aria-label="Workspaces">${rows}</ul><p class="hint">Drag or ⌥ ↑ ⌥ ↓ to reorder</p>` : `<div class="empty"><span>A Workspace is a named group of windows on one display.</span><button type="button" class="btn sm ink" data-act="new">${ic("ic-plus", "sm")}New Workspace</button></div>`}
      <p class="lp-group">Behaviour</p>
      <ul class="wkl">
        ${nav("keys", "ic-key", "Keys", mac() ? `${keyCount} set` : "macOS only")}
        ${nav("layout", "ic-tiles", "Layout and spacing", `${MODES[S.space.layout]} · ${S.space.inner} pt`)}
        ${nav("rules", "ic-exclude", "App rules", `${S.rules.length} rules`)}
        ${nav("events", "ic-play", "Events", S.events.window ? "2 set" : "1 set")}
      </ul></aside>`;
  }

  // ---------- the right pane ----------
  const ihead = (icon, title, meta, acts = "", below = "") => `<div class="ih">${icon}<div style="min-width:0"><h2>${title}</h2><div class="meta">${meta}</div>${below ? `<div class="btnrow" style="margin-top:8px">${below}</div>` : ""}</div><div class="acts">${acts}</div></div>`;
  const narrowClose = () => (S.narrow ? `<button type="button" class="icon-btn" data-sel="desktop" aria-label="Close">${ic("ic-x")}</button>` : "");

  const PANES = {
    desktop() {
      const d0 = connected()[0];
      const tries = [
        mac() ? (S.bar.on ? ["ic-bar", "The bar", "Its look, its numbers and its readings", `bar:${d0.id}`] : ["ic-bar", "The dashed bar strip", "The Workspace bar is off. Turn it back on", `bar:${d0.id}`]) : null,
        ["ic-focus", "The highlighted window", "How the focus highlight looks", "focus"],
        ["ic-tiles", "The other windows", "That display’s layout and gaps", `layout:${d0.id}`],
        ["ic-display", "A display’s name", "Its Workspaces, bar and layout", `display:${d0.id}`],
      ].filter(Boolean);
      return `${ihead(bigic("ic-display"), "Your desktop", `${connected().length} ${connected().length === 1 ? "display" : "displays"} · ${S.ws.length} Workspaces`, narrowClose())}
        ${hint("Select part of a display to change it. Selecting a Workspace doesn’t switch to it.")}
        ${card("Try selecting", `<div class="tryl">${tries.map(([i, t, s, sel]) => `<button type="button" data-sel="${sel}" data-flash="${sel}"><span class="tic">${ic(i)}</span><span><b>${t}</b><small>${s}</small></span>${ic("ic-chev", "sm faint")}</button>`).join("")}</div>`)}
        ${card("On every display", `${mac() ? `<div class="prow"><span><b>Workspace bar</b><small>${S.bar.on ? `${esc(S.bar.look)} look · <a class="ln" data-sel="bar:${d0.id}">Change</a>` : "Off"}</small></span>${sw(S.bar.on, "bar-on", "Show the Workspace bar")}</div>` : ""}
          <div class="prow"><span><b>Focus highlight</b><small>${S.focus.on ? `${FOCUS_STYLES.find((f) => f[0] === S.focus.style)[1]} · <a class="ln" data-sel="focus">Change</a>` : "Off"}</small></span>${sw(S.focus.on, "focus-on", "Highlight the focused window")}</div>`)}
        <div class="btnrow"><button type="button" class="btn ink" data-act="new">${ic("ic-plus", "sm")}New Workspace</button>${mac() ? `<button type="button" class="btn" data-act="dialog" data-arg="suggest">Use suggested keys…</button>` : ""}</div>`;
    },
    guide() {
      const done = guideSteps();
      const nowAt = done.findIndex((x) => !x);
      const step = (i, title, body) => `<li class="gstep ${done[i] ? "done" : ""} ${i === nowAt ? "now" : ""}"><span class="n">${done[i] ? "✓" : i + 1}</span><b>${title}</b>${i === nowAt || (!done[i] && i < nowAt + 1) ? `<div class="gb">${body}</div>` : ""}</li>`;
      const w = S.ws[0];
      return `${ihead(bigic("ic-sparkle"), "Set up your desktop", `${guideDone()} of 5 done`, narrowClose())}
        <p class="faint small">Five steps. Each one changes the picture of your displays on the left.</p>
        <ol class="gsteps">
          ${step(0, "Make a Workspace", `<span>A Workspace is a named group of windows on one display, such as Code or Mail.</span><div class="btnrow"><button type="button" class="btn ink sm" data-act="new">${ic("ic-plus", "sm")}New Workspace</button></div>`)}
          ${step(1, "Give it keys", `<span>Hold ${chord("⌥")} and press its number to switch to it.</span><div class="btnrow"><button type="button" class="btn sm" data-act="dialog" data-arg="suggest">Use suggested keys…</button></div>`)}
          ${step(2, "Choose its display", w ? `<span>${esc(w.name)} is on ${esc(displayName(w.display))}. Drag its chip under another display to move it.</span>` : `<span>Drag a Workspace’s chip under a display.</span>`)}
          ${mac() ? step(3, "Show the Workspace bar", `<span>It shows each display’s Workspaces across the top.</span><div class="prow"><span><b>Workspace bar</b></span>${sw(S.bar.on, "bar-on", "Show the Workspace bar")}</div>`) : ""}
          ${step(4, "Pick a focus highlight", `<span>It marks the window you’re using.</span>${focusTiles()}`)}
        </ol>
        ${done.every(Boolean) ? hint("You’re set up. Select any part of a display to fine-tune it.") : ""}
        <div class="btnrow"><button type="button" class="btn ghost" data-act="guide-hide">${done.every(Boolean) ? "Close the guide" : "Not now"}</button></div>`;
    },
    ws(id) {
      const w = wsById(id);
      if (!w) return PANES.desktop();
      const focused = w === focusedWs();
      const d = disp(resolved(w));
      const state = waiting(w) ? `Waiting on ${esc(d.name)}` : focused ? `<span class="state focused"><span class="mark-focused"></span>Focused on ${esc(d.name)}</span>` : currentWs(d.id) === w ? `Active on ${esc(d.name)}` : `On ${esc(d.name)}`;
      const why = focused ? "This Workspace is already focused." : S.managing === "paused" ? "Resume to switch." : S.managing === "off" ? "Turn on window management to switch." : "";
      const below = `<button type="button" class="btn sm" data-act="switch" data-arg="${w.id}" ${why ? `disabled title="${why}"` : ""}>Switch to</button><button type="button" class="btn sm" data-act="menu" data-arg="ws:${w.id}" aria-label="More for ${esc(w.name)}">More ${ic("ic-down", "sm")}</button>${why ? `<small class="faint">${why}</small>` : ""}`;
      const opts = [["main", "Main display"], ...connected().map((x) => [x.id, x.full]), ...remembered().map((x) => [x.id, `${x.full} · Not connected`])];
      const actList = (list, trigger) => list.length
        ? `<ol class="acts-list">${list.map((a, i) => `<li class="act2"><span class="tyb">${ic({ bench: "ic-bench", url: "ic-url", app: "ic-app", command: "ic-cmd" }[a.kind])}</span><span style="min-width:0"><b>${esc(a.title)}</b><small>${esc(a.detail)}</small>${a.when ? `<small class="${a.result}">${a.result === "ok" ? ic("ic-check", "sm") : ic("ic-warn", "sm")} ${esc(a.when)}</small>` : ""}</span><button type="button" class="icon-btn" data-act="act-remove" data-arg="${trigger}:${i}" aria-label="Remove ${esc(a.title)}">${ic("ic-x", "sm")}</button></li>`).join("")}</ol>`
        : `<p class="faint small">Nothing yet.</p>`;
      const keys = !mac() ? `<p class="faint small">Workspace keys work on macOS.</p>` : w.key
        ? `<div class="krow"><span>Switch to ${esc(w.name)}</span><button type="button" class="chord-btn ${S.rec === `${w.id}` ? "rec" : ""}" data-act="rec" data-arg="${w.id}" aria-label="Change the key">${S.rec === w.id ? `<span class="faint small">Press a number…</span>` : chord("⌥", w.key)}</button></div><div class="krow"><span>Send window and follow</span>${chord("⌥", "⇧", w.key)}</div>`
        : `<div class="krow"><span class="faint small">No keys.</span>${freeDigit() ? `<button type="button" class="btn sm" data-act="give-key" data-arg="${w.id}">Use ${chord("⌥", freeDigit())}</button>` : ""}</div>`;
      return `${ihead(`<span class="plate lg c${plate(w)}">${order(w)}</span>`, `<button type="button" data-act="dialog" data-arg="rename:${w.id}" title="Rename">${esc(w.name)} ${ic("ic-pencil")}</button>`, `Workspace ${order(w)} of ${S.ws.length} · ${state}`, narrowClose(), below)}
        ${hint(`Drag ${esc(w.name)}’s chip under another display to move it. Selecting it here doesn’t switch to it.`)}
        ${card("Display", `${select("ws-display", w.display, opts, `aria-label="Display for ${esc(w.name)}"`)}${waiting(w) ? `<p class="faint small">${esc(displayName(w.display))} isn’t connected. ${esc(w.name)} waits on ${esc(d.name)} until it’s back.</p>` : ""}`)}
        ${wsLayoutCard(w, d)}
        ${card("Colour", `<div class="swatches"><button type="button" class="swatch auto ${w.colour === "auto" ? "on" : ""}" data-act="ws-colour" data-arg="auto" aria-label="Auto">A</button>${[1, 2, 3, 4, 5, 6].map((c) => `<button type="button" class="swatch c${c} ${w.colour === c ? "on" : ""}" data-act="ws-colour" data-arg="${c}" aria-label="Colour ${c}"></button>`).join("")}</div>`, `<span class="sub">In the bar and the keys</span>`)}
        ${card("Keys", keys, mac() ? `<a class="ln small" data-sel="keys">All keys</a>` : "")}
        ${card(`When you switch to ${esc(w.name)}`, actList(w.enter, "enter"), `<button type="button" class="btn sm" data-act="dialog" data-arg="action:enter:${w.id}">${ic("ic-plus", "sm")}Add</button>`)}
        ${card(`When you leave ${esc(w.name)}`, actList(w.leave, "leave"), `<button type="button" class="btn sm" data-act="dialog" data-arg="action:leave:${w.id}">${ic("ic-plus", "sm")}Add</button>`)}
        <p class="foot-note">${w.benches.length ? `Bench <b>${esc(w.benches[0])}</b> lands here. ` : ""}Actions run while window management is on, starting with the Workspace you leave.</p>`;
    },
    display(id) {
      const d = disp(id);
      const sp = spacing(id);
      const own = ownGaps(id);
      const rd = resolveIn(S, id, null);
      const layoutName = `${MODES[rd.mode]}${rd.mode === "zones" ? ` · ${layoutOf(S.zl, rd.zones).name}` : ""}`;
      const wsOwn = Object.keys(S.wsl).filter((k) => k.endsWith(`@${id}`) && wsById(k.split("@")[0]));
      const kept = `<ul class="impact"><li>${ic("ic-tiles")}<span>Layout · ${esc(layoutName)}${own ? ` · ${sp.inner} between, ${sp.outer} around` : " · default gaps"}</span><span></span></li>${wsOwn.length ? `<li>${ic("ic-zones")}<span>${wsOwn.map((k) => esc(wsById(k.split("@")[0]).name)).join(", ")}: own zones here</span><span></span></li>` : ""}${mac() ? `<li>${ic("ic-bar")}<span>Bar · ${esc(LAYOUTS.find((l) => l[0] === S.bar.layout[id])[1])} layout · ${(S.bar.widgets[id] ?? []).length} readings</span><span></span></li>` : ""}${S.ws.some((w) => w.display === id) ? `<li>${ic("ic-grip")}<span>${S.ws.filter((w) => w.display === id).length} Workspaces</span><span></span></li>` : ""}</ul>`;
      if (!isConnected(id)) {
        const waitingHere = S.ws.filter((w) => w.display === id);
        return `${ihead(bigic("ic-unplug"), esc(d.full), `Not connected · last connected ${d.seen === "now" ? "today" : d.seen}`, narrowClose())}
          ${hint(`Nimble keeps ${esc(d.name)}’s settings and uses them again as soon as it’s connected.`)}
          ${card("Kept for when it’s back", kept)}
          ${waitingHere.length ? card("Waiting on " + esc(mainDisplay().name), `<div class="wschips">${waitingHere.map((w) => wchip(w)).join("")}</div><p class="faint small">Drag one under a connected display to move it for good.</p>`) : ""}
          <div class="btnrow"><button type="button" class="btn sm danger" data-act="dialog" data-arg="forget:${id}">Forget ${esc(d.name)}…</button></div>`;
      }
      const here = S.ws.filter((w) => resolved(w) === id);
      return `${ihead(bigic(dispIcon(d)), esc(d.full), `${d.main ? "Main display · " : ""}${d.res}${d.notch ? " · Notch" : ""}`, narrowClose())}
        ${hint(`Drag a Workspace’s chip onto ${esc(d.name)} to move it here.`)}
        ${card(`Workspaces on ${esc(d.name)}`, `<div class="wschips">${here.map((w) => wchip(w)).join("") || `<span class="faint small">None yet.</span>`}<button type="button" class="wchip add" data-act="new" data-arg="display:${id}">${ic("ic-plus", "sm")}New</button></div>`)}
        ${card("Layout", `<div class="prow"><span><b>${esc(layoutName)}</b><small>${S.space.own[id]?.layout ? "Its own" : "The default"} · ${sp.inner} between, ${sp.outer} around</small></span><button type="button" class="btn sm" data-sel="layout:${id}">Change</button></div>${rd.mode === "zones" ? zThumb(S.zl, rd.zones, d, "big") : ""}`)}
        ${mac() ? card("Bar on this display", S.bar.on ? `<div class="field"><label>Layout</label>${select("bar-layout", S.bar.layout[id], LAYOUTS, `data-arg="${id}"`)}</div><div class="btnrow"><button type="button" class="btn sm" data-act="dialog" data-arg="widgets:${id}">Readings…</button><a class="ln small" data-sel="bar:${id}">Bar look</a></div>` : `<div class="prow"><span><b>The Workspace bar is off</b><small>It shows on every display when it’s on.</small></span>${sw(false, "bar-on", "Show the Workspace bar")}</div>`) : ""}
        <p class="foot-note">Nimble remembers these settings for ${esc(d.name)}, and uses them again whenever it’s connected.</p>`;
    },
    bar(id) {
      const d = disp(id) ?? connected()[0];
      const ro = S.bar.look === "Default";
      return `${ihead(bigic("ic-bar"), "Workspace bar", `On ${connected().length} ${connected().length === 1 ? "display" : "displays"} · ${esc(S.bar.look)} look`, `${sw(S.bar.on, "bar-on", "Show the Workspace bar")}${narrowClose()}`)}
        ${S.bar.on ? hint("Select a number or a reading on the bar to change just that part.") : hint("The bar is off. Turn it on with the switch above, and it shows on every display. Its dashed strip stays on the map so you can always find it.")}
        ${card("Look", `${select("bar-look", S.bar.look, [...S.bar.looks.map((l) => [l, l === "Default" ? "Default (read-only)" : l]), ["__new", "New look…"]], 'aria-label="Bar look"')}
          <div class="prow"><span><b>Theme</b></span>${seg("bar-theme", S.bar.theme, [["glass", "Glass"], ["black", "Black"]], ro ? "disabled" : "")}</div>
          ${ro ? `<p class="faint small">Default is read-only. Duplicate it to change it.</p>` : ""}
          <div class="btnrow"><button type="button" class="btn sm" data-act="dialog" data-arg="look:layout" ${ro ? "disabled" : ""}>Edit look…</button><button type="button" class="btn sm" data-act="dup-look">Duplicate</button><button type="button" class="btn sm" data-act="menu" data-arg="look" aria-label="More for this look">More ${ic("ic-down", "sm")}</button></div>`)}
        ${card(`On ${esc(d.name)}`, `<div class="field"><label>Layout</label>${select("bar-layout", S.bar.layout[d.id], LAYOUTS, `data-arg="${d.id}"`)}</div><div class="btnrow"><button type="button" class="btn sm" data-act="dialog" data-arg="widgets:${d.id}">Readings…</button></div>`)}
        <p class="foot-note">The bar takes room at the top, so windows tile below it. Hide the macOS menu bar to use the space: in System Settings, set <b>Automatically hide and show the menu bar</b> to <b>Always</b>.</p>`;
    },
    part(id, wid) {
      const d = disp(id);
      const ro = S.bar.look === "Default";
      if (wid === "workspaces") {
        return `${ihead(bigic("ic-bar"), "Workspace numbers", `On ${esc(d.name)}’s bar · ${esc(S.bar.look)} look`, narrowClose())}
          ${hint("The numbers follow your Workspace order and keys. Changes here apply to the look on every display.")}
          ${card("Marker", `<div class="prow"><span><b>Current</b></span>${seg("bar-current", S.bar.current, [["pill", "Pill"], ["ring", "Ring"], ["bar", "Bar"], ["dot", "Dot"]], ro ? "disabled" : "")}</div>
            <div class="prow"><span><b>Position</b></span><span></span><div class="full">${seg("bar-position", S.bar.position, [["notch", "At the notch"], ["leftIfNoNotch", "Left if no notch"], ["left", "Left"]], ro ? "disabled" : "")}</div></div>
            <div class="prow"><span><b>Notch</b></span>${seg("bar-notch", S.bar.notch, [["black", "Black"], ["glass", "Glass"], ["split", "Split"]], ro ? "disabled" : "")}</div>`)}
          ${ro ? hint("Default is read-only. Duplicate it to change it.", true) : ""}
          <p class="foot-note">Slot size, top flare and camera gap are in <a class="ln" data-act="dialog" data-arg="look:notch">Edit look…</a></p>`;
      }
      const W = WIDGETS[wid];
      const list = S.bar.widgets[id];
      const same = list.filter((x) => WIDGETS[x].side === W.side);
      const pos = same.indexOf(wid);
      const ai = wid === "ai" ? card("Providers", `<div class="wlist">${S.bar.providers.map((p) => `<div class="wl">${ic("ic-sparkle", "sm")}<span>${p}</span><span class="faint small">${p === "Claude" ? "42%" : "18%"}</span><button type="button" class="icon-btn" data-act="provider-remove" data-arg="${p}" aria-label="Remove ${p}">${ic("ic-x", "sm")}</button></div>`).join("")}</div>
          <div class="prow"><span><b>Check every</b></span>${select("ai-interval", S.bar.interval, [["5", "5 minutes"], ["10", "10 minutes"], ["30", "30 minutes"]])}</div>
          <p class="faint small">Nimble checks only the providers you add, and only while a bar shows this reading.</p>`, `<button type="button" class="btn sm" data-act="menu" data-arg="ai">${ic("ic-plus", "sm")}Add</button>`) : "";
      const what = { frontApp: "Shows the app you’re using. Click it on the bar to see its windows.", cpu: "Click it on the bar to see what’s using the processor.", memory: "Click it on the bar to see memory pressure and the largest apps.", battery: "Click it on the bar to see charge and time left.", volume: "Click it on the bar to change the volume.", clock: "Click it on the bar to see the calendar.", ai: "Shows how much of your AI plans you’ve used." }[wid];
      return `${ihead(bigic(W.ic), W.label, `On ${esc(d.name)}’s bar`, narrowClose())}
        ${hint(what)}
        ${card("On this display", `<div class="prow"><span><b>Show on ${esc(d.name)}</b></span>${sw(true, "widget-hide", `Show ${W.label}`, `data-arg="${id}:${wid}"`)}</div>
          <div class="prow"><span><b>Move</b><small>${W.side === "left" ? "Left side" : "Right side"} · ${pos + 1} of ${same.length}</small></span><div class="btnrow"><button type="button" class="btn sm" data-act="widget-move" data-arg="${id}:${wid}:-1" ${pos === 0 ? "disabled" : ""} aria-label="Move left">←</button><button type="button" class="btn sm" data-act="widget-move" data-arg="${id}:${wid}:1" ${pos === same.length - 1 ? "disabled" : ""} aria-label="Move right">→</button></div></div>`, `<a class="ln small" data-act="dialog" data-arg="widgets:${id}">All readings</a>`)}
        ${ai}`;
    },
    focus() {
      const label = FOCUS_STYLES.find((f) => f[0] === S.focus.style)[1];
      const wayland = S.platform === "linux";
      return `${ihead(bigic("ic-focus"), "Focus highlight", `Marks the window you’re using · ${label}`, `${sw(S.focus.on && !wayland, "focus-on", "Highlight the focused window", wayland ? "disabled" : "")}${narrowClose()}`)}
        ${wayland ? `<div class="notice warn">${ic("ic-warn")}<div><b>Wayland doesn’t let apps draw over other windows</b><p>Copy a snippet that makes your compositor draw the highlight instead.</p><div class="btnrow" style="margin-top:6px"><button type="button" class="btn sm">${ic("ic-copy", "sm")}Copy the Hyprland snippet</button></div></div></div>` : ""}
        ${hint("It follows you to every display. While Nimble is paused it turns dashed, and while a leader menu is open it turns amber.")}
        ${card("Style", focusTiles())}
        ${card("Colour", `${seg("focus-colour", S.focus.colour, [["accent", "Accent"], ["workspace", "Workspace"], ["custom", "Custom"]])}${S.focus.colour === "custom" ? `<input type="color" value="${S.focus.custom}" data-act="focus-custom" aria-label="Custom colour" style="width:60px;height:30px;border:0;background:none">` : ""}${S.focus.colour === "workspace" ? `<p class="faint small">Each Workspace’s colour, as in the bar.</p>` : ""}`)}
        <div class="btnrow"><button type="button" class="btn sm" data-act="dialog" data-arg="focus:shape">Customise…</button><button type="button" class="btn sm" data-act="dialog" data-arg="focus:when">When it shows…</button></div>`;
    },
    layout(did) {
      const d = did ? disp(did) : null;
      const placing = card("Placing windows in zones", mac() ? `<div class="prow"><span><b>Snap while dragging</b><small>Hold ${chord(MODKEYS[S.place.mod][0])} as you drag a window, then let go over a zone</small></span>${sw(S.place.drag, "place-drag", "Snap while dragging")}</div>
          ${S.place.drag ? `<div class="prow"><span><b>Key to hold</b></span>${seg("place-mod", S.place.mod, Object.entries(MODKEYS).map(([k, [g, l]]) => [k, `${g} ${l}`]))}</div>` : ""}
          <div class="prow"><span><b>Zone picker</b><small>Press it, then a zone’s number</small></span>${chord("⌥", S.place.picker)}</div>
          <p class="faint small">New windows take the first empty zone. Drag a window out of its zone to float it at its old size.</p>
          <div class="btnrow"><button type="button" class="btn sm" data-act="zones-try" data-arg="display:${(connected().find((x) => resolveIn(S, x.id, null).mode === "zones") ?? mainDisplay()).id}">${ic("ic-play", "sm")}Try it…</button></div>`
        : `<p class="faint small">Nimble places windows in zones on macOS. You can set up and preview zones here, and they’re used when you open Nimble on a Mac.</p>`);
      if (!d) {
        const owners = DISPLAYS.filter((x) => S.space.own[x.id] && !S.forgotten.includes(x.id) && (S.space.own[x.id].layout || S.space.own[x.id].zones || ownGaps(x.id)));
        const mine = Object.entries(S.zl).filter(([, l]) => !l.builtIn);
        return `${ihead(bigic("ic-tiles"), "Layout and spacing", "The defaults for every display", narrowClose())}
          ${hint("A display or a Workspace can have its own layout. Select the windows on a display to change just that one.")}
          ${card("Layout", `${seg("layout", S.space.layout, [["tiles", "Tiles"], ["accordion", "Accordion"], ["zones", "Zones"]])}<p class="faint small">${S.space.layout === "zones" ? "Every display without its own layout uses zones." : mac() ? `Switch between Tiles and Accordion with ${chord("⌥", "/")}.` : ""}</p>`)}
          ${card("Zones", `<div class="prow"><span><b>${esc(layoutOf(S.zl, S.space.zones).name)}</b><small>${S.space.layout === "zones" ? "Used by every display without its own" : "Used when a display or Workspace switches to Zones"}</small></span><button type="button" class="btn sm" data-act="zones-open" data-arg="default">Edit zones…</button></div>${zThumb(S.zl, S.space.zones, mainDisplay(), "big")}
            ${mine.length ? `<div class="wlist">${mine.map(([id, l]) => { const u = usersOf(S, id); return `<div class="wl" style="grid-template-columns:44px minmax(0,1fr) auto"><span style="width:44px">${zThumb(S.zl, id, null)}</span><span><b class="small">${esc(l.name)}</b><small class="faint" style="display:block;font-size:11.5px">${u.length ? esc(u.map(scopeLabel).join(", ")) : "Not used"}</small></span><span class="faint small">${l.zones.length} zones</span></div>`; }).join("")}</div>` : ""}`, `<span class="sub">Your zone layouts</span>`)}
          ${card("Gaps", `${slider("gap-inner", "Between windows", S.space.inner, 0, 32, " pt", 'data-arg=""')}${slider("gap-outer", "Around the edges", S.space.outer, 0, 40, " pt", 'data-arg=""')}<p class="faint small">Zones keep these gaps too.</p>`)}
          ${placing}
          ${card("Animation", `<div class="prow"><span><b>Animate retiling</b><small>${S.space.duration} ms · ${S.space.easing}</small></span>${sw(S.space.animate, "animate", "Animate retiling")}</div><div class="btnrow"><button type="button" class="btn sm" data-act="dialog" data-arg="anim">More…</button></div>`)}
          ${owners.length ? card("Displays with their own", `<div class="wschips">${owners.map((x) => `<button type="button" class="wchip" data-sel="layout:${x.id}">${ic(dispIcon(x), "sm")}${esc(x.name)}<span class="faint small">${MODES[resolveIn(S, x.id, null).mode]}</span></button>`).join("")}</div>`) : ""}`;
      }
      const own = ownGaps(d.id);
      const sp = spacing(d.id);
      const scope = own ? `data-arg="${d.id}"` : 'data-arg=""';
      const rd = resolveIn(S, d.id, null);
      const shown = mapWs(d.id);
      const rs = resolveIn(S, d.id, shown?.id);
      const setHere = S.space.own[d.id]?.layout;
      const wsOwn = S.ws.filter((w) => resolved(w) === d.id && (S.wsl[w.id] || S.wsl[`${w.id}@${d.id}`]));
      const fromWs = shown && (rs.modeAt.key.startsWith(shown.id) || rs.zonesAt.key.startsWith(shown.id));
      return `${ihead(bigic("ic-tiles"), `Layout on ${esc(d.name)}`, setHere ? "Its own layout" : "Uses the default layout", narrowClose())}
        ${hint(fromWs ? `The map shows ${esc(shown.name)}, which has its own layout. These settings are for every other Workspace on ${esc(d.name)}.` : `Drag a slider and watch the windows on ${esc(d.name)} move.`)}
        ${card("Layout", `${seg("layout", rd.mode, [["tiles", "Tiles"], ["accordion", "Accordion"], ["zones", "Zones"]], `data-key="${d.id}"`)}<p class="faint small">${setHere ? `Only ${esc(d.name)}. <a class="ln" data-act="layout-clear" data-arg="${d.id}">Use the default (${MODES[S.space.layout]})</a>` : `From the default. Choosing one here sets ${esc(d.name)}’s own.`}</p>`)}
        ${rd.mode === "zones" ? card("Zones", `<div class="prow"><span><b>${esc(layoutOf(S.zl, rd.zones).name)}</b><small>${rd.zonesAt.key === "default" ? "From the default" : `Only ${esc(d.name)}`} · ${layoutOf(S.zl, rd.zones).zones.length} zones</small></span><button type="button" class="btn sm ink" data-act="zones-open" data-arg="display:${d.id}">Edit zones…</button></div>${zThumb(S.zl, rd.zones, d, "big")}<div class="btnrow"><button type="button" class="btn sm" data-act="zones-onscreen" data-arg="display:${d.id}" ${canEditOnScreen(d.id) ? "" : `disabled title="${esc(onScreenWhy(d.id))}"`}>${ic("ic-display", "sm")}Edit on ${esc(d.name)}</button></div><p class="faint small">Windows fill the zones in number order. An empty zone keeps its space.</p>`) : ""}
        ${wsOwn.length ? card("Workspaces with their own", `<div class="wschips">${wsOwn.map((w) => { const r = resolveIn(S, d.id, w.id); return `<button type="button" class="wchip" data-sel="ws:${w.id}"><span class="plate c${plate(w)}">${order(w)}</span>${esc(w.name)}<span class="faint small">${MODES[r.mode]}${r.mode === "zones" ? ` · ${esc(layoutOf(S.zl, r.zones).name)}` : ""}</span></button>`; }).join("")}</div><p class="faint small">Select one to preview it on the map.</p>`) : ""}
        ${card("Gaps", `<div class="prow"><span><b>Own gaps for ${esc(d.name)}</b><small>${own ? "Only this display" : "Changes here change the defaults"}</small></span>${sw(!!own, "own-gaps", "Own gaps", `data-arg="${d.id}"`)}</div>
          ${slider("gap-inner", "Between windows", sp.inner, 0, 32, " pt", scope)}${slider("gap-outer", "Around the edges", sp.outer, 0, 40, " pt", scope)}`)}
        <p class="foot-note">Animation and the defaults are in <a class="ln" data-sel="layout">Layout and spacing</a>. Nimble remembers ${esc(d.name)}’s layout for when it’s connected again.</p>`;
    },
    keys() {
      const n = S.ws.filter((w) => w.key).length;
      return `${ihead(bigic("ic-key"), "Keys", mac() ? `${n * 2 + 17} set · saved on this Mac` : "macOS only", narrowClose())}
        ${mac() ? hint("The keyboard under the map shows your Workspace keys. Select a key to open its Workspace, or a free key to make one.") : hint("Workspace and window keys work on macOS.", true)}
        ${mac() ? card("Workspace keys", `<div class="prow"><span><b>Match digit keys to the order</b><small>Reordering Workspaces renumbers their keys</small></span>${sw(S.matchDigits, "match-digits", "Match digit keys to the order")}</div>
          <div class="btnrow"><button type="button" class="btn sm" data-act="dialog" data-arg="suggest">Use suggested keys…</button><button type="button" class="btn sm danger" data-act="dialog" data-arg="clear-keys" ${n ? "" : "disabled"}>Clear…</button></div>`) : ""}
        ${mac() ? card("Window keys", `<p class="small">Focus with ${chord("⌥", "H")} ${chord("⌥", "J")} ${chord("⌥", "K")} ${chord("⌥", "L")}, and hold ${chord("⇧")} too to move the window instead.</p><div class="btnrow"><button type="button" class="btn sm" data-act="dialog" data-arg="allkeys">All keys…</button></div>`) : ""}`;
    },
    rules() {
      return `${ihead(bigic("ic-exclude"), "App rules", `${S.rules.length} rules`, narrowClose())}
        ${hint("Rules apply to an app’s windows on every display and in every Workspace.")}
        <div class="wlist">${S.rules.map((r) => `<div class="wl">${appTile(r.app, 22)}<span><b>${esc(r.app)}</b></span><span class="faint small">${RULES[r.rule]}${r.ws ? ` · ${esc(wsById(r.ws)?.name ?? "")}` : ""}</span><button type="button" class="icon-btn" data-act="rule-remove" data-arg="${esc(r.app)}" aria-label="Remove the rule for ${esc(r.app)}">${ic("ic-x", "sm")}</button></div>`).join("") || `<p class="faint small">No rules yet.</p>`}</div>
        <div class="btnrow"><button type="button" class="btn sm" data-act="dialog" data-arg="rule:">${ic("ic-plus", "sm")}Add rule…</button></div>`;
    },
    events() {
      return `${ihead(bigic("ic-play"), "Events", "Commands that run when something changes", narrowClose())}
        ${hint("Use these to tell other tools, such as SketchyBar, what Nimble is doing.")}
        ${card("When the focused Workspace changes", `<input type="text" value="${esc(S.events.workspace)}" data-act="event" data-arg="workspace" class="mono" aria-label="Command"><p class="small" style="color:var(--ok)">${ic("ic-check", "sm")} Ran 4 min ago</p>`)}
        ${card("When the focused window changes", `<input type="text" value="${esc(S.events.window)}" placeholder="A command, such as sketchybar --trigger …" data-act="event" data-arg="window" class="mono" aria-label="Command">`)}`;
    },
  };
  // A Workspace's layout: what it uses on its display, where each part comes
  // from, and its own choice.
  function wsLayoutCard(w, d) {
    const r = resolveIn(S, d.id, w.id);
    const own = S.wsl[w.id]?.layout ?? "";
    const inherited = resolveIn(S, d.id, w.id, 2).mode;
    const from = (at) => (at.key === "default" ? "the default" : esc(at.label));
    const name = layoutOf(S.zl, r.zones).name;
    return card("Layout", `<div class="prow"><span><b>${MODES[r.mode]}${r.mode === "zones" ? ` · ${esc(name)}` : ""}</b><small>Layout from ${from(r.modeAt)}${r.mode === "zones" ? ` · zones from ${from(r.zonesAt)}` : ""}</small></span></div>
      ${r.mode === "zones" ? zThumb(S.zl, r.zones, d, "big") : ""}
      <div class="field"><label>For ${esc(w.name)}</label>${select("ws-layout", own, [["", `Same as ${d.name} (${MODES[inherited]})`], ["tiles", "Tiles"], ["accordion", "Accordion"], ["zones", "Zones"]], `aria-label="Layout for ${esc(w.name)}"`)}</div>
      <div class="btnrow"><button type="button" class="btn sm" data-act="zones-open" data-arg="ws:${w.id}">${ic("ic-zones", "sm")}Zones…</button>${S.wsl[`${w.id}@${d.id}`] ? `<span class="faint small">Own zones on ${esc(d.name)}</span>` : ""}</div>`, `<span class="sub">On ${esc(d.name)}</span>`);
  }
  function focusTiles() {
    return `<div class="ftiles" role="radiogroup" aria-label="Style">${FOCUS_STYLES.map(([v, l]) => `<button type="button" class="ftile" role="radio" aria-checked="${S.focus.on && S.focus.style === v}" data-act="focus-style" data-arg="${v}"><span class="thumb"><span class="w"></span><span class="fx look-${v}"></span></span>${l}</button>`).join("")}</div>`;
  }
  function paneHTML() {
    const p = parse();
    const f = PANES[p.kind] ?? PANES.desktop;
    return f(p.a, p.b);
  }

  // ---------- the zones dialog ----------
  // Everything in the dialog is a draft: Apply copies it into the settings,
  // Cancel and Esc drop it. Geometry edits go to a working copy of the layout
  // you started from, until you choose whether they change it everywhere it's
  // used or only here.
  const SIM_APPS = ["Zed", "Safari", "Ghostty", "Notes", "Slack", "Figma", "Mail"];
  function openZones(arg, tryOnly = false) {
    const [kind, id] = arg.split(":");
    let did = mainDisplay().id, wid = "", scope = "default";
    if (kind === "display") { did = id; scope = `display:${id}`; }
    else if (kind === "ws") { const w = wsById(id); did = resolved(w); wid = id; scope = S.wsl[`${id}@${did}`] ? `${id}@${did}` : id; }
    else if (kind === "study") { const w = wsById("docs") ?? S.ws[0]; if (w) { did = resolved(w); wid = w.id; scope = S.wsl[`${w.id}@${did}`] ? `${w.id}@${did}` : w.id; } }
    S.menu = null;
    S.dialog = { type: "zones", did, wid, scope, src: { space: structuredClone(S.space), wsl: structuredClone(S.wsl), zl: structuredClone(S.zl), place: structuredClone(S.place) }, work: null, base: null, workScope: null, share: "only", copyName: "", sel: [], preview: tryOnly ? "windows" : "edit", try: tryOnly, tryOnly, ask: false, sim: null, msg: "", hist: [], fut: [], changed: false, top: 0 };
    render();
  }
  const zSnap = (D) => JSON.stringify({ src: D.src, work: D.work, base: D.base, workScope: D.workScope, share: D.share, copyName: D.copyName, sel: D.sel, scope: D.scope, did: D.did, wid: D.wid });
  const zPush = (D) => { D.hist.push(zSnap(D)); if (D.hist.length > 80) D.hist.shift(); D.fut = []; };
  function zRestore(D, snap) { Object.assign(D, JSON.parse(snap)); D.changed = true; }
  // What the dialog is editing: the level, and the layout that level resolves to.
  function zState(D) {
    const chain = chainFor(D.src, D.did, D.wid);
    const i = Math.max(0, chain.findIndex((c) => c.key === D.scope));
    const r = resolveIn(D.src, D.did, D.wid, i);
    const id = D.work ? D.base : r.zones;
    return { chain, i, id, lay: layoutOf(D.src.zl, id), modeAt: r.modeAt, zonesAt: r.zonesAt, mode: r.mode };
  }
  const zView = (D, st = zState(D)) => { const zs = D.work ?? st.lay.zones; return isTurned(disp(D.did)) ? zs.map(T) : zs.map((z) => ({ ...z })); };
  function zEdit(D, fn, record = true) {
    const st = zState(D);
    if (record) zPush(D);
    if (!D.work) {
      const users = usersOf(D.src, st.id);
      D.base = st.id; D.workScope = D.scope;
      D.work = structuredClone(st.lay.zones);
      D.copyName = `${st.lay.name} for ${scopeLabel(D.scope)}`;
      D.share = !st.lay.builtIn && users.length === 1 && users[0] === D.scope ? "all" : "only";
    }
    const turn = isTurned(disp(D.did));
    const view = turn ? D.work.map(T) : D.work.map((z) => ({ ...z }));
    const out = fn(view);
    D.work = turn ? view.map(T) : view;
    D.changed = true;
    return out;
  }
  // Put the working copy into the draft: change the layout it came from, or
  // save a copy and point the level you're editing at it.
  function zCommitInto(src, D) {
    if (!D.work) return null;
    const base = layoutOf(src.zl, D.base);
    if (D.share === "all" && !base.builtIn) { src.zl[D.base].zones = D.work; return D.base; }
    let id = "mine"; let n = 1;
    while (src.zl[id]) id = `mine-${++n}`;
    src.zl[id] = { name: D.copyName.trim() || `${base.name} copy`, zones: D.work };
    scopeSet(src, D.workScope, "zones", id);
    return id;
  }
  function zCommit(D) { zCommitInto(D.src, D); D.work = null; D.base = null; D.workScope = null; }
  const zIdTop = (D, zs) => Math.max(D.top || 0, ...zs.map((z) => Number(z.id.slice(1)) || 0));

  // Splitting, merging, removing and moving the lines between zones.
  function splitZone(D, zs, id, dir, f = 0.5) {
    const i = zs.findIndex((z) => z.id === id);
    const z = zs[i];
    const [p, s] = dir === "v" ? ["x", "w"] : ["y", "h"];
    if (z[s] * Math.min(f, 1 - f) < MINF - EPS) return null;
    D.top = zIdTop(D, zs) + 1;
    const total = z[s];
    const nz = { ...z, id: `z${D.top}` };
    z[s] = total * f; nz[p] = z[p] + total * f; nz[s] = total * (1 - f);
    zs.splice(i + 1, 0, nz);
    return nz.id;
  }
  function mergeBox(zs, ids) {
    const g = zs.filter((z) => ids.includes(z.id));
    if (g.length < 2) return null;
    const x = Math.min(...g.map((z) => z.x)), y = Math.min(...g.map((z) => z.y));
    const r = Math.max(...g.map((z) => z.x + z.w)), b = Math.max(...g.map((z) => z.y + z.h));
    const area = g.reduce((n, z) => n + z.w * z.h, 0);
    return Math.abs(area - (r - x) * (b - y)) < EPS ? { x, y, w: r - x, h: b - y } : null;
  }
  // The first zone, by number, keeps its id and number.
  function mergeZones(zs, ids) {
    const box = mergeBox(zs, ids);
    if (!box) return null;
    const keep = zs.find((z) => ids.includes(z.id));
    Object.assign(keep, box);
    for (let i = zs.length - 1; i >= 0; i--) if (zs[i] !== keep && ids.includes(zs[i].id)) zs.splice(i, 1);
    return keep.id;
  }
  const neighbours = (zs, id) => zs.filter((z) => z.id !== id && mergeBox(zs, [id, z.id]));
  // Removing a zone gives its space to a neighbour that shares a whole side.
  function removeZone(zs, id) {
    const n = neighbours(zs, id)[0];
    if (!n) return null;
    Object.assign(n, mergeBox(zs, [id, n.id]));
    zs.splice(zs.findIndex((z) => z.id === id), 1);
    return n.id;
  }
  // A line between zones is a straight run of shared edges, so a line you see
  // as one moves as one, even where zones meet at a corner.
  function dividers(zs) {
    const out = [];
    for (const dir of ["v", "h"]) {
      const [p, s, q, t] = dir === "v" ? ["x", "w", "y", "h"] : ["y", "h", "x", "w"];
      const cs = new Map();
      zs.forEach((z) => { const e = z[p] + z[s]; if (e < 1 - EPS) cs.set(e.toFixed(4), e); });
      for (const c of cs.values()) {
        const A = zs.filter((z) => near(z[p] + z[s], c)), B = zs.filter((z) => near(z[p], c));
        const parent = new Map([...A, ...B].map((z) => [z.id, z.id]));
        const find = (x) => { while (parent.get(x) !== x) x = parent.get(x); return x; };
        A.forEach((a) => B.forEach((b) => { if (Math.min(a[q] + a[t], b[q] + b[t]) - Math.max(a[q], b[q]) > -EPS) parent.set(find(a.id), find(b.id)); }));
        const groups = new Map();
        [...A, ...B].forEach((z) => { const r = find(z.id); if (!groups.has(r)) groups.set(r, []); groups.get(r).push(z); });
        for (const g of groups.values()) {
          const a = g.filter((z) => A.includes(z)), b = g.filter((z) => B.includes(z));
          if (!a.length || !b.length) continue;
          out.push({ dir, c, from: Math.min(...g.map((z) => z[q])), to: Math.max(...g.map((z) => z[q] + z[t])), a: a.map((z) => z.id), b: b.map((z) => z.id), key: `${dir}:${a.map((z) => z.id).join(",")}|${b.map((z) => z.id).join(",")}` });
        }
      }
    }
    return out;
  }
  function moveDivider(zs, dv, to) {
    const [p, s] = dv.dir === "v" ? ["x", "w"] : ["y", "h"];
    const A = zs.filter((z) => dv.a.includes(z.id)), B = zs.filter((z) => dv.b.includes(z.id));
    if (!A.length || !B.length) return null;
    const lo = Math.max(...A.map((z) => z[p] + MINF)), hi = Math.min(...B.map((z) => z[p] + z[s] - MINF));
    const c = Math.min(hi, Math.max(lo, to));
    A.forEach((z) => { z[s] = c - z[p]; });
    B.forEach((z) => { z[s] = z[p] + z[s] - c; z[p] = c; });
    return c;
  }
  const snapTo = (v) => { const hit = SNAPS.find(([f]) => Math.abs(f - v) < 0.014); return hit ? hit[0] : v; };
  const fracLabel = (v) => SNAPS.find(([f]) => near(f, v))?.[1] ?? `${Math.round(v * 100)}%`;
  // The zone next to this one in a direction, sharing the most edge.
  function zoneToward(zs, id, key) {
    const z = zs.find((x) => x.id === id);
    if (!z) return null;
    const [p, s, q, t, fwd] = { ArrowRight: ["x", "w", "y", "h", 1], ArrowLeft: ["x", "w", "y", "h", 0], ArrowDown: ["y", "h", "x", "w", 1], ArrowUp: ["y", "h", "x", "w", 0] }[key];
    let best = null, bestO = 0;
    zs.forEach((o) => {
      if (o === z) return;
      const touches = fwd ? near(o[p], z[p] + z[s]) : near(o[p] + o[s], z[p]);
      const ov = Math.min(o[q] + o[t], z[q] + z[t]) - Math.max(o[q], z[q]);
      if (touches && ov > bestO) { best = o; bestO = ov; }
    });
    return best;
  }

  // The sample windows for the previews.
  function simStart(D, zs) {
    D.sim = { wins: [], focus: -1, clock: 0, n: 0 };
    for (let i = 0; i < Math.min(3, zs.length + 1); i++) simOpen(D, zs);
    D.sim.focus = 0; D.sim.wins[0].t = ++D.sim.clock;
  }
  function simOpen(D, zs) {
    const sim = D.sim;
    const app = SIM_APPS[sim.n++ % SIM_APPS.length];
    const taken = new Set(sim.wins.map((w) => w.z));
    const empty = zs.find((z) => !taken.has(z.id));
    const fz = sim.wins[sim.focus]?.z;
    const z = empty?.id ?? (fz && zs.some((x) => x.id === fz) ? fz : zs[0].id);
    sim.wins.push({ app, z, t: ++sim.clock });
    sim.focus = sim.wins.length - 1;
    return { app, z, stacked: !empty };
  }
  function simFix(D, zs) {
    if (!D.sim) return;
    const ids = zs.map((z) => z.id);
    const moved = [];
    D.sim.wins.forEach((w) => {
      if (w.z && !ids.includes(w.z)) {
        const taken = new Set(D.sim.wins.map((x) => x.z));
        w.z = zs.find((z) => !taken.has(z.id))?.id ?? zs[0].id;
        moved.push(w.app);
      }
    });
    if (moved.length) D.msg = `${moved.join(" and ")} moved: ${moved.length === 1 ? "its zone was" : "their zones were"} removed`;
  }
  const frontOf = (D, zid) => D.sim.wins.filter((w) => w.z === zid).sort((a, b) => b.t - a.t);
  function simPlace(D, zs, zid) {
    const sim = D.sim;
    const f = sim.wins[sim.focus];
    if (!f) return;
    const n = zs.findIndex((z) => z.id === zid) + 1;
    if (f.z === zid) {
      const stack = frontOf(D, zid);
      if (stack.length < 2) { D.msg = `${f.app} is already in zone ${n}`; return; }
      const next = stack[stack.length - 1];
      next.t = ++sim.clock; sim.focus = sim.wins.indexOf(next);
      D.msg = `Zone ${n}: ${next.app} is in front`;
      return;
    }
    const others = frontOf(D, zid).length;
    f.z = zid; f.t = ++sim.clock;
    D.msg = others ? `${f.app} joined zone ${n} · ${others + 1} windows, press ${n} again to cycle` : `${f.app} moved to zone ${n}`;
  }

  // ---------- the zones dialog: drawing ----------
  function zGaps(src, did) { const own = src.space.own[did] ?? {}; return { inner: own.inner ?? src.space.inner, outer: own.outer ?? src.space.outer }; }
  function zBox(d) {
    const fw = document.getElementById("frame")?.clientWidth || 1600;
    const narrow = S.narrow || fw < 1100;
    const D = S.dialog;
    const dlgW = Math.min(D?.try ? 920 : 1180, fw - 50);
    const maxW = Math.max(280, dlgW - (narrow || D?.try ? 0 : 276) - 84);
    const maxH = narrow ? 340 : D?.try ? 420 : 470;
    const [pw, ph] = PT[d.id];
    const k = Math.min(maxW / pw, maxH / ph);
    return { W: Math.round(pw * k), H: Math.round(ph * k), k };
  }
  // The display at a size you can work on, with its bar, its gaps to scale
  // and each zone's size in points.
  // Workspaces on this display with their own layout, which win over the
  // display's while they're there.
  const zOwnHere = (D) => (D.wid ? [] : S.ws.filter((w) => resolved(w) === D.did && [w.id, `${w.id}@${D.did}`].some((k) => D.src.wsl[k]?.zones || D.src.wsl[k]?.layout)));
  // On the display itself: as big as the screen allows.
  function zScreenBox(d) {
    const [pw, ph] = PT[d.id];
    const k = Math.min((window.innerWidth - 40) / pw, (window.innerHeight - 40) / ph);
    return { W: Math.round(pw * k), H: Math.round(ph * k), k };
  }
  function zGeom(D, st = zState(D)) {
    const d = disp(D.did);
    const box = D.os ? zScreenBox(d) : zBox(d);
    const gp = zGaps(D.src, D.did);
    const bar = mac() && S.bar.on ? 32 : 0;
    const barPx = bar ? Math.max(12, Math.round(bar * box.k)) : 0;
    const o = Math.max(3, gp.outer * box.k), g = Math.max(3, gp.inner * box.k);
    const x0 = o, y0 = barPx + o, w = box.W - 2 * o, h = box.H - barPx - 2 * o;
    const [pw, ph] = PT[d.id];
    const u = { w: pw - 2 * gp.outer, h: ph - bar - 2 * gp.outer };
    const zs = zView(D, st);
    const px = placeZones(zs, x0, y0, w, h, g);
    const pt = (z) => [Math.round(z.w * u.w - (z.x > EPS ? gp.inner / 2 : 0) - (z.x + z.w < 1 - EPS ? gp.inner / 2 : 0)), Math.round(z.h * u.h - (z.y > EPS ? gp.inner / 2 : 0) - (z.y + z.h < 1 - EPS ? gp.inner / 2 : 0))];
    return { d, box, barPx, x0, y0, w, h, zs, px, pt, gp, u };
  }
  const NARROW_PT = 560;
  // Zones you can select and split, and the lines between them you can drag.
  function zEditLayer(D, G) {
    const { x0, y0, w, h, zs, px } = G;
    const os = !!D.os;
    let inner = px.map((r, i) => {
      const z = zs[i];
      const [pw, ph] = G.pt(z);
      const sel = D.sel.includes(z.id);
      const small = Math.min(pw, ph) < NARROW_PT;
      return `<div class="zz ${sel ? "sel" : ""}" role="button" tabindex="0" aria-pressed="${sel}" data-act="z-sel" data-arg="${z.id}" data-zone="${z.id}" aria-label="Zone ${i + 1}, ${pw} by ${ph} points" style="left:${r.x}px;top:${r.y}px;width:${r.w}px;height:${r.h}px"><span class="zn">${i + 1}</span><span class="zsz ${small ? "warn" : ""}">${pw} × ${ph}${small ? " ⚠" : ""}</span></div>`;
    }).join("");
    inner += dividers(zs).map((dv) => {
      const pos = dv.dir === "v" ? `left:${x0 + dv.c * w}px;top:${y0 + dv.from * h}px;height:${(dv.to - dv.from) * h}px` : `top:${y0 + dv.c * h}px;left:${x0 + dv.from * w}px;width:${(dv.to - dv.from) * w}px`;
      const names = (ids) => ids.map((id) => zs.findIndex((z) => z.id === id) + 1).join(" and ");
      return `<div class="zdiv ${dv.dir} ${D.dragKey === dv.key ? "active" : ""}" role="slider" tabindex="0" aria-orientation="${dv.dir === "v" ? "horizontal" : "vertical"}" aria-label="Line between zone ${names(dv.a)} and zone ${names(dv.b)}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round(dv.c * 100)}" aria-valuetext="${fracLabel(dv.c)}" data-div="${dv.key}" style="${pos}"><span class="grab"></span><span class="frac">${fracLabel(dv.c)}${os ? ` · ${Math.round(dv.c * (dv.dir === "v" ? G.u.w : G.u.h))} pt` : ""}</span></div>`;
    }).join("");
    return inner;
  }
  function zCanvasHTML(D, st, G = zGeom(D, st)) {
    const { d, box, barPx, x0, y0, w, h, zs, px } = G;
    const mode = D.preview;
    let inner = barPx ? `<div class="zbarstrip" style="height:${barPx}px">Workspace bar</div>` : "";
    if (mode === "edit") inner += zEditLayer(D, G);
    else {
      if (!D.sim) simStart(D, zs);
      const sim = D.sim;
      const focused = sim.wins[sim.focus];
      // Zones under the windows: an empty zone keeps its space.
      inner += px.map((r, i) => `<div class="zz slot" style="left:${r.x}px;top:${r.y}px;width:${r.w}px;height:${r.h}px"><span class="zn">${i + 1}</span>${frontOf(D, zs[i].id).length || mode !== "windows" ? "" : `<span class="zsz">Empty · kept</span>`}</div>`).join("");
      const lines = `<span class="ln"><i></i><i></i><i></i><i></i><i></i></span>`;
      const win = (wn, r, extra = "") => `<button type="button" class="fwin ${wn === focused ? "focus" : ""} ${extra}" data-act="z-focus" data-arg="${sim.wins.indexOf(wn)}" aria-label="${esc(wn.app)}${wn === focused ? ", focused" : ""}" style="left:${r.x}px;top:${r.y}px;width:${r.w}px;height:${r.h}px"><span class="tb"><i></i><i></i><i></i>${esc(wn.app)}</span>${lines}</button>`;
      px.forEach((r, i) => {
        const stack = frontOf(D, zs[i].id);
        if (!stack.length) return;
        stack.slice(1, 3).forEach((_, j) => { inner += `<span class="zstk" style="left:${r.x + 5 * (j + 1)}px;top:${r.y - 4 * (j + 1)}px;width:${r.w}px;height:${r.h}px"></span>`; });
        inner += win(stack[0], r);
        if (stack.length > 1 && mode === "windows") inner += `<span class="zcount" style="left:${r.x + 8}px;top:${r.y + r.h - 28}px">${stack.length} windows · ${stack.map((x) => esc(x.app)).join(", ")}</span>`;
      });
      sim.wins.filter((wn) => !wn.z).forEach((wn, j) => { inner += win(wn, { x: box.W * 0.3 + j * 18, y: box.H * 0.24 + j * 14, w: box.W * 0.4, h: box.H * 0.5 }, "float"); });
      const n = zs.length;
      if (mode === "drag" || mode === "picker") {
        inner += `<div class="zov ${mode === "picker" ? "dim" : ""}"></div>`;
        // While dragging, the window hangs over a zone, as it would on screen.
        const hov = mode === "drag" && focused ? (zs.findIndex((z) => !frontOf(D, z.id).length && z.id !== focused.z) + 1 || zs.findIndex((z) => z.id !== focused.z) + 1) - 1 : -1;
        inner += px.map((r, i) => {
          const z = zs[i];
          const stack = frontOf(D, z.id);
          const here = focused && focused.z === z.id;
          const occ = stack.length ? stack.map((x) => esc(x.app)).join(", ") : "Empty";
          const drop = !focused ? "" : here ? (stack.length > 1 ? `Cycle the ${stack.length} windows here` : `${esc(focused.app)} is here`) : stack.length ? `Join ${esc(stack[0].app)} · stack of ${stack.length + 1}` : `Place ${esc(focused.app)} here`;
          const label = mode === "picker" ? `<span class="kc zk">${i + 1}</span>` : `<span class="zn">${i + 1}</span>`;
          return `<div class="zz target ${here ? "here" : ""} ${i === hov ? "hov" : ""}" role="button" tabindex="0" data-act="z-place" data-arg="${z.id}" aria-label="Zone ${i + 1}: ${occ}. ${drop}" style="left:${r.x}px;top:${r.y}px;width:${r.w}px;height:${r.h}px">${label}<span class="zocc ${stack.length ? "" : "empty"}">${occ}${here && stack.length > 1 && mode === "picker" ? ` · press ${i + 1} again to cycle` : ""}</span><span class="zdrop">${drop}</span></div>`;
        }).join("");
        if (hov >= 0) {
          const r = px[hov];
          const gw = Math.min(r.w * 0.8, box.W * 0.22), gh = Math.min(r.h * 0.5, box.H * 0.26);
          inner += `<span class="fwin zghost" style="left:${r.x + r.w / 2 - gw / 2 + 16}px;top:${r.y + r.h - gh - 10}px;width:${gw}px;height:${gh}px"><span class="tb"><i></i><i></i><i></i>${esc(focused.app)}</span><span class="ln"><i></i><i></i><i></i></span></span>`;
        }
      }
    }
    const mod = MODKEYS[D.src.place.mod];
    const focusedApp = D.sim?.wins[D.sim.focus]?.app ?? "a window";
    const cap = mode === "drag"
      ? `<span class="zcap"><kbd class="kc xs">${mod[0]}</kbd> held · let go over a zone · <kbd class="kc xs">Esc</kbd> cancels</span>`
      : mode === "picker" ? `<span class="zcap">Place ${esc(focusedApp)}: <kbd class="kc xs">1</kbd>–<kbd class="kc xs">${zs.length}</kbd> · <kbd class="kc xs">←</kbd><kbd class="kc xs">→</kbd><kbd class="kc xs">↑</kbd><kbd class="kc xs">↓</kbd> next zone · <kbd class="kc xs">Esc</kbd> cancels</span>` : "";
    const status = D.msg || cap ? `<div class="zstatus">${D.msg ? `<span class="zmsg" role="status">${esc(D.msg)}</span>` : ""}${cap}</div>` : `<div class="zstatus" role="status"></div>`;
    return `<div class="zcv ${d.kind}" id="zcv"><div class="zcv-in" id="zcv-in" style="width:${box.W}px;height:${box.H}px" data-x0="${x0}" data-y0="${y0}" data-w="${w}" data-h="${h}">${inner}</div></div>${status}`;
  }
  function zPreviewHTML(D) {
    const mod = MODKEYS[D.src.place.mod];
    const focused = D.sim?.wins[D.sim.focus];
    const notMac = !mac() && D.preview !== "edit" && D.preview !== "windows" ? `<div class="notice warn">${ic("ic-warn")}<div><b>Placing windows in zones works on macOS</b><p>On ${S.platform === "windows" ? "Windows" : "Linux"}, Nimble shows how it works here but doesn’t move your windows.</p></div></div>` : "";
    const row = {
      edit: `<p>Select a zone to split, merge or remove it. Drag a line between zones, or double-click a zone to split it where you click. Lines snap to quarters, thirds and halves.</p>`,
      windows: `<div class="zprev-row"><button type="button" class="btn sm" data-act="z-open-win">${ic("ic-plus", "sm")}Open a window</button><button type="button" class="btn sm" data-act="z-close-win" ${focused ? "" : "disabled"}>Close ${esc(focused?.app ?? "")}</button><button type="button" class="btn ghost sm" data-act="z-sim-reset">Start again</button></div><p>New windows take the first empty zone by number, then stack in the focused zone. Close one and its zone stays empty, so nothing else moves. Click a window to focus it.</p>`,
      drag: `<div class="zprev-row"><span class="zinline">${sw(D.src.place.drag, "z-place-drag", "Snap while dragging")}<b class="small">Snap while dragging</b></span>${seg("z-mod", D.src.place.mod, Object.entries(MODKEYS).map(([k, [g, l]]) => [k, `${g} ${l}`]))}<button type="button" class="btn sm" data-act="z-unsnap" ${focused?.z ? "" : "disabled"}>Drag ${esc(focused?.app ?? "it")} out</button></div><p>${D.src.place.drag ? `Hold ${chord(mod[0])} while you drag a window, and let go over a zone.` : `Off until you turn it on. Then hold ${chord(mod[0])} while you drag a window, and let go over a zone.`} Drag it out without the key and it floats at the size it had before. Click a zone here to try it.</p>`,
      picker: `<div class="zprev-row"><span class="zinline"><b class="small">Zone picker</b>${chord("⌥", D.src.place.picker)}</span><span class="faint small">Change it in <a class="ln" data-act="z-keys">Keys</a></span></div><p>Press ${chord("⌥", D.src.place.picker)}, then a zone’s number to send the focused window there. Press the number again to cycle a stack. Arrow keys send it to the next zone that way. Try it now: press a number.</p>`,
    }[D.preview];
    return `<div class="zprev">${seg("z-preview", D.preview, [["windows", "New windows"], ["drag", "Drag to place"], ["picker", "Zone picker"]])}${notMac}${row}</div>`;
  }
  // The panel shows what you can do with the selection, and nothing else.
  function zInspectorHTML(D, st, G) {
    const { zs } = G;
    const sel = zs.filter((z) => D.sel.includes(z.id));
    const num = (z) => zs.indexOf(z) + 1;
    const ORD = ["", "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth"];
    if (sel.length === 1) {
      const z = sel[0];
      const n = num(z);
      const [pw, ph] = G.pt(z);
      const nb = neighbours(zs, z.id);
      return `<div class="zpanel">
        <div class="zpanel-head"><b>Zone ${n}</b><small>New windows fill it ${ORD[n] ?? `${n}th`}</small></div>
        <div class="field"><span class="label">Size</span>${sizeInputs(z, G)}${Math.min(pw, ph) < NARROW_PT ? `<p class="zwarn">${ic("ic-warn", "sm")}Some apps can’t get this small. They sit centred in the zone.</p>` : ""}</div>
        <div class="field"><span class="label">Split</span><div class="zbtns two"><button type="button" class="btn sm" data-act="z-split" data-arg="${z.id}:v" title="V">${ic("ic-splitv", "sm")}Side by side</button><button type="button" class="btn sm" data-act="z-split" data-arg="${z.id}:h" title="H">${ic("ic-splith", "sm")}Top and bottom</button></div></div>
        ${nb.length ? `<div class="field"><span class="label">Merge with</span><div class="btnrow">${nb.map((o) => `<button type="button" class="btn sm" data-act="z-merge-with" data-arg="${z.id}:${o.id}">${ic("ic-merge", "sm")}Zone ${num(o)}</button>`).join("")}</div></div>` : ""}
        <div class="zpanel-foot">${zs.length > 1 ? `<span class="zorder"><span class="faint small">Fill order</span><button type="button" class="icon-btn box" data-act="z-order" data-arg="${z.id}:-1" ${n === 1 ? "disabled" : ""} aria-label="Fill earlier" title="Fill earlier">‹</button><button type="button" class="icon-btn box" data-act="z-order" data-arg="${z.id}:1" ${n === zs.length ? "disabled" : ""} aria-label="Fill later" title="Fill later">›</button></span>` : "<span></span>"}<button type="button" class="btn sm ghost danger" data-act="z-remove" data-arg="${z.id}" ${zs.length > 1 && nb.length ? "" : "disabled"} title="⌫">${ic("ic-trash", "sm")}Remove</button></div>
      </div>`;
    }
    if (sel.length > 1) {
      const ok = mergeBox(zs, D.sel);
      const names = sel.map(num).sort((a, b) => a - b);
      return `<div class="zpanel"><div class="zpanel-head"><b>Zones ${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}</b><small>${ok ? `Merged, they keep number ${names[0]}` : "They don’t make a rectangle, so they can’t merge"}</small></div>${ok ? `<div class="btnrow"><button type="button" class="btn sm ink" data-act="z-merge">${ic("ic-merge", "sm")}Merge</button></div>` : ""}</div>`;
    }
    return `<div class="zpanel empty">
        <div class="zpanel-head"><b>${esc(st.lay.name)}${D.work ? ` <span class="tag">Edited</span>` : ""}</b><small>${zs.length} ${zs.length === 1 ? "zone" : "zones"}. Numbers are the order new windows fill.</small></div>
        <ul class="zhow"><li><b>Drag a line</b> between zones to resize them.</li><li><b>Select a zone</b> to type its size, split, merge or remove it.</li><li><b>Double-click</b> a zone to split it there.</li></ul>
        <p class="zkeysline">${chord("V")} ${chord("H")} split · ${chord("⌫")} remove · ${chord("⌘", "Z")} undo</p>
      </div>`;
  }
  // Who the zones are for is one sentence in the title: a Workspace (or every
  // Workspace) on a display (or every display). That picks one of the four
  // levels without showing them.
  const zEvery = (D) => D.scope === "default" || (!D.scope.includes("@") && !D.scope.startsWith("display:"));
  const zCompose = (wid, dv) => (dv === "*" ? wid || "default" : wid ? `${wid}@${dv}` : `display:${dv}`);
  const zNeedsAsk = (D) => { if (!D.work) return false; const base = layoutOf(D.src.zl, D.base); const u = usersOf(D.src, D.base); return !base.builtIn && !(u.length === 1 && u[0] === D.workScope); };
  // Under the title: whose zones these are now, and what wins on screen.
  function zStateLine(D, st) {
    const where = esc(scopeLabel(D.scope));
    const d = disp(D.did);
    const whose = (c) => (c.key === "default" ? "the default" : `${esc(c.label)}’s`);
    const lines = [];
    if (D.scope === "default") lines.push("Every display and Workspace uses these unless it has its own.");
    else if (st.zonesAt.key === D.scope) lines.push(`${where} has its own zones. <a class="ln" data-act="z-clear-zones">Use ${zEvery(D) ? "each display’s" : whose(resolveIn(D.src, D.did, D.wid, st.i + 1).zonesAt)} instead</a>`);
    else if (D.work) lines.push(`Your changes give ${where} its own zones.`);
    else lines.push(`${where} uses ${whose(st.zonesAt)} zones. Change them to give it its own.`);
    const full = resolveIn(D.src, D.did, D.wid);
    if (full.mode === "zones" && st.chain.findIndex((c) => c.key === full.zonesAt.key) < st.i) lines.push(`${ic("ic-warn", "sm")} On ${esc(d.name)}, ${esc(full.zonesAt.label)} has its own, which win. <a class="ln" data-act="z-ws-pick" data-arg="${full.zonesAt.key}">Edit those</a>`);
    const ownHere = zOwnHere(D);
    if (ownHere.length) lines.push(`${ownHere.map((w) => `<button type="button" class="zwsln" data-act="z-ws-pick" data-arg="${w.id}" title="Edit ${esc(w.name)}’s zones"><span class="plate c${plate(w)}">${order(w)}</span>${esc(w.name)}</button>`).join(" ")} ${ownHere.length === 1 ? "has its" : "have their"} own zones on ${esc(d.name)}.`);
    return lines.map((l) => `<span>${l}</span>`).join("");
  }
  function zonesDialogHTML(D) {
    if (D.try) return zTryHTML(D);
    const st = zState(D);
    const d = disp(D.did);
    const G = zGeom(D, st);
    const every = zEvery(D);
    const full = resolveIn(D.src, D.did, D.wid);
    const on = full.mode === "zones";
    const here = `${D.wid ? `${esc(wsById(D.wid).name)} on ` : ""}${esc(d.name)}`;
    const wsSel = zWsToken(D);
    const dSel = zDispToken(D, every);
    const tplChip = ([id, l]) => `<button type="button" class="ztpl" role="radio" aria-checked="${st.id === id && !D.work}" data-act="z-tpl" data-arg="${id}">${zThumb(D.src.zl, id, d)}<span>${esc(l.name)}</span></button>`;
    const mine = Object.entries(D.src.zl).filter(([, l]) => !l.builtIn);
    const mineSel = mine.length ? select("z-tpl-sel", mine.some(([id]) => id === st.id) && !D.work ? st.id : "", [["", "Your layouts…"], ...mine.map(([id, l]) => [id, l.name])], 'class="zmine" aria-label="Your layouts"') : "";
    const where = every
      ? `<span class="zinline">${ic("ic-display", "sm")}<span class="faint small">Shown on</span>${select("z-prevdisp", D.did, connected().sort((a, b) => a.x - b.x).map((x) => [x.id, x.name]), 'class="zmini-sel" aria-label="Shown on"')}</span>`
      : `<span class="zinline">${ic(dispIcon(d), "sm")}<b class="small">${esc(d.name)}</b><span class="faint small">${PT[d.id].join(" × ")} pt</span></span>`;
    const askFoot = () => {
      const base = layoutOf(D.src.zl, D.base);
      const others = usersOf(D.src, D.base).filter((u) => u !== D.workScope);
      return `<div class="zask">${ic("ic-info", "sm")}<span><b>${esc(base.name)} is also used by ${esc(others.map(scopeLabel).join(", "))}.</b> Change it there too?</span></div><button type="button" class="btn ghost" data-act="z-ask-cancel">Back</button><button type="button" class="btn" data-act="z-apply" data-arg="all">Change all ${others.length + 1}</button><button type="button" class="btn ink" data-act="z-apply" data-arg="only">Only ${esc(scopeLabel(D.workScope))}</button>`;
    };
    return `<div class="scrim"><div class="dlg zdlg" role="dialog" aria-modal="true" aria-label="Zones" style="width:1180px;max-width:100%">
      <div class="dlg-head"><div class="ztitle"><h2>Zones for ${wsSel} on ${dSel}</h2><p class="zstate">${zStateLine(D, st)}</p>${D.pick === "ws" ? zWsMenu(D) : D.pick === "disp" ? zDispMenu(D, every) : ""}</div>
        <div class="zhead-acts"><button type="button" class="icon-btn box" data-act="z-undo" aria-label="Undo" title="Undo (⌘ Z)" ${D.hist.length ? "" : "disabled"}>${ic("ic-back", "sm")}</button><button type="button" class="icon-btn box" data-act="z-redo" aria-label="Redo" title="Redo (⌘ ⇧ Z)" ${D.fut.length ? "" : "disabled"}>${ic("ic-redo", "sm")}</button></div>
        <button type="button" class="icon-btn" data-act="close" aria-label="Close (Esc)">${ic("ic-x")}</button></div>
      <div class="dlg-body">
        <section class="zmain" aria-label="Zones">
          <div class="zstart"><span class="zlabel">Start from</span><div class="ztpls" role="radiogroup" aria-label="Start from">${Object.entries(D.src.zl).filter(([, l]) => l.builtIn).map(tplChip).join("")}</div>${mineSel}</div>
          <div class="zstage">
            <div class="zstage-head">${where}<span class="zuse ${on ? "" : "off"}">${sw(on, "z-toggle", `Use zones on ${here}`)}<span><b class="small">Use zones</b>${on ? "" : `<small>${here} uses ${MODES[full.mode]} now. These zones are kept for later.</small>`}</span></span><button type="button" class="btn sm" data-act="z-onscreen" ${canEditOnScreen(D.did) ? "" : `disabled title="${esc(onScreenWhy(D.did))}"`}>${ic("ic-display", "sm")}Edit on ${esc(d.name)}</button></div>
            ${zCanvasHTML(D, st, G)}
          </div>
        </section>
        <aside class="zinsp" aria-label="Selection">${zInspectorHTML(D, st, G)}</aside>
      </div>
      <div class="dlg-foot">${D.ask ? askFoot() : `<button type="button" class="btn ghost sm zfoot-left" data-act="z-try">${ic("ic-play", "sm")}Try placing windows…</button><button type="button" class="btn ghost" data-act="close">Cancel</button><button type="button" class="btn ink" data-act="z-apply" ${D.changed ? "" : "disabled"}>Apply</button>`}</div>
    </div></div>`;
  }
  // How windows use the zones: new windows, dragging and the picker. A
  // separate step, so editing zones stays about zones.
  function zTryHTML(D) {
    const st = zState(D);
    const G = zGeom(D, st);
    if (D.sim) simFix(D, G.zs);
    const d = disp(D.did);
    return `<div class="scrim"><div class="dlg zdlg ztry" role="dialog" aria-modal="true" aria-label="Try placing windows" style="width:920px;max-width:100%">
      <div class="dlg-head"><div><p class="eyebrow">Zones · try it</p><h2>How windows use the zones on ${esc(d.name)}</h2></div><button type="button" class="icon-btn" data-act="close" aria-label="Close (Esc)">${ic("ic-x")}</button></div>
      <div class="dlg-body"><section class="zmain">${zPreviewHTML(D)}<div class="zstage">${zCanvasHTML(D, st, G)}</div></section></div>
      <div class="dlg-foot"><span class="why">Sample windows. Nothing here moves yours.</span>${D.tryOnly ? `<button type="button" class="btn ink" data-act="z-try-done">Done</button>` : `<button type="button" class="btn ink" data-act="z-try-back">${ic("ic-chevback", "sm")}Back to the zones</button>`}</div>
    </div></div>`;
  }
  // Redraw only the dialog, so dragging a line stays smooth.
  function renderDialog() {
    const sc = document.querySelector("#frame .scrim, #frame .zos");
    if (!sc || !S.dialog) { render(); return; }
    if (!sc.parentNode) return;
    const sig = sc.contains(document.activeElement) ? sigOf(document.activeElement) : "";
    const scroll = sc.querySelector(".zmain")?.scrollTop ?? 0;
    const insp = sc.querySelector(".zinsp")?.scrollTop ?? 0;
    sc.outerHTML = DIALOGS[S.dialog.type](S.dialog);
    const nsc = document.querySelector("#frame .scrim, #frame .zos");
    if (nsc.querySelector(".zmain")) nsc.querySelector(".zmain").scrollTop = scroll;
    if (nsc.querySelector(".zinsp")) nsc.querySelector(".zinsp").scrollTop = insp;
    if (sig) nsc.querySelector(sig)?.focus({ preventScroll: true });
  }



  // ---------- the zones dialog: who the zones are for ----------
  // The title's two pickers. Each is a button that looks like what it picks:
  // a Workspace's plate, or a small drawing of the display with its zones.
  const stackPlates = (n = 3) => `<span class="zstack" aria-hidden="true">${S.ws.slice(0, n).map((w) => `<i class="c${plate(w)}"></i>`).join("")}</span>`;
  // A display drawn small: its shape, and its zones or its layout.
  function zScreen(D, x, size = 34) {
    const r = resolveIn(D.src, x.id, D.wid);
    const k = size / Math.max(x.w, x.h);
    const w = Math.round(x.w * k), h = Math.round(x.h * k);
    const inner = r.mode === "zones" ? viewZones(D.src.zl, r.zones, x).map((z) => `<i style="left:${z.x * 100}%;top:${z.y * 100}%;width:${z.w * 100}%;height:${z.h * 100}%"></i>`).join("") : `<b>${ic(r.mode === "accordion" ? "ic-accordion" : "ic-tiles", "sm")}</b>`;
    return `<span class="zscr ${x.kind} ${isConnected(x.id) ? "" : "away"}" style="width:${w}px;height:${h}px" aria-hidden="true"><span class="zscr-in">${inner}</span></span>`;
  }
  const allScreens = (D, size = 18) => `<span class="zscrs" aria-hidden="true">${connected().sort((a, b) => a.x - b.x).slice(0, 3).map((x) => zScreen(D, x, size)).join("")}</span>`;
  function zWsToken(D) {
    const w = D.wid ? wsById(D.wid) : null;
    return `<button type="button" class="ztok ${D.pick === "ws" ? "open" : ""}" data-act="z-pick" data-arg="ws" aria-haspopup="listbox" aria-expanded="${D.pick === "ws"}" aria-label="Workspace: ${w ? esc(w.name) : "every Workspace"}">${w ? `<span class="plate c${plate(w)}">${order(w)}</span>` : stackPlates()}<span>${w ? esc(w.name) : "every Workspace"}</span>${ic("ic-down", "sm")}</button>`;
  }
  function zDispToken(D, every) {
    const d = disp(D.did);
    return `<button type="button" class="ztok ${D.pick === "disp" ? "open" : ""}" data-act="z-pick" data-arg="disp" aria-haspopup="listbox" aria-expanded="${D.pick === "disp"}" aria-label="Display: ${every ? "every display" : esc(d.name)}">${every ? allScreens(D) : zScreen(D, d, 30)}<span>${every ? "every display" : esc(d.name)}</span>${ic("ic-down", "sm")}</button>`;
  }
  // Does this level have its own zones or layout?
  const hasOwn = (D, key) => { const v = scopeGet(D.src, key); return !!(v?.zones || v?.layout); };
  function zWsMenu(D) {
    const every = zEvery(D);
    const did = D.did;
    const opt = (w) => {
      const key = every ? w.id : `${w.id}@${did}`;
      const own = hasOwn(D, key);
      const here = resolved(w) === did;
      return `<button type="button" class="zopt ${D.wid === w.id ? "on" : ""}" role="option" aria-selected="${D.wid === w.id}" data-act="z-ws" data-arg="${w.id}"><span class="plate c${plate(w)}">${order(w)}</span><span class="zopt-txt"><b>${esc(w.name)}</b><small>${own ? "Own zones" : here || every ? "Uses the display’s" : `Lives on ${esc(disp(resolved(w)).name)}`}</small></span>${own ? `<i class="zdot" title="Has its own zones"></i>` : ""}</button>`;
    };
    const onHere = S.ws.filter((w) => every || resolved(w) === did);
    const elsewhere = every ? [] : S.ws.filter((w) => resolved(w) !== did);
    return `<div class="zpop zpop-ws" role="listbox" aria-label="Workspace">
      <button type="button" class="zopt wide ${!D.wid ? "on" : ""}" role="option" aria-selected="${!D.wid}" data-act="z-ws" data-arg="">${stackPlates(4)}<span class="zopt-txt"><b>Every Workspace</b><small>${every ? "The default zones" : `Unless one has its own on ${esc(disp(did).name)}`}</small></span></button>
      <p class="zpop-h">${every ? "Only this Workspace, on every display" : `On ${esc(disp(did).name)}`}</p>
      <div class="zopt-grid">${onHere.map(opt).join("")}</div>
      ${elsewhere.length ? `<p class="zpop-h">Elsewhere, when they move to ${esc(disp(did).name)}</p><div class="zopt-grid">${elsewhere.map(opt).join("")}</div>` : ""}
    </div>`;
  }
  function zDispMenu(D, every) {
    const opt = (x) => {
      const key = D.wid ? `${D.wid}@${x.id}` : `display:${x.id}`;
      const own = !!scopeGet(D.src, key)?.zones;
      const on = !every && D.did === x.id;
      return `<button type="button" class="zdopt ${on ? "on" : ""} ${isConnected(x.id) ? "" : "away"}" role="option" aria-selected="${on}" data-act="z-disp" data-arg="${x.id}">${zScreen(D, x, 64)}<b>${esc(x.name)}</b><small>${!isConnected(x.id) ? "Not connected" : own ? "Own zones" : x.main ? "Main" : x.kind === "laptop" ? "Built in" : x.kind === "portrait" ? "Portrait" : "&nbsp;"}</small></button>`;
    };
    const conn = connected().sort((a, b) => a.x - b.x);
    return `<div class="zpop zpop-disp" role="listbox" aria-label="Display">
      <div class="zdopts">${conn.map(opt).join("")}</div>
      ${remembered().length ? `<p class="zpop-h">Not connected · Nimble keeps their zones</p><div class="zdopts">${remembered().map(opt).join("")}</div>` : ""}
      <button type="button" class="zopt wide ${every ? "on" : ""}" role="option" aria-selected="${every}" data-act="z-disp" data-arg="*">${allScreens(D, 28)}<span class="zopt-txt"><b>Every display</b><small>${D.wid ? `${esc(wsById(D.wid).name)} wherever it is` : "The default zones"}</small></span></button>
    </div>`;
  }

  // ---------- the zones dialog: editing on the display ----------
  // The dialog steps aside and the zones are drawn over the display at full
  // size, see-through, with your windows behind them, so you can line zones
  // up with what's really there.
  const canEditOnScreen = (did) => isConnected(did) && S.platform !== "linux";
  const onScreenWhy = (did) => (!isConnected(did) ? `Connect ${disp(did).name} to edit on it.` : S.platform === "linux" ? "Wayland doesn’t let apps draw over other windows. On X11 this opens on the display." : "");
  const winRects = (did) => (SCREEN_WINS[did] ?? []).map(([app, x, y, w, h]) => ({ app, x, y, w, h }));
  // Window edges a line can snap to, along one direction.
  function windowEdges(did, dir) {
    if (!mac() || !S.dialog?.os) return [];
    return winRects(did).flatMap((r) => (dir === "v" ? [[r.x, `${r.app}’s left edge`], [r.x + r.w, `${r.app}’s right edge`]] : [[r.y, `${r.app}’s top edge`], [r.y + r.h, `${r.app}’s bottom edge`]])).filter(([c]) => c > MINF && c < 1 - MINF);
  }
  function snapLine(D, dir, v, free = false) {
    if (free) { D.msg = ""; return v; }
    const edge = windowEdges(D.did, dir).find(([c]) => Math.abs(c - v) < 0.012);
    if (edge) { D.msg = `Lined up with ${edge[1]}`; return edge[0]; }
    const f = snapTo(v);
    D.msg = f !== v ? `Snapped to ${fracLabel(f)}` : "";
    return f;
  }
  // Zones from the windows as they are: columns where no window crosses,
  // then rows inside each column. The biggest zone is number 1.
  function zonesFromWindows(D, wins) {
    const cluster = (vals) => {
      const out = [];
      [...vals].sort((a, b) => a - b).forEach((v) => { const last = out[out.length - 1]; if (last && v - last.at(-1) < 0.05) last.push(v); else out.push([v]); });
      return out.map((g) => g.reduce((a, b) => a + b, 0) / g.length);
    };
    const cuts = (rects, p, s) => cluster(rects.flatMap((r) => [r[p], r[p] + r[s]])).filter((c) => c > MINF && c < 1 - MINF && !rects.some((r) => r[p] < c - 0.03 && r[p] + r[s] > c + 0.03));
    const tidy = (c) => { const n = SNAPS.find(([f]) => Math.abs(f - c) < 0.015); return n ? n[0] : Math.round(c * 200) / 200; };
    const xs = [0, ...cuts(wins, "x", "w").map(tidy), 1];
    const zs = [];
    for (let i = 0; i < xs.length - 1; i++) {
      const col = wins.filter((r) => r.x + r.w / 2 > xs[i] && r.x + r.w / 2 < xs[i + 1]);
      const ys = [0, ...cuts(col, "y", "h").map(tidy), 1];
      for (let j = 0; j < ys.length - 1; j++) zs.push({ x: xs[i], y: ys[j], w: xs[i + 1] - xs[i], h: ys[j + 1] - ys[j] });
    }
    zs.sort((a, b) => b.w * b.h - a.w * a.h);
    let top = zIdTop(D, zView(D));
    zs.forEach((z) => { z.id = `z${++top}`; });
    D.top = top;
    return zs;
  }
  // Set a zone's width or height in points by moving the line on its far
  // side, or its near side when it reaches the edge of the display.
  function zSetSize(D, id, dim, value) {
    const G = zGeom(D);
    const g = G.gp.inner;
    const [p, s, dir, uu] = dim === "w" ? ["x", "w", "v", G.u.w] : ["y", "h", "h", G.u.h];
    let result = "";
    zEdit(D, (v) => {
      const z = v.find((x) => x.id === id);
      if (!z) return;
      const f = (value + (z[p] > EPS ? g / 2 : 0) + (z[p] + z[s] < 1 - EPS ? g / 2 : 0)) / uu;
      const dvs = dividers(v);
      const far = dvs.find((d) => d.dir === dir && d.a.includes(id));
      const nearL = dvs.find((d) => d.dir === dir && d.b.includes(id));
      if (far) moveDivider(v, far, z[p] + f);
      else if (nearL) moveDivider(v, nearL, z[p] + z[s] - f);
      else result = `Zone ${v.indexOf(z) + 1} already fills the display’s ${dim === "w" ? "width" : "height"}`;
    });
    if (!result) {
      const zs = zView(D);
      const n = zs.findIndex((x) => x.id === id);
      const got = zGeom(D).pt(zs[n])[dim === "w" ? 0 : 1];
      result = Math.abs(got - value) > 1 ? `Zone ${n + 1} can be ${got} pt at most here: its neighbours need room too` : "";
    }
    D.msg = result;
  }
  const sizeInputs = (z, G) => { const [pw, ph] = G.pt(z); return `<span class="zsize"><label>W<input type="number" inputmode="numeric" min="100" step="1" value="${pw}" data-act="z-size" data-arg="${z.id}:w" aria-label="Width in points"></label><span>×</span><label>H<input type="number" inputmode="numeric" min="100" step="1" value="${ph}" data-act="z-size" data-arg="${z.id}:h" aria-label="Height in points"></label><span class="faint">pt</span></span>`; };
  function zOnScreenHTML(D) {
    const st = zState(D);
    const G = zGeom(D, st);
    const { d, box, barPx, zs, px } = G;
    const os = D.os;
    const wins = winRects(D.did).map((r) => `<span class="fwin realwin" style="left:${G.x0 + r.x * G.w}px;top:${G.y0 + r.y * G.h}px;width:${r.w * G.w}px;height:${r.h * G.h}px"><span class="tb"><i></i><i></i><i></i>${esc(r.app)}</span><span class="ln"><i></i><i></i><i></i><i></i><i></i><i></i><i></i></span></span>`).join("");
    const sel = zs.filter((z) => D.sel.includes(z.id));
    let hud = "";
    if (sel.length === 1) {
      const z = sel[0], i = zs.indexOf(z), r = px[i];
      const nb = neighbours(zs, z.id);
      // Under the zone's number, inside the zone.
      const top = Math.min(r.y + r.h / 2 + 56, r.y + r.h - 56);
      hud = `<div class="zhud nb" data-theme="dark" style="left:${Math.min(Math.max(r.x + r.w / 2, 240), box.W - 240)}px;top:${top}px;transform:translateX(-50%)"><b>Zone ${i + 1}</b>${sizeInputs(z, G)}<span class="sep"></span><button type="button" class="icon-btn" data-act="z-split" data-arg="${z.id}:v" title="Split side by side (V)" aria-label="Split side by side">${ic("ic-splitv", "sm")}</button><button type="button" class="icon-btn" data-act="z-split" data-arg="${z.id}:h" title="Split top and bottom (H)" aria-label="Split top and bottom">${ic("ic-splith", "sm")}</button>${nb.map((o) => `<button type="button" class="btn sm" data-act="z-merge-with" data-arg="${z.id}:${o.id}" title="Merge with zone ${zs.indexOf(o) + 1}">${ic("ic-merge", "sm")}${zs.indexOf(o) + 1}</button>`).join("")}<button type="button" class="icon-btn" data-act="z-remove" data-arg="${z.id}" title="Remove (⌫)" aria-label="Remove zone ${i + 1}" ${nb.length ? "" : "disabled"}>${ic("ic-trash", "sm")}</button></div>`;
    } else if (sel.length > 1) {
      const r = px[zs.indexOf(sel[0])];
      hud = `<div class="zhud nb" data-theme="dark" style="left:${r.x + r.w / 2}px;top:${r.y + r.h / 2 + 56}px;transform:translateX(-50%)"><b>${sel.length} zones</b>${mergeBox(zs, D.sel) ? `<button type="button" class="btn sm ink" data-act="z-merge">${ic("ic-merge", "sm")}Merge</button>` : `<span class="faint small">Not a rectangle</span>`}</div>`;
    }
    const all = Object.entries(D.src.zl);
    // The toolbar: what you're editing, where to start, undo, how strongly
    // zones cover your windows, and Done. On a narrow display, icons only.
    const compact = box.W < 1000;
    const bar = `<div class="zos-bar nb ${os.at} ${compact ? "compact" : ""}" data-theme="dark" role="toolbar" aria-label="Zone editor">
        <span class="zos-title">${ic(dispIcon(d))}<b>Zones for ${esc(scopeLabel(D.scope))}</b></span>
        <span class="sep"></span>
        ${select("z-tpl-sel", "", [["", D.work ? `${st.lay.name}, edited` : st.lay.name], ...all.filter(([id]) => id !== st.id || D.work).map(([id, l]) => [id, `Start from ${l.name}`])], 'aria-label="Start from" class="zos-sel"')}
        ${mac() ? `<button type="button" class="btn sm" data-act="z-from-wins" title="Draw zones where your windows are now" aria-label="Zones from my windows">${ic("ic-tiles", "sm")}<span class="lbl">From my windows</span></button>` : ""}
        <button type="button" class="icon-btn" data-act="z-undo" aria-label="Undo" title="Undo (⌘ Z)" ${D.hist.length > os.h0 ? "" : "disabled"}>${ic("ic-back", "sm")}</button><button type="button" class="icon-btn" data-act="z-redo" aria-label="Redo" title="Redo (⌘ ⇧ Z)" ${D.fut.length ? "" : "disabled"}>${ic("ic-redo", "sm")}</button>
        <label class="zos-see" title="How strongly zones cover your windows"><span class="lbl">Tint</span><input type="range" min="5" max="80" value="${os.see}" data-act="z-see" aria-label="Zone tint"></label>
        <button type="button" class="icon-btn" data-act="z-os-move" aria-label="Move the toolbar to the ${os.at === "top" ? "bottom" : "top"}" title="Move the toolbar">${ic("ic-down", "sm")}</button>
        <span class="sep"></span>
        <button type="button" class="btn sm ghost" data-act="z-os-cancel">Cancel</button><button type="button" class="btn sm ink" data-act="z-os-done" title="Back to the dialog with your changes">Done</button>
      </div>`;
    const tip = D.msg ? `<span class="zmsg" role="status">${esc(D.msg)}</span>` : compact ? `<span class="zos-tip">Drag a line · <kbd class="kc xs">←</kbd><kbd class="kc xs">→</kbd> 1 pt · <kbd class="kc xs">Esc</kbd> cancels</span>` : `<span class="zos-tip">Drag a line · double-click a zone to split it · <kbd class="kc xs">←</kbd><kbd class="kc xs">→</kbd> move a line 1 pt, with <kbd class="kc xs">⇧</kbd> 10 pt${mac() ? ` · lines snap to your windows; hold <kbd class="kc xs">⌥</kbd> to drag freely` : ""} · <kbd class="kc xs">Esc</kbd> cancels</span>`;
    return `<div class="zos" role="dialog" aria-modal="true" aria-label="Edit zones on ${esc(d.name)}">
      <div class="zos-screen" id="zcv-in" style="width:${box.W}px;height:${box.H}px;--see:${os.see / 100}" data-x0="${G.x0}" data-y0="${G.y0}" data-w="${G.w}" data-h="${G.h}">
        ${barPx ? `<div class="zbarstrip" style="height:${barPx}px">Workspace bar</div>` : ""}
        ${wins}${zEditLayer(D, G)}${hud}${bar}
        <div class="zos-status ${os.at === "top" ? "bottom" : "top"}">${tip}</div>
      </div>
    </div>`;
  }

  // ---------- the zones dialog: actions ----------
  function zAct(name, arg, el, event) {
    const D = S.dialog;
    const st = zState(D);
    const zs = () => zView(D);
    D.msg = name === "z-place" || name === "z-open-win" || name === "z-close-win" || name === "z-unsnap" ? D.msg : "";
    switch (name) {
      case "z-sel": {
        // A double-click splits the zone where you click, across its longer side.
        if (event?.detail >= 2 && el?.getBoundingClientRect && D.preview === "edit") {
          const r = el.getBoundingClientRect();
          const dir = r.width >= r.height ? "v" : "h";
          const f = dir === "v" ? (event.clientX - r.left) / r.width : (event.clientY - r.top) / r.height;
          const at = Math.min(0.85, Math.max(0.15, Math.abs(f - 0.5) < 0.04 ? 0.5 : f));
          const done = zEdit(D, (v) => splitZone(D, v, arg, dir, at));
          D.sel = done ? [arg] : [];
          if (!done) D.msg = "That zone is too small to split";
          break;
        }
        if (event?.shiftKey) D.sel = D.sel.includes(arg) ? D.sel.filter((x) => x !== arg) : [...D.sel, arg];
        else D.sel = D.sel.length === 1 && D.sel[0] === arg ? [] : [arg];
        break;
      }
      case "z-split": { const [id, dir] = arg.split(":"); const nid = zEdit(D, (v) => splitZone(D, v, id, dir)); if (nid) D.sel = [id]; else D.msg = "That zone is too small to split"; break; }
      case "z-merge": { const keep = zEdit(D, (v) => mergeZones(v, D.sel)); if (keep) D.sel = [keep]; break; }
      case "z-merge-with": { const [a, b] = arg.split(":"); const keep = zEdit(D, (v) => mergeZones(v, [a, b])); if (keep) D.sel = [keep]; break; }
      case "z-remove": { const keep = zEdit(D, (v) => removeZone(v, arg)); if (keep) D.sel = [keep]; break; }
      case "z-order": { const [id, dir] = arg.split(":"); zEdit(D, (v) => { const i = v.findIndex((z) => z.id === id), j = i + Number(dir); if (j >= 0 && j < v.length) [v[i], v[j]] = [v[j], v[i]]; }); break; }
      case "z-tpl": {
        if (st.id === arg && !D.work) break;
        zPush(D);
        D.work = null; D.base = null; D.workScope = null; D.sel = [];
        scopeSet(D.src, D.scope, "zones", arg);
        D.changed = true;
        break;
      }
      case "z-pick": D.pick = D.pick === arg ? null : arg; renderDialog(); document.querySelector(".zpop [aria-selected=true]")?.focus({ preventScroll: true }); return;
      case "z-ws": {
        zPush(D); zCommit(D);
        D.wid = el?.tagName === "SELECT" ? el.value : arg;
        D.pick = null;
        D.scope = zCompose(D.wid, zEvery(D) ? "*" : D.did);
        D.sel = []; D.sim = null;
        break;
      }
      case "z-disp": {
        zPush(D); zCommit(D);
        const v = el?.tagName === "SELECT" ? el.value : arg;
        if (v !== "*") D.did = v;
        D.scope = zCompose(D.wid, v);
        D.pick = null;
        D.sel = []; D.sim = null;
        break;
      }
      case "z-prevdisp": D.did = el.value; D.sel = []; D.sim = null; break;
      // A link in the state line: edit the Workspace whose zones win on screen.
      case "z-ws-pick": {
        zPush(D); zCommit(D);
        const [wid] = arg.split("@");
        D.wid = wid;
        D.scope = arg.includes("@") ? arg : D.src.wsl[`${wid}@${D.did}`]?.zones ? `${wid}@${D.did}` : wid;
        D.sel = []; D.sim = null;
        break;
      }
      case "z-clear-zones": {
        zPush(D);
        if (D.work && D.workScope === D.scope) { D.work = null; D.base = null; D.workScope = null; }
        scopeSet(D.src, D.scope, "zones", null);
        D.changed = true; D.sel = [];
        break;
      }
      // Use zones: sets the layout at the level you're editing.
      case "z-toggle": {
        zPush(D);
        const on = resolveIn(D.src, D.did, D.wid).mode === "zones";
        if (on) {
          if (scopeGet(D.src, D.scope)?.layout === "zones") scopeSet(D.src, D.scope, "layout", null);
          if (resolveIn(D.src, D.did, D.wid).mode === "zones") scopeSet(D.src, D.scope, "layout", "tiles");
        } else scopeSet(D.src, D.scope, "layout", "zones");
        const now = resolveIn(D.src, D.did, D.wid);
        if (!on && now.mode !== "zones") D.msg = `${now.modeAt.label} sets ${MODES[now.mode]}, which wins here`;
        D.changed = true;
        break;
      }
      case "z-try": D.try = true; D.preview = "windows"; D.sel = []; if (!D.sim) simStart(D, zs()); else simFix(D, zs()); break;
      case "z-try-back": D.try = false; D.preview = "edit"; D.msg = ""; break;
      case "z-try-done": S.place = D.src.place; S.dialog = null; render(); return;
      case "z-ask-cancel": D.ask = false; break;
      case "z-preview": D.preview = arg; D.sel = []; if (arg !== "edit" && !D.sim) simStart(D, zs()); if (D.sim) simFix(D, zs()); break;
      case "z-open-win": { const r = simOpen(D, zs()); const n = zs().findIndex((z) => z.id === r.z) + 1; D.msg = r.stacked ? `${r.app} stacked in zone ${n}: no zone was empty` : `${r.app} took zone ${n}, the first empty one`; break; }
      case "z-close-win": { const sim = D.sim; const f = sim.wins[sim.focus]; if (!f) break; const n = zs().findIndex((z) => z.id === f.z) + 1; sim.wins.splice(sim.focus, 1); const next = f.z ? frontOf(D, f.z)[0] : null; sim.focus = next ? sim.wins.indexOf(next) : sim.wins.length - 1; D.msg = f.z ? `Closed ${f.app}. ${next ? `${next.app} fills zone ${n}` : `Zone ${n} stays empty`}` : `Closed ${f.app}`; break; }
      case "z-sim-reset": simStart(D, zs()); D.msg = ""; break;
      case "z-focus": { const w = D.sim.wins[Number(arg)]; if (!w) break; D.sim.focus = Number(arg); w.t = ++D.sim.clock; break; }
      case "z-place": simPlace(D, zs(), arg); break;
      case "z-unsnap": { const f = D.sim.wins[D.sim.focus]; if (f?.z) { f.z = null; f.t = ++D.sim.clock; D.msg = `${f.app} floats at the size it had before`; } break; }
      case "z-place-drag": D.src.place.drag = !D.src.place.drag; D.changed = true; break;
      case "z-mod": D.src.place.mod = arg; D.src.place.drag = true; D.changed = true; break;
      case "z-keys": S.dialog = null; S.sel = "keys"; render(); return;
      case "z-onscreen": {
        if (!canEditOnScreen(D.did)) return;
        D.os = { at: "top", see: 34, snap0: zSnap(D), h0: D.hist.length };
        D.preview = "edit"; D.sel = []; D.msg = "";
        break;
      }
      case "z-os-cancel": zRestore(D, D.os.snap0); D.hist.length = D.os.h0; D.fut = []; D.changed = D.hist.length > 0; D.os = null; D.sel = []; break;
      case "z-os-done": D.os = null; D.sel = []; D.msg = ""; break;
      case "z-os-move": D.os.at = D.os.at === "top" ? "bottom" : "top"; break;
      case "z-tpl-sel": if (!el.value) return; zAct("z-tpl", el.value, el, event); return;
      case "z-from-wins": {
        const wins = winRects(D.did);
        zEdit(D, (v) => { v.splice(0, v.length, ...zonesFromWindows(D, wins)); });
        D.sel = []; D.msg = `Made ${zView(D).length} zones from ${wins.length} windows. Drag the lines to fine-tune them.`;
        break;
      }
      case "z-size": {
        const [id, dim] = arg.split(":");
        const val = Math.round(Number(el.value));
        const z = zView(D).find((x) => x.id === id);
        if (!z || !(val > 0) || zGeom(D).pt(z)[dim === "w" ? 0 : 1] === val) return;
        zSetSize(D, id, dim, val);
        break;
      }
      case "z-undo": if (!D.hist.length) return; D.fut.push(zSnap(D)); zRestore(D, D.hist.pop()); break;
      case "z-redo": if (!D.fut.length) return; D.hist.push(zSnap(D)); zRestore(D, D.fut.pop()); break;
      case "z-apply": {
        if (arg) D.share = arg;
        else if (zNeedsAsk(D)) { D.ask = true; break; }
        zCommit(D);
        const before = { space: S.space, wsl: S.wsl, zl: S.zl, place: S.place };
        Object.assign(S, { space: D.src.space, wsl: D.src.wsl, zl: D.src.zl, place: D.src.place });
        S.dialog = null;
        toast(`Applied zones for ${scopeLabel(D.scope)}.`, () => { Object.assign(S, before); });
        render();
        return;
      }
      default: return;
    }
    renderDialog();
  }

  // ---------- dialogs ----------
  function nameProblem(name, except) {
    const n = name.trim();
    if (!n) return "";
    if (S.ws.some((w) => w.id !== except && w.name.toLowerCase() === n.toLowerCase())) return `${S.ws.find((w) => w.name.toLowerCase() === n.toLowerCase()).name} already uses that name. Names ignore case.`;
    return "";
  }
  const dlg = (title, eyebrow, body, foot, width = 540, extra = "") => `<div class="scrim" data-act="scrim"><div class="dlg" role="dialog" aria-modal="true" aria-label="${esc(title)}" style="width:${width}px;max-width:100%">${extra}<div class="dlg-head"><div>${eyebrow ? `<p class="eyebrow">${eyebrow}</p>` : ""}<h2>${title}</h2></div><button type="button" class="icon-btn" data-act="close" aria-label="Close (Esc)">${ic("ic-x")}</button></div><div class="dlg-body">${body}</div><div class="dlg-foot">${foot}</div></div></div>`;
  const autoNote = (D) => `Auto takes the next colour, so ${esc(D.name.trim() || "it")} would be ${["blue", "green", "olive", "amber", "red", "violet"][S.ws.length % 6]}.`;

  const DIALOGS = {
    new(D) {
      const nm = D.name.trim() || "Workspace";
      const prob = nameProblem(D.name);
      const create = `<button type="button" class="btn ink" data-act="create" id="dlg-create" ${!D.name.trim() || prob ? "disabled" : ""}>Create ${esc(nm)}</button>`;
      const dispOpts = [["main", "Main display"], ...connected().map((x) => [x.id, x.full])];
      const keyline = D.keys && D.key ? `<span>${chord("⌥", D.key)} switches to <b class="nm">${esc(nm)}</b></span><span>${chord("⌥", "⇧", D.key)} sends the focused window there and follows</span>` : `<span><span class="nm">${esc(nm)}</span> won’t have keys. You can add them later in its pane.</span>`;
      if (D.step === 0) {
        return dlg("New Workspace", "", `
          <div class="field"><label for="dlg-name">Name</label><input id="dlg-name" type="text" value="${esc(D.name)}" data-act="dlg-name" placeholder="Music" autocomplete="off"><p class="msg bad" id="dlg-msg" ${prob ? "" : "hidden"}>${esc(prob)}</p></div>
          <div class="field"><span class="label">Colour</span><div class="swatches"><button type="button" class="swatch auto ${D.colour === "auto" ? "on" : ""}" data-act="dlg-colour" data-arg="auto" aria-label="Auto">A</button>${[1, 2, 3, 4, 5, 6].map((c) => `<button type="button" class="swatch c${c} ${D.colour === c ? "on" : ""}" data-act="dlg-colour" data-arg="${c}" aria-label="Colour ${c}"></button>`).join("")}</div>${D.colour === "auto" ? `<p class="faint small" id="dlg-auto">${autoNote(D)}</p>` : ""}</div>
          <div class="row" style="gap:10px;align-items:flex-start"><div class="field" style="flex:1"><label>Display</label>${select("dlg-display", D.display, dispOpts)}</div><div class="field" style="flex:1"><label>Place it</label>${select("dlg-place", D.place, [["end", "At the end"], ["start", "At the start"], ...S.ws.map((w) => [`after:${w.id}`, `After ${w.name}`])])}</div></div>
          ${mac() ? `<div class="keybox">${sw(D.keys && !!D.key, "dlg-keys", "Give it keys", D.key ? "" : "disabled")}<div><b class="small">Keys</b>${D.key ? `<span class="keyline">${keyline}</span><span class="faint small">${D.key} is the next free number. Step by step lets you pick another.</span>` : `<span class="faint small">Every number already has a Workspace. Add keys later in its pane.</span>`}</div></div>` : ""}`,
          `${mac() ? `<button type="button" class="btn ghost" style="margin-right:auto" data-act="dlg-step" data-arg="1">Step by step…</button>` : ""}<button type="button" class="btn ghost" data-act="close">Cancel</button>${create}`, 540);
      }
      const dots = `<div class="dots"><i class="${D.step === 1 ? "on" : ""}"></i><i class="${D.step === 2 ? "on" : ""}"></i></div>`;
      if (D.step === 1) {
        const cards = [...connected().map((x) => [x.id, x.full, `${x.main ? "Main · " : ""}${S.ws.filter((w) => resolved(w) === x.id).length} Workspaces`]), ["main", "Main display", `Follows whichever display is main, now ${mainDisplay().name}`]];
        return dlg("New Workspace", "Step by step · Display", `<p class="sub">Where should <b class="nm">${esc(nm)}</b> show its windows?</p>
          <div class="dcards" role="radiogroup">${cards.map(([v, l, s]) => `<button type="button" class="dcard" role="radio" aria-checked="${D.display === v}" data-act="dlg-display-card" data-arg="${v}"><span class="pic"></span><span><b>${esc(l)}</b><small>${esc(s)}</small></span></button>`).join("")}</div>
          <p class="faint small">You can drag its chip to another display later.</p>`,
          `<button type="button" class="btn ghost" style="margin-right:auto" data-act="dlg-step" data-arg="0">Back</button><button type="button" class="btn ghost" data-act="close">Cancel</button><button type="button" class="btn" data-act="create" ${!D.name.trim() || prob ? "disabled" : ""}>Create now</button><button type="button" class="btn ink" data-act="dlg-step" data-arg="2">Next: Keys</button>`, 600, dots);
      }
      const caps = DIGITS.map((dg) => {
        const w = S.ws.find((x) => x.key === dg);
        if (w) return `<span class="kb taken" style="--pc:var(--c${plate(w)})"><span class="cap">${dg}</span><small>${esc(w.name)}</small></span>`;
        const on = D.keys && D.key === dg;
        return `<button type="button" class="kb ${on ? "sel" : "empty"}" data-act="dlg-key" data-arg="${dg}" aria-pressed="${on}"><span class="cap">${dg}</span><small>${on ? esc(nm) : "Free"}</small></button>`;
      }).join("");
      return dlg("New Workspace", "Step by step · Keys", `<p class="sub">Pick a free number. Nimble sets both keys from it.</p>
        <div class="keypick"><div class="kstrip"><div class="kb mod held"><span class="cap">⌥</span><small>Option</small></div><span class="kplus">+</span>${caps}</div></div>
        <p class="keyline">${keyline}</p>
        <div class="btnrow">${D.keys ? `<button type="button" class="btn ghost sm" data-act="dlg-nokeys">No keys for now</button>` : ""}</div>`,
        `<button type="button" class="btn ghost" style="margin-right:auto" data-act="dlg-step" data-arg="1">Back</button><button type="button" class="btn ghost" data-act="close">Cancel</button>${create}`, 600, dots);
    },
    rename(D) {
      const w = wsById(D.id);
      const prob = nameProblem(D.name, D.id);
      return dlg(`Rename ${esc(w.name)}`, "", `<div class="field"><label for="dlg-name">Name</label><input id="dlg-name" type="text" value="${esc(D.name)}" data-act="dlg-name"><p class="msg bad" id="dlg-msg" ${prob ? "" : "hidden"}>${esc(prob)}</p></div>
        <ul class="impact"><li>${ic("ic-key")}<span>Its keys keep working</span><span></span></li>${w.benches.length ? `<li>${ic("ic-bench")}<span>Bench <b>${esc(w.benches[0])}</b> still lands here</span><span></span></li>` : ""}<li>${ic("ic-cmd")}<span>Commands that name ${esc(w.name)} are updated in tiling.toml</span><span></span></li></ul>`,
        `<button type="button" class="btn ghost" data-act="close">Cancel</button><button type="button" class="btn ink" data-act="rename-save" id="dlg-create" ${!D.name.trim() || prob ? "disabled" : ""}>Rename</button>`, 460);
    },
    remove(D) {
      const w = wsById(D.id);
      const others = S.ws.filter((x) => x !== w);
      return dlg(`Remove ${esc(w.name)}?`, "", `${others.length ? `<div class="field"><label>Move its windows to</label>${select("dlg-dest", D.dest, others.map((x) => [x.id, x.name]))}</div>` : `<p class="sub">It’s your last Workspace. Its windows stay where they are.</p>`}
        <ul class="impact">${w.key ? `<li>${ic("ic-key")}<span>${chord("⌥", w.key)} and ${chord("⌥", "⇧", w.key)} become free</span><span></span></li>` : ""}<li>${ic("ic-play")}<span>${w.enter.length + w.leave.length} actions are removed</span><span></span></li>${w.benches.length ? `<li>${ic("ic-bench")}<span>Bench <b>${esc(w.benches[0])}</b> stops landing here</span><span></span></li>` : ""}</ul>`,
        `<button type="button" class="btn ghost" data-act="close">Cancel</button><button type="button" class="btn danger solid" data-act="remove-do">Remove ${esc(w.name)}</button>`, 460);
    },
    action(D) {
      const w = wsById(D.id);
      const kinds = [["command", "ic-cmd", "Command"], ["bench", "ic-bench", "Bench"], ["app", "ic-app", "App"], ["url", "ic-url", "URL"]];
      const field = { command: `<div class="field"><label>Command</label><input type="text" class="mono" data-act="dlg-value" placeholder="shortcuts run &quot;Focus: Code&quot;" value="${esc(D.value)}"><p class="faint small">Runs in your login shell.</p></div>`, bench: `<div class="field"><label>Bench</label>${select("dlg-value-sel", D.value || "Coding", [["Coding", "Coding"], ["Deep work", "Deep work"], ["Writing", "Writing"]])}<p class="faint small">Opens anything missing and leaves open windows where they are.</p></div>`, app: `<div class="field"><label>App</label>${select("dlg-value-sel", D.value || "Music", Object.keys(APPS).map((a) => [a, a]))}</div>`, url: `<div class="field"><label>URL</label><input type="text" class="mono" data-act="dlg-value" placeholder="https://" value="${esc(D.value)}"></div>` }[D.kind];
      return dlg(`${D.trigger === "enter" ? "When you switch to" : "When you leave"} ${esc(w.name)}`, "Add an action", `<div class="kindgrid" role="radiogroup">${kinds.map(([k, i, l]) => `<button type="button" role="radio" aria-checked="${D.kind === k}" data-act="dlg-kind" data-arg="${k}">${ic(i)}${l}</button>`).join("")}</div>${field}`,
        `<button type="button" class="btn ghost" data-act="close">Cancel</button><button type="button" class="btn ink" data-act="action-add">Add action</button>`, 500);
    },
    rule(D) {
      return dlg(D.app ? `A rule for ${esc(D.app)}` : "Add an app rule", "App rules", `<div class="field"><label>App</label>${select("dlg-app", D.app || "Music", Object.keys(APPS).map((a) => [a, a]))}</div>
        <div class="kindgrid" style="grid-template-columns:repeat(3,minmax(0,1fr))" role="radiogroup">${[["float", "ic-float", "Float"], ["out", "ic-exclude", "Keep out"], ["ws", "ic-arrow", "Send to"]].map(([k, i, l]) => `<button type="button" role="radio" aria-checked="${D.rule === k}" data-act="dlg-rule" data-arg="${k}">${ic(i)}${l}</button>`).join("")}</div>
        ${D.rule === "ws" ? `<div class="field"><label>Workspace</label>${select("dlg-rule-ws", D.ws, S.ws.map((w) => [w.id, w.name]))}</div>` : `<p class="faint small">${D.rule === "float" ? "Its windows float above the tiled ones." : "Nimble leaves its windows alone."}</p>`}`,
        `<button type="button" class="btn ghost" data-act="close">Cancel</button><button type="button" class="btn ink" data-act="rule-add">Add rule</button>`, 480);
    },
    widgets(D) {
      const d = disp(D.id);
      const on = S.bar.widgets[D.id];
      return dlg(`Readings on ${esc(d.name)}’s bar`, "Workspace bar", `<p class="sub">The Workspace numbers always show. Choose the rest, then select a reading on the map to move it.</p><div class="wlist">${Object.entries(WIDGETS).map(([k, W]) => `<div class="wl">${ic(W.ic, "sm")}<span>${W.label}</span><span class="faint small">${W.side === "left" ? "Left" : "Right"}</span>${sw(on.includes(k), "widget-toggle", W.label, `data-arg="${D.id}:${k}"`)}</div>`).join("")}</div>${on.includes("ai") ? "" : `<p class="faint small">AI usage checks only the providers you add.</p>`}`,
        `<button type="button" class="btn ink" data-act="close">Done</button>`, 460);
    },
    look(D) {
      const L = S.look;
      const ro = S.bar.look === "Default";
      const dis = ro ? "disabled" : "";
      const tabs = [["layout", "Layout"], ["notch", "Notch"], ["glass", "Glass"], ["shape", "Shape"], ["type", "Type"], ["motion", "Motion"]];
      const p = (label, ctl) => `<div class="prow"><span><b>${label}</b></span>${ctl}</div>`;
      const body = {
        layout: p("Capsules", seg("look", L.capsules, [["grouped", "Grouped"], ["single", "Single"], ["tray", "Tray"], ["tabs", "Tabs"]], `data-key="capsules" ${dis}`)) + p("Capsules sit", seg("look", L.sit, [["edges", "At the edges"], ["notch", "Beside the notch"]], `data-key="sit" ${dis}`)) + p("Rail sits", seg("look", L.rail, [["centred", "Centred"], ["under", "Under notch"]], `data-key="rail" ${dis}`)) + p("Dividers", sw(L.dividers, "look-sw", "Dividers", `data-key="dividers" ${dis}`)),
        notch: p("Current", seg("bar-current", S.bar.current, [["pill", "Pill"], ["ring", "Ring"], ["bar", "Bar"], ["dot", "Dot"]], dis)) + p("Notch", seg("bar-notch", S.bar.notch, [["black", "Black"], ["glass", "Glass"], ["split", "Split"]], dis)) + slider("look-range", "Top flare", L.flare, 0, 16, " pt", `data-key="flare" ${dis}`) + slider("look-range", "Slot width", L.slot, 12, 32, " pt", `data-key="slot" ${dis}`) + slider("look-range", "Camera gap", L.camgap, 0, 20, " pt", `data-key="camgap" ${dis}`),
        glass: p("Theme", seg("bar-theme", S.bar.theme, [["glass", "Glass"], ["black", "Black"]], dis)) + slider("look-range", "Blur", L.blur, 0, 40, " pt", `data-key="blur" ${dis}`) + slider("look-range", "Tint", L.tint, 0, 100, "%", `data-key="tint" ${dis}`),
        shape: slider("look-range", "Bottom radius", L.radius, 0, 20, " pt", `data-key="radius" ${dis}`) + slider("look-range", "Side padding", L.padding, 0, 24, " pt", `data-key="padding" ${dis}`),
        type: slider("look-range", "Size", L.size, 11, 16, " pt", `data-key="size" ${dis}`),
        motion: slider("look-range", "Speed", L.speed, 0.5, 3, "×", `step="0.1" data-key="speed" ${dis}`) + slider("look-range", "Bounce", L.bounce, 0, 100, "%", `data-key="bounce" ${dis}`) + slider("look-range", "Stagger", L.stagger, 0, 120, " ms", `data-key="stagger" ${dis}`) + p("Opening", sw(L.opening, "look-sw", "Opening", `data-key="opening" ${dis}`)) + p("Notch sweep", sw(L.sweep, "look-sw", "Notch sweep", `data-key="sweep" ${dis}`)) + p("Panels open", seg("look", L.panels, [["capsule", "From capsule"], ["drop", "Drop"]], `data-key="panels" ${dis}`)),
      }[D.tab];
      return dlg(`Edit the ${esc(S.bar.look)} look`, "Workspace bar", `<div class="barprev">${barHTML(connected()[connected().length - 1], true)}</div>
        ${seg("look-tab", D.tab, tabs)}${ro ? hint("Default is read-only. Duplicate it to change it.", true) : ""}<div class="card">${body}</div>`,
        `<span class="why">Changes show on every bar as you make them.</span><button type="button" class="btn ink" data-act="close">Done</button>`, 600);
    },
    newlook(D) {
      return dlg("New bar look", "Workspace bar", `<div class="field"><label for="dlg-name">Name</label><input id="dlg-name" type="text" value="${esc(D.name)}" data-act="dlg-name" placeholder="Evening"></div><div class="field"><label>Start from</label>${select("dlg-from", D.from, S.bar.looks.map((l) => [l, l]))}</div>`,
        `<button type="button" class="btn ghost" data-act="close">Cancel</button><button type="button" class="btn ink" data-act="newlook-save" id="dlg-create" ${D.name.trim() ? "" : "disabled"}>Create look</button>`, 440);
    },
    focus(D) {
      const F = S.focus;
      const p = (label, ctl, sub = "") => `<div class="prow"><span><b>${label}</b>${sub ? `<small>${sub}</small>` : ""}</span>${ctl}</div>`;
      const body = D.tab === "shape"
        ? slider("focus-range", "Width", F.width, 1, 12, " px", 'data-key="width"') + p("Match the window’s corners", sw(F.corners, "focus-sw", "Match the window’s corners", 'data-key="corners"')) + p("Placement", seg("focus-seg", F.placement, [["outside", "Outside"], ["inside", "Inside"]], 'data-key="placement"')) + slider("focus-range", "Opacity", F.opacity, 10, 100, "%", 'data-key="opacity"') + p("Dim others", sw(F.dim, "focus-sw", "Dim others", 'data-key="dim"')) + p("Motion", seg("focus-seg", F.motion, [["glide", "Glide"], ["flash", "Flash"], ["none", "None"]], 'data-key="motion"'))
        : p("Signals", sw(F.signals, "focus-sw", "Signals", 'data-key="signals"'), "Dashed while paused, amber while a leader menu is open") + p("Hide in full screen", sw(F.fullscreen, "focus-sw", "Hide in full screen", 'data-key="fullscreen"')) + p("Hide while moving", sw(F.moving, "focus-sw", "Hide while moving", 'data-key="moving"')) + `<div class="field"><label>Skip these apps</label><input type="text" data-act="focus-skip" value="${esc(F.skip)}" placeholder="Bundle IDs, separated by commas"></div>`;
      return dlg("Focus highlight", "", `${seg("focus-tab", D.tab, [["shape", "Customise"], ["when", "When it shows"]])}<div class="card">${body}</div>`, `<button type="button" class="btn ink" data-act="close">Done</button>`, 500);
    },
    suggest() {
      const rows = S.ws.map((w) => [w, w.key]);
      const missing = S.ws.filter((w) => !w.key);
      return dlg("Use the suggested keys", "Keys", S.ws.length ? `<table class="tbl2"><thead><tr><th>Workspace</th><th>Switch</th><th>Send and follow</th></tr></thead><tbody>${rows.map(([w, k]) => `<tr><td><span class="plate xs c${plate(w)}" style="width:18px;height:18px;font-size:10px;display:inline-grid;vertical-align:-4px;margin-right:6px">${order(w)}</span>${esc(w.name)}</td><td>${k ? chord("⌥", k) : `<span class="faint">${chord("⌥", DIGITS[order(w) - 1] ?? "–")} new</span>`}</td><td>${k ? chord("⌥", "⇧", k) : `<span class="faint">new</span>`}</td></tr>`).join("")}</tbody></table><p class="faint small">Window keys: ${chord("⌥", "H")} ${chord("⌥", "J")} ${chord("⌥", "K")} ${chord("⌥", "L")} and 13 more. Keys you already use are skipped.</p>` : `<p class="sub">Make a Workspace first. Each one gets ${chord("⌥")} and its number.</p>`,
        `<button type="button" class="btn ghost" data-act="close">Cancel</button><button type="button" class="btn ink" data-act="suggest-do" ${missing.length ? "" : "disabled"}>${missing.length ? `Add ${missing.length * 2} keys` : "Nothing to add"}</button>`, 520);
    },
    "clear-keys"() {
      return dlg("Clear Workspace keys?", "Keys", `<p class="sub">Every Workspace loses its switch and send-and-follow keys. Window keys stay.</p>`, `<button type="button" class="btn ghost" data-act="close">Cancel</button><button type="button" class="btn danger solid" data-act="clear-keys-do">Clear keys</button>`, 420);
    },
    allkeys() {
      const k = [["Focus left, down, up, right", "⌥ H J K L"], ["Move the window", "⌥ ⇧ H J K L"], ["Previous and next window", "⌥ [ ]"], ["Shrink and grow", "⌥ − ="], ["Toggle layout", "⌥ /"], ["Float or tile", "⌥ F"], ["Show or hide the bar", "⌥ B"], ["Keep the display awake", "⌥ C"], ["Previous and next Workspace", "⌥ , ."], ["Back to the last Workspace", "⌥ Tab"]];
      return dlg("All keys", "Keys · saved on this Mac", `<table class="tbl2"><tbody>${k.map(([a, b]) => `<tr><td>${a}</td><td style="text-align:right"><span class="mono small">${b}</span></td></tr>`).join("")}</tbody></table><p class="faint small">Select a key to record another. Esc cancels; Backspace clears.</p>`, `<button type="button" class="btn ink" data-act="close">Done</button>`, 480);
    },
    anim() {
      return dlg("Animation", "Layout and spacing", `${slider("anim-duration", "Duration", S.space.duration, 0, 500, " ms")}<div class="field"><label>Easing</label>${select("anim-easing", S.space.easing, [["ease-out", "Ease out"], ["ease-in-out", "Ease in and out"], ["linear", "Linear"]])}</div><p class="faint small">With Reduce motion on in System Settings, windows move without animating.</p>`, `<button type="button" class="btn ink" data-act="close">Done</button>`, 440);
    },
    forget(D) {
      const d = disp(D.id);
      const n = S.ws.filter((w) => w.display === D.id).length;
      return dlg(`Forget ${esc(d.full)}?`, "Display", `<p class="sub">Nimble stops keeping its settings. If you connect it again, it starts with the defaults.</p>
        <ul class="impact"><li>${ic("ic-tiles")}<span>Its layout and gaps are deleted</span><span></span></li>${mac() ? `<li>${ic("ic-bar")}<span>Its bar layout and readings are deleted</span><span></span></li>` : ""}${n ? `<li>${ic("ic-grip")}<span>${n} ${n === 1 ? "Workspace moves" : "Workspaces move"} to the main display</span><span></span></li>` : ""}</ul>`,
        `<button type="button" class="btn ghost" data-act="close">Cancel</button><button type="button" class="btn danger solid" data-act="forget-do">Forget ${esc(d.name)}</button>`, 460);
    },
    zones: (D) => (D.os ? zOnScreenHTML(D) : zonesDialogHTML(D)),
    restore() {
      return dlg("Restore window positions?", "", `<p class="sub">Windows go back to where they were before Nimble tiled them. Window management turns off.</p>`, `<button type="button" class="btn ghost" data-act="close">Cancel</button><button type="button" class="btn ink" data-act="restore-do">Restore positions</button>`, 420);
    },
  };

  // ---------- menus ----------
  const MENUS = {
    ws(id) {
      const w = wsById(id);
      const i = S.ws.indexOf(w);
      return `<button type="button" data-act="dialog" data-arg="rename:${id}">Rename…</button><button type="button" data-act="move" data-arg="${id}:-1" ${i === 0 ? "disabled" : ""}>Move up<small>⌥ ↑</small></button><button type="button" data-act="move" data-arg="${id}:1" ${i === S.ws.length - 1 ? "disabled" : ""}>Move down<small>⌥ ↓</small></button><hr><button type="button" class="danger" data-act="dialog" data-arg="remove:${id}">Remove…</button>`;
    },
    mgr() {
      return `<button type="button" data-act="manage" data-arg="off">Turn off</button><button type="button" data-act="dialog" data-arg="restore">Restore positions…</button><button type="button" data-act="toast" data-arg="Brought all windows back.">Bring all windows back</button><hr><button type="button" data-act="guide-show">Show setup guide</button><button type="button" data-act="toast" data-arg="Opened tiling.toml.">Open tiling.toml</button>`;
    },
    look() {
      const ro = S.bar.look === "Default";
      return `<button type="button" data-act="dialog" data-arg="newlook">New look…</button><button type="button" data-act="toast" data-arg="Rename opens a small dialog." ${ro ? "disabled" : ""}>Rename…</button><button type="button" class="danger" data-act="delete-look" ${ro ? "disabled" : ""}>Delete ${esc(S.bar.look)}</button>`;
    },
    ai() {
      return ["Claude", "Codex", "Copilot", "Antigravity"].filter((p) => !S.bar.providers.includes(p)).map((p) => `<button type="button" data-act="provider-add" data-arg="${p}">${p}</button>`).join("") || `<button type="button" disabled>Every provider is added</button>`;
    },
  };

  // ---------- notes under the app ----------
  const NOTES = {
    desktop: [["One page, one picture", "Focus and Bar leave the toolbar. Everything on this page changes the picture of your displays, so the picture is how you find each setting.", "changed"], ["The right pane guides first", "With nothing selected it says what you can select, and keeps the two switches people reach for most: the Workspace bar and the focus highlight. The Appearance group in the left list is gone.", "new"], ["Only the displays you have", "The map draws the displays connected now, in their arrangement, scaled to fit. With three or four, small displays get a compact bar. Try Four displays and HISENSE unplugged above.", "changed"], ["The bar when it’s off", "Its place stays on every display as a dashed strip. Select it to turn the bar back on; the switch is also here and in each display’s pane.", "new"]],
    guide: [["A guide in the right pane", "First run puts the five setup steps where the inspector goes, beside your own displays. Each step changes the picture. Not now hides it; More → Show setup guide brings it back, and the list shows Setup n of 5 until it’s done.", "new"]],
    ws: [["One display, this Mac only", "Preferred display and On this Mac become one Display picker. Settings apply to this computer only, so there’s no every-computer choice and no Move dialog: drag a chip to another display and undo from the toast.", "changed"], ["Shorter pane", "Header, display, colour, keys and the two action lists. Links and the run order fold into one line at the end. Rename, Move up, Move down and Remove are in More.", "changed"]],
    display: [["Select a display", "Its bezel or its name opens its Workspaces, its layout and its bar layout and readings.", "new"], ["Nimble remembers each display", "Settings belong to the display, so they come back when you connect it again. Displays that aren’t connected sit in a row under the map, with the Workspaces that wait for them. Forget… deletes what Nimble kept.", "new"]],
    bar: [["The bar is a part of the map", "Select the bar on any display. Its look is shared; its layout and readings belong to that display. The 46 look values move to Edit look…, a dialog with a live preview, because people pick a look often and fine-tune it rarely.", "changed"]],
    part: [["Each part of the bar", "The numbers open the Workspace marker; each reading opens its own settings. AI usage keeps its providers and interval with the reading.", "new"]],
    focus: [["The highlighted window", "Select it to change the focus highlight: on or off, style and colour inline; shape and When it shows in a dialog.", "changed"]],
    layout: [["Layout belongs to a display", "Select the windows on a display to change its layout and gaps. Layout and spacing in the list holds the defaults. A display or a Workspace can have its own.", "changed"], ["Zones", "A third layout. Windows fill numbered zones, and an empty zone keeps its space, so closing a reference window never resizes your editor. Edit zones… opens the zone editor for this display. LG uses zones in Four displays; select Docs to preview its own.", "new"], ["Placing windows", "Snap while dragging is off until you turn it on, so a plain drag never surprises anyone. The zone picker works from the keyboard. Both are macOS only; Windows and Linux edit and preview.", "new"], ["Sample windows", "The windows are samples that show the layout, the gaps and the focus highlight. App rules stay in the list.", "changed"]],
    keys: [["The keyboard stays", "The keys keyboard under the map is part of the same diagram. Select a key to open its Workspace, or a free key to make one.", "existing"]],
    rules: [["Rules on the map", "Windows with a rule show a badge while App rules is selected.", "new"]],
    events: [["Events", "Unchanged, now in the right pane.", "existing"]],
    "dlg-zones": [
      ["Who the zones are for, in one sentence", "Zones for every Workspace on Built-in. Each picker looks like what it picks: a Workspace’s colour plate, or the display drawn with its zones. Together they pick one of four levels: a Workspace on a display, the Workspace everywhere, the display, or the default. The line under the title says whose zones these are now and how to go back.", "changed"],
      ["One switch", "Use zones turns the layout on for the same level. It starts as it is now, so choosing zones never switches the layout on its own.", "changed"],
      ["Only what the selection needs", "With nothing selected, three lines on how to edit. Select a zone to type its size, split, merge, reorder or remove it.", "changed"],
      ["Asked at Apply, not before", "Changing a layout other levels use asks at Apply: only here, or everywhere it’s used.", "changed"],
      ["Placing windows is its own step", "Try placing windows… shows how new windows fill and stack, dragging with a key held, and the zone picker. It’s also under Layout and spacing.", "changed"],
      ["Edit on the display", "Fine-tune on the display itself, see-through over your windows, then Done brings you back here to Apply.", "new"],
    ],
    "dlg-zones-os": [
      ["Edit on the display", "The dialog steps aside and the zones are drawn over the display at full size, see-through, with your windows behind them, as in FancyZones.", "new"],
      ["Line up with what’s there", "On macOS, lines snap to the edges of your windows and say which edge; hold ⌥ to drag freely. From my windows draws zones where your windows are now.", "new"],
      ["Exact sizes", "Select a zone to type its width and height in points. Arrow keys move a line 1 point, 10 with ⇧.", "new"],
      ["Two ways out", "Done goes back to the dialog with your changes; Apply is there. Cancel and Esc put back what you had.", "changed"],
    ],
    "dlg-new": [["New Workspace", "Kept from the Opus study: one screen with the next free key filled in, and Step by step… for people who want to see each choice.", "existing"], ["Display without sharing", "The every-computer and only-this-Mac choice is gone: settings apply to this Mac.", "changed"], ["Simpler keys step", "One keyboard and one choice: pick a free number. Both keys follow from it. No Switch, Send and follow, Step and Windows tabs, and no recorder; record other keys later in the Workspace’s pane.", "changed"]],
  };
  function notesHTML() {
    const key = S.dialog?.type === "new" ? "dlg-new" : S.dialog?.type === "zones" ? (S.dialog.os ? "dlg-zones-os" : "dlg-zones") : parse().kind;
    const list = NOTES[key] ?? NOTES.desktop;
    return `<h2>Notes on what you’re looking at</h2>${list.map(([t, b, s]) => `<div class="note"><b>${t}</b><p>${b}</p><span class="st ${s}">${s}</span></div>`).join("")}`;
  }

  // ---------- render ----------
  function studyHTML() {
    const theme = root.dataset.theme;
    return `<span class="grp"><b>Customise · final</b></span>
      <span class="grp">Theme ${seg("theme", theme, [["light", "Light"], ["dark", "Dark"]])}</span>
      <span class="grp">Scenario ${seg("scenario", S.scenario, [["two", "Two displays"], ["four", "Four displays"], ["unplugged", "HISENSE unplugged"], ["first", "First run"], ["paused", "Paused"]])}</span>
      <span class="grp">Platform ${seg("platform", S.platform, [["mac", "macOS"], ["windows", "Windows"], ["linux", "Linux"]])}</span>
      <span class="grp">Window ${seg("narrow", String(S.narrow), [["false", "Wide"], ["true", "Narrow"]])}</span>
      <span class="spacer"></span><button type="button" class="btn sm" data-act="zones-open" data-arg="study">Zones editor</button><a href="README.md">README and plan</a><a href="../README.md">All studies</a><button type="button" class="btn sm" data-act="reset">Reset</button>`;
  }
  function winHTML() {
    const isFolded = folded || S.narrow;
    const p = parse();
    const paneClosed = S.narrow && p.kind === "desktop";
    let menu = "";
    if (S.menu) menu = `<div class="pop" role="menu" style="left:${S.menu.x}px;top:${S.menu.y}px">${MENUS[S.menu.id](S.menu.arg)}</div>`;
    const dialog = S.dialog ? DIALOGS[S.dialog.type](S.dialog) : "";
    const toast = S.toast ? `<div class="toast" role="status"><span>${esc(S.toast.text)}</span>${S.toast.undo ? `<button type="button" data-act="undo">Undo</button>` : ""}</div>` : "";
    const zone = S.ws.length ? `${connected().length} ${connected().length === 1 ? "display" : "displays"} · ${esc(mainDisplay().name)} is main` : "Your displays, before you make any Workspaces";
    return `<div class="win f">${toolbarHTML()}${stripHTML()}
      <div class="app"><div class="fbody ${isFolded ? "folded" : ""}" style="--rw:${rightWidth}px">
        ${railHTML()}<div class="vline"></div>
        <section class="centre f" aria-label="Your desktop"><div class="zone-head"><h2>Your desktop <span class="faint">${zone}</span></h2>${p.kind !== "desktop" && p.kind !== "guide" ? `<button type="button" class="btn ghost sm" data-sel="${S.ws.length ? "desktop" : "guide"}">Clear selection</button>` : ""}</div>
          <div class="stage f" id="stage"><div id="mapslot">${mapHTML()}</div>${keysHTML()}<p class="maphint">${ic("ic-info", "sm")}<span>Select the bar, a number or reading on it, the highlighted window, the other windows or a display. The windows are samples that show your layout. Drag a Workspace under another display to move it.</span></p><div class="ftip" id="tip" hidden></div></div>
        </section>
        <div class="rz" role="separator" aria-orientation="vertical" aria-label="Resize the right pane" aria-valuemin="300" aria-valuemax="560" aria-valuenow="${rightWidth}" tabindex="0" id="rz"></div>
        <aside class="insp f ${paneClosed ? "closed" : ""}" aria-label="Selection" id="pane">${paneHTML()}</aside>
      </div></div>${menu}${dialog}${toast}</div>`;
  }
  function render() {
    const active = document.activeElement;
    const sig = sigOf(active);
    const paneScroll = document.getElementById("pane")?.scrollTop ?? 0;
    const lastSel = render.lastSel;
    document.getElementById("study").innerHTML = studyHTML();
    const frame = document.getElementById("frame");
    frame.className = `fframe ${S.narrow ? "narrow" : ""}`;
    frame.innerHTML = winHTML();
    document.getElementById("notes").innerHTML = notesHTML();
    if (lastSel === S.sel) document.getElementById("pane").scrollTop = paneScroll;
    render.lastSel = S.sel;
    if (fit()) renderMap();
    if (S.dialog) {
      const input = frame.querySelector(".dlg input[type=text]");
      if (input && render.lastDialog !== S.dialog) { input.focus(); input.setSelectionRange(input.value.length, input.value.length); }
      else if (sig) frame.querySelector(`.dlg ${sig}`)?.focus();
      else if (render.lastDialog !== S.dialog) frame.querySelector(".dlg [data-act=close]")?.focus();
      render.lastDialog = S.dialog;
    } else {
      render.lastDialog = null;
      if (sig) (frame.querySelector(sig) ?? document.querySelector(`#study ${sig}`))?.focus?.({ preventScroll: true });
    }
  }
  const SIG_ATTRS = ["data-act", "data-sel", "data-arg", "data-row", "data-zone", "data-div"];
  const sigOf = (el) => (el && el !== document.body ? SIG_ATTRS.map((a) => (el.hasAttribute(a) ? `[${a}="${CSS.escape(el.getAttribute(a))}"]` : "")).join("") : "");
  const renderMap = () => { document.getElementById("mapslot").innerHTML = mapHTML(); };
  // The map fills the centre: displays grow or shrink with the space the
  // list and the right pane leave.
  function fit() {
    const slot = document.getElementById("mapslot");
    if (!slot) return false;
    const ds = connected();
    const want = ds.reduce((n, d) => n + d.w, 0) + 44 * Math.max(0, ds.length - 1) + 90;
    const k = Math.max(0.42, Math.min(1.3, slot.clientWidth / want));
    if (Math.abs(k - K) < 0.02) return false;
    K = k;
    return true;
  }
  new ResizeObserver(() => { if (fit()) renderMap(); if (S.dialog?.type === "zones") renderDialog(); }).observe(document.getElementById("frame"));

  // ---------- actions ----------
  const select_ = (sel) => { S.sel = sel; S.menu = null; S.rec = null; render(); };
  function toast(text, undoFn = null) {
    S.toast = { text, undo: !!undoFn };
    undo = undoFn;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { S.toast = null; undo = null; render(); }, 5000);
  }
  function openNew(arg = "") {
    const [k, v] = arg.split(":");
    const free = freeDigit();
    S.dialog = { type: "new", step: 0, name: "", colour: "auto", display: k === "display" ? v : "main", place: "end", keys: !!free, key: k === "key" ? v : free };
    S.menu = null;
    render();
  }
  function moveWs(id, target) {
    const w = wsById(id);
    if (!w || resolved(w) === target && w.display === target) return;
    const before = w.display;
    w.display = target;
    S.sel = `ws:${id}`;
    toast(`Moved ${w.name} to ${disp(target).name}.`, () => { w.display = before; });
    render();
  }
  function create() {
    const D = S.dialog;
    const name = D.name.trim();
    if (!name || nameProblem(name)) return;
    const w = { id: `${name.toLowerCase().replace(/[^a-z0-9]+/g, "-")}-${Date.now() % 10000}`, name, colour: D.colour, display: D.display, key: D.keys ? D.key : null, windows: [], enter: [], leave: [], benches: [] };
    if (D.place === "start") S.ws.unshift(w);
    else if (D.place.startsWith("after:")) S.ws.splice(S.ws.indexOf(wsById(D.place.slice(6))) + 1, 0, w);
    else S.ws.push(w);
    S.dialog = null;
    if (S.sel !== "guide") S.sel = `ws:${w.id}`;
    toast(`Created ${name}.`);
    render();
  }

  function act(name, arg, el, event) {
    const D = S.dialog;
    if (name.startsWith("z-") && D?.type === "zones") { zAct(name, arg, el, event); return; }
    switch (name) {
      case "zones-open": openZones(arg); return;
      case "zones-try": openZones(arg, true); if (!S.dialog.sim) simStart(S.dialog, zView(S.dialog)); render(); return;
      case "zones-onscreen": openZones(arg); zAct("z-onscreen", "", el, event); return;
      case "open-benches": location.assign(`benches.html${root.dataset.theme === "dark" ? "?theme=dark" : ""}`); return;
      case "theme": root.dataset.theme = arg; document.body.className = arg; break;
      case "scenario": S = fresh(arg, S); break;
      case "platform": S.platform = arg; if (arg !== "mac" && (parse().kind === "bar" || parse().kind === "part")) S.sel = "desktop"; break;
      case "narrow": S.narrow = arg === "true"; break;
      case "reset": S = fresh(S.scenario, S); break;
      case "fold": folded = !folded; store.set("folded", folded); break;
      case "new": openNew(arg); return;
      case "menu": {
        const win = el.closest(".win").getBoundingClientRect();
        const b = el.getBoundingClientRect();
        const [id, a] = arg.split(/:(.*)/s);
        if (S.menu?.id === id && S.menu.arg === a) { S.menu = null; break; }
        S.menu = { id, arg: a, x: Math.min(b.left - win.left, win.width - 240), y: b.bottom - win.top + 4 };
        break;
      }
      case "close": S.dialog = null; break;
      case "scrim": if (event.target === el) S.dialog = null; else return; break;
      case "dialog": {
        S.menu = null;
        const [type, a, b] = arg.split(":");
        if (type === "rename") S.dialog = { type, id: a, name: wsById(a).name };
        else if (type === "remove") S.dialog = { type, id: a, dest: S.ws.find((x) => x.id !== a)?.id };
        else if (type === "action") S.dialog = { type, trigger: a, id: b, kind: "command", value: "" };
        else if (type === "rule") S.dialog = { type, app: a, rule: "float", ws: S.ws[0]?.id };
        else if (type === "widgets") S.dialog = { type, id: a };
        else if (type === "look") S.dialog = { type, tab: a || "layout" };
        else if (type === "focus") S.dialog = { type, tab: a || "shape" };
        else if (type === "newlook") S.dialog = { type, name: "", from: S.bar.look };
        else if (type === "zones") { openZones(`display:${a}`); return; }
        else if (type === "forget") S.dialog = { type, id: a };
        else S.dialog = { type };
        break;
      }
      case "toast": S.menu = null; toast(arg); break;
      case "undo": undo?.(); undo = null; S.toast = null; break;
      case "manage": S.managing = arg; S.menu = null; if (arg === "off") toast("Window management is off."); break;
      case "restore-do": S.dialog = null; S.managing = "off"; toast("Restored window positions."); break;
      case "guide-show": S.guideHidden = false; S.menu = null; S.sel = "guide"; break;
      case "guide-hide": S.guideHidden = true; S.sel = "desktop"; if (guideDone() < 5) toast("Reopen the guide from More → Show setup guide."); break;
      case "switch": { const w = wsById(arg); const d = resolved(w); S.current[d] = w.id; S.focusDisplay = d; break; }
      case "move": { const i = S.ws.findIndex((w) => w.id === arg.split(":")[0]); const j = i + Number(arg.split(":")[1]); [S.ws[i], S.ws[j]] = [S.ws[j], S.ws[i]]; if (S.matchDigits) S.ws.forEach((w, k) => { if (w.key && k < 10) w.key = DIGITS[k]; }); S.menu = null; break; }
      case "ws-colour": wsById(parse().a).colour = arg === "auto" ? "auto" : Number(arg); break;
      case "ws-display": { const w = wsById(parse().a); const before = w.display; w.display = el.value; toast(`${w.name} now shows on ${displayName(el.value)}.`, () => { w.display = before; }); break; }
      case "rec": S.rec = S.rec === arg ? null : arg; break;
      case "give-key": wsById(arg).key = freeDigit(); break;
      case "act-remove": { const w = wsById(parse().a); const [t, i] = arg.split(":"); const [gone] = w[t].splice(Number(i), 1); toast(`Removed ${gone.title}.`, () => { w[t].splice(Number(i), 0, gone); }); break; }
      case "rename-save": { const w = wsById(D.id); const old = w.name; w.name = D.name.trim(); S.dialog = null; toast(`Renamed ${old} to ${w.name}.`); break; }
      case "remove-do": { const w = wsById(D.id); const i = S.ws.indexOf(w); S.ws.splice(i, 1); S.dialog = null; S.sel = "desktop"; Object.keys(S.current).forEach((k) => { if (S.current[k] === w.id) S.current[k] = D.dest; }); toast(`Removed ${w.name}.`); break; }
      case "action-add": { const w = wsById(D.id); const v = D.value || { bench: "Coding", app: "Music", command: "echo hello", url: "https://example.com" }[D.kind]; w[D.trigger].push({ kind: D.kind, title: { command: "Run a command", bench: `Switch to Bench ${v}`, app: `Open ${v}`, url: "Open a URL" }[D.kind], detail: v }); S.dialog = null; toast("Action added."); break; }
      case "rule-add": { const app = D.app || "Music"; S.rules = S.rules.filter((r) => r.app !== app); S.rules.push({ app, rule: D.rule, ws: D.rule === "ws" ? D.ws : undefined }); S.dialog = null; toast(`Added a rule for ${app}.`); break; }
      case "rule-remove": { const r = ruleFor(arg); S.rules = S.rules.filter((x) => x !== r); toast(`Removed the rule for ${arg}.`, () => { S.rules.push(r); }); break; }
      case "keyview": S.keyView = arg; break;
      case "match-digits": S.matchDigits = !S.matchDigits; break;
      case "suggest-do": S.ws.forEach((w, i) => { if (!w.key && i < 10 && !S.ws.some((x) => x.key === DIGITS[i])) w.key = DIGITS[i]; }); S.dialog = null; toast("Added the suggested keys."); break;
      case "clear-keys-do": { const keys = S.ws.map((w) => w.key); S.ws.forEach((w) => { w.key = null; }); S.dialog = null; toast("Cleared Workspace keys.", () => { S.ws.forEach((w, i) => { w.key = keys[i]; }); }); break; }
      case "bar-on": S.bar.on = !S.bar.on; break;
      case "bar-look": if (el.value === "__new") S.dialog = { type: "newlook", name: "", from: S.bar.look }; else S.bar.look = el.value; break;
      case "dup-look": { let n = `${S.bar.look} copy`; let i = 2; while (S.bar.looks.includes(n)) n = `${S.bar.look} copy ${i++}`; S.bar.looks.push(n); S.bar.look = n; toast(`Duplicated as ${n}.`); break; }
      case "delete-look": { const l = S.bar.look; S.bar.looks = S.bar.looks.filter((x) => x !== l); S.bar.look = "Default"; S.menu = null; toast(`Deleted ${l}. The bar uses Default.`); break; }
      case "newlook-save": S.bar.looks.push(D.name.trim()); S.bar.look = D.name.trim(); S.dialog = null; break;
      case "bar-theme": S.bar.theme = arg; break;
      case "bar-current": S.bar.current = arg; break;
      case "bar-position": S.bar.position = arg; break;
      case "bar-notch": S.bar.notch = arg; break;
      case "bar-layout": S.bar.layout[el.dataset.arg] = el.value; break;
      case "look": S.look[el.dataset.key] = arg; break;
      case "look-sw": S.look[el.dataset.key] = !S.look[el.dataset.key]; break;
      case "look-tab": D.tab = arg; break;
      case "widget-hide": case "widget-toggle": {
        const [d, w] = arg.split(":");
        const list = S.bar.widgets[d];
        if (list.includes(w)) { S.bar.widgets[d] = list.filter((x) => x !== w); if (name === "widget-hide") { S.sel = `bar:${d}`; toast(`Hid ${WIDGETS[w].label} on ${disp(d).name}.`, () => { S.bar.widgets[d] = list; S.sel = `part:${d}:${w}`; }); } }
        else S.bar.widgets[d] = [...list, w];
        break;
      }
      case "widget-move": {
        const [d, w, dir] = arg.split(":");
        const list = S.bar.widgets[d];
        const side = WIDGETS[w].side;
        const same = list.filter((x) => WIDGETS[x].side === side);
        const i = same.indexOf(w), j = i + Number(dir);
        [same[i], same[j]] = [same[j], same[i]];
        S.bar.widgets[d] = side === "left" ? [...same, ...list.filter((x) => WIDGETS[x].side !== side)] : [...list.filter((x) => WIDGETS[x].side !== side), ...same];
        break;
      }
      case "provider-add": S.bar.providers.push(arg); S.menu = null; break;
      case "provider-remove": S.bar.providers = S.bar.providers.filter((p) => p !== arg); break;
      case "ai-interval": S.bar.interval = el.value; break;
      case "focus-on": S.focus.on = !S.focus.on; break;
      case "focus-style": S.focus.style = arg; S.focus.on = true; break;
      case "focus-colour": S.focus.colour = arg; break;
      case "focus-custom": S.focus.custom = el.value; break;
      case "focus-tab": D.tab = arg; break;
      case "focus-sw": S.focus[el.dataset.key] = !S.focus[el.dataset.key]; break;
      case "focus-seg": S.focus[el.dataset.key] = arg; break;
      case "layout": {
        const did = el.dataset.key;
        if (!did) { S.space.layout = arg; break; }
        scopeSet(S, `display:${did}`, "layout", arg);
        break;
      }
      case "layout-clear": scopeSet(S, `display:${arg}`, "layout", null); break;
      case "ws-layout": scopeSet(S, parse().a, "layout", el.value || null); { const w = wsById(parse().a); toast(el.value ? `${w.name} uses ${MODES[el.value]}.` : `${w.name} uses its display’s layout.`); } break;
      case "place-drag": S.place.drag = !S.place.drag; break;
      case "place-mod": S.place.mod = arg; break;
      case "forget-do": {
        const d = disp(D.id);
        S.forgotten.push(D.id);
        delete S.space.own[D.id];
        Object.keys(S.wsl).forEach((k) => { if (k.endsWith(`@${D.id}`)) delete S.wsl[k]; });
        S.ws.forEach((w) => { if (w.display === D.id) w.display = "main"; });
        S.dialog = null; S.sel = "desktop";
        toast(`Forgot ${d.name}. Its Workspaces use the main display.`);
        break;
      }
      case "animate": S.space.animate = !S.space.animate; break;
      case "anim-easing": S.space.easing = el.value; break;
      case "own-gaps": if (ownGaps(arg)) { scopeSet(S, `display:${arg}`, "inner", null); scopeSet(S, `display:${arg}`, "outer", null); } else { scopeSet(S, `display:${arg}`, "inner", S.space.inner); scopeSet(S, `display:${arg}`, "outer", S.space.outer); } break;
      // dialog fields
      case "dlg-colour": D.colour = arg === "auto" ? "auto" : Number(arg); break;
      case "dlg-display": D.display = el.value; break;
      case "dlg-display-card": D.display = arg; break;
      case "dlg-place": D.place = el.value; break;
      case "dlg-keys": D.keys = !D.keys; break;
      case "dlg-key": D.key = arg; D.keys = true; break;
      case "dlg-nokeys": D.keys = false; break;
      case "dlg-step": D.step = Number(arg); break;
      case "dlg-kind": D.kind = arg; D.value = ""; break;
      case "dlg-value-sel": D.value = el.value; return;
      case "dlg-app": D.app = el.value; return;
      case "dlg-rule": D.rule = arg; break;
      case "dlg-rule-ws": D.ws = el.value; return;
      case "dlg-dest": D.dest = el.value; return;
      case "dlg-from": D.from = el.value; return;
      case "create": create(); return;
      default: return;
    }
    render();
  }

  // Text and range inputs change state without rebuilding the page, so the
  // field keeps focus and a slider keeps its drag.
  function input(name, el) {
    const D = S.dialog;
    const out = el.parentElement.querySelector("output");
    const unit = out?.textContent.replace(/^[\d.]+/, "") ?? "";
    switch (name) {
      case "dlg-name": {
        D.name = el.value;
        const except = D.type === "rename" ? D.id : undefined;
        const prob = D.type === "newlook" ? "" : nameProblem(D.name, except);
        const msg = document.getElementById("dlg-msg");
        if (msg) { msg.hidden = !prob; msg.textContent = prob; }
        const nm = D.name.trim() || "Workspace";
        document.querySelectorAll(".dlg #dlg-create, .dlg [data-act=create]").forEach((b) => { b.disabled = !D.name.trim() || !!prob; if (D.type === "new" && b.id === "dlg-create") b.textContent = `Create ${nm}`; });
        document.querySelectorAll(".dlg .nm").forEach((n) => { n.textContent = nm; });
        const auto = document.getElementById("dlg-auto");
        if (auto) auto.textContent = autoNote(D);
        return;
      }
      case "dlg-value": D.value = el.value; return;
      case "z-copyname": D.copyName = el.value; return;
      case "z-see": D.os.see = Number(el.value); document.getElementById("zcv-in")?.style.setProperty("--see", D.os.see / 100); return;
      case "event": S.events[el.dataset.arg] = el.value; return;
      case "focus-skip": S.focus.skip = el.value; return;
      case "focus-custom": S.focus.custom = el.value; renderMap(); return;
      case "gap-inner": case "gap-outer": {
        const key = name === "gap-inner" ? "inner" : "outer";
        const d = el.dataset.arg;
        if (d && ownGaps(d)) S.space.own[d][key] = Number(el.value); else S.space[key] = Number(el.value);
        if (out) out.textContent = `${el.value}${unit}`;
        renderMap();
        return;
      }
      case "look-range": S.look[el.dataset.key] = Number(el.value); if (out) out.textContent = `${el.value}${unit}`; return;
      case "focus-range": S.focus[el.dataset.key] = Number(el.value); if (out) out.textContent = `${el.value}${unit}`; return;
      case "anim-duration": S.space.duration = Number(el.value); if (out) out.textContent = `${el.value}${unit}`; return;
      default:
    }
  }

  // ---------- events ----------
  document.addEventListener("click", (event) => {
    const t = event.target;
    if (!(t instanceof Element)) return;
    // A click outside the zone pickers closes them.
    if (S.dialog?.pick && !t.closest(".zpop, [data-act=z-pick]")) { S.dialog.pick = null; if (!t.closest("[data-act],[data-sel]")) { renderDialog(); return; } }
    if (S.menu && !t.closest(".pop") && !t.closest('[data-act="menu"]')) { S.menu = null; if (!t.closest("[data-act],[data-sel]")) { render(); return; } }
    const a = t.closest("[data-act]");
    if (a && !a.disabled && !(a.matches("select, input"))) {
      if (a.dataset.act === "scrim" && t !== a) return;
      event.preventDefault();
      act(a.dataset.act, a.dataset.arg ?? "", a, event);
      return;
    }
    const s = t.closest("[data-sel]");
    if (s) { event.preventDefault(); select_(s.dataset.sel); }
  });
  document.addEventListener("change", (event) => {
    const el = event.target;
    if (el.matches("select[data-act], input[type=color][data-act], input[type=number][data-act]")) act(el.dataset.act, el.dataset.arg ?? "", el, event);
    else if (el.matches("input[type=range][data-act]")) render();
  });
  document.addEventListener("input", (event) => {
    const el = event.target;
    if (el.matches("input[data-act]")) input(el.dataset.act, el);
  });
  document.addEventListener("keydown", (event) => {
    const t = event.target;
    if (S.rec && /^[0-9]$/.test(event.key)) {
      const w = wsById(S.rec);
      const other = S.ws.find((x) => x.key === event.key && x !== w);
      if (other) toast(`⌥ ${event.key} already switches to ${other.name}.`);
      else w.key = event.key;
      S.rec = null; render(); event.preventDefault(); return;
    }
    if (S.dialog?.type === "zones" && zKey(event)) return;
    if (event.key === "Escape") {
      if (S.rec) S.rec = null;
      else if (S.menu) S.menu = null;
      else if (S.dialog) S.dialog = null;
      else if (S.sel !== "desktop" && S.sel !== "guide") S.sel = S.ws.length ? "desktop" : "guide";
      else return;
      render(); return;
    }
    if (event.key === "Enter" && S.dialog && t.matches?.(".dlg input[type=text]")) {
      document.querySelector(".dlg #dlg-create:not(:disabled)")?.click(); return;
    }
    if ((event.key === "Enter" || event.key === " ") && t.matches?.("[role=option],[role=button][data-sel]")) { event.preventDefault(); select_(t.dataset.sel); return; }
    if (t.matches?.("[role=option][data-row]") && event.altKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      const i = S.ws.findIndex((w) => w.id === t.dataset.row), j = i + (event.key === "ArrowUp" ? -1 : 1);
      if (j < 0 || j >= S.ws.length) return;
      event.preventDefault(); act("move", `${t.dataset.row}:${event.key === "ArrowUp" ? -1 : 1}`, t, event); return;
    }
    if (t.matches?.("[role=option][data-row]") && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      event.preventDefault();
      const rows = [...document.querySelectorAll("[role=option][data-row]")];
      rows[rows.indexOf(t) + (event.key === "ArrowUp" ? -1 : 1)]?.focus();
      return;
    }
    if (t.id === "rz" && (event.key === "ArrowLeft" || event.key === "ArrowRight")) {
      event.preventDefault();
      setWidth(rightWidth + (event.key === "ArrowLeft" ? 16 : -16));
    }
  });

  // Keys in the zones dialog. Returns true when it handled the key.
  function zKey(event) {
    const D = S.dialog;
    const t = event.target;
    const typing = t.matches?.("input, select, textarea");
    const k = event.key;
    if ((event.metaKey || event.ctrlKey) && k.toLowerCase() === "z" && !typing) { event.preventDefault(); zAct(event.shiftKey ? "z-redo" : "z-undo", "", t, event); return true; }
    if (D.pick) {
      if (k === "Escape") { const which = D.pick; D.pick = null; renderDialog(); document.querySelector(`.ztok[data-arg="${which}"]`)?.focus(); return true; }
      if (["ArrowDown", "ArrowUp", "ArrowLeft", "ArrowRight"].includes(k)) {
        const opts = [...document.querySelectorAll(".zpop [role=option]")];
        const i = opts.indexOf(t);
        event.preventDefault();
        (opts[i < 0 ? opts.findIndex((o) => o.classList.contains("on")) : Math.max(0, Math.min(opts.length - 1, i + (k === "ArrowDown" || k === "ArrowRight" ? 1 : -1)))] ?? opts[0])?.focus();
        return true;
      }
    }
    if (k === "Escape" && D.sel.length) { D.sel = []; renderDialog(); return true; }
    if (k === "Escape" && D.os) { zAct("z-os-cancel", "", t, event); return true; }
    // Enter commits a typed size; leaving the field fires the change.
    if (k === "Enter" && t.dataset?.act === "z-size") { event.preventDefault(); t.blur(); return true; }
    if (typing) return false;
    const zs = zView(D);
    const arrow = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(k);
    if ((k === "Enter" || k === " ") && t.matches?.(".zz[data-act], .zlrow[data-act]")) { event.preventDefault(); zAct(t.dataset.act, t.dataset.arg, t, event); return true; }
    if (t.matches?.(".zdiv") && arrow) {
      const div = dividers(zs).find((x) => x.key === t.dataset.div);
      const along = div?.dir === "v" ? ["ArrowLeft", "ArrowRight"] : ["ArrowUp", "ArrowDown"];
      if (!div || !along.includes(k)) return false;
      event.preventDefault();
      const sign = k === along[0] ? -1 : 1;
      const pts = SNAPS.map(([f]) => f);
      const span = div.dir === "v" ? zGeom(D).u.w : zGeom(D).u.h;
      // ← → move a line 1 point, with ⇧ 10 points, with ⌥ to the next snap.
      const to = event.altKey ? (sign > 0 ? pts.find((f) => f > div.c + EPS) : [...pts].reverse().find((f) => f < div.c - EPS)) ?? div.c : div.c + (sign * (event.shiftKey ? 10 : 1)) / span;
      D.msg = "";
      zEdit(D, (v) => moveDivider(v, div, to));
      renderDialog();
      return true;
    }
    if ((D.preview === "edit" || D.os) && t.matches?.(".zz[data-zone]")) {
      const id = t.dataset.zone;
      const lk = k.toLowerCase();
      if (lk === "v" || k === "|") { event.preventDefault(); zAct("z-split", `${id}:v`, t, event); return true; }
      if (lk === "h" || k === "-") { event.preventDefault(); zAct("z-split", `${id}:h`, t, event); return true; }
      if (lk === "m" && D.sel.length > 1) { event.preventDefault(); zAct("z-merge", "", t, event); return true; }
      if (k === "Backspace" || k === "Delete") { event.preventDefault(); zAct("z-remove", id, t, event); return true; }
      if (arrow) {
        const o = zoneToward(zs, id, k);
        event.preventDefault();
        if (o) { if (event.shiftKey && !D.sel.includes(o.id)) { D.sel = [...new Set([...D.sel, id, o.id])]; renderDialog(); } document.querySelector(`.zz[data-zone="${o.id}"]`)?.focus(); }
        return true;
      }
    }
    if ((D.preview === "picker" || D.preview === "drag") && D.sim) {
      if (/^[1-9]$/.test(k) && zs[Number(k) - 1]) { event.preventDefault(); zAct("z-place", zs[Number(k) - 1].id, t, event); return true; }
      const f = D.sim.wins[D.sim.focus];
      if (D.preview === "picker" && arrow && f?.z && !t.matches?.("[role=radio], .seg button")) {
        event.preventDefault();
        const o = zoneToward(zs, f.z, k);
        if (o) zAct("z-place", o.id, t, event); else { D.msg = "No zone that way"; renderDialog(); }
        return true;
      }
    }
    return false;
  }

  // Drag a line between zones.
  document.addEventListener("pointerdown", (event) => {
    const el = event.target.closest?.(".zdiv");
    if (!el || S.dialog?.type !== "zones") return;
    const D = S.dialog;
    const div = dividers(zView(D)).find((x) => x.key === el.dataset.div);
    if (!div) return;
    event.preventDefault();
    const box = document.getElementById("zcv-in");
    const r = box.getBoundingClientRect();
    const [x0, y0, w, h] = ["x0", "y0", "w", "h"].map((k) => Number(box.dataset[k]));
    let first = true;
    D.dragKey = div.key;
    const move = (e) => {
      const f = div.dir === "v" ? (e.clientX - r.left - x0) / w : (e.clientY - r.top - y0) / h;
      zEdit(D, (v) => moveDivider(v, div, snapLine(D, div.dir, f, e.altKey)), first);
      first = false;
      renderDialog();
    };
    const up = () => { D.dragKey = null; document.removeEventListener("pointermove", move); document.removeEventListener("pointerup", up); renderDialog(); document.querySelector(`.zdiv[data-div="${CSS.escape(div.key)}"]`)?.focus({ preventScroll: true }); };
    document.addEventListener("pointermove", move);
    document.addEventListener("pointerup", up);
  });
  // The right pane's handle.
  function setWidth(w) {
    rightWidth = Math.round(Math.min(560, Math.max(300, w)));
    const body = document.querySelector(".fbody");
    body?.style.setProperty("--rw", `${rightWidth}px`);
    document.getElementById("rz")?.setAttribute("aria-valuenow", rightWidth);
    store.set("rw", rightWidth);
  }
  document.addEventListener("pointerdown", (event) => {
    const rz = event.target.closest?.("#rz");
    if (!rz) return;
    event.preventDefault();
    rz.setPointerCapture(event.pointerId);
    rz.classList.add("active");
    const startX = event.clientX, start = rightWidth;
    const move = (e) => setWidth(start - (e.clientX - startX));
    const up = () => { rz.classList.remove("active"); rz.removeEventListener("pointermove", move); rz.removeEventListener("pointerup", up); };
    rz.addEventListener("pointermove", move);
    rz.addEventListener("pointerup", up);
  });
  document.addEventListener("dblclick", (event) => { if (event.target.closest?.("#rz")) setWidth(352); });

  // Drag a Workspace to another display, or to another place in the list.
  let dragging = null;
  document.addEventListener("dragstart", (event) => {
    const el = event.target.closest?.("[data-drag]");
    if (!el) return;
    dragging = el.dataset.drag;
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", dragging);
    el.classList.add("drag");
  });
  document.addEventListener("dragover", (event) => {
    if (!dragging) return;
    const shelf = event.target.closest?.("[data-shelf]");
    const row = event.target.closest?.("[data-row]");
    document.querySelectorAll(".shelf.drop, .drop-before").forEach((x) => x.classList.remove("drop", "drop-before"));
    if (shelf) { event.preventDefault(); shelf.classList.add("drop"); }
    else if (row && row.dataset.row !== dragging) { event.preventDefault(); row.classList.add("drop-before"); }
  });
  document.addEventListener("drop", (event) => {
    if (!dragging) return;
    const shelf = event.target.closest?.("[data-shelf]");
    const row = event.target.closest?.("[data-row]");
    event.preventDefault();
    const id = dragging; dragging = null;
    if (shelf) { moveWs(id, shelf.dataset.shelf); return; }
    if (row && row.dataset.row !== id) {
      const w = wsById(id);
      S.ws.splice(S.ws.indexOf(w), 1);
      S.ws.splice(S.ws.indexOf(wsById(row.dataset.row)), 0, w);
      if (S.matchDigits) S.ws.forEach((x, k) => { if (x.key && k < 10) x.key = DIGITS[k]; });
      toast(`Moved ${w.name} to position ${order(w)}.`);
      render();
    }
  });
  document.addEventListener("dragend", () => { dragging = null; document.querySelectorAll(".drag, .shelf.drop, .drop-before").forEach((x) => x.classList.remove("drag", "drop", "drop-before")); });

  // Name each part of the map on hover, as the Leader Cuts keyboard does.
  document.addEventListener("pointerover", (event) => {
    const tip = document.getElementById("tip");
    if (!tip) return;
    const el = event.target.closest?.("#stage [data-label]");
    if (!el) { tip.hidden = true; return; }
    const stage = document.getElementById("stage").getBoundingClientRect();
    const r = el.getBoundingClientRect();
    tip.textContent = el.dataset.label;
    tip.style.left = `${r.left - stage.left + r.width / 2}px`;
    tip.style.top = `${Math.max(r.top - stage.top, 26)}px`;
    tip.hidden = false;
  });

  const q = new URLSearchParams(location.search);
  if (q.get("sel")) S.sel = q.get("sel");
  if (q.get("narrow")) S.narrow = true;
  if (q.get("platform")) S.platform = q.get("platform");
  render();
  if (q.get("zones")) {
    openZones(q.get("zones"));
    const D = S.dialog;
    if (q.get("zscope")) D.scope = q.get("zscope");
    if (q.get("zpreview")) { zAct("z-try", "", document.body, null); zAct("z-preview", q.get("zpreview"), document.body, null); }
    if (q.get("zsel")) { D.sel = q.get("zsel").split(","); }
    if (q.get("zsplit")) zAct("z-split", q.get("zsplit"), document.body, null);
    if (q.get("onscreen")) zAct("z-onscreen", "", document.body, null);
    if (q.get("zsel") && D.os) D.sel = q.get("zsel").split(",");
    render();
  }
  if (q.get("dialog") === "new") openNew(q.get("arg") || "");
  else if (q.get("dialog")) act("dialog", q.get("dialog"), document.body, new Event("x"));
  if (q.get("step") && S.dialog) { S.dialog.step = Number(q.get("step")); if (q.get("name")) S.dialog.name = q.get("name"); render(); }
})();
