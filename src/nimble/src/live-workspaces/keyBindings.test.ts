import { afterEach, describe, expect, it } from "vitest";
import {
  applyPlan, assess, bind, chordId, chordsFor, clearAll, commandPrefix, defaultToggleActive, describe as describeBinding, digitsOutOfOrder, offered,
  bindKey, parseDesk, refusedChords, setToggle, toggleState, rememberWorkspaceIds, workspaceName, workspaceRef, renumber, reservedBy, setWrap, shortChord, suggestions, unbind, wrapState, windowCells, windowHint, type KeyCell,
} from "./keyBindings";
import type { TilingSettings } from "./tiling";

const keys = (direct: Record<string, string | { run: string }>): TilingSettings => ({
  inner: 8, shortcuts: { direct, service: { R: "reload" } }, hooks: { deskChanged: "bar" },
});

describe("window command hints", () => {
  it("names the keys and units each system uses", () => {
    expect(windowHint("bar-focus", "macos")).toBe("Arrows move, Return switches, Esc leaves");
    expect(windowHint("bar-focus", "windows")).toBe("Arrows move, Enter switches, Esc leaves");
    expect(windowHint("bar-focus", "linux")).toBe("Arrows move, Enter switches, Esc leaves");
    expect(windowHint("resize grow", "macos")).toBe("By 50 points");
    expect(windowHint("resize shrink", "windows")).toBe("By 50 pixels");
    expect(windowHint("resize grow", "linux")).toBe("By 50 pixels");
  });
});

describe("reading Workspace commands", () => {
  it("reads both spellings, a name, and --no-wrap only on steps", () => {
    expect(parseDesk("workspace-switch My Code")).toEqual({ prefix: "workspace-", verb: "switch", workspace: "My Code", noWrap: false });
    expect(parseDesk(" desk-next  --no-wrap ")).toEqual({ prefix: "desk-", verb: "next", noWrap: true });
    expect(parseDesk("workspace-back")).toEqual({ prefix: "workspace-", verb: "back", noWrap: false });
    for (const bad of ["workspace-switch", "workspace-next 2", "workspace-back --no-wrap", "workspace-jump 1", "focus left"]) {
      expect(parseDesk(bad), bad).toBeNull();
    }
  });

  it("reads --toggle only on a switch with a name", () => {
    expect(parseDesk("workspace-switch --toggle My Code")).toEqual({ prefix: "workspace-", verb: "switch", workspace: "My Code", noWrap: false, toggle: true });
    expect(parseDesk("workspace-switch --toggle")).toBeNull();
    expect(parseDesk("workspace-send-and-follow --toggle Mail")?.toggle).toBeUndefined();
    expect(describeBinding("workspace-switch --toggle Mail")).toBe("switches to Mail, or goes back when already there");
  });

  it("sets Same key again on every Switch to it key and keeps it for new keys", () => {
    const settings = keys({ "Alt+1": "workspace-switch Code", "Alt+2": "workspace-switch Mail", "Alt+Shift+1": "workspace-send-and-follow Code" });
    expect(toggleState(settings)).toBe("stay");
    const back = setToggle(settings, true);
    expect(back.shortcuts?.direct).toEqual({ "Alt+1": "workspace-switch --toggle Code", "Alt+2": "workspace-switch --toggle Mail", "Alt+Shift+1": "workspace-send-and-follow Code" });
    expect(toggleState(back)).toBe("back");
    expect(bind(back, { kind: "switch", workspace: "Web" }, "Alt+3").shortcuts?.direct?.["Alt+3"]).toBe("workspace-switch --toggle Web");
    expect(toggleState(keys({ "Alt+1": "workspace-switch --toggle Code", "Alt+2": "workspace-switch Mail" }))).toBe("mixed");
    expect(toggleState(keys({ "Alt+O": "focus-display next" }))).toBeNull();
    expect(setToggle(back, false).shortcuts?.direct).toEqual(settings.shortcuts?.direct);
  });

  it("treats every spelling of a chord as one key", () => {
    expect(chordId("Option+KeyJ")).toBe(chordId("Alt+J"));
    expect(chordId("Shift+Alt+Digit1")).toBe(chordId("Alt+Shift+1"));
    expect(chordId("Hyper+K")).toBe(chordId("Control+Alt+Shift+Super+K"));
    expect(chordId("Cmd+Comma")).toBe("super+,");
    expect(shortChord("Alt+Shift+Digit1")).toBe("Alt+Shift+1");
    expect(shortChord("Alt+KeyJ")).toBe("Alt+J");
    expect(shortChord("Alt+Comma")).toBe("Alt+Comma");
  });

  it("describes what a key does today", () => {
    expect(describeBinding("focus left")).toBe("focuses the window to the left");
    expect(describeBinding("workspace-send-and-follow Mail")).toBe("sends the window to Mail and follows");
    expect(describeBinding({ run: "open -a Terminal" })).toBe("runs a command");
    expect(describeBinding("toggle-layout")).toBe("switches between Tiles and Accordion");
    expect(describeBinding("focus-display up")).toBe("focuses the display above");
    expect(describeBinding("send-to-display down")).toBe("sends the window to the display below");
  });
});

