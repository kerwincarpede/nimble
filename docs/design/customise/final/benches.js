// Benches, final design. Local fixtures only: nothing here opens an app, runs a
// command, reads your computer or reaches the network. A reload resets it.
(() => {
  "use strict";

  /* ---------- helpers ---------- */
  const $ = (s, el = document) => el.querySelector(s);
  const $$ = (s, el = document) => [...el.querySelectorAll(s)];
  const esc = (v) => String(v ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  // Inline paths also work when the prototype is opened directly from disk.
  const paths = { play:'M8 5l11 7-11 7z', plus:'M12 5v14M5 12h14', x:'M6 6l12 12M18 6L6 18', down:'m6 9 6 6 6-6', chev:'m9 6 6 6-6 6', chevback:'m15 6-6 6 6 6', more:'M4 12h1m6 0h1m6 0h1', check:'m4 12 5 5L20 6', warn:'m12 3 10 17H2zM12 9v5m0 2v1', info:'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zm0-10v6m0-10v1', display:'M3 4h18v13H3zM12 17v3m-5 0h10', laptop:'M5 5h14v12H5zM2 20h20', unplug:'m3 3 18 18M7 4h14v12M3 8v9h13m-4 0v3m-5 0h10', grip:'M9 6h.5M14 6h.5M9 12h.5M14 12h.5M9 18h.5M14 18h.5', record:'M8 3H3v5m13-5h5v5M3 16v5h5m13-5v5h-5M8 8h8v8H8z', copy:'M8 8h12v13H8zM16 4H4v12', trash:'M4 7h16M8 7V4h8v3m-10 0 1 14h10l1-14', tiles:'M3 4h8v16H3zM14 4h7v7h-7zm0 10h7v6h-7z', pencil:'m4 16 12-12 4 4L8 20H4z', follow:'M4 12h15m-6-6 6 6-6 6', arrow:'M6 18 18 6M8 6h10v10', app:'M3 5h18v14H3zM3 9h18', folder:'M3 6h6l3 3h9v11H3z', url:'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zm-8-9h16M12 3c-5 6-5 12 0 18 5-6 5-12 0-18z', cmd:'m4 7 5 5-5 5m8 0h8', code:'m8 6-6 6 6 6m8-12 6 6-6 6', key:'M3 7h18v10H3zm5 6h8', sparkle:'m12 2 2 7 7 3-7 2-2 8-3-8-7-2 7-3z', search:'M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zm5-2 4 4' };
  const ic = (n, cls = '') => `<svg class="ic bx-icon ${cls}" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="${paths[n] || paths.app}"/></svg>`;
  const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
  const nth = (n) => `${n}${n % 100 >= 11 && n % 100 <= 13 ? "th" : ["th", "st", "nd", "rd"][n % 10] || "th"}`;
  const list = (words) => words.length < 2 ? words.join("") : `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`;
  let uid = 0;
  const id = (p) => `${p}${++uid}`;

  /* ---------- fixtures ---------- */
  const DISPLAYS = [
    { id: "studio", name: "Studio Display", short: "Studio", icon: "display", size: "2560 × 1440", ratio: "16 / 9", weight: 1.5, s: 1, ar: 16 / 9 },
    { id: "builtin", name: "Built-in", short: "Built-in", icon: "laptop", size: "1512 × 982", ratio: "1512 / 982", weight: 1, s: 982 / 1440, ar: 1512 / 982 },
  ];
  const WORKSPACES = [
    { name: "Code", colour: 1 }, { name: "Web", colour: 2 }, { name: "Chat", colour: 3 }, { name: "Design", colour: 6 },
    { name: "Docs", colour: 4 }, { name: "Mail", colour: 5 }, { name: "Notes", colour: 3 },
  ];
  const APPS = {
    Zed: { bundle: "dev.zed.Zed", tint: 1 },
    Ghostty: { bundle: "com.mitchellh.ghostty", tint: 6 },
    Safari: { bundle: "com.apple.Safari", tint: 1 },
    Slack: { bundle: "com.tinyspeck.slackmacgap", tint: 5 },
    Notes: { bundle: "com.apple.Notes", tint: 4 },
    Figma: { bundle: "com.figma.Desktop", tint: 5 },
    Mail: { bundle: "com.apple.mail", tint: 1 },
    Calendar: { bundle: "com.apple.iCal", tint: 5 },
    Music: { bundle: "com.apple.Music", tint: 5 },
    "iA Writer": { bundle: "pro.writer.mac", tint: 3, installed: false },
    "Windows Terminal": { bundle: "", tint: 2, installed: false, elsewhere: "Windows" },
  };
  // Extra local targets for the crowded display fixture.
  ['Books','Calculator','Chess','Contacts','Dictionary','FaceTime','Freeform','Home','Maps','Messages','Photos','Preview','Reminders','Shortcuts','Stickies','TextEdit','TV','Voice Memos','Weather'].forEach((name,n) => { APPS[name] = { bundle: `sample.${name.replaceAll(' ', '')}`, tint: n % 6 + 1 }; });
  const PRESETS = {
    full: { name: "Full screen", short: "Full", r: [0, 0, 1, 1] },
    left: { name: "Left half", short: "Left ½", r: [0, 0, 0.5, 1] },
    right: { name: "Right half", short: "Right ½", r: [0.5, 0, 0.5, 1] },
    left23: { name: "Left two-thirds", short: "Left ⅔", r: [0, 0, 2 / 3, 1] },
    right3: { name: "Right third", short: "Right ⅓", r: [2 / 3, 0, 1 / 3, 1] },
    top: { name: "Top half", short: "Top ½", r: [0, 0, 1, 0.5] },
    left3: { name: "Left third", short: "Left ⅓", r: [0, 0, 1 / 3, 1] },
    right23: { name: "Right two-thirds", short: "Right ⅔", r: [1 / 3, 0, 2 / 3, 1] },
    bottom: { name: "Bottom half", short: "Bottom ½", r: [0, 0.5, 1, 0.5] },
  };
  const KINDS = {
    app: { name: "App", icon: "app", add: "An app", hint: "Opens it, then puts its window in place." },
    folder: { name: "Folder", icon: "folder", add: "A folder", hint: "Opens it in Finder or the app you choose for folders." },
    url: { name: "Website", icon: "url", add: "A website", hint: "Opens it in your default browser." },
    command: { name: "Command", icon: "cmd", add: "A command", hint: "Runs it in your login shell." },
  };
  const OPEN_NOW = [
    { app: "Notes", display: "studio", preset: "left23" },
    { app: "Mail", display: "studio", preset: "right3" },
    { app: "Safari", display: "builtin", preset: "left" },
    { app: "Slack", display: "builtin", preset: "right" },
  ];
  const GLYPHS = ["ring", "bars", "diamond", "square", "tri", "cross"];
  const GLYPH_SVG = {
    ring: '<circle cx="10" cy="10" r="5.5"/>', square: '<rect x="5" y="5" width="10" height="10" rx="1.5"/>',
    tri: '<path d="M10 4.5l6 10.5H4z"/>', diamond: '<path d="M10 3.5l6.5 6.5-6.5 6.5-6.5-6.5z"/>',
    bars: '<path d="M5 6.5h10M5 10h10M5 13.5h6"/>', cross: '<path d="M10 4v12M4 10h12"/>',
  };

  const FAIL = "exited with code 1: no such folder ~/Projects/nimbel";
  const app = (label, place = null, extra = {}) => ({ id: id("i"), kind: "app", label, app: label, place, rerun: false, ...extra });
  const at = (display, preset, desk = null) => ({ display, preset, desk });
  function fixtures() {
    return [
      {
        id: id("b"), name: "Coding", colour: 1, glyph: "ring", landing: "Code",
        keys: [{ keys: ["B", "C"], mode: "launch" }],
        activity: [{ when: "Yesterday, 17:40", tone: "ok", text: "Launched · 5 of 5 ready" }, { when: "Mon, 09:02", tone: "ok", text: "Switched · 2 opened" }],
        items: [
          app("Zed", at("studio", "left23", "Code")),
          app("Ghostty", at("studio", "right3")),
          app("Safari", at("builtin", "full")),
          { id: id("i"), kind: "folder", label: "nimble", path: "~/Projects/nimble", rerun: false },
          { id: id("i"), kind: "url", label: "Issues", url: "https://github.com/kerwincarpede/nimble/issues", rerun: true },
        ],
      },
      {
        id: id("b"), name: "Writing", colour: 4, glyph: "bars", landing: "Docs",
        keys: [{ keys: ["B", "W"], mode: "switch" }],
        activity: [],
        items: [
          app("iA Writer", at("studio", "left")),
          app("Notes", at("studio", "right")),
          { id: id("i"), kind: "folder", label: "Drafts", path: "~/Writing/Drafts", rerun: false },
          { id: id("i"), kind: "url", label: "Style guide", url: "https://docs.example.com/style", rerun: false },
        ],
      },
      {
        id: id("b"), name: "Review", colour: 6, glyph: "diamond", landing: null,
        keys: [],
        activity: [{ when: "Mon, 16:20", tone: "bad", text: "Launched · 3 of 5 ready · 1 problem" }],
        items: [
          { id: id("i"), kind: "command", label: "Fetch branches", command: "git fetch --prune", cwd: "~/Projects/nimble", rerun: true },
          { id: id("i"), kind: "command", label: "Dev server", command: "npm run tauri dev", cwd: "~/Projects/nimbel", rerun: true, fails: FAIL, lastFailed: true },
          app("Ghostty"),
          { id: id("i"), kind: "url", label: "Pull requests", url: "https://github.com/kerwincarpede/nimble/pulls", rerun: false },
          app("Windows Terminal"),
        ],
      },
    ];
  }

  /* ---------- state ---------- */
  const params = new URLSearchParams(location.search);
  let S;
  function reset(scenario) {
    const benches = scenario === "first" ? [] : fixtures();
    if (scenario === 'large') {
      const names = Object.keys(APPS).filter(name => APPS[name].installed !== false);
      benches.unshift({ id: id('b'), name: 'Project studio', colour: 2, glyph: 'square', landing: 'Design', keys: [], activity: [], items: [
        ...names.map((name,n) => app(name, n % 5 === 4 ? null : at(n % 2 ? 'builtin' : 'studio', ['left','right','full'][n % 3]))),
        ...benches[2].items.filter(i => i.kind !== 'app').map(i => ({ ...i, id: id('i') })),
        ...benches[0].items.filter(i => i.kind !== 'app').map(i => ({ ...i, id: id('i') }))] });
    }
    S = {
      scenario,
      benches,
      current: benches[0]?.id ?? null,
      selected: null,
      renaming: false,
      active: null,
      runningApps: new Set(["Safari", "Slack", "Notes", "Mail"]),
      dismissed: new Set(),
      menu: false,
    };
  }
  reset(["ready", "unplugged", "first", "large"].includes(params.get("scenario")) ? params.get("scenario") : "ready");
  const ui = { theme: params.get("theme") === "dark" ? "dark" : "light", width: "wide" };

  const bench = () => S.benches.find((b) => b.id === S.current) ?? null;
  const item = () => bench()?.items.find((i) => i.id === S.selected) ?? null;
  const connected = (displayId) => !(S.scenario === "unplugged" && displayId === "studio");
  const displayOf = (displayId) => DISPLAYS.find((d) => d.id === displayId);
  const fallback = () => DISPLAYS.find((d) => connected(d.id));

  function health(i) {
    if (i.kind !== "app") return { kind: "ok" };
    const a = APPS[i.app];
    if (a?.elsewhere) return { kind: "off", chip: "Not set up here", text: `Set up on ${a.elsewhere} only. Nimble skips it on this Mac.` };
    if (a?.installed === false) return { kind: "missing", chip: "Not installed", text: `${i.app} isn't installed on this Mac. Nimble skips it when you run this Bench.` };
    return { kind: "ok" };
  }
  const problems = (b) => b.items.filter((i) => health(i).kind === "missing" || i.lastFailed).length;
  const placed = (b) => b.items.filter((i) => i.kind === "app" && i.place);
  const overlaps = (p, q) => p[0] < q[0] + q[2] - 1e-6 && q[0] < p[0] + p[2] - 1e-6 && p[1] < q[1] + q[3] - 1e-6 && q[1] < p[1] + p[3] - 1e-6;
  const targetText = (i) => ({ app: APPS[i.app]?.bundle || `Not set up on macOS`, folder: i.path, url: (i.url || "").replace(/^https?:\/\//, ""), command: i.command }[i.kind]);
  const benchMeta = (b) => [plural(b.items.length, "thing"), b.landing ? `lands in ${b.landing}` : null].filter(Boolean).join(" · ");
  const modeVerb = { launch: "launches", switch: "switches to", rearrange: "rearranges" };

  /* ---------- small pieces ---------- */
  const plate = (b, cls = "") => `<span class="bx-plate${cls ? ` ${cls}` : ""}" style="--pc:var(--c${b.colour})" aria-hidden="true"><svg viewBox="0 0 20 20">${GLYPH_SVG[b.glyph]}</svg></span>`;
  const wsPlate = (name) => {
    const w = WORKSPACES.find((x) => x.name === name);
    return `<span class="bx-ws" style="--pc:var(--c${w?.colour ?? 1})">${esc(name)}</span>`;
  };
  function tile(i, cls = "") {
    if (i.kind !== "app") return `<span class="bx-tile kind${cls ? ` ${cls}` : ""}" aria-hidden="true">${ic(KINDS[i.kind].icon)}</span>`;
    const t = APPS[i.app]?.tint ?? 1;
    const letters = i.app.split(/\s+/).map((w) => w[0]).join("").slice(0, 2);
    return `<span class="bx-tile${cls ? ` ${cls}` : ""}" style="background:var(--t${t}-bg);color:var(--t${t}-fg)" aria-hidden="true">${esc(letters)}</span>`;
  }
  const btn = (a, label, { cls = "", fk = a, arg = "", off = false, why = "", attrs = "" } = {}) =>
    `<button type="button" class="btn sm ${cls}" data-a="${a}"${arg !== "" ? ` data-arg="${esc(arg)}"` : ""} data-fk="${esc(fk)}"${off ? ` aria-disabled="true"${why ? ` data-why="${esc(why)}"` : ""}` : ""} ${attrs}>${label}</button>`;
  const options = (values, current) => values.map(([v, label]) => `<option value="${esc(v)}"${v === current ? " selected" : ""}>${esc(label)}</option>`).join("");
  const chip = (text, tone = "") => `<span class="bx-chip${tone ? ` ${tone}` : ""}">${tone === "warn" || tone === "bad" ? ic("warn", "sm") : ""}${esc(text)}</span>`;

  function rowStatus(i) {
    const h = health(i);
    if (h.kind === "missing") return chip(h.chip, "warn");
    if (h.kind === "off") return chip(h.chip, "off");
    if (i.lastFailed) return chip("Failed last run", "bad");
    if (i.kind === "app") return "";
    return i.rerun ? chip("Reruns on Switch") : "";
  }
  function rowLine(i) {
    if (i.kind !== "app") return `${esc(KINDS[i.kind].name)} · <span class="mono">${esc(targetText(i))}</span>`;
    if (health(i).kind === "off") return `App · <span class="mono">${esc(targetText(i))}</span>`;
    if (!i.place) return `<span class="bx-place muted">App · no saved position</span>`;
    const where = `${esc(displayOf(i.place.display).name)} · ${esc(PRESETS[i.place.preset].short)}`;
    return i.place.desk ? `<span class="bx-place">In ${wsPlate(i.place.desk)} · ${where}</span>` : `<span class="bx-place">${where}</span>`;
  }

  /* ---------- run simulation ---------- */
  function whereText(i) {
    if (!i.place) return "";
    if (i.place.desk) return ` · in ${i.place.desk}`;
    if (!connected(i.place.display)) return ` · on ${fallback().name}, ${displayOf(i.place.display).name} isn't connected`;
    return ` · ${PRESETS[i.place.preset].name.toLowerCase()}, ${displayOf(i.place.display).name}`;
  }
  function outcome(i, mode) {
    const h = health(i);
    if (mode === "rearrange") {
      if (h.kind !== "ok") return { tone: "skip", text: "Skipped · not installed" };
      if (!S.runningApps.has(i.app)) return { tone: "skip", text: "Skipped · not open" };
      return { tone: "ok", text: `✓ Placed${whereText(i)}` };
    }
    if (h.kind === "off") return { tone: "skip", text: "Skipped · not set up on macOS" };
    if (h.kind === "missing") return { tone: "skip", text: "Skipped · not installed on this Mac" };
    if (i.kind === "app") {
      if (S.runningApps.has(i.app)) return mode === "switch" ? { tone: "ok", text: "✓ Already running · kept in place" } : { tone: "ok", text: `✓ Already running${whereText(i)}` };
      S.runningApps.add(i.app);
      return { tone: "ok", text: `✓ Opened${whereText(i)}` };
    }
    if (mode === "switch" && !i.rerun) return { tone: "skip", text: "Skipped · not rerun on Switch" };
    if (i.kind === "command") {
      i.lastFailed = !!i.fails;
      return i.fails ? { tone: "fail", text: `! Failed · ${i.fails}` } : { tone: "ok", text: "✓ Finished" };
    }
    return { tone: "hand", text: "↗ Handed to the system" };
  }
  function start(b, mode) {
    if (S.active) return;
    const items = mode === "rearrange" ? placed(b) : b.items;
    const run = { bench: b.id, name: b.name, mode, state: "running", at: 0, steps: items.map((i) => ({ item: i.id, label: i.label, tone: "", text: "Waiting" })) };
    b.run = run;
    S.active = run;
    S.dismissed.delete(b.id);
    step(run);
    render();
    announce(`${{ launch: "Launching", switch: "Switching to", rearrange: "Rearranging" }[mode]} ${b.name}.`);
  }
  function step(run) {
    const b = S.benches.find((x) => x.id === run.bench);
    const s = run.steps[run.at];
    if (!s || !b) return;
    s.tone = "opening";
    s.text = run.mode === "rearrange" ? "Placing…" : "Opening…";
    run.timer = setTimeout(() => {
      const i = b.items.find((x) => x.id === s.item);
      Object.assign(s, i ? outcome(i, run.mode) : { tone: "skip", text: "Skipped · removed from the Bench" });
      run.at += 1;
      if (run.at >= run.steps.length) finish(run, "finished");
      else if (run.state === "cancelling") {
        run.steps.slice(run.at).forEach((x) => Object.assign(x, { tone: "skip", text: "Skipped" }));
        finish(run, "cancelled");
      } else step(run);
      refreshProgress(b);
    }, run.mode === "rearrange" ? 380 : 620);
  }
  function refreshProgress(b) {
    const old = $('.bx-run');
    if (bench() === b && old) {
      const fk = old.contains(document.activeElement) && document.activeElement.dataset.fk;
      const log = $('.bx-log', old), onSummary = log?.querySelector('summary') === document.activeElement;
      const scroll = $('.bx-run-list', old).scrollTop;
      b.run.logOpen = !!log?.open;
      old.outerHTML = runPanel(b);
      $('.bx-run-list').scrollTop = scroll;
      if (onSummary) $('.bx-log summary')?.focus({preventScroll:true});
      if (fk) ($(`[data-fk="${CSS.escape(fk)}"]`) || $('[data-a=dismiss]'))?.focus({preventScroll:true});
    }
    // Refresh actions and the library without destroying the selected editor or rename draft.
    const lib = $('#library'); const t = lib.scrollTop, x = $('.bx-recipes',lib).scrollLeft;
    const focus = lib.contains(document.activeElement) && document.activeElement.dataset.fk;
    lib.outerHTML = library(); $('#library').scrollTop=t; $('.bx-recipes').scrollLeft=x;
    if(focus) $(`[data-fk="${CSS.escape(focus)}"]`)?.focus({preventScroll:true});
    $('#toggle-library').textContent = S.active ? `Library · ${b.run.at}/${b.run.steps.length}` : 'Library';
    if (!S.active) {
      const shown=bench(); if (!shown) return;
      if(shown===b) for (const i of b.items) { const end=$(`[data-row="${i.id}"] .bx-row-end`); if(end) end.innerHTML=rowStatus(i); }
      if(shown===b && item() && $('#problem')) $('#problem').innerHTML=problemBlock(item());
      const frag=document.createElement('template'); frag.innerHTML=header(shown);
      const oldActions=$('.bx-run-actions'); if(oldActions){const fk=oldActions.contains(document.activeElement) && document.activeElement.dataset.fk; oldActions.replaceWith(frag.content.querySelector('.bx-run-actions')); if(fk)$(`[data-fk="${CSS.escape(fk)}"]`)?.focus({preventScroll:true});}
      if(shown===b){ $('.bx-nudge')?.remove(); $('.bx-run')?.insertAdjacentHTML('afterend',nudge(b)); if(!item() && $('#pane')){const next=document.createElement('template');next.innerHTML=benchPane(b);const sec=$('.bx-acts',next.content)?.closest('section');const activity=$$('#pane section').find(s=>s.querySelector('h3')?.textContent==='Recent runs');if(sec && activity)activity.replaceWith(sec);} }
    }
  }
  function finish(run, state) {
    run.state = state;
    S.active = null;
    const b = S.benches.find((x) => x.id === run.bench);
    const sum = summary(run);
    if (b) b.activity.unshift({ when: "Just now", tone: sum.bad ? "bad" : "ok", text: sum.log });
    announce(sum.text);
  }
  function summary(run) {
    const n = (tones) => run.steps.filter((s) => tones.includes(s.tone)).length;
    const total = run.steps.length;
    const done = n(["ok", "hand"]);
    const failed = n(["fail"]);
    const notHere = run.steps.filter((s) => /not installed|not set up/.test(s.text)).length;
    const elsewhere = run.steps.filter((s) => /isn't connected/.test(s.text)).length;
    const verb = { launch: "Launched", switch: "Switched", rearrange: "Rearranged" }[run.mode];
    if (run.state === "cancelled") {
      const skipped = total - done - failed;
      return { bad: true, text: `Cancelled · ${done} done, ${skipped} skipped. Anything already open stays open.`, log: `Cancelled · ${done} of ${total} done` };
    }
    if (run.mode === "rearrange") {
      const notOpen = run.steps.filter((s) => /not open/.test(s.text)).length;
      const text = [`${plural(n(["ok"]), "window")} in place`, notOpen ? `${notOpen} not open, so left alone` : null].filter(Boolean).join(" · ");
      return { bad: false, text: elsewhere ? `${text}. ${plural(elsewhere, "window")} went to ${fallback().name} because Studio Display isn't connected.` : text, log: `${verb} · ${plural(n(["ok"]), "window")} placed` };
    }
    const ready = run.mode === "switch" ? done + run.steps.filter((s) => /not rerun/.test(s.text)).length : done;
    const parts = [failed || notHere ? `${run.name} finished · ${ready} of ${total} ready` : `${run.name} is ready · ${ready} of ${total}`];
    if (failed) parts.push(plural(failed, "problem"));
    if (notHere) parts.push(`${notHere} skipped`);
    const text = parts.join(" · ") + (elsewhere ? `. ${plural(elsewhere, "window")} went to ${fallback().name} because Studio Display isn't connected.` : "");
    return { bad: failed > 0 || notHere > 0, text, log: `${verb} · ${[`${ready} of ${total} ready`, failed ? plural(failed, "problem") : null].filter(Boolean).join(" · ")}` };
  }

  /* ---------- library ---------- */
  function library() {
    const attention = S.benches.filter((b) => problems(b));
    return `<aside class="bx-lib" id="library" aria-label="Benches">
      <div class="bx-lib-head"><h1>Benches</h1>${btn("new", `${ic("plus", "sm")}New`, { cls: "ink" })}</div>
      <p class="bx-sub">${S.benches.length ? `${plural(S.benches.length, "Bench", "Benches")} · recipes you run` : "No Benches yet"}</p>
      ${attention.length ? `<button type="button" class="bx-attn" data-a="attention" data-fk="attention">${ic("warn", "sm")}<span>${plural(attention.length, "Bench", "Benches")} ${attention.length === 1 ? "needs" : "need"} attention</span></button>` : ""}
      <ul class="bx-recipes" aria-label="Bench list">${S.benches.map((b) => {
        const run = S.active?.bench === b.id ? S.active : null;
        const keys = b.keys[0];
        const issue = problems(b);
        const label = `${b.name}, ${benchMeta(b)}${keys ? `, keys Hyper ${keys.keys.join(" ")}` : ""}${issue ? ", needs attention" : ""}${run ? ", running" : ""}`;
        return `<li class="bx-recipe${b.id === S.current ? " on" : ""}">
          <button type="button" class="bx-recipe-btn" data-bench="${b.id}" data-fk="bench-${b.id}" aria-current="${b.id === S.current}" aria-label="${esc(label)}">
            ${plate(b)}
            <span class="bx-recipe-txt"><b data-bench-name="${b.id}">${esc(b.name)}</b><small${issue && !run ? ' class="warn"' : ""}>${run ? `${{ launch: "Launching", switch: "Switching", rearrange: "Rearranging" }[run.mode]}… ${run.at} of ${run.steps.length}` : issue ? "Needs attention" : esc(plural(b.items.length, "thing"))}</small></span>
            <span class="bx-recipe-end">${keys ? keys.keys.map((k) => `<kbd class="kc xs">${k}</kbd>`).join("") : ""}</span>
            ${run ? `<span class="bx-rowprog" aria-hidden="true"><i style="width:${(run.at / Math.max(1, run.steps.length)) * 100}%"></i></span>` : ""}
          </button>
          <button type="button" class="bx-go" data-a="quick-launch" data-arg="${b.id}" data-fk="go-${b.id}" aria-label="Launch ${esc(b.name)}"${S.active || !b.items.length ? ` aria-disabled="true" data-why="${S.active ? `Wait for ${esc(S.active.name)} to finish.` : `${esc(b.name)} has nothing to open yet.`}"` : ""}>${ic("play", "sm")}</button>
        </li>`;
      }).join("")}</ul>
      <div class="bx-lib-foot">
        ${btn("editor", `${ic("code", "sm")}Open in editor`, { cls: "ghost" })}
        <p>Benches live in <code>benches.toml</code>. Selecting one never runs it.</p>
      </div>
    </aside>`;
  }

  /* ---------- the selected Bench ---------- */
  function header(b) {
    const run = S.active;
    const busy = run ? `Wait for ${run.name} to finish.` : "";
    const empty = !b.items.length ? `Add something to open first.` : "";
    const canPlace = placed(b).length > 0;
    const name = S.renaming
      ? `<div class="bx-name-edit" role="group" aria-label="Rename Bench">
          <input class="bx-name-in" id="bench-name" data-fk="bench-name" aria-label="Bench name" aria-describedby="name-tip name-err" value="${esc(b.name)}" maxlength="60" autocomplete="off" spellcheck="false">
          <button type="button" class="btn sm icon ink" data-a="rename-save" data-fk="rename-save" aria-label="Save name">${ic("check", "sm")}</button>
          <button type="button" class="btn sm icon ghost" data-a="rename-cancel" data-fk="rename-cancel" aria-label="Keep the old name">${ic("x", "sm")}</button>
        </div>`
      : `<h2 class="bx-name"><button type="button" data-a="rename" data-fk="rename" aria-label="${esc(b.name)}. Rename"><span data-bench-name="${b.id}" title="${esc(b.name)}">${esc(b.name)}</span>${ic("pencil", "sm")}</button></h2>`;
    return `<div class="bx-top"><header class="bx-head">
      ${plate(b, "lg")}
      <div class="bx-head-txt">
        ${name}
        ${S.renaming ? `<p class="bx-meta" id="name-tip">Enter saves. Esc keeps the old name.</p>` : `<p class="bx-meta">${esc(plural(b.items.length, "thing"))}${placed(b).length ? ` · ${plural(placed(b).length, "window")} placed` : ""} · <span class="bx-saved">${ic("check", "sm")}Saved</span></p>`}
        <p class="bx-err" id="name-err" role="alert"></p>
      </div>
    </header>
    <div class="bx-run-actions" role="group" aria-label="Run ${esc(b.name)}">
      ${btn("launch", `${ic("play", "sm")}Launch`, { cls: "ink", off: !!(busy || empty), why: busy || empty, attrs: 'data-hint="Opens everything in order, then puts each window in its saved place."' })}
      ${btn("switch", `${ic("follow", "sm")}Switch`, { off: !!(busy || empty), why: busy || empty, attrs: 'data-hint="Opens only what isn’t running. Open windows stay where they are."' })}
      ${btn("rearrange", `${ic("tiles", "sm")}Rearrange`, { off: !!(busy || !canPlace), why: busy || "Save a window position first.", attrs: 'data-hint="Moves open windows back to their saved places. Opens nothing."' })}
      <span class="bx-more-wrap">
        <button type="button" class="btn sm icon" data-a="more" data-fk="more" aria-haspopup="menu" aria-expanded="${S.menu === "more"}" aria-label="More for ${esc(b.name)}">${ic("more")}</button>
        ${S.menu === "more" ? `<div class="bx-menu" role="menu" aria-label="More for ${esc(b.name)}">
          <button type="button" role="menuitem" data-a="rename" data-fk="m-rename">${ic("pencil", "sm")}Rename</button>
          <button type="button" role="menuitem" data-a="duplicate" data-fk="m-duplicate">${ic("copy", "sm")}Duplicate</button>
          <hr>
          <button type="button" role="menuitem" class="danger" data-a="delete" data-fk="m-delete">${ic("trash", "sm")}Delete…</button>
        </div>` : ""}
      </span>
    </div></div>
    <p class="bx-hint" id="run-hint" aria-live="polite">${b.landing ? `Opens everything in order, then puts each window in its saved place. You finish in ${wsPlate(b.landing)}.` : "Opens everything in order, then puts each window in its saved place."}</p>`;
  }

  function runPanel(b) {
    const run = b.run;
    if (!run || S.dismissed.has(b.id)) return "";
    const live = run.state === "running" || run.state === "cancelling";
    const title = { launch: "Launching", switch: "Switching to", rearrange: "Rearranging" }[run.mode];
    let foot;
    if (live) {
      foot = `<p class="bx-run-sum" role="status"><span class="bx-spin" aria-hidden="true"></span>${run.state === "cancelling" ? "Finishing this step, then stopping…" : `${title} ${esc(run.name)}… ${run.at} of ${run.steps.length}${run.steps.length > 8 ? ` · ${esc(run.steps[run.at]?.label || '')}` : ''}`}</p>
        ${btn("cancel", run.state === "cancelling" ? "Stopping…" : "Stop", { off: run.state === "cancelling", why: "Nimble finishes the step it's on first." })}`;
    } else {
      const sum = summary(run);
      const failed = run.steps.find((s) => s.tone === "fail");
      const failedItem = failed && b.items.find((i) => i.id === failed.item);
      const recover = failedItem
        ? `<p class="bx-recover">${ic("info", "sm")}<span>Fix <b>${esc(failedItem.label)}</b>, then ${failedItem.rerun ? "<b>Switch</b> to run only what's missing or set to rerun." : "<b>Launch</b> again. Apps already open aren't opened twice."}</span></p>`
        : "";
      foot = `<p class="bx-run-sum${sum.bad ? " bad" : ""}" role="status">${ic(sum.bad ? "warn" : "check", "sm")}<span>${esc(sum.text)}</span></p>
        <span class="bx-run-btns">${failedItem ? btn("select-item", `Show ${esc(failedItem.label)}`, { arg: failedItem.id, fk: "show-failed" }) : ""}${btn("dismiss", "Done", { cls: failedItem ? "" : "ink" })}</span>${recover}`;
    }
    return `<section class="bx-run${live ? " running" : ""}" aria-label="${esc(title)} ${esc(run.name)}">
      <div class="bx-rail" aria-hidden="true">${run.steps.map((s) => `<i class="${s.tone}"></i>`).join("")}</div>
      ${run.steps.length > 8 ? `<details class="bx-log" ${run.logOpen ? 'open' : ''}><summary>Step results (${run.steps.length})</summary>` : ''}<ol class="bx-run-list">${run.steps.map((s) => `<li class="${s.tone}"><span class="bx-st" aria-hidden="true"></span><span class="bx-run-name">${esc(s.label)}</span><span class="bx-run-st">${esc(s.text)}</span></li>`).join("")}</ol>
      ${run.steps.length > 8 ? '</details>' : ''}<div class="bx-run-foot">${foot}</div>
    </section>`;
  }

  function nudge(b) {
    const run = b.run;
    if (!run || run.state !== "finished" || run.mode === "rearrange" || S.dismissed.has(`n-${b.id}`)) return "";
    const extra = [...S.runningApps].find((a) => APPS[a] && !b.items.some((i) => i.kind === "app" && i.app === a) && !S.dismissed.has(`n-${b.id}-${a}`));
    if (!extra) return "";
    return `<div class="bx-nudge">${ic("sparkle", "sm")}<span><b>${esc(extra)}</b> is open but isn't in this Bench.</span>
      ${btn("nudge-add", `${ic("plus", "sm")}Add it`, { arg: extra })}
      <button type="button" class="btn sm icon ghost" data-a="nudge-dismiss" data-arg="${esc(extra)}" data-fk="nudge-x" aria-label="Don't suggest ${esc(extra)}">${ic("x", "sm")}</button></div>`;
  }

  function opens(b) {
    const query = (b.query || '').trim().toLowerCase();
    const matches = b.items.filter(i => [i.label, KINDS[i.kind].name, targetText(i), i.place ? `${displayOf(i.place.display).name} ${PRESETS[i.place.preset].name} ${PRESETS[i.place.preset].short} ${i.place.desk || ''}` : 'no saved position'].some(v => String(v).toLowerCase().includes(query)));
    const rows = matches.map(i => { const n = b.items.indexOf(i); return `<li class="bx-row${i.id === S.selected ? " on" : ""}" data-row="${i.id}">
        <button type="button" class="bx-grip" ${query ? 'disabled title="Clear the search to reorder"' : ''} tabindex="-1" data-grip="${i.id}" data-fk="grip-${i.id}" aria-label="Move ${esc(i.label)}, ${nth(n + 1)} of ${b.items.length}. Use the up and down arrow keys.">${ic("grip", "sm")}</button>
        <button type="button" class="bx-row-btn" tabindex="${i === (matches.find(x=>x.id === S.selected) || matches[0]) ? 0 : -1}" data-item="${i.id}" data-fk="row-${i.id}" aria-pressed="${i.id === S.selected}">
          <span class="bx-ord" aria-hidden="true">${n + 1}</span>
          ${tile(i)}
          <span class="bx-row-txt"><b data-label="${i.id}">${esc(i.label)}</b><small data-target="${i.id}">${rowLine(i)}</small></span>
          <span class="bx-row-end">${rowStatus(i)}</span>
          ${ic("chev", "sm")}
        </button>
      </li>`; }).join("");
    return `<section class="bx-sec opens" aria-labelledby="opens-h">
      <div class="bx-sec-head">
        <div><h3 id="opens-h">What opens <span class="bx-count">${b.items.length}</span></h3>
        <p>${b.items.length > 1 ? "Top to bottom. Drag a handle or press <kbd class=\"kc xs\">⌥</kbd> <kbd class=\"kc xs\">↑</kbd> <kbd class=\"kc xs\">↓</kbd> to reorder." : "Apps, folders, websites and commands, opened in order."}</p></div>
        <span class="bx-sec-acts">${b.items.length >= 9 || b.query ? `<span class="bx-filter"><label for="recipe-search" class="visually-hidden">Find an item</label>${ic('search', 'sm')}<input type="search" data-fk="recipe-search" id="recipe-search" placeholder="Find an item" value="${esc(b.query || '')}" aria-describedby="recipe-count"><span id="recipe-count" role="status" class="${query ? '' : 'visually-hidden'}">${matches.length} of ${b.items.length}</span></span>` : ''}${addMenu("add")}</span>
      </div>
      ${query ? `<p class="bx-filter-note">${matches.length ? 'Numbers are positions in the full recipe.' : 'No matching items.'} ${btn('clear-search','Clear search')}</p>` : ''}
      ${b.items.length ? `<ol class="bx-list" id="item-list">${rows}</ol>` : `<div class="bx-blank">
        <p><b>Nothing to open yet.</b> Choose the first thing this Bench opens.</p>
        <div class="bx-kinds">${Object.entries(KINDS).map(([k, v]) => `<button type="button" class="bx-kind" data-a="add-kind" data-arg="${k}" data-fk="blank-${k}">${ic(v.icon)}<b>${v.add}</b><small>${v.hint}</small></button>`).join("")}</div>
      </div>`}
    </section>`;
  }

  function addMenu(where) {
    const open = S.menu === where;
    return `<span class="bx-more-wrap">
      <button type="button" class="btn sm" data-a="menu-${where}" data-fk="menu-${where}" aria-haspopup="menu" aria-expanded="${open}">${ic("plus", "sm")}Add${ic("down", "sm")}</button>
      ${open ? `<div class="bx-menu end" role="menu" aria-label="Add to the Bench">${Object.entries(KINDS).map(([k, v]) => `<button type="button" role="menuitem" data-a="add-kind" data-arg="${k}" data-fk="m-add-${k}">${ic(v.icon, "sm")}<span><b>${v.add}</b><small>${v.hint}</small></span></button>`).join("")}</div>` : ""}
    </span>`;
  }

  function windows(b) {
    const apps = b.items.filter((i) => i.kind === "app");
    const loose = apps.filter((i) => !i.place);
    const closed = b.mapClosed ?? !placed(b).length;
    const unplugged = S.scenario === "unplugged";
    const scopes = [...new Set(placed(b).map(i => i.place.desk || 'No Workspace'))];
    if (!scopes.includes(b.layer)) b.layer='';
    const screen = (d) => {
      const here = placed(b).filter(i => i.place.display === d.id && (!b.layer || (i.place.desk || 'No Workspace') === b.layer));
      const groups = [];
      for (const i of here) { let g = groups.find(x => x.preset === i.place.preset); if (!g) groups.push(g = { preset: i.place.preset, r: PRESETS[i.place.preset].r, items: [] }); g.items.push(i); }
      // Larger windows sit behind; each window that overlaps one behind it drops by a title bar, so every name stays readable.
      groups.sort((p, q) => q.r[2] * q.r[3] - p.r[2] * p.r[3]);
      // Only a window whose title bar would land on another's drops, and the drop leaves at least a bar and a body.
      const sameRow = (o, g) => Math.abs(o.r[1] - g.r[1]) < 1e-6 && o.r[0] < g.r[0] + g.r[2] - 1e-6 && g.r[0] < o.r[0] + o.r[2] - 1e-6;
      groups.forEach((g, n) => { g.depth = Math.max(-1, ...groups.slice(0, n).filter(o => sameRow(o, g)).map(o => o.depth)) + 1; g.covered = groups.slice(n + 1).some(o => overlaps(o.r, g.r)); });
      const live = connected(d.id);
      const crowded = groups.some((g) => g.depth > 0 || g.items.length > 1);
      return `<figure class="bx-disp${live ? "" : " gone"}" style="--s:${d.s};--ar:${d.ar}">
        <div class="bx-screen" style="aspect-ratio:${d.ratio}">
          ${groups.map((g, n) => {
            const sel = g.items.find(x => x.id === S.selected);
            const i = sel || g.items[0];
            const [x, y, w, h] = g.r;
            const hl = health(i);
            const stack = g.items.length > 1;
            const where = `${PRESETS[g.preset].name} of ${d.name}`;
            const label = stack
              ? `${where}: ${plural(g.items.length, "window")}, ${list(g.items.map(o => o.label))}.${sel ? ` ${sel.label} is selected.` : ""} Choose one`
              : `${i.label}: ${where}${i.place.desk ? `, in Workspace ${i.place.desk}` : ""}${hl.kind !== "ok" ? `. ${hl.chip}` : ""}`;
            return `<button type="button" class="bx-win${sel ? " on" : ""}${hl.kind !== "ok" ? " warn" : ""}${g.depth ? " under" : ""}${g.covered ? " covered" : ""}" ${stack ? `data-a="stack" data-arg="${d.id}:${g.preset}" aria-haspopup="dialog"` : `data-item="${i.id}" aria-pressed="${!!sel}"`} data-fk="win-${i.id}" style="--off:min(${g.depth} * var(--bar), max(0px, ${h * 100}% - 6px - 2 * var(--bar)));z-index:${n + 1};left:calc(${x * 100}% + 3px);top:calc(${y * 100}% + 3px + var(--off));width:calc(${w * 100}% - 6px);height:calc(${h * 100}% - 6px - var(--off))" aria-label="${esc(label)}">
              <span class="bx-win-bar"><span class="bx-win-dots" aria-hidden="true"><i></i><i></i><i></i></span><b>${esc(i.label)}</b>${stack ? `<span class="bx-win-n">+${g.items.length - 1}</span>` : ""}</span>
              <span class="bx-win-body" aria-hidden="true">${tile(i, "sm")}<small>${hl.kind !== "ok" ? `${ic("warn", "sm")}${esc(hl.chip)}` : i.place.desk ? `in ${esc(i.place.desk)}` : esc(PRESETS[g.preset].short)}</small></span>
            </button>`;
          }).join("") || `<span class="bx-screen-empty">No windows saved here</span>`}
        </div>
        <div class="bx-stand ${d.icon}" aria-hidden="true"></div>
        <figcaption title="${esc(d.name)}, ${esc(d.size)}">${ic(live ? d.icon : "unplug", "sm")}<b>${esc(d.name)}</b>${!live ? `<span>Not connected</span>` : crowded ? btn('display-items', `${here.length}<span class="bx-cap-word">&nbsp;${here.length === 1 ? "window" : "windows"}</span>${ic("down", "sm")}`, {cls: 'ghost bx-cap-btn', arg:d.id, fk:`display-${d.id}`, attrs:`aria-label="Choose from all ${here.length} windows on ${d.name}" aria-haspopup="dialog"`}) : `<span>${esc(d.size)}</span>`}</figcaption>
      </figure>`;
    };
    return `<section class="bx-sec map" aria-labelledby="win-h">
      <div class="bx-sec-head">
        <div><h3 id="win-h"><button type="button" class="bx-map-toggle" data-a="toggle-map" data-fk="map-toggle" aria-controls="placement-map" aria-expanded="${!closed}">${ic(closed ? 'chev' : 'down','sm')} Window arrangement</button></h3>
        <p>${placed(b).length ? `${plural(placed(b).length, 'window')} placed` : 'Nothing placed yet'}${unplugged ? " · a display isn't connected" : ""}${loose.length ? ` · ${btn('display-items', `${loose.length} without a place`, { cls: 'bx-link', arg: 'unplaced', fk: 'display-unplaced', attrs: `aria-label="Choose from ${loose.length} apps without a saved place" aria-haspopup="dialog"` })}` : ''}</p></div>
        <span class="bx-sec-acts">${closed ? '' : btn('capture', `${ic('record','sm')}Update from what's open…`, {cls:'ghost', attrs:'title="Save where your open windows are now"'})}${b.items.length && placed(b).length ? btn('jump-items','Opening order ↓', {cls:'ghost'}) : ''}</span>
      </div>
      <div id="placement-map" ${closed ? 'hidden' : ''}>
      ${unplugged && apps.some((i) => i.place?.display === "studio" && !i.place.desk) ? `<p class="bx-note warn">${ic("unplug", "sm")}<span>Studio Display isn't connected, so windows saved there open on Built-in for now. Their saved places are kept for when you plug it back in.</span></p>` : ""}
      ${scopes.length>1 ? `<label class="bx-layer">Show <select id="map-layer" data-fk="map-layer">${options([['','All Workspaces'],...scopes.map(s=>[s,s])],b.layer)}</select></label><small class="bx-help">Workspace windows show their fallback positions.</small>` : ''}
      <div class="bx-map" style="--sum:${DISPLAYS.reduce((t, d) => t + d.s * d.ar, 0).toFixed(3)}">${DISPLAYS.map(screen).join("")}</div>
      ${!apps.length ? `<p class="bx-note">${ic("info", "sm")}<span>No apps yet, so nothing to place. Add an app, or update from what's open to save the windows you have now.</span></p>` : ""}</div>
    </section>`;
  }

  function main(b) {
    return `<main class="bx-main" id="main" aria-label="${esc(b.name)}">
      ${header(b)}
      ${runPanel(b)}
      ${nudge(b)}
      <div class="bx-body${placed(b).length && !(b.mapClosed ?? false) ? " side-by-side" : ""}">${placed(b).length ? windows(b) + opens(b) : opens(b) + windows(b)}</div>
    </main>`;
  }

  /* ---------- details pane ---------- */
  function benchPane(b) {
    return `<aside class="bx-pane" id="pane" aria-label="Bench settings" tabindex="-1">
      <p class="bx-eyebrow">Bench settings</p>
      <section>
        <h3>When it finishes</h3>
        <label class="bx-field"><span>Landing Workspace</span>
          <select id="landing" data-fk="landing">${options([["", "Stay where you are"], ...WORKSPACES.map((w) => [w.name, w.name])], b.landing ?? "")}</select></label>
        <p class="bx-help">After a launch or switch, Nimble shows this Workspace. Each window still goes to its own place.</p>
      </section>
      <section>
        <h3>Keys</h3>
        ${b.keys.length ? `<ul class="bx-keys">${b.keys.map((k) => `<li><span class="bx-chord"><kbd class="kc sm">Hyper</kbd><span>then</span>${k.keys.map((x) => `<kbd class="kc sm">${x}</kbd>`).join("")}</span><span>${modeVerb[k.mode]} it</span></li>`).join("")}</ul>` : `<p class="bx-help">No key reaches this Bench yet.</p>`}
        ${btn("leader-cuts", b.keys.length ? `Show in Leader Cuts${ic("arrow", "sm")}` : `${ic("key", "sm")}Add a key in Leader Cuts`, { fk: "keys-link" })}
      </section>
      <section>
        <h3>Recent runs</h3>
        ${b.activity.length ? `<ul class="bx-acts">${b.activity.slice(0, 4).map((a) => `<li><span class="bx-adot ${a.tone}" aria-hidden="true"></span><b>${esc(a.when)}</b><span>${esc(a.text)}</span></li>`).join("")}</ul>` : `<p class="bx-help">Not run yet. Launches, switches and rearranges show up here.</p>`}
      </section>
      <section class="bx-pane-foot">
        ${btn("duplicate", `${ic("copy", "sm")}Duplicate`)}
        ${btn("delete", `${ic("trash", "sm")}Delete…`, { cls: "danger" })}
      </section>
    </aside>`;
  }

  function problemBlock(i) {
    const h = health(i);
    if (h.kind === "missing") return `<div class="bx-problem warn">${ic("warn", "sm")}<div><p>${esc(h.text)}</p>${btn("pick-app", "Choose another app", { arg: i.id, fk: "fix-app" })}</div></div>`;
    if (h.kind === "off") return `<div class="bx-problem off">${ic("info", "sm")}<div><p>${esc(h.text)}</p></div></div>`;
    if (!i.lastFailed) return "";
    if (!i.fails) return `<div class="bx-problem info">${ic("check", "sm")}<div><p><b>Changed since it failed.</b> ${i.rerun ? "Switch to run it again without reopening the rest." : "Launch the Bench to try it again."}</p></div></div>`;
    return `<div class="bx-problem bad">${ic("warn", "sm")}<div><p><b>Failed last run.</b> It ${esc(i.fails)}.</p><p class="bx-help">Change the command or the folder it runs in. ${i.rerun ? "Then Switch to run it again without reopening the rest." : "Then launch the Bench again."}</p></div></div>`;
  }

  function pickList(b, items, where) {
    const first = items.find((x) => x.id === S.selected) || items[0];
    return `<div class="bx-pick-list">${items.map((x) => btn('choose-window', `${tile(x, 'xs')}<span class="bx-pick-name">${esc(x.label)}</span><small>${where && x.place ? `${esc(PRESETS[x.place.preset].short)} · ` : ''}${nth(b.items.indexOf(x) + 1)} to open${x.place?.desk ? ` · in ${esc(x.place.desk)}` : ''}</small>`, { arg: x.id, fk: `pick-${x.id}`, cls: x.id === S.selected ? 'on' : '', attrs: `${x.id === S.selected ? 'aria-current="true" ' : ''}${x === first ? 'autofocus' : ''}` })).join('')}</div>`;
  }

  function miniMap(b, i) {
    const d = displayOf(i.place.display);
    const box = (r, cls) => `<i class="${cls}" style="left:calc(${r[0] * 100}% + 2px);top:calc(${r[1] * 100}% + 2px);width:calc(${r[2] * 100}% - 4px);height:calc(${r[3] * 100}% - 4px)"></i>`;
    const others = placed(b).filter((o) => o !== i && o.place.display === d.id && (o.place.desk || '') === (i.place.desk || ''));
    return `<figure class="bx-mini" aria-hidden="true"><div class="bx-mini-screen" style="aspect-ratio:${d.ratio}">${others.map((o) => box(PRESETS[o.place.preset].r, "other")).join("")}${box(PRESETS[i.place.preset].r, "me")}</div>
      <figcaption><b>${esc(i.label)}</b> · ${esc(PRESETS[i.place.preset].name)} of ${esc(d.name)}${others.length ? `<br><span>Outlines are the other ${plural(others.length, "window")} saved there${i.place.desk ? ` in ${esc(i.place.desk)}` : ""}.</span>` : ""}</figcaption></figure>`;
  }

  function itemPane(b, i) {
    const n = b.items.indexOf(i);
    const h = health(i);
    const kind = KINDS[i.kind];
    const placeFields = () => {
      if (h.kind === "off") return "";
      const p = i.place;
      return `<section>
        <h3>Window</h3>
        ${p ? miniMap(b, i) : ""}
        <label class="bx-field"><span>Display</span>
          <select id="place-display" data-fk="place-display">${options([["", "Wherever the app opens it"], ...DISPLAYS.map((d) => [d.id, connected(d.id) ? d.name : `${d.name} (not connected)`])], p?.display ?? "")}</select></label>
        ${p ? `<label class="bx-field"><span>Workspace</span>
          <select id="place-desk" data-fk="place-desk">${options([["", "None, use the position below"], ...WORKSPACES.map((w) => [w.name, w.name])], p.desk ?? "")}</select></label>
        <p class="bx-help">${p.desk ? `The window joins ${esc(p.desk)} and takes its place in that Workspace's layout.` : "Choose a Workspace to tile the window there instead."}</p>
        <div class="bx-field"><span id="pos-label">${p.desk ? `If ${esc(p.desk)} isn't available` : "Position"}</span>
          <div class="bx-presets" role="radiogroup" aria-labelledby="pos-label">${Object.entries(PRESETS).map(([k, v]) => `<button type="button" role="radio" aria-checked="${p.preset === k}" tabindex="${p.preset === k ? 0 : -1}" class="bx-preset" data-a="preset" data-arg="${k}" data-fk="preset-${k}" title="${v.name}" aria-label="${v.name}"><span style="left:calc(${v.r[0] * 100}% + 2px);top:calc(${v.r[1] * 100}% + 2px);width:calc(${v.r[2] * 100}% - 4px);height:calc(${v.r[3] * 100}% - 4px)"></span></button>`).join("")}</div>
          <small class="bx-help">${esc(PRESETS[p.preset].name)} of ${esc(displayOf(p.display).name)}</small></div>
        ${!connected(p.display) && !p.desk ? `<p class="bx-note warn">${ic("unplug", "sm")}<span>${esc(displayOf(p.display).name)} isn't connected, so this window opens on ${esc(fallback().name)} for now.</span></p>` : ""}` : `<p class="bx-help">The app decides where its window goes. Choose a display to give it a saved place.</p>`}
      </section>`;
    };
    const targetField = {
      app: h.kind === "off"
        ? `<div class="bx-field"><span>App on this Mac</span><p class="bx-help">None yet. ${esc(i.label)} is set up on Windows only.</p>${btn("pick-app", "Choose an app for this Mac", { arg: i.id })}</div>`
        : `<div class="bx-field"><span>App</span><div class="bx-app-row">${tile(i, "sm")}<span><b>${esc(i.app)}</b><small class="mono">${esc(APPS[i.app]?.bundle)}</small></span>${btn("pick-app", "Change…", { arg: i.id })}</div></div>`,
      folder: `<label class="bx-field"><span>Folder</span><input id="f-path" data-fk="f-path" class="mono" value="${esc(i.path)}" spellcheck="false"></label>`,
      url: `<label class="bx-field"><span>Website address</span><input id="f-url" data-fk="f-url" class="mono" type="url" value="${esc(i.url)}" spellcheck="false"></label>`,
      command: `<label class="bx-field"><span>Command</span><input id="f-command" data-fk="f-command" class="mono" value="${esc(i.command)}" spellcheck="false"></label>
        <label class="bx-field"><span>Runs in</span><input id="f-cwd" data-fk="f-cwd" class="mono" value="${esc(i.cwd ?? "~")}" spellcheck="false"></label>
        <p class="bx-help">Runs in your login shell. Nimble waits for it to finish before opening the next thing.</p>`,
    }[i.kind];
    const nameSec = `      <section>
        <label class="bx-field"><span>Name</span><input id="f-label" data-fk="f-label" value="${esc(i.label)}" maxlength="60" autocomplete="off"></label>
        <p class="bx-err" id="label-err" role="alert"></p>
        ${targetField}
      </section>`;
    return `<aside class="bx-pane item" id="pane" aria-label="${esc(i.label)}" tabindex="-1">
      <div class="bx-pane-top">
        <button type="button" class="btn sm bx-sheet-size" data-a="sheet-size" data-fk="sheet-size" aria-expanded="${!!ui.sheetTall}">${ui.sheetTall?'Reduce details':'Expand details'}</button>
        <button type="button" class="btn sm ghost bx-back" data-a="deselect" data-fk="back" aria-label="Back to ${esc(b.name)} settings">${ic("chevback", "sm")}Bench settings</button>
        <kbd class="kc xs bx-esc" title="Escape also goes back">esc</kbd>
        <button type="button" class="btn sm bx-done" data-a="deselect" data-fk="done">Done</button>
      </div>
      <div class="bx-item-head">${tile(i)}<div><h3 data-label="${i.id}" id="pane-title" tabindex="-1">${esc(i.label)}</h3><p>${kind.name} · opens ${nth(n + 1)} of ${b.items.length}</p></div></div>
      <div class="bx-item-links">${btn('show-row','Show in order')}${i.place ? btn('show-map','Show on map') : ''}</div>
      <div id="problem">${problemBlock(i)}</div>
      ${i.kind === "app" ? `${placeFields()}${nameSec}` : `${nameSec}${`<section>
        <h3>On Switch</h3>
        <label class="bx-check"><input type="checkbox" id="rerun" data-fk="rerun"${i.rerun ? " checked" : ""}><span><b>Run again on Switch</b><small>Switch opens apps that aren't running and skips ${i.kind === "command" ? "commands" : `${kind.name.toLowerCase()}s`} unless this is on.</small></span></label>
      </section>`}`}
      <section>
        <h3>Order</h3>
        <div class="bx-order">${btn("up", `${ic("down", "sm flip")}Earlier`, { off: n === 0, why: "It already opens first." })}${btn("down", `${ic("down", "sm")}Later`, { off: n === b.items.length - 1, why: "It already opens last." })}<span>${nth(n + 1)} of ${b.items.length}</span></div>
        ${b.items.length > 8 ? `<div class="bx-order">${btn('first-item','Move to first',{off:n===0,why:'It already opens first.'})}${btn('last-item','Move to last',{off:n===b.items.length-1,why:'It already opens last.'})}</div>` : ''}
      </section>
      <section class="bx-pane-foot">
        ${btn("remove", `${ic("trash", "sm")}Remove from ${esc(b.name)}`, { cls: "danger" })}
      </section>
    </aside>`;
  }

  /* ---------- first run ---------- */
  function welcome() {
    return `<main class="bx-main bx-welcome" id="main" aria-label="Benches">
      <svg class="bx-art" viewBox="0 0 220 90" aria-hidden="true">
        <rect x="2" y="4" width="132" height="76" rx="6" fill="none" stroke="var(--ink-3)" stroke-width="1.5"/>
        <rect x="146" y="30" width="72" height="50" rx="5" fill="none" stroke="var(--ink-3)" stroke-width="1.5"/>
        <rect x="10" y="12" width="74" height="60" rx="3" fill="none" stroke="var(--line-2)" stroke-dasharray="4 3" stroke-width="1.5"/>
        <rect x="90" y="12" width="36" height="60" rx="3" fill="none" stroke="var(--line-2)" stroke-dasharray="4 3" stroke-width="1.5"/>
        <rect x="153" y="37" width="58" height="36" rx="3" fill="none" stroke="var(--line-2)" stroke-dasharray="4 3" stroke-width="1.5"/>
        <circle cx="47" cy="42" r="4" fill="var(--accent)"/>
      </svg>
      <h2>Open a whole project in one go</h2>
      <p>A Bench opens the apps, folders, websites and commands a project needs, then puts each window where it belongs. Run it from here or from a key.</p>
      <div class="bx-welcome-acts">
        ${btn("new-capture", `${ic("record", "sm")}From what's open now`, { cls: "ink" })}
        ${btn("new-blank", `${ic("plus", "sm")}Start blank`)}
      </div>
    </main>`;
  }

  /* Panel preferences belong to the frame, not to a recipe. Reserve room for the map. */
  const limits = { library:[212,248,400], details:[300,352,560] };
  const panels = { library:248, details:352, hideLibrary:false, hideDetails:false };
  const hiddenKey = side => side === 'library' ? 'hideLibrary' : 'hideDetails';
  const clamp = (v,lo,hi) => Math.max(lo,Math.min(v,hi));
  const splitter = side => `<div class="bx-split" data-side="${side}" role="separator" tabindex="0" aria-orientation="vertical" aria-controls="${side==='library'?'library':'pane'}" aria-label="Resize ${side}" title="Drag or use the arrow keys. Double-click to reset."></div>`;
  function layoutPanels() {
    const shell = $('#shell');
    $('#toggle-library').textContent = S.active ? `Library · ${S.active.at}/${S.active.steps.length}` : 'Library';
    const sides = Object.keys(limits);
    const room = shell.clientWidth - 520 - 16;
    const widths = {};
    for (const side of sides) {
      const visible = !panels[hiddenKey(side)] && (side === 'library' || !!bench());
      widths[side] = visible ? panels[side] : 0;
      shell.classList.toggle(`no-${side}`, !visible);
      const button = $('#toggle-'+side);
      button.disabled = side==='details' && !bench();
      button.setAttribute('aria-expanded',String(visible));
      button.title = `${visible?'Hide':'Show'} ${side}`;
    }
    for (const side of sides) {
      if (widths[side]) widths[side] = Math.max(limits[side][0], Math.min(widths[side],room-widths[side==='library'?'details':'library']));
    }
    for (const side of sides) {
      shell.style.setProperty('--'+side,widths[side]+'px');
      const grip = $(`[data-side="${side}"]`);
      if(!grip) continue;
      grip.setAttribute('aria-valuemin',limits[side][0]);
      grip.setAttribute('aria-valuemax',Math.max(limits[side][0], Math.min(limits[side][2],room-widths[side==='library'?'details':'library'])));
      grip.setAttribute('aria-valuenow',widths[side]);
      grip.setAttribute('aria-valuetext',`${widths[side]} pixels`);
    }
  }
  for (const side of Object.keys(limits)) $('#toggle-'+side).onclick = () => { const key = hiddenKey(side); panels[key] = !panels[key]; layoutPanels(); if (side==='details' && !panels[key] && narrow()) $('#pane')?.focus(); };
  function sizePanel(grip, v) { panels[grip.dataset.side] = clamp(v,+grip.getAttribute('aria-valuemin'),+grip.getAttribute('aria-valuemax')); layoutPanels(); }
  let resizing = null;
  document.addEventListener('pointerdown', e => { const g = e.target.closest('.bx-split'); if (!g || e.button!==0) return; e.preventDefault(); g.focus(); g.setPointerCapture(e.pointerId); resizing = {g,x:e.clientX,w:+g.getAttribute('aria-valuenow')}; });
  document.addEventListener('pointermove', e => { if(resizing) { const {g,x,w} = resizing; sizePanel(g,w+(e.clientX-x)*(g.dataset.side==='library'?1:-1)); } });
  document.addEventListener('lostpointercapture', () => { resizing=null; });
  document.addEventListener('dblclick', e => { if(e.target.matches('.bx-split')) sizePanel(e.target,limits[e.target.dataset.side][1]); });
  document.addEventListener('keydown', e => { const g=e.target; if(!g.matches('.bx-split'))return; const by=(e.shiftKey?48:16)*(g.dataset.side==='library'?1:-1); const now=+g.getAttribute('aria-valuenow'); const v={Home:0,End:Infinity,ArrowLeft:now-by,ArrowRight:now+by}[e.key]; if(v!==undefined){e.preventDefault();sizePanel(g,v);} });
  new ResizeObserver(layoutPanels).observe($('#app'));

  /* ---------- render ---------- */
  function render(focusKey) {
    const fk = focusKey ?? document.activeElement?.closest?.("[data-fk]")?.dataset.fk;
    const b = bench();
    const i = item();
    if (!i) S.selected = null;
    const shell = $("#shell");
    const same = shell.dataset.bench === b?.id;
    const offsets = [$('#main'),$('#library'),$('#pane')].map(el => el?.scrollTop || 0);
    const stripLeft=$('.bx-recipes')?.scrollLeft || 0;
    const wasItem = shell.dataset.item;
    if (i && i.id !== wasItem) panels.hideDetails = false;
    shell.dataset.item = i?.id || ''; shell.dataset.bench = b?.id || '';
    shell.className = `bx-shell${b ? "" : " empty"}${i ? " has-item" : ""}`;
    shell.innerHTML = library() + splitter('library') + (b ? main(b) + splitter('details') + (i ? itemPane(b, i) : benchPane(b)) : welcome());
    shell.classList.toggle('tall-sheet', !!ui.sheetTall);
    layoutPanels();
    if (same) $('#main').scrollTop = offsets[0];
    $('#library').scrollTop = offsets[1]; $('.bx-recipes').scrollLeft=stripLeft;
    if (same && $('#pane') && wasItem === shell.dataset.item) $('#pane').scrollTop = offsets[2];
    if (fk) {
      const el = $(`[data-fk="${CSS.escape(fk)}"]`);
      if (el && el !== document.activeElement) { el.focus({ preventScroll: true }); if(focusKey && (el.dataset.bench || el.dataset.grip || el.dataset.item)) el.scrollIntoView({block:'nearest',inline:'nearest'}); }
    }
    if (S.renaming) {
      const input = $("#bench-name");
      if (input && fk !== "bench-name") { input.focus(); input.select(); }
    }
  }

  /* ---------- notices ---------- */
  let noticeTimer;
  function notice(text, undo) {
    clearTimeout(noticeTimer);
    const el = $("#notice");
    el.innerHTML = `<span>${esc(text)}</span>${undo ? `<button type="button" class="btn sm" data-a="undo">Undo</button>` : ""}`;
    el.classList.add("on");
    notice.undo = undo ?? null;
    noticeTimer = setTimeout(() => { el.classList.remove("on"); notice.undo = null; }, undo ? 7000 : 3200);
  }
  function announce(text) {
    const el = $("#announce");
    el.textContent = "";
    requestAnimationFrame(() => { el.textContent = text; });
  }

  /* ---------- dialogs ---------- */
  const dlg = $("#dialog");
  let opener = null;
  function dialog(title, body, { save = "", wide = false, eyebrow = "" } = {}) {
    if (!dlg.open) opener = document.activeElement?.closest?.("[data-fk]")?.dataset.fk ?? null;
    dlg.classList.toggle("wide", wide);
    dlg.onchange = null;
    dlg.innerHTML = `<form method="dialog" class="bx-dlg" novalidate>
      <header>${eyebrow ? `<p class="bx-eyebrow">${esc(eyebrow)}</p>` : ""}<h2 id="dialog-title">${title}</h2>
        <button type="button" class="btn sm icon ghost" data-a="close" aria-label="Close">${ic("x", "sm")}</button></header>
      <div class="bx-dlg-body">${body}</div>
      <footer>${btn("close", save ? "Cancel" : "Close", { cls: "ghost", fk: "d-close" })}${save ? `<button type="submit" class="btn sm ink" id="d-save">${save}</button>` : ""}</footer>
    </form>`;
    if (!dlg.open) dlg.showModal();
    const first = $("[autofocus]", dlg) ?? $("input, select, button.bx-choice", dlg);
    first?.focus();
  }
  function closeDialog(focus) {
    if (dlg.open) dlg.close();
    const key = focus ?? opener;
    if (key) $(`[data-fk="${CSS.escape(key)}"]`)?.focus();
  }
  dlg.addEventListener("close", () => {
    dlg.innerHTML = "";
    const lost = !document.activeElement || document.activeElement === document.body;
    if (lost && opener) $(`[data-fk="${CSS.escape(opener)}"]`)?.focus();
  });
  const onSubmit = (fn) => { $("form", dlg).onsubmit = (e) => { e.preventDefault(); fn(); }; };
  function fieldError(input, text) {
    input.setAttribute("aria-invalid", "true");
    const box = input.closest(".bx-field, fieldset");
    let err = box?.querySelector(".bx-err");
    if (!err) { err = document.createElement("p"); err.className = "bx-err"; err.setAttribute("role", "alert"); box?.append(err); }
    err.textContent = text;
    input.focus();
    input.addEventListener("input", () => { input.removeAttribute("aria-invalid"); err.textContent = ""; }, { once: true });
  }

  function newBench(start = "capture") {
    const used = new Set(S.benches.map((b) => b.name.toLowerCase()));
    const windowsList = OPEN_NOW.map((w, n) => `<label class="bx-pick"><input type="checkbox" name="win" value="${n}" checked>${tile({ kind: "app", app: w.app }, "sm")}<span><b>${esc(w.app)}</b><small>${esc(PRESETS[w.preset].name)} · ${esc(displayOf(w.display).name)}</small></span></label>`).join("");
    dialog("New Bench", `
      <label class="bx-field"><span>Name</span><input id="d-name" maxlength="60" autocomplete="off" placeholder="Research" autofocus></label>
      <fieldset class="bx-start"><legend>Start from</legend>
        <label class="bx-choice"><input type="radio" name="start" value="capture"${start === "capture" ? " checked" : ""}><span><b>What's open now</b><small>Adds the apps you choose and saves where their windows are.</small></span></label>
        <label class="bx-choice"><input type="radio" name="start" value="blank"${start === "blank" ? " checked" : ""}><span><b>Nothing</b><small>Add apps, folders, websites and commands one at a time.</small></span></label>
      </fieldset>
      <fieldset class="bx-wins"${start === "blank" ? " hidden" : ""}><legend>Open windows <small>Sample windows on this Mac</small></legend>${windowsList}</fieldset>`, { save: "Create Bench" });
    const sync = () => {
      const capture = $("input[name=start]:checked", dlg).value === "capture";
      $(".bx-wins", dlg).hidden = !capture;
      const n = $$("input[name=win]:checked", dlg).length;
      $("#d-save").textContent = capture ? `Create with ${plural(n, "app")}` : "Create Bench";
    };
    dlg.onchange = sync;
    sync();
    onSubmit(() => {
      const input = $("#d-name");
      const name = input.value.trim();
      if (!name) return fieldError(input, "Give the Bench a name.");
      if (used.has(name.toLowerCase())) return fieldError(input, `Another Bench is called ${name}. Choose another name.`);
      const capture = $("input[name=start]:checked", dlg).value === "capture";
      const chosen = capture ? $$("input[name=win]:checked", dlg).map((c) => OPEN_NOW[+c.value]) : [];
      if (capture && !chosen.length) return fieldError($("input[name=win]", dlg), "Choose at least one window, or start from nothing.");
      const n = S.benches.length;
      const b = { id: id("b"), name, colour: (n % 6) + 1, glyph: GLYPHS[(n + 3) % 6], landing: null, keys: [], activity: [], items: chosen.map((w) => app(w.app, at(w.display, w.preset))) };
      S.benches.push(b);
      S.current = b.id;
      S.selected = null;
      closeDialog();
      render(`bench-${b.id}`);
      $(`[data-fk="bench-${b.id}"]`)?.focus();
      notice(capture ? `Created ${name} with ${plural(chosen.length, "app")}.` : `Created ${name}. Add the first thing it opens.`);
    });
  }

  function addDialog(kind, replacing = null) {
    const b = bench();
    if (kind === "app") {
      const taken = new Set(b.items.filter((i) => i.kind === "app" && i.id !== replacing?.id).map((i) => i.app));
      const names = Object.keys(APPS).filter((a) => APPS[a].installed !== false);
      dialog(replacing ? `Choose an app for ${esc(replacing.label)}` : "Add an app", `
        <label class="bx-field"><span>Find an app</span><input id="d-find" type="search" autocomplete="off" placeholder="Type to filter" autofocus></label>
        <div class="bx-apps" role="${replacing?'radiogroup':'group'}" aria-label="Installed apps">${names.map((a) => `<label class="bx-pick${taken.has(a) ? " off" : ""}" data-app="${esc(a.toLowerCase())}"><input type="${replacing?'radio':'checkbox'}" name="app" value="${esc(a)}"${taken.has(a) ? " disabled" : ""}>${tile({ kind: "app", app: a }, "sm")}<span><b>${esc(a)}</b><small>${taken.has(a) ? "Already in this Bench" : `<span class="mono">${esc(APPS[a].bundle)}</span>`}</small></span></label>`).join("")}</div>
        <p class="bx-help" id="d-none" hidden>No installed app matches. Sample apps only.</p>`, { save: replacing ? "Use this app" : "Add app", eyebrow: b.name });
      if(!replacing) dlg.onchange=()=>{const n=$$('input[name=app]:checked',dlg).length; $('#d-save').textContent=n?`Add ${plural(n,'app')}`:'Add app';};
      $("#d-find").oninput = (e) => {
        const q = e.target.value.trim().toLowerCase();
        let shown = 0;
        $$(".bx-apps .bx-pick", dlg).forEach((el) => { el.hidden = !!q && !el.dataset.app.includes(q); shown += el.hidden ? 0 : 1; });
        $("#d-none").hidden = shown > 0;
      };
      onSubmit(() => {
        const pick = $("input[name=app]:checked", dlg);
        if (!pick) return fieldError($("#d-find"), "Choose an app from the list.");
        const name = pick.value;
        if (replacing) {
          const old = replacing.label;
          if (replacing.label === replacing.app) replacing.label = name;
          replacing.app = name;
          replacing.lastFailed = false;
          closeDialog();
          render(`row-${replacing.id}`);
          $("#pane-title")?.focus();
          notice(`${old} now opens ${name}.`);
        } else {
          const added = $$('input[name=app]:checked',dlg).map(p=>app(p.value));
          b.items.push(...added); b.query=''; S.selected=added[0].id; S.returnKey=`row-${S.selected}`;
          closeDialog(); render(S.returnKey); $('#pane-title')?.focus({preventScroll:!narrow()});
          notice(`Added ${added.length===1?name:plural(added.length,'app')}.`);
        }
      });
      return;
    }
    const f = {
      folder: { label: "Folder", id: "d-target", ph: "~/Projects/site", type: "text", eg: "A path on this Mac." },
      url: { label: "Website address", id: "d-target", ph: "https://", type: "url", eg: "Opens in your default browser." },
      command: { label: "Command", id: "d-target", ph: "npm run dev", type: "text", eg: "Runs in your login shell." },
    }[kind];
    dialog(`Add ${KINDS[kind].add.toLowerCase()}`, `
      <label class="bx-field"><span>${f.label}</span><input id="d-target" class="mono" type="text" inputmode="${f.type === "url" ? "url" : "text"}" placeholder="${f.ph}" autocomplete="off" spellcheck="false" autofocus></label>
      ${kind === "command" ? `<label class="bx-field"><span>Runs in</span><input id="d-cwd" class="mono" value="~" spellcheck="false"></label>` : ""}
      <p class="bx-help">${f.eg}</p>
      <label class="bx-field"><span>Name <small>optional</small></span><input id="d-label" maxlength="60" autocomplete="off" placeholder="Taken from the ${f.label.toLowerCase()}"></label>`, { save: `Add ${KINDS[kind].name.toLowerCase()}`, eyebrow: b.name });
    onSubmit(() => {
      const input = $("#d-target");
      let value = input.value.trim();
      if (!value) return fieldError(input, kind === "url" ? "Type a website address." : kind === "folder" ? "Type a folder path." : "Type a command.");
      if (kind === "url") {
        if (!/^[a-z]+:\/\//i.test(value)) value = `https://${value}`;
        let host = "";
        try { host = new URL(value).hostname; } catch { host = ""; }
        if (/\s/.test(value) || !(host.includes(".") || host === "localhost")) return fieldError(input, "That isn't a website address. Try one like example.com.");
      }
      const label = $("#d-label").value.trim() || (kind === "url" ? new URL(value).hostname.replace(/^www\./, "") : kind === "folder" ? value.split("/").filter(Boolean).at(-1) || value : value.split(/\s+/).slice(0, 3).join(" "));
      const i = { id: id("i"), kind, label, rerun: false, [{ folder: "path", url: "url", command: "command" }[kind]]: value, ...(kind === "command" ? { cwd: $("#d-cwd").value.trim() || "~" } : {}) };
      b.items.push(i);
      S.selected = i.id;
      closeDialog();
      render();
      $("#pane-title")?.focus();
      notice(`Added ${label} to ${b.name}.`);
    });
  }

  function captureDialog() {
    const b = bench();
    const rows = OPEN_NOW.map((w, n) => {
      const inBench = b.items.some((i) => i.kind === "app" && i.app === w.app);
      return `<label class="bx-pick"><input type="checkbox" name="win" value="${n}"${inBench ? " checked" : ""}>${tile({ kind: "app", app: w.app }, "sm")}<span><b>${esc(w.app)}</b><small>${esc(PRESETS[w.preset].name)} · ${esc(displayOf(w.display).name)}${inBench ? "" : " · not in this Bench yet"}</small></span></label>`;
    }).join("");
    dialog("Update from what's open", `<p class="bx-help">Saves where the chosen windows are now. Apps that aren't in ${esc(b.name)} yet are added at the end. Windows you leave unticked keep their saved places.</p>
      <fieldset class="bx-wins"><legend>Open windows <small>Sample windows on this Mac</small></legend>${rows}</fieldset>`, { save: "Save chosen windows", eyebrow: b.name });
    onSubmit(() => {
      const chosen = $$("input[name=win]:checked", dlg).map((c) => OPEN_NOW[+c.value]);
      if (!chosen.length) return fieldError($("input[name=win]", dlg), "Choose at least one window.");
      let added = 0;
      for (const w of chosen) {
        const existing = b.items.find((i) => i.kind === "app" && i.app === w.app);
        if (existing) existing.place = { display: w.display, preset: w.preset, desk: existing.place?.desk ?? null };
        else { b.items.push(app(w.app, at(w.display, w.preset))); added += 1; }
      }
      closeDialog();
      render();
      notice(`Saved ${plural(chosen.length, "window")}${added ? `, ${added} added to ${b.name}` : ""}.`);
    });
  }

  function confirmDelete() {
    const b = bench();
    dialog(`Delete ${esc(b.name)}?`, `<p>${esc(b.name)} and its ${plural(b.items.length, "thing")} to open are removed from <code>benches.toml</code>. Windows that are open now stay open.</p>
      ${b.keys.length ? `<p class="bx-note warn">${ic("key", "sm")}<span>${b.keys.map((k) => `Hyper then ${k.keys.join(" ")}`).join(", ")} stops working. The key stays in Leader Cuts until you change it.</span></p>` : ""}`, { save: "Delete Bench" });
    $("#d-save").classList.replace("ink", "danger-solid");
    onSubmit(() => {
      const at = S.benches.indexOf(b);
      S.benches.splice(at, 1);
      S.current = S.benches[Math.min(at, S.benches.length - 1)]?.id ?? null;
      S.selected = null;
      closeDialog("new");
      render(S.current ? `bench-${S.current}` : "new");
      notice(`Deleted ${b.name}.`, () => { S.benches.splice(at, 0, b); S.current = b.id; render(`bench-${b.id}`); notice(`Restored ${b.name}.`); });
    });
  }

  /* ---------- editing ---------- */
  function move(i, by, focusKey) {
    const b = bench();
    if(b.query?.trim()) { notice('Clear the search before reordering.'); return; }
    const from = b.items.indexOf(i);
    const to = from + by;
    if (to < 0 || to >= b.items.length) return;
    b.items.splice(from, 1);
    b.items.splice(to, 0, i);
    render(focusKey);
    announce(`${i.label} moved to ${nth(to + 1)} of ${b.items.length}.`);
  }
  function leaveDetails() {
    const row = `row-${S.selected}`, origin = S.returnKey; S.selected=null; S.returnKey=null; render();
    const target = (origin && $(`[data-fk="${CSS.escape(origin)}"]`)) || $(`[data-fk="${row}"]`) || $('#recipe-search') || $('[data-a=launch]'); target?.focus();
  }
  function setPlace(i, patch) {
    if (patch.display === "") i.place = null;
    else if (patch.display) i.place = { preset: i.place?.preset ?? "full", desk: i.place?.desk ?? null, ...i.place, display: patch.display };
    else i.place = { ...i.place, ...patch };
  }
  function commitRename(input, keep) {
    const b = bench();
    const name = input.value.trim();
    const err = $("#name-err");
    if (keep) {
      if (!name) { err.textContent = "Give the Bench a name."; return false; }
      if (S.benches.some((x) => x !== b && x.name.toLowerCase() === name.toLowerCase())) { err.textContent = `Another Bench is called ${name}. Choose another name.`; return false; }
      if (name !== b.name) { b.name = name; notice(`Renamed to ${name}.`); }
    }
    S.renaming = false;
    return true;
  }

  /* ---------- events ---------- */
  document.addEventListener("click", (e) => {
    const el = e.target.closest("button, a");
    if (!el) {
      if (S.menu && !e.target.closest(".bx-menu")) { S.menu = false; render(); }
      return;
    }
    if (el.closest(".bx-study")) return study(el);
    if (el.getAttribute("aria-disabled") === "true") {
      e.preventDefault();
      if (el.dataset.why) notice(el.dataset.why);
      return;
    }
    if (el.dataset.bench) {
      if (S.current !== el.dataset.bench) { S.current = el.dataset.bench; S.selected = null; S.renaming = false; }
      S.menu = false;
      render();
      return;
    }
    if (el.dataset.item) {
      panels.hideDetails = false;
      S.returnKey = el.dataset.fk;
      S.selected = el.dataset.item;
      S.menu = false;
      render();
      // From the keyboard (or on a narrow window) go straight to the details; Escape comes back.
      if (e.detail === 0 || narrow()) $("#pane-title")?.focus({ preventScroll: !narrow() });
      return;
    }
    const a = el.dataset.a;
    if (!a) return;
    const b = bench();
    const i = item();
    if (a !== "more" && !a.startsWith("menu-") && S.menu) S.menu = false;
    switch (a) {
      case "close": closeDialog(); break;
      case "undo": notice.undo?.(); break;
      case "leader-cuts": notice("Leader Cuts isn't part of this prototype. In the app this opens it with the key selected."); break;
      case "editor": notice("In the app this opens benches.toml in your editor, once your changes have saved."); break;
      case "attention": {
        const issues = S.benches.filter(x => problems(x));
        const first = issues[(issues.findIndex(x => x.id === S.lastAttention) + 1) % issues.length]; S.lastAttention = first.id; panels.hideDetails=false;
        S.current = first.id;
        S.selected = first.items.find((x) => health(x).kind === "missing" || x.lastFailed)?.id ?? null;
        render();
        $("#pane-title")?.focus();
        break;
      }
      case 'sheet-size': ui.sheetTall=!ui.sheetTall; render('sheet-size'); break;
      case 'first-item': case 'last-item': move(i, (a==='first-item'?0:b.items.length-1)-b.items.indexOf(i), a); break;
      case 'show-row': case 'show-map': { const map = a==='show-map'; if(map){b.layer='';b.mapClosed=false;}else b.query=''; const key=`${map?'win':'row'}-${i.id}`; if(narrow()) panels.hideDetails=true; render(key); const target=$(`[data-fk="${key}"]`); if(target){target.focus();target.scrollIntoView({block:'nearest'});} break; }
      case 'toggle-map': b.mapClosed = !(b.mapClosed ?? !placed(b).length); render('map-toggle'); break;
      case 'jump-items': { $('.bx-sec.opens')?.scrollIntoView({ block: 'start' }); ($('#recipe-search') || $('.bx-row-btn'))?.focus({ preventScroll: true }); break; }
      case 'clear-search': b.query = ''; render('recipe-search'); break;
      case 'display-items': { const d = el.dataset.arg; const items = b.items.filter(i => i.kind === 'app' && (d === 'unplaced' ? !i.place : i.place?.display === d && (!b.layer || (i.place.desk || 'No Workspace')===b.layer))); dialog(d === 'unplaced' ? 'Apps without a saved position' : `Windows on ${displayOf(d).name}`, pickList(b, items, d !== 'unplaced'), { eyebrow: 'Choose a window' }); break; }
      case 'stack': { const [d, p] = el.dataset.arg.split(':'); const items = placed(b).filter(x => x.place.display === d && x.place.preset === p && (!b.layer || (x.place.desk || 'No Workspace') === b.layer)); if (i && items.includes(i) && panels.hideDetails) { panels.hideDetails = false; S.returnKey = el.dataset.fk; render(); $("#pane-title")?.focus({ preventScroll: !narrow() }); break; } dialog(`${PRESETS[p].name} of ${displayOf(d).name}`, `<p class="bx-help">${plural(items.length, 'window')} share this position. The one opened last ends up in front.</p>${pickList(b, items, false)}`, { eyebrow: 'Choose a window' }); break; }
      case 'choose-window': S.returnKey = opener; panels.hideDetails=false; closeDialog(); S.selected = el.dataset.arg; render(); $('#pane-title')?.focus(); break;
      case "new": newBench(); break;
      case "new-capture": newBench("capture"); break;
      case "new-blank": newBench("blank"); break;
      case "quick-launch": { const x = S.benches.find((y) => y.id === el.dataset.arg); S.current = x.id; S.selected = null; start(x, "launch"); break; }
      case "launch": case "switch": case "rearrange": start(b, a); break;
      case "cancel": if (S.active) { S.active.state = "cancelling"; render(); } break;
      case "dismiss": S.dismissed.add(b.id); render("launch"); break;
      case "select-item": S.selected = el.dataset.arg; render(); $("#pane-title")?.focus(); break;
      case "nudge-add": {
        const name = el.dataset.arg;
        const w = OPEN_NOW.find((x) => x.app === name);
        b.items.push(app(name, w ? at(w.display, w.preset) : null));
        render("launch");
        notice(`Added ${name} to ${b.name}${w ? ", with its window where it is now" : ""}.`);
        break;
      }
      case "nudge-dismiss": S.dismissed.add(`n-${b.id}-${el.dataset.arg}`); render("launch"); break;
      case "more": S.menu = S.menu === "more" ? false : "more"; render(); if (S.menu) $(".bx-menu [role=menuitem]")?.focus(); break;
      case "menu-add": S.menu = S.menu === "add" ? false : "add"; render(); if (S.menu) { $(".bx-menu")?.scrollIntoView({ block: "nearest" }); $(".bx-menu [role=menuitem]")?.focus({ preventScroll: true }); } break;
      case "rename": S.renaming = true; S.renameAt = performance.now(); S.menu = false; render(); break;
      case "rename-save": { const input = $("#bench-name"); if (input && commitRename(input, true)) render("rename"); else input?.focus(); break; }
      case "rename-cancel": { const input = $("#bench-name"); if (input) commitRename(input, false); render("rename"); break; }
      case "duplicate": {
        let n = 2;
        let name;
        do name = `${b.name} ${n++}`; while (S.benches.some((x) => x.name === name));
        const copy = { ...structuredClone({ ...b, run: undefined }), id: id("b"), name, keys: [], activity: [], run: null };
        copy.items = b.items.map((x) => ({ ...structuredClone(x), id: id("i") }));
        S.benches.splice(S.benches.indexOf(b) + 1, 0, copy);
        S.current = copy.id;
        S.selected = null;
        render(`bench-${copy.id}`);
        $(`[data-fk="bench-${copy.id}"]`)?.focus();
        notice(`Duplicated as ${name}. Keys stay with ${b.name}.`);
        break;
      }
      case "delete": confirmDelete(); break;
      case "add-kind": S.menu = false; render(); addDialog(el.dataset.arg); break;
      case "capture": captureDialog(); break;
      case "pick-app": addDialog("app", b.items.find((x) => x.id === el.dataset.arg)); break;
      case "deselect": leaveDetails(); break;
      case "preset": setPlace(i, { preset: el.dataset.arg }); render(); break;
      case "up": case "down": move(i, a === "up" ? -1 : 1, a); break;
      case "remove": {
        const at = b.items.indexOf(i);
        b.items.splice(at, 1);
        S.selected = null;
        const next = b.items[Math.min(at, b.items.length - 1)];
        render(next ? `row-${next.id}` : "menu-add");
        notice(`Removed ${i.label} from ${b.name}.`, () => { b.items.splice(at, 0, i); S.selected = i.id; render(); notice(`Put ${i.label} back.`); });
        break;
      }
    }
  });

  document.addEventListener("change", (e) => {
    const t = e.target;
    const i = item();
    const b = bench();
    if (!b || t.closest("dialog")) return;
    if (t.id === "landing") { b.landing = t.value || null; notice(t.value ? `${b.name} now finishes in ${t.value}.` : `${b.name} now leaves you where you are.`); }
    else if (t.id === 'map-layer') b.layer=t.value;
    else if (t.id === "place-display") setPlace(i, { display: t.value });
    else if (t.id === "place-desk") setPlace(i, { desk: t.value || null });
    else if (t.id === "rerun") i.rerun = t.checked;
    else return;
    render(t.dataset.fk);
  });

  // Text fields save as you type, without redrawing the page under the cursor.
  document.addEventListener("input", (e) => {
    const t = e.target;
    const i = item();
    if (t.id === 'recipe-search') {
      const b=bench(), sec=t.closest('section');
      b.query=t.value;
      const fresh=document.createElement('template'); fresh.innerHTML=opens(b);
      const next=fresh.content;
      $('.bx-list',sec).replaceWith($('.bx-list',next));
      const status=$('.bx-filter [role=status]',sec), fresher=$('.bx-filter [role=status]',next);
      status.textContent=fresher.textContent; status.className=fresher.className;
      $('.bx-filter-note',sec)?.remove();
      const note=$('.bx-filter-note',next); if(note) $('.bx-sec-head',sec).after(note);
      return;
    }
    if (!i || t.closest("dialog")) return;
    const v = t.value;
    if (t.id === "f-label") {
      const err = $("#label-err");
      err.textContent = v.trim() ? "" : "Give it a name. The old one is kept until you do.";
      if (v.trim()) { i.label = v.trim(); $$(`[data-label="${i.id}"]`).forEach((x) => { x.textContent = i.label; }); }
      return;
    }
    const field = { "f-path": "path", "f-url": "url", "f-command": "command", "f-cwd": "cwd" }[t.id];
    if (!field) return;
    i[field] = v.trim();
    if (i.kind === "command" && i.lastFailed) {
      i.fails = /nimbel/.test(`${i.command} ${i.cwd}`) ? FAIL : null;
      const box = $("#problem");
      if (box) box.innerHTML = problemBlock(i);
    }
    $$(`[data-target="${i.id}"] .mono`).forEach((x) => { x.textContent = targetText(i); });
  });

  document.addEventListener("focusout", (e) => {
    // Moving to Save or Keep lets that button decide.
    if (e.target.id === "bench-name" && S.renaming && !e.relatedTarget?.closest?.(".bx-name-edit")) {
      const ok = commitRename(e.target, true);
      if (!ok) { commitRename(e.target, false); notice("Kept the old name."); }
      // Redraw after the click that moved focus has landed.
      setTimeout(() => render(), 0);
    }
  });

  document.addEventListener("keydown", (e) => {
    const t = e.target;
    if (t.id === "recipe-search" && e.key === "Escape" && t.value) {
      e.preventDefault(); e.stopPropagation(); t.value = ""; t.dispatchEvent(new Event("input", { bubbles: true })); return;
    }
    if (t.id === "bench-name") {
      if (e.key === "Enter") { e.preventDefault(); if (commitRename(t, true)) render("rename"); }
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); commitRename(t, false); render("rename"); }
      return;
    }
    if (dlg.open) return;
    // Menus: arrows move, Escape closes.
    const menu = t.closest(".bx-menu");
    if (menu) {
      const items = $$("[role=menuitem]", menu);
      const at = items.indexOf(t);
      if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); items[(at + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length].focus(); }
      if (e.key === "Home") { e.preventDefault(); items[0].focus(); }
      if (e.key === "End") { e.preventDefault(); items.at(-1).focus(); }
      if (e.key === "Escape" || e.key === "Tab") { const back = S.menu === "more" ? "more" : `menu-${S.menu}`; S.menu = false; e.key === "Escape" && e.preventDefault(); render(back); }
      return;
    }
    if (e.key === "Escape") {
      if (S.menu) { const back = S.menu === "more" ? "more" : `menu-${S.menu}`; S.menu = false; render(back); return; }
      if (S.selected && (t.closest("#pane") || t.closest(".bx-main"))) leaveDetails();
      return;
    }
    const vertical = e.key === "ArrowUp" || e.key === "ArrowDown";
    const by = e.key === "ArrowUp" ? -1 : 1;
    // Library: arrows move between Benches. Selecting never runs anything.
    if (vertical && t.dataset.bench) {
      e.preventDefault();
      const at = S.benches.findIndex((x) => x.id === t.dataset.bench);
      const next = S.benches[at + by];
      if (next) { S.current = next.id; S.selected = null; S.renaming = false; render(`bench-${next.id}`); }
      return;
    }
    // Opening order: the grip moves with plain arrows; a row moves with Option and arrows, and arrows alone move focus.
    const rowId = t.dataset.grip ?? (t.classList.contains("bx-row-btn") ? t.dataset.item : null);
    if (vertical && rowId) {
      e.preventDefault();
      const b = bench();
      const i = b.items.find((x) => x.id === rowId);
      if (t.dataset.grip || e.altKey) { if (b.query?.trim()) notice('Clear the search before reordering.'); else move(i, by, t.dataset.fk); }
      else { const rows = $$('.bx-row-btn'); rows[rows.indexOf(t) + by]?.focus(); }
      return;
    }
    // Position presets behave as one radio group.
    if (t.classList.contains("bx-preset") && ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key)) {
      e.preventDefault();
      const keys = Object.keys(PRESETS);
      const at = keys.indexOf(t.dataset.arg);
      const next = keys[(at + ({ArrowLeft:-1,ArrowRight:1,ArrowUp:-3,ArrowDown:3}[e.key]) + keys.length) % keys.length];
      setPlace(item(), { preset: next });
      render(`preset-${next}`);
    }
  });

  // Hovering or focusing a run button says what it will do, before you press it.
  const hintFor = (el) => {
    const b = bench();
    const base = el?.dataset.hint;
    const hint = $("#run-hint");
    if (!hint || !b) return;
    const land = b.landing ? ` You finish in ${wsPlate(b.landing)}.` : "";
    hint.innerHTML = base ? esc(base) + (el.dataset.a === "rearrange" ? "" : land) : `Opens everything in order, then puts each window in its saved place.${land}`;
  };
  document.addEventListener("pointerover", (e) => { const el = e.target.closest?.(".bx-run-actions [data-hint]"); if (el) hintFor(el); });
  document.addEventListener("pointerout", (e) => { if (e.target.closest?.(".bx-run-actions [data-hint]") && !e.relatedTarget?.closest?.(".bx-run-actions [data-hint]")) hintFor(document.activeElement?.closest?.(".bx-run-actions [data-hint]")); });
  document.addEventListener("focusin", (e) => { if (e.target.closest?.(".bx-run-actions")) hintFor(e.target.closest("[data-hint]")); });

  // Drag a grip to change the opening order.
  let drag = null;
  // Rename controls keep focus in the field, so a click never commits by blurring first.
  // The second click of a double-click that started editing keeps the whole name selected.
  document.addEventListener("mousedown", (e) => {
    if (e.target.closest?.(".bx-name-edit button")) e.preventDefault();
    else if (e.target.id === "bench-name" && performance.now() - (S.renameAt || 0) < 450) e.preventDefault();
  });
  document.addEventListener("dblclick", (e) => { if (e.target.id === "bench-name") e.target.select(); });

  document.addEventListener("pointerdown", (e) => {
    const grip = e.target.closest(".bx-grip");
    if (!grip || grip.disabled || e.button !== 0) return;
    const row = grip.closest(".bx-row");
    drag = { id: grip.dataset.grip, row, list: row.parentElement, moved: false };
    grip.setPointerCapture(e.pointerId);
    row.classList.add("dragging");
  });
  document.addEventListener("pointermove", (e) => {
    if (!drag) return;
    const main=$('#main'), box=main.getBoundingClientRect();
    const top=narrow()?0:box.top, bottom=narrow()?innerHeight:box.bottom;
    const edge=e.clientY < top+40 ? -22 : e.clientY > bottom-40 ? 22 : 0;
    if(edge) (narrow()?window:main).scrollBy(0,edge);
    const rows = $$(".bx-row", drag.list).filter((r) => r !== drag.row);
    const before = rows.find((r) => { const box = r.getBoundingClientRect(); return e.clientY < box.top + box.height / 2; });
    if (before !== drag.row.nextElementSibling || (!before && drag.row !== drag.list.lastElementChild)) {
      drag.list.insertBefore(drag.row, before ?? null);
      drag.moved = true;
    }
  });
  const endDrag = () => {
    if (!drag) return;
    const { id: dragged, list: ul, moved } = drag;
    drag.row.classList.remove("dragging");
    drag = null;
    if (!moved) return;
    const b = bench();
    const order = $$(".bx-row", ul).map((r) => r.dataset.row);
    b.items.sort((x, y) => order.indexOf(x.id) - order.indexOf(y.id));
    const i = b.items.find((x) => x.id === dragged);
    render(`grip-${dragged}`);
    announce(`${i.label} moved to ${nth(b.items.indexOf(i) + 1)} of ${b.items.length}.`);
  };
  document.addEventListener("pointerup", endDrag);
  document.addEventListener("pointercancel", endDrag);

  /* ---------- prototype controls ---------- */
  const narrow = () => $('#app').clientWidth <= 1060;
  function study(el) {
    const { study: what, value } = el.dataset;
    if (what === "theme") ui.theme = value;
    if (what === "width") ui.width = value;
    if (what === "scenario") {
      if (S.active) { clearTimeout(S.active.timer); }
      reset(value);
      render();
      notice({ ready: "Two displays connected. The sample is reset.", unplugged: "Studio Display is unplugged. The sample is reset.", first: "First run: no Benches yet.", large: "Large Bench: overlapping and unplaced apps." }[value]);
    }
    chrome();
  }
  function chrome() {
    document.body.dataset.theme = ui.theme;
    $("#frame").classList.toggle("narrow", ui.width === "narrow");
    $("#to-workspaces").href = ui.theme === "dark" ? "index.dark.html" : "index.html";
    $$(".bx-study [data-study]").forEach((b) => b.setAttribute("aria-pressed", String(ui[b.dataset.study] === b.dataset.value || (b.dataset.study === "scenario" && S.scenario === b.dataset.value))));
  }

  // Prototype only: sticky offsets follow the height of the controls bar above the app.
  new ResizeObserver(() => document.documentElement.style.setProperty("--study-h", `${$(".bx-study").offsetHeight}px`)).observe($(".bx-study"));

  chrome();
  render();
})();
