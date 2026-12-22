import { describe, expect, it } from "vitest";
import keyLayouts from "../test/keyLayouts.json";
import type { KeyLayout, Platform } from "../runtime/types";
import { chordId, setToggle, toggleState } from "./keyBindings";
import type { TilingSettings } from "./tiling";
import {
  applyStyle, boundNow, chordCaps, compareKeys, currentStyle, defaultModifier, helpCaps, HYPER, joinChord, keyLayers, modifiersFor, NO_LAYOUT, placeId, planStyle, styleKeys, styleNotes, STYLE_HINTS, STYLE_NAMES,
  TILING_STYLES,
  type StyleChoice, type StyleContext, type StyleId, type StyleModifier, type StyleNote,
} from "./keyStyles";

const US: KeyLayout = { ...NO_LAYOUT, question: "Slash" };
const GERMAN: KeyLayout = { ...NO_LAYOUT, modifierTypes: true, question: "Minus", labels: { BracketLeft: "Ü", Slash: "-", Minus: "ß" } };

const REAL = keyLayouts as unknown as Record<string, KeyLayout>;
const NINE = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
const LAYOUTS: Record<Platform, Record<string, KeyLayout>> = {
  macos: { us: US, german: GERMAN },
  windows: { us: REAL["windows-us"], german: REAL["windows-de"], french: REAL["windows-fr"], czech: REAL["windows-cz"] },
  linux: {
    us: REAL["x11-us"], german: REAL["x11-de"], french: REAL["x11-fr"], czech: REAL["x11-cz"],
    "gnome us": { ...REAL["x11-us"], gnome: true }, "gnome german": { ...REAL["x11-de"], gnome: true }, "gnome french": { ...REAL["x11-fr"], gnome: true }, "gnome czech": { ...REAL["x11-cz"], gnome: true },
  },
};

function context(platform: Platform, change: Partial<StyleContext> = {}): StyleContext {
  return { platform, layout: US, portal: false, workspaces: ["1", "2", "3", "4"], leaderKeys: [], ...change };
}

const pick = (style: StyleId, modifier: StyleModifier = "Alt"): StyleChoice => ({ style, modifier });

const said = ({ parts }: StyleNote) => parts.flat().join("");

function keys(choice: StyleChoice, where: StyleContext): Record<string, string> {
  return Object.fromEntries(styleKeys(choice, where).filter((key) => key.group !== "Service mode").map((key) => [key.command, key.chord]));
}