describe("cells", () => {
  const settings = keys({
    "Alt+1": "workspace-switch Code", "Alt+F1": "workspace-switch Code", "Alt+Shift+1": "workspace-send-and-follow Code",
    "Alt+J": "focus left", "Alt+Period": "workspace-next --no-wrap", "Alt+Return": { run: "open -a Terminal" },
  });

  it("finds each cell's chords", () => {
    expect(chordsFor(settings, { kind: "switch", workspace: "Code" })).toEqual(["Alt+1", "Alt+F1"]);
    expect(chordsFor(settings, { kind: "send", workspace: "Code" })).toEqual(["Alt+Shift+1"]);
    expect(chordsFor(settings, { kind: "next" })).toEqual(["Alt+Period"]);
    expect(chordsFor(null, { kind: "back" })).toEqual([]);
  });

  it("refuses chords without a modifier, reserved by the system or a Leader Cut's", () => {
    const cell = { kind: "switch" as const, workspace: "Mail" };
    expect(assess(settings, cell, "J", [], "macos")).toEqual({ kind: "refused", message: "Keys need a modifier, such as ⌥ or ⌃." });
    expect(assess(settings, cell, "J", [], "windows")).toEqual({ kind: "refused", message: "Keys need a modifier, such as Alt or Ctrl." });
    expect(assess(settings, cell, "Super+Tab", [], "macos")).toEqual({ kind: "refused", message: "macOS keeps ⌘ Tab. Pick another." });
    expect(reservedBy("Alt+Tab", "windows")).toContain("Windows keeps");
    expect(reservedBy("Alt+Tab", "macos")).toBeNull();
    expect(reservedBy("Alt+Space", "windows")).toContain("Windows keeps Alt+Space");
    expect(reservedBy("Alt+Space", "linux")).toContain("Your desktop keeps Alt+Space");
    expect(reservedBy("Super+E", "windows")).toBe("Windows keeps Windows-key shortcuts. Pick another.");
    expect(reservedBy("Super+E", "linux")).toBeNull();
    expect(reservedBy("Alt+Space", "macos")).toBeNull();
    expect(assess(settings, cell, "Alt+Space", [{ name: "Main", key: "Option+Space" }], "macos"))
      .toEqual({ kind: "refused", message: "The Main Leader Cut opens with this key. Pick another." });
  });

  it("names a clash with another Nimble key and knows a cell's own chord", () => {
    expect(assess(settings, { kind: "switch", workspace: "Mail" }, "Option+KeyJ", [], "macos"))
      .toEqual({ kind: "clash", chord: "Alt+J", does: "focuses the window to the left" });
    expect(assess(settings, { kind: "switch", workspace: "Code" }, "Alt+Digit1", [], "macos")).toEqual({ kind: "same" });
    expect(assess(settings, { kind: "switch", workspace: "Mail" }, "Alt+2", [], "macos")).toEqual({ kind: "ok" });
  });

  it("binds and clears a cell without touching other keys", () => {
    const bound = bind(settings, { kind: "switch", workspace: "Code" }, "Alt+C");
    expect(bound.shortcuts?.direct).toEqual({
      "Alt+Shift+1": "workspace-send-and-follow Code", "Alt+J": "focus left", "Alt+Period": "workspace-next --no-wrap",
      "Alt+Return": { run: "open -a Terminal" }, "Alt+C": "workspace-switch Code",
    });
    expect(bound.shortcuts?.service).toEqual({ R: "reload" });
    expect(bound.hooks).toEqual({ deskChanged: "bar" });
    expect(bound.inner).toBe(8);
    const moved = bind(settings, { kind: "switch", workspace: "Mail" }, "Option+KeyJ");
    expect(moved.shortcuts?.direct?.["Alt+J"]).toBe("workspace-switch Mail");
    expect(Object.keys(moved.shortcuts?.direct ?? {})).not.toContain("Option+KeyJ");
    const cleared = unbind(settings, { kind: "switch", workspace: "Code" });
    expect(Object.keys(cleared.shortcuts?.direct ?? {})).toEqual(["Alt+Shift+1", "Alt+J", "Alt+Period", "Alt+Return"]);
    expect(clearAll(settings, ["Code"]).shortcuts?.direct).toEqual({ "Alt+J": "focus left", "Alt+Return": { run: "open -a Terminal" } });
  });

  it("writes new commands in the spelling the file uses", () => {
    const legacy = keys({ "Alt+1": "desk-switch 1" });
    expect(commandPrefix(legacy)).toBe("desk-");
    expect(commandPrefix(keys({ "Alt+1": "desk-switch 1", "Alt+2": "workspace-switch 2" }))).toBe("workspace-");
    expect(commandPrefix(null)).toBe("workspace-");
    expect(bind(legacy, { kind: "previous" }, "Alt+Comma").shortcuts?.direct?.["Alt+Comma"]).toBe("desk-previous --no-wrap");
    expect(bind(legacy, { kind: "next" }, "Alt+Period", false).shortcuts?.direct?.["Alt+Period"]).toBe("desk-next");
  });

  it("sets stop or wrap on both steps at once", () => {
    const steps = keys({ "Alt+Comma": "desk-previous", "Alt+Period": "workspace-next --no-wrap", "Alt+J": "focus left" });
    expect(wrapState(steps)).toBe("mixed");
    expect(wrapState(setWrap(steps, true))).toBe("stop");
    expect(setWrap(steps, false).shortcuts?.direct).toEqual({ "Alt+Comma": "desk-previous", "Alt+Period": "workspace-next", "Alt+J": "focus left" });
    expect(wrapState(keys({}))).toBeNull();
  });
});

