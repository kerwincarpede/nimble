import { describe, expect, it } from "vitest";
import type { KeyLayout, Platform } from "../runtime/types";
import { chordId } from "./keyBindings";
import {
  applyStyle, boundNow, chordCaps, compareKeys, currentStyle, defaultModifier, HYPER, keyLayers, modifiersFor, NO_LAYOUT, planStyle, styleKeys, styleNotes, STYLE_HINTS, STYLE_NAMES, TILING_STYLES,
  type StyleChoice, type StyleContext, type StyleId, type StyleModifier,
} from "./keyStyles";

const US: KeyLayout = { ...NO_LAYOUT, question: "Slash" };
const GERMAN: KeyLayout = { ...NO_LAYOUT, modifierTypes: true, question: "Minus", labels: { BracketLeft: "Ü", Slash: "-", Minus: "ß" } };

function context(platform: Platform, change: Partial<StyleContext> = {}): StyleContext {
  return { platform, layout: US, portal: false, workspaces: ["1", "2", "3", "4"], leaderKeys: [], ...change };
}

const pick = (style: StyleId, modifier: StyleModifier = "Alt"): StyleChoice => ({ style, modifier });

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
        T: "layout tiles", A: "layout accordion", S: "layout scrolling", Z: "layout zones", R: "balance", F: "flatten",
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

  it.each(["macos", "windows", "linux"] as const)("never uses one key twice on %s", (platform) => {
    for (const layout of [US, GERMAN, { ...US, gnome: true }]) {
      for (const style of [...TILING_STYLES, "snap"] as StyleId[]) {
        for (const modifier of modifiersFor(platform, style)) {
          const bound = styleKeys({ style, modifier }, context(platform, { layout, workspaces: ["1", "2", "3", "4", "5", "6", "7", "8", "9"] }));
          const ids = bound.map((key) => `${key.group === "Service mode"} ${chordId(key.chord)}`);
          expect(new Set(ids).size, `${platform} ${style} ${modifier}`).toBe(ids.length);
        }
      }
    }
  });

  it("names no other app in the styles", () => {
    expect(Object.keys(STYLE_NAMES)).toEqual(["nimble", "vim", "scrolling", "snap", "none"]);
    expect([...Object.values(STYLE_NAMES), ...Object.values(STYLE_HINTS)].join(" ")).not.toMatch(/i3|yabai|AeroSpace|niri|Rectangle|Magnet|Hyprland/i);
  });

  it("skips the keys the system, a leader or the keyboard can’t give, with a reason", () => {
    const plan = planStyle(pick("nimble"), context("linux", { layout: { ...US, gnome: true, missing: ["Semicolon"] }, leaderKeys: [{ name: "Main", key: "Alt+O" }] }));
    const reasons = Object.fromEntries(plan.skipped.map((key) => [key.command, key.reason]));
    expect(reasons).toEqual({
      "workspace-back": "Switches windows of one app", "focus-display next": "Opens your Main menu", service: "Your keyboard has no key for this",
    });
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
    expect(styleNotes(pick("nimble"), context("macos"))[0].text).toMatch(/⌥I and ⌥` normally start accents/);
    expect(styleNotes(pick("vim"), context("windows"))[0].text).toMatch(/open menus with Alt and a letter/);
    expect(styleNotes(pick("snap", "Control+Alt"), context("windows", { layout: GERMAN }))[0].text).toMatch(/every letter adds Shift/);
  });

  it("shows the key list as a question mark wherever that sits", () => {
    expect(chordCaps("Alt+Shift+Slash", "macos", US)).toEqual(["⌥", "?"]);
    expect(keys(pick("nimble"), context("macos", { layout: GERMAN }))["show-keys"]).toBe("Alt+Shift+Minus");
    expect(chordCaps("Alt+Shift+Minus", "macos", GERMAN)).toEqual(["⌥", "?"]);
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
  const saved = () => applyStyle(null, planStyle(nimble, where), null, where);

  it("recognises the saved style and its modifier", () => {
    expect(currentStyle(saved(), where)).toEqual(nimble);
    const hyper = pick("vim", HYPER);
    expect(currentStyle(applyStyle(null, planStyle(hyper, where), null, where), where)).toEqual(hyper);
    expect(currentStyle({ shortcuts: { direct: { "Alt+G": "balance" } } }, where)).toBeNull();
    expect(currentStyle(null, where)).toBeNull();
  });

  it("shows what is added, replaced, kept and removed, and replaces service mode too", () => {
    const settings = saved();
    const vim = planStyle(pick("vim"), where, settings, nimble);
    const changes = compareKeys(boundNow(settings, nimble, where), vim.bound);
    expect(changes.replaced.find((key) => key.command === "focus left")).toMatchObject({ chord: "Alt+H", was: { chord: "Alt+J" } });
    expect(changes.kept.map((key) => key.command)).toContain("focus right");
    const next = applyStyle(settings, vim, nimble, where);
    expect(next.shortcuts?.direct?.["Alt+I"]).toBeUndefined();
    expect(next.shortcuts?.service).toMatchObject({ H: "join left", K: "join up", T: "layout tiles" });
    expect(next.shortcuts?.service?.I).toBeUndefined();
    expect(currentStyle(next, where)).toEqual(pick("vim"));
    expect(compareKeys(boundNow(next, pick("vim"), where), vim.bound)).toMatchObject({ added: [], replaced: [], removed: [] });
  });

  it("keeps the user’s key on a clash, or moves its action to a free key when they give it up", () => {
    const settings = { ...saved(), shortcuts: { ...saved().shortcuts, direct: { ...saved().shortcuts?.direct, "Alt+H": { run: "echo hi" }, "Alt+G": "flatten" } } };
    const kept = planStyle(pick("vim"), where, settings, nimble);
    expect(kept.clashes).toEqual([{ chord: "Alt+H", label: "Focus left", own: "Run a command" }]);
    expect(applyStyle(settings, kept, nimble, where).shortcuts?.direct).toMatchObject({ "Alt+H": { run: "echo hi" }, "Alt+G": "flatten" });
    const given = planStyle(pick("vim"), where, settings, nimble, new Set([chordId("Alt+H")]));
    const moved = given.clashes[0].movedTo;
    expect(moved).toBe("Alt+A");
    const direct = applyStyle(settings, given, nimble, where).shortcuts?.direct ?? {};
    expect(direct["Alt+H"]).toBe("focus left");
    expect(direct[moved ?? ""]).toEqual({ run: "echo hi" });
  });

  it("turns the Workspace shortcut layer back on when the style needs its keys", () => {
    const off = { shortcuts: { workspaceLayer: { enabled: false } } };
    expect(applyStyle(off, planStyle(nimble, where, off), null, where).shortcuts?.workspaceLayer?.enabled).toBe(true);
  });
});