describe("key styles", () => {
  it.each([
    ["nimble", ["Alt+J", "Alt+K", "Alt+I", "Alt+L"], { "toggle-layout": "Alt+T", "cycle-layout": "Alt+Slash", "toggle-fullscreen": "Alt+F", "toggle-float": "Alt+X", balance: "Alt+0" }],
    ["vim", ["Alt+H", "Alt+J", "Alt+K", "Alt+L"], { "toggle-layout": "Alt+Slash", "cycle-layout": "Alt+T", "toggle-fullscreen": "Alt+Shift+F", "toggle-float": "Alt+Shift+Space", balance: "Alt+Shift+Equal" }],
  ] as const)("gives %s its focus, move and layout keys", (style, focus, others) => {
    const bound = keys(pick(style), context("macos"));
    const directions = ["left", "down", "up", "right"];
    expect(directions.map((direction) => bound[`focus ${direction}`])).toEqual(focus);
    expect(directions.map((direction) => bound[`move ${direction}`])).toEqual(focus.map((chord) => chord.replace("Alt+", "Alt+Shift+")));
    expect(bound).toMatchObject({
      ...others,
      previous: "Alt+BracketLeft", next: "Alt+BracketRight", "resize shrink": "Alt+Minus", "resize grow": "Alt+Equal",
      "workspace-switch 1": "Alt+1", "workspace-send-and-follow 4": "Alt+Shift+4",
      "workspace-previous --no-wrap": "Alt+Comma", "workspace-next --no-wrap": "Alt+Period",
      "workspace-send-previous --no-wrap": "Alt+Shift+Comma", "workspace-send-next --no-wrap": "Alt+Shift+Period",
      "workspace-back": "Alt+Tab", "focus-display next": "Alt+O", "send-to-display next": "Alt+Shift+O",
      "choose-layout": "Alt+Shift+T", service: "Alt+Shift+Semicolon", "bar-focus": "Alt+B",
      "toggle-display-awake": "Alt+C", "toggle-nimble": "Alt+Backquote", "show-keys": "Alt+Shift+Slash",
    });
  });

  it("gives each Workspace its label's keys, or the next free number when the style uses them", () => {
    const labelled = { workspaces: ["Code", "Mail", "Web"], labels: ["T", "M", "3"] };
    expect(keys(pick("nimble"), context("macos", labelled))).toMatchObject({
      "toggle-layout": "Alt+T", "workspace-switch Code": "Alt+1", "workspace-send-and-follow Code": "Alt+Shift+1",
      "workspace-switch Mail": "Alt+M", "workspace-send-and-follow Mail": "Alt+Shift+M", "workspace-switch Web": "Alt+3",
    });
    expect(keys(pick("scrolling"), context("macos", { ...labelled, labels: ["S", "M", "3"] }))).toMatchObject({
      "workspace-switch Code": "Alt+S", "workspace-send-and-follow Code": "Control+Alt+S",
    });
  });

  it("keeps the user's own key on a label's letter and moves label keys between styles", () => {
    const where = context("macos", { workspaces: ["Code", "Mail"], labels: ["M", "2"] });
    const start = applyStyle({ shortcuts: { direct: { "Alt+M": "make-main" } } }, planStyle(pick("nimble"), where, { shortcuts: { direct: { "Alt+M": "make-main" } } }), where);
    expect(start.shortcuts?.direct).toMatchObject({ "Alt+M": "make-main", "Alt+1": "workspace-switch Code", "Alt+Shift+1": "workspace-send-and-follow Code" });
    const current = currentStyle(start, where);
    expect(current).toEqual(pick("nimble"));
    const hyper = applyStyle(start, planStyle(pick("nimble", HYPER), where, start, current), where);
    const switches = Object.entries(hyper.shortcuts?.direct ?? {}).filter(([, value]) => value === "workspace-switch Code").map(([chord]) => chord);
    expect(switches).toEqual(["Control+Alt+Super+M"]);
  });

  it("keeps a Workspace key on a letter that is no label, which may be the user's own", () => {
    const where = context("macos", { workspaces: ["Code"], labels: ["M"] });
    const start = applyStyle(null, planStyle(pick("nimble"), where), where);
    const own = { shortcuts: { ...start.shortcuts, direct: { ...start.shortcuts?.direct, "Alt+G": "workspace-switch Code" } } };
    const hyper = applyStyle(own, planStyle(pick("nimble", HYPER), where, own, pick("nimble")), where);
    expect(hyper.shortcuts?.direct).toMatchObject({ "Alt+G": "workspace-switch Code", "Control+Alt+Super+M": "workspace-switch Code" });
  });

  it("moves with Control in Scrolling, and keeps Shift where Control is taken", () => {
    const mac = keys(pick("scrolling"), context("macos"));
    expect(mac).toMatchObject({
      "move left": "Control+Alt+H", "workspace-send-and-follow 1": "Control+Alt+1", "workspace-send-next --no-wrap": "Alt+Shift+Period",
      "column take-in": "Alt+BracketLeft", "column take-out": "Alt+BracketRight", "column cycle-width": "Alt+R", "column maximise": "Alt+F", "column centre": "Alt+C",
      "workspace-previous --no-wrap": "Alt+PageUp", "workspace-next --no-wrap": "Alt+PageDown",
      "focus-display left": "Alt+Shift+H", "send-to-display right": "Control+Alt+Shift+L",
    });
    expect(mac["toggle-layout"]).toBeUndefined();
    expect(mac["toggle-display-awake"]).toBeUndefined();
    expect(keys(pick("scrolling", HYPER), context("macos"))).toMatchObject({
      "move left": "Control+Alt+Shift+Super+H", "workspace-previous --no-wrap": "Control+Alt+Super+U", "focus-display next": "Control+Alt+Super+O",
    });
    expect(keys(pick("scrolling"), context("windows"))).toMatchObject({ "move left": "Alt+Shift+H", "workspace-next --no-wrap": "Alt+I", "send-to-display next": "Alt+Shift+O" });
    expect(keys(pick("scrolling"), context("linux"))).toMatchObject({ "move left": "Control+Alt+H", "workspace-previous --no-wrap": "Alt+U" });
  });

  it("leaves out the Workspace bar keys on Windows and goes back with Alt and the backtick", () => {
    const bound = keys(pick("nimble"), context("windows"));
    expect(bound["choose-layout"]).toBeUndefined();
    expect(bound["bar-focus"]).toBeUndefined();
    expect(bound["toggle-nimble"]).toBeUndefined();
    expect(bound["workspace-back"]).toBe("Alt+Backquote");
  });

  it("puts the same commands in service mode for every tiling style", () => {
    for (const style of TILING_STYLES) {
      const service = Object.fromEntries(styleKeys(pick(style), context("macos")).filter((key) => key.group === "Service mode").map((key) => [key.chord, key.command]));
      expect(service).toMatchObject({
        T: "layout tiles", D: "layout split", M: "layout main-and-stack", A: "layout accordion", S: "layout scrolling", Z: "layout zones", R: "balance", F: "flatten",
        Backspace: "close-others", P: "pause", Minus: "resize shrink --stay", Equal: "resize grow --stay",
        [style === "nimble" ? "I" : "K"]: "join up",
      });
    }
  });

  it("snaps with arrows, and changes what each system already uses", () => {
    const snap = pick("snap", "Control+Alt");
    expect(keys(snap, context("macos"))).toMatchObject({
      "snap left": "Control+Alt+ArrowLeft", "snap maximise": "Control+Alt+Enter", "snap top-right": "Control+Alt+I", "snap right-two-thirds": "Control+Alt+T",
      "snap grow": "Control+Alt+Equal", "snap restore": "Control+Alt+Backspace", "snap next-display": "Control+Alt+Super+ArrowRight",
    });
    expect(keys(snap, context("windows", { layout: GERMAN }))).toMatchObject({
      "snap left": "Control+Alt+ArrowLeft", "snap top-left": "Control+Alt+Shift+U", "snap centre": "Control+Alt+Shift+C",
      "snap shrink": "Control+Alt+PageDown", "snap grow": "Control+Alt+PageUp", "snap next-display": "Control+Alt+Shift+ArrowRight",
    });
    expect(keys(snap, context("windows"))).toMatchObject({ "snap top-left": "Control+Alt+U", "snap grow": "Control+Alt+Equal" });
    expect(keys(snap, context("linux", { layout: { ...US, gnome: true } }))).toMatchObject({
      "snap left": "Control+Alt+H", "snap bottom": "Control+Alt+PageDown", "snap top": "Control+Alt+PageUp", "snap right": "Control+Alt+L",
      "snap right-two-thirds": "Control+Alt+Shift+T", "snap previous-display": "Control+Alt+Shift+H",
    });
  });

  it.each(["macos", "windows", "linux"] as const)("never uses one physical key twice on %s", (platform) => {
    for (const [name, layout] of Object.entries(LAYOUTS[platform])) {
      for (const style of [...TILING_STYLES, "snap"] as StyleId[]) {
        for (const modifier of modifiersFor(platform, style)) {
          const { bound, skipped } = planStyle({ style, modifier }, context(platform, { layout, workspaces: NINE }));
          const ids = bound.map((key) => `${key.group === "Service mode"} ${placeId(key.chord, layout)}`);
          expect(new Set(ids).size, `${name} ${style} ${modifier}`).toBe(ids.length);
          expect(skipped.every(({ reason }) => reason), `${name} ${style} ${modifier}`).toBe(true);
        }
      }
    }
  });

  it("binds Undo and Redo layout change to the style's modifier with Z and Shift+Z in every tiling style", () => {
    for (const platform of ["macos", "windows", "linux"] as const) {
      for (const style of TILING_STYLES) {
        for (const modifier of modifiersFor(platform, style)) {
          const bound = keys(pick(style, modifier), context(platform, { workspaces: NINE }));
          expect(bound, `${platform} ${style} ${modifier}`).toMatchObject({ undo: joinChord(`${modifier}+Z`), redo: joinChord(`${modifier}+Shift+Z`) });
        }
      }
    }
    const { bound } = planStyle(pick("nimble"), context("macos"));
    expect(bound.filter(({ command }) => command === "undo" || command === "redo").map(({ label }) => label))
      .toEqual(["Undo layout change", "Redo layout change"]);
  });

  it("binds the chords the Rust shortcut tests check on each platform", async () => {
    const chords = Object.fromEntries((["macos", "windows", "linux"] as const).map((platform) => [platform, Object.fromEntries(
      Object.entries(LAYOUTS[platform]).flatMap(([name, layout]) => ([...TILING_STYLES, "snap"] as StyleId[]).flatMap((style) => modifiersFor(platform, style).map((modifier) => {
        const { bound } = planStyle({ style, modifier }, context(platform, { layout, workspaces: NINE }));
        const list = (service: boolean) => bound.filter((key) => (key.group === "Service mode") === service).map(({ chord }) => chord).join(" ");
        return [`${name} ${style} ${modifier}`, { direct: list(false), service: list(true) }];
      }))),
    )]));
    await expect(`${JSON.stringify(chords, null, 2)}\n`).toMatchFileSnapshot("../test/styleChords.json");
  });

  it("moves a key to a spare one when another key sits on the same physical key", () => {
    const german = context("linux", { layout: REAL["x11-de"], workspaces: NINE });
    const bound = keys(pick("nimble"), german);
    expect(REAL["x11-de"].places.Slash).toBe(REAL["x11-de"].places["7"]);
    expect(bound).toMatchObject({ "workspace-switch 7": "Alt+7", "cycle-layout": "Alt+N", "resize grow": "Alt+Equal", balance: "Alt+Shift+0" });
    const { skipped } = planStyle(pick("nimble"), german);
    expect(skipped.find(({ command }) => command === "previous")).toMatchObject({ by: "keyboard", reason: "Same key as Go to 8 on your keyboard" });
    expect(skipped.find(({ command }) => command === "workspace-back")?.reason).toBe("Your keyboard has no key for this");
  });

  it("opens the key list with the question mark’s own key, and only calls that shortcut a question mark", () => {
    const shown = (platform: Platform, name: string) => {
      const where = context(platform, { layout: LAYOUTS[platform][name], workspaces: NINE });
      const { bound } = planStyle(pick("nimble"), where);
      return { chord: bound.find(({ command }) => command === "show-keys")?.chord, caps: helpCaps(bound, platform, where.layout), where, bound };
    };
    expect(shown("linux", "german").chord).toBe("Alt+Shift+Backslash");
    expect(shown("windows", "german").chord).toBe("Alt+Shift+BracketLeft");
    for (const [platform, name] of [["linux", "french"], ["linux", "czech"], ["windows", "french"], ["windows", "czech"]] as const) {
      const { chord, caps, where, bound } = shown(platform, name);
      expect(where.layout.question).toBe("Comma");
      expect(chord, `${platform} ${name}`).not.toBe("Alt+Shift+Comma");
      expect(caps).not.toContain("?");
      const send = bound.find(({ chord: each }) => each === "Alt+Shift+Comma");
      expect(send?.command).toMatch(/^workspace-send-previous/);
      expect(chordCaps("Alt+Shift+Comma", platform, where.layout, false, send?.command)).toEqual(["Alt", "Shift", ","]);
    }
    expect(helpCaps([], "macos", US)).toBeNull();
  });

  it("names no other app in the styles", () => {
    expect(Object.keys(STYLE_NAMES)).toEqual(["nimble", "vim", "scrolling", "snap", "none"]);
    expect([...Object.values(STYLE_NAMES), ...Object.values(STYLE_HINTS)].join(" ")).not.toMatch(/i3|yabai|AeroSpace|niri|Rectangle|Magnet|Hyprland/i);
  });

  it("skips the keys the system, a leader or the keyboard can’t give, with a reason", () => {
    const plan = planStyle(pick("nimble"), context("linux", { layout: { ...US, gnome: true, missing: ["Semicolon", "Quote", "Backslash", "Backspace"] }, leaderKeys: [{ name: "Main", key: "Alt+O" }] }));
    const outside = plan.skipped.filter((key) => key.group !== "Service mode");
    const reasons = Object.fromEntries(outside.map((key) => [key.command, key.reason]));
    expect(reasons).toEqual({
      "workspace-back": "Switches windows of one app", "focus-display next": "Opens your Main menu", service: "Your keyboard has no key for this",
    });
    const inside = plan.skipped.filter((key) => key.group === "Service mode");
    expect(inside).toHaveLength(16);
    expect(new Set(inside.map(({ reason }) => reason))).toEqual(new Set(["Service mode has no key"]));
  });

  it("skips a service key the keyboard doesn’t have", () => {
    const french = planStyle(pick("nimble"), context("windows", { layout: REAL["windows-fr"] }));
    expect(REAL["windows-fr"].missing).toEqual(["Minus"]);
    expect(french.skipped.find(({ command }) => command === "resize shrink --stay")).toMatchObject({ group: "Service mode", by: "keyboard", reason: "Your keyboard has no key for this" });
    expect(french.bound.some(({ command }) => command === "resize grow --stay")).toBe(true);
  });

  it("skips service mode where the desktop passes no plain letters", () => {
    const plan = planStyle(pick("vim"), context("linux", { portal: true }));
    expect(plan.bound.some((key) => key.group === "Service mode" || key.command === "service")).toBe(false);
    expect(plan.skipped.find((key) => key.command === "service")?.reason).toMatch(/Wayland/);
  });

  it("picks Control and Option where Option types characters", () => {
    expect(defaultModifier("macos", US)).toBe("Alt");
    expect(defaultModifier("macos", GERMAN)).toBe("Control+Alt");
    expect(defaultModifier("windows", GERMAN)).toBe("Alt");
    expect(styleNotes(pick("nimble"), context("macos", { layout: GERMAN }))).toContainEqual(expect.objectContaining({ tone: "warn" }));
    expect(said(styleNotes(pick("nimble"), context("macos"))[0])).toMatch(/⌥I and ⌥` normally start accents/);
    expect(said(styleNotes(pick("scrolling"), context("macos"))[0])).toBe("⌥` normally starts an accent. Nimble uses it to show or hide its window. ⌥U and ⌥I also start accents, so previous and next Workspace use Page Up and Page Down.");
    expect(said(styleNotes(pick("vim"), context("windows"))[0])).toMatch(/open menus with Alt and a letter/);
    expect(said(styleNotes(pick("snap", "Control+Alt"), context("windows", { layout: GERMAN }))[0])).toMatch(/every letter adds Shift/);
  });

  it("shows the key list as a question mark wherever that sits", () => {
    expect(chordCaps("Alt+Shift+Slash", "macos", US, false, "show-keys")).toEqual(["⌥", "?"]);
    expect(keys(pick("nimble"), context("macos", { layout: GERMAN }))["show-keys"]).toBe("Alt+Shift+Minus");
    expect(chordCaps("Alt+Shift+Minus", "macos", GERMAN, false, "show-keys")).toEqual(["⌥", "?"]);
    expect(chordCaps("Control+Alt+Super+H", "macos", US, true)).toEqual(["Hyper", "H"]);
  });

  it("orders the keyboard tabs with the style’s modifier first and service mode last", () => {
    const layers = keyLayers(planStyle(pick("scrolling"), context("macos")), "Alt").map(({ id }) => id);
    expect(layers[0]).toBe("alt");
    expect(layers[layers.length - 1]).toBe("service");
    expect(layers).toContain("control+alt");
  });
});

describe("changing key style", () => {
  const where = context("macos");
  const nimble = pick("nimble");
  const saved = () => applyStyle(null, planStyle(nimble, where), where);

  it("recognises the saved style and its modifier", () => {
    expect(currentStyle(saved(), where)).toEqual(nimble);
    const hyper = pick("vim", HYPER);
    expect(currentStyle(applyStyle(null, planStyle(hyper, where), where), where)).toEqual(hyper);
    expect(currentStyle({ shortcuts: { direct: { "Alt+G": "balance" } } }, where)).toBeNull();
    expect(currentStyle(null, where)).toBeNull();
  });

  it("shows what is added, replaced, kept and removed, and replaces service mode too", () => {
    const settings = saved();
    const vim = planStyle(pick("vim"), where, settings, nimble);
    const changes = compareKeys(boundNow(settings, nimble, where), vim.bound);
    expect(changes.replaced.find((key) => key.command === "focus left")).toMatchObject({ chord: "Alt+H", was: { chord: "Alt+J" } });
    expect(changes.kept.map((key) => key.command)).toContain("focus right");
    const next = applyStyle(settings, vim, where);
    expect(next.shortcuts?.direct?.["Alt+I"]).toBeUndefined();
    expect(next.shortcuts?.service).toMatchObject({ H: "join left", K: "join up", T: "layout tiles" });
    expect(next.shortcuts?.service?.I).toBeUndefined();
    expect(currentStyle(next, where)).toEqual(pick("vim"));
    expect(compareKeys(boundNow(next, pick("vim"), where), vim.bound)).toMatchObject({ added: [], replaced: [], removed: [] });
  });

  it("keeps Same key again on Go back when the style changes", () => {
    const settings = setToggle(saved(), true, "macos");
    expect(toggleState(settings, "macos")).toBe("back");
    const next = applyStyle(settings, planStyle(pick("vim"), where, settings, nimble), where);
    expect(toggleState(next, "macos")).toBe("back");
    expect(currentStyle(next, where)).toEqual(pick("vim"));
  });

  it("keeps the user’s key on a clash, or moves its action to a free key when they give it up", () => {
    const settings = { ...saved(), shortcuts: { ...saved().shortcuts, direct: { ...saved().shortcuts?.direct, "Alt+H": { run: "echo hi" }, "Alt+G": "flatten" } } };
    const kept = planStyle(pick("vim"), where, settings, nimble);
    expect(kept.clashes).toEqual([{ id: chordId("Alt+H"), chord: "Alt+H", label: "Focus left", own: "Run echo hi" }]);
    expect(applyStyle(settings, kept, where).shortcuts?.direct).toMatchObject({ "Alt+H": { run: "echo hi" }, "Alt+G": "flatten" });
    const given = planStyle(pick("vim"), where, settings, nimble, new Set([chordId("Alt+H")]));
    const moved = given.clashes[0].movedTo;
    expect(moved).toBe("Alt+A");
    const direct = applyStyle(settings, given, where).shortcuts?.direct ?? {};
    expect(direct["Alt+H"]).toBe("focus left");
    expect(direct[moved ?? ""]).toEqual({ run: "echo hi" });
  });

  it("keeps both of the user’s keys when they share one physical key", () => {
    const german = context("linux", { layout: REAL["x11-de"] });
    expect(REAL["x11-de"].places.Equal).toBe(REAL["x11-de"].places["0"]);
    const settings: TilingSettings = { shortcuts: { direct: { "Alt+0": { run: "echo a" }, "Alt+Equal": { run: "echo b" } }, service: {} } };
    const own = (given?: ReadonlySet<string>) => Object.values(applyStyle(settings, planStyle(nimble, german, settings, null, given), german).shortcuts?.direct ?? {});
    const plan = planStyle(nimble, german, settings);
    expect(own()).toEqual(expect.arrayContaining([{ run: "echo a" }, { run: "echo b" }]));
    expect(own(new Set(plan.clashes.map(({ id }) => id)))).toEqual(expect.arrayContaining([{ run: "echo a" }, { run: "echo b" }]));
  });

  it("adds, replaces, keeps and removes service keys, and leaves the user’s own ones alone", () => {
    const base = saved();
    const settings: TilingSettings = { ...base, shortcuts: { ...base.shortcuts, service: { ...base.shortcuts?.service, X: "toggle-float" } } };
    const plan = planStyle(pick("vim"), where, settings, nimble);
    const changes = compareKeys(boundNow(settings, nimble, where), plan.bound);
    const service = (each: { group: string; command: string }[]) => each.filter(({ group }) => group === "Service mode").map(({ command }) => command);
    expect(service(changes.kept)).toEqual(expect.arrayContaining(["toggle-float", "layout tiles", "join right"]));
    expect(service(changes.replaced)).toEqual(["join left", "join down", "join up"]);
    expect(applyStyle(settings, plan, where).shortcuts?.service).toMatchObject({ X: "toggle-float", K: "join up" });
    const bare: TilingSettings = { shortcuts: { direct: base.shortcuts?.direct, service: { X: "toggle-float" } } };
    expect(service(compareKeys(boundNow(bare, nimble, where), planStyle(nimble, where, bare, nimble).bound).added)).toContain("layout tiles");
    expect(service(compareKeys(boundNow(settings, nimble, where), planStyle(pick("snap", "Control+Alt"), where, settings, nimble).bound).removed)).toContain("layout tiles");
  });

  it("asks about a clash in service mode, and moves the user’s action to a free letter", () => {
    const base = saved();
    const settings: TilingSettings = { ...base, shortcuts: { ...base.shortcuts, service: { ...base.shortcuts?.service, H: "toggle-float" } } };
    const plan = planStyle(pick("vim"), where, settings, nimble);
    const id = "service h";
    expect(plan.clashes).toEqual([{ id, chord: "H", label: "Join group left", own: "Floats or tiles the window", service: true }]);
    expect(applyStyle(settings, plan, where).shortcuts?.service).toMatchObject({ H: "toggle-float" });
    const given = planStyle(pick("vim"), where, settings, nimble, new Set([id]));
    const moved = given.clashes[0].movedTo ?? "";
    expect(applyStyle(settings, given, where).shortcuts?.service).toMatchObject({ H: "join left", [moved]: "toggle-float" });
    expect(given.bound.filter(({ group, chord }) => group === "Service mode" && chord === moved)).toHaveLength(1);
  });

  it("turns the Workspace shortcut layer back on when the style needs its keys", () => {
    const off = { shortcuts: { workspaceLayer: { enabled: false } } };
    expect(applyStyle(off, planStyle(nimble, where, off), where).shortcuts?.workspaceLayer?.enabled).toBe(true);
  });
});