describe("suggested keys and digits", () => {
  it("fills only empty cells and lists every suggestion it skips", () => {
    const settings = keys({ "Alt+2": "focus right", "Alt+1": "workspace-switch Code" });
    const plan = suggestions(settings, ["Code", "Web"], [{ name: "Main", key: "Alt+Comma" }], "windows");
    expect(plan).toEqual([
      { cell: { kind: "send", workspace: "Code" }, chord: "Alt+Shift+1" },
      { cell: { kind: "switch", workspace: "Web" }, chord: "Alt+2", skipped: "Already focuses the window to the right." },
      { cell: { kind: "send", workspace: "Web" }, chord: "Alt+Shift+2" },
      { cell: { kind: "previous" }, chord: "Alt+Comma", skipped: "The Main Leader Cut opens with this key. Pick another." },
      { cell: { kind: "next" }, chord: "Alt+Period" },
      { cell: { kind: "back" }, chord: "Alt+Backquote" },
    ]);
    expect(applyPlan(settings, plan, true, [], "windows").shortcuts?.direct).toEqual({
      "Alt+2": "focus right", "Alt+1": "workspace-switch Code", "Alt+Shift+1": "workspace-send-and-follow Code",
      "Alt+Shift+2": "workspace-send-and-follow Web", "Alt+Period": "workspace-next --no-wrap", "Alt+Backquote": "workspace-back",
    });
  });

  it("renumbers digit keys to the list order, keeping modifiers and other keys", () => {
    const settings = keys({
      "Alt+2": "workspace-switch Code", "Alt+Shift+2": "workspace-send-and-follow Code",
      "Alt+1": "workspace-switch Web", "Alt+Digit3": "workspace-switch Mail", "Alt+J": "focus left",
    });
    expect(digitsOutOfOrder(settings, ["Code", "Web", "Mail"])).toBe(true);
    const { settings: renumbered, skipped } = renumber(settings, ["Code", "Web", "Mail"]);
    expect(skipped).toEqual([]);
    expect(renumbered.shortcuts?.direct).toEqual({
      "Alt+Digit3": "workspace-switch Mail", "Alt+J": "focus left",
      "Alt+1": "workspace-switch Code", "Alt+Shift+1": "workspace-send-and-follow Code", "Alt+2": "workspace-switch Web",
    });
    expect(digitsOutOfOrder(renumbered, ["Code", "Web", "Mail"])).toBe(false);
    const blocked = renumber(keys({ "Alt+2": "workspace-switch Code", "Alt+1": "focus left" }), ["Code"]);
    expect(blocked.settings.shortcuts?.direct).toEqual({ "Alt+1": "focus left", "Alt+2": "workspace-switch Code" });
    const original = { "Alt+2": "workspace-switch Code", "Alt+3": "workspace-switch Mail" };
    const layer = renumber({ shortcuts: { direct: original, workspaceLayer: {
      items: [{ type: "submenu", key: "1", label: "Tools", items: [] }],
    } } }, ["Code", "Mail"]);
    expect(layer.settings.shortcuts?.direct).toEqual(original);
    expect(layer.skipped).toMatchObject([
      { chord: "Alt+1", skipped: "Used by an action in Workspace shortcuts." },
      { chord: "Alt+2", skipped: "Already switches to Code." },
    ]);
    expect(blocked.skipped[0].skipped).toBe("Already focuses the window to the left.");
  });

  it("matches digit keys to labels, or the next free number when a label's key is taken", () => {
    const settings = keys({
      "Alt+1": "workspace-switch Code", "Alt+Shift+1": "workspace-send-and-follow Code",
      "Alt+3": "workspace-switch Mail", "Alt+2": "workspace-switch Web", "Alt+M": "make-main", "Alt+J": "cycle-layout",
    });
    const names = ["Code", "Mail", "Web"];
    const labels = ["T", "M", "3"];
    expect(digitsOutOfOrder(settings, names, "macos", labels)).toBe(true);
    const { settings: matched, skipped } = renumber(settings, names, "macos", labels);
    expect(skipped).toEqual([]);
    expect(matched.shortcuts?.direct).toEqual({
      "Alt+M": "make-main", "Alt+J": "cycle-layout", "Alt+T": "workspace-switch Code", "Alt+Shift+T": "workspace-send-and-follow Code",
      "Alt+1": "workspace-switch Mail", "Alt+3": "workspace-switch Web",
    });
    expect(digitsOutOfOrder(matched, names, "macos", labels)).toBe(false);
  });

  it("suggests a label's keys, or a number no other label uses", () => {
    const plan = suggestions(keys({ "Alt+T": "toggle-layout", "Alt+J": "cycle-layout" }), ["Code", "Mail", "Web"], [], "macos", "workspace", ["T", "M", "1"]);
    expect(plan.filter(({ cell }) => cell.kind === "switch").map(({ chord }) => chord)).toEqual(["Alt+2", "Alt+M", "Alt+1"]);
  });

  it("lets a Workspace label take its letter from a bar panel, but from no other command", () => {
    const names = ["Code", "Mail"];
    const labels = ["1", "M"];
    const mail = { cell: { kind: "send" as const, workspace: "Mail" }, chord: "Alt+Shift+M" };
    const panel = keys({ "Alt+Shift+M": "bar-panel memory" });
    const plan = suggestions(panel, names, [], "macos", "workspace", labels);
    expect(plan).toContainEqual(mail);
    expect(applyPlan(panel, plan, true, [], "macos").shortcuts?.direct?.["Alt+Shift+M"]).toBe("workspace-send-and-follow Mail");
    expect(suggestions(keys({ "Alt+Shift+M": "flatten" }), names, [], "macos", "workspace", labels)).not.toContainEqual(mail);
    const numbered = keys({ "Alt+2": "workspace-switch Mail", "Alt+Shift+2": "workspace-send-and-follow Mail", "Alt+Shift+M": "bar-panel memory" });
    expect(renumber(numbered, names, "macos", labels).settings.shortcuts?.direct).toEqual({ "Alt+M": "workspace-switch Mail", "Alt+Shift+M": "workspace-send-and-follow Mail" });
  });

  it("finds the chord the system refused to register", () => {
    expect(refusedChords("Cannot register alt+Digit7: already in use")).toEqual([chordId("Alt+7")]);
    expect(refusedChords("Cannot register alt+Digit7, shift+alt+Digit7: HotKey already registered"))
      .toEqual([chordId("Alt+7"), chordId("Alt+Shift+7")]);
    expect(refusedChords("Unknown window command: x")).toEqual([]);
    expect(refusedChords(null)).toEqual([]);
  });
});

describe("window keys", () => {
  it("finds, binds and clears a window command without touching Workspace keys", () => {
    const settings = keys({ "Alt+J": "focus  left", "Alt+1": "workspace-switch Code" });
    const left: KeyCell = { kind: "window", command: "focus left" };
    expect(chordsFor(settings, left)).toEqual(["Alt+J"]);
    expect(windowCells()).toContainEqual({ kind: "window", command: "toggle-layout" });
    expect(assess(settings, left, "Alt+J", [], "macos")).toEqual({ kind: "same" });
    expect(assess(settings, left, "Alt+1", [], "macos")).toEqual({ kind: "clash", chord: "Alt+1", does: "switches to Code" });
    expect(bind(settings, left, "Alt+H").shortcuts?.direct).toEqual({ "Alt+1": "workspace-switch Code", "Alt+H": "focus left" });
    expect(unbind(settings, left).shortcuts?.direct).toEqual({ "Alt+1": "workspace-switch Code" });
    expect(clearAll(settings, ["Code"]).shortcuts?.direct).toEqual({ "Alt+J": "focus  left" });
  });

  it("suggests window keys for empty cells only", () => {
    const settings = keys({ "Alt+J": "focus down", "Alt+H": "workspace-switch Code" });
    const plan = suggestions(settings, ["Code"], [], "macos", "window");
    expect(plan.find((step) => step.chord === "Alt+J")).toBeUndefined();
    expect(plan[0]).toEqual({ cell: { kind: "window", command: "focus left" }, chord: "Alt+H", skipped: "Already switches to Code." });
    expect(applyPlan(settings, plan, true, [], "macos").shortcuts?.direct).toMatchObject({ "Alt+L": "focus right", "Alt+Shift+H": "move left", "Alt+Slash": "toggle-layout", "Alt+B": "bar-focus" });
  });

  it("leaves the Workspace bar's keyboard commands out where the bar cannot take the keyboard", () => {
    const suggested = (platform: "windows" | "linux", barTakesKeys?: boolean) => suggestions(keys({}), [], [], platform, "window", [], barTakesKeys)
      .some((step) => step.cell.kind === "window" && step.cell.command === "bar-focus");
    expect(suggested("windows")).toBe(false);
    expect(suggested("linux")).toBe(true);
    expect(suggested("linux", false)).toBe(false);
    expect(offered("choose-layout", false)).toBe(false);
    expect(offered("choose-layout", true)).toBe(true);
    expect(offered("toggle-layout", false)).toBe(true);
  });

  it("does not replace an Alt+C binding when suggesting display awake", () => {
    const settings = keys({ "Alt+C": { run: "open -a Calendar" } });
    const plan = suggestions(settings, [], [], "macos", "window");
    expect(plan).toContainEqual({
      cell: { kind: "window", command: "toggle-display-awake" }, chord: "Alt+C", skipped: "Already runs a command.",
    });
    expect(applyPlan(settings, plan, true, [], "macos").shortcuts?.direct?.["Alt+C"]).toEqual({ run: "open -a Calendar" });
  });

  it("preserves shortcuts added while suggested window keys were open", () => {
    const plan = suggestions(null, ["Code"], [], "macos", "window");
    const latest = keys({ "Option+H": "workspace-switch Code", "Alt+X": "toggle-layout" });
    const direct = applyPlan(latest, plan, true, [{ name: "Main", key: "Alt+J" }], "macos").shortcuts?.direct;
    expect(direct).toMatchObject({ "Option+H": "workspace-switch Code", "Alt+X": "toggle-layout", "Alt+L": "focus right" });
    expect(direct).not.toHaveProperty("Alt+H");
    expect(direct).not.toHaveProperty("Alt+Slash");
    expect(direct).not.toHaveProperty("Alt+J");
  });

  it("knows when the built-in Alt+Backquote key shows or hides Nimble", () => {
    expect(defaultToggleActive(keys({}), "macos")).toBe(true);
    expect(defaultToggleActive(null, "macos")).toBe(true);
    expect(defaultToggleActive(keys({}), "linux")).toBe(false);
    expect(defaultToggleActive(keys({ "Alt+N": "toggle-nimble" }), "macos")).toBe(false);
    expect(defaultToggleActive(keys({ "Option+`": "next" }), "macos")).toBe(false);
    expect(describeBinding("toggle-nimble")).toBe("shows or hides Nimble");
    expect(suggestions(keys({}), [], [], "macos", "window").some((step) => step.cell.kind === "window" && step.cell.command === "toggle-nimble")).toBe(false);
  });

  it("warns before another key takes the built-in Nimble key", () => {
    const toggle: KeyCell = { kind: "window", command: "toggle-nimble" };
    const next: KeyCell = { kind: "window", command: "next" };
    expect(assess(keys({}), next, "Alt+Backquote", [], "macos")).toEqual({ kind: "clash", chord: "Alt+Backquote", does: "shows or hides Nimble" });
    expect(assess(keys({}), next, "Alt+Backquote", [], "linux")).toEqual({ kind: "ok" });
    expect(assess(keys({}), toggle, "Alt+Backquote", [], "macos")).toEqual({ kind: "ok" });
    expect(assess(keys({ "Alt+N": "toggle-nimble" }), next, "Alt+Backquote", [], "macos")).toEqual({ kind: "ok" });
    expect(bind(keys({}), next, "Alt+Backquote").shortcuts?.direct).toEqual({ "Alt+Backquote": "next" });
  });

  it("suggests Alt+B for bar-focus and keeps a key the user already bound", () => {
    const empty = suggestions(keys({}), ["Code"], [], "macos", "window");
    expect(empty).toContainEqual({ cell: { kind: "window", command: "bar-focus" }, chord: "Alt+B" });
    expect(describeBinding("bar-focus")).toBe("moves the keyboard to the Workspace bar");
    const bound = keys({ "Alt+Shift+B": "bar-focus", "Alt+B": "workspace-switch Code" });
    expect(suggestions(bound, ["Code"], [], "macos", "window").some((step) => step.chord === "Alt+B")).toBe(false);
    const taken = keys({ "Alt+B": "workspace-switch Code" });
    expect(suggestions(taken, ["Code"], [], "macos", "window")).toContainEqual({
      cell: { kind: "window", command: "bar-focus" }, chord: "Alt+B", skipped: "Already switches to Code.",
    });
  });
});

describe("Workspace IDs in bindings", () => {
  afterEach(() => rememberWorkspaceIds([]));

  it("shows a binding's Workspace ID by its current name and saves new bindings by ID", () => {
    rememberWorkspaceIds([{ id: "dev-tools", name: "Tools" }, { name: "Mail" }]);
    expect(parseDesk("workspace-switch dev-tools")).toMatchObject({ verb: "switch", workspace: "Tools" });
    expect(parseDesk("workspace-switch Mail")).toMatchObject({ workspace: "Mail" });
    expect(describeBinding("workspace-send dev-tools")).toBe("sends the window to Tools");
    expect(workspaceName("gone")).toBe("gone");
    expect(workspaceRef("Tools")).toBe("dev-tools");
    expect(workspaceRef("Mail")).toBe("Mail");
    expect(Object.values(bindKey(null, "Tools", "3", "macos").shortcuts?.direct ?? {})).toContain("workspace-switch dev-tools");
  });
});
