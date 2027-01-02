import type { KeyboardEvent } from "react";
import { describe, expect, it } from "vitest";
import { rememberKeyLabels, rememberRecordedKeys } from "../app/keys";
import { unavailableTargets, type Platform } from "../runtime/types";
import keyLayouts from "../test/keyLayouts.json";
import type { Profile } from "../workspace/api";
import {
  HINT_RANGE,
  HOLD_RANGE,
  MODE_HELP,
  modeHelp,
  conflicts,
  countItems,
  holdsCommandModifier,
  leaderSummary,
  leadersProblem,
  menusOf,
  modeWord,
  quickKeys,
  recordedKey,
  suggestKey,
  suggestedTriggers,
  triggerHelp,
  triggerPhrase,
  triggerProblem,
  unusableKey,
  workspacePaths,
} from "./triggers";
import type { Leader, MenuItem, Trigger, TriggerMode } from "./types";

const TYPED: Record<"us" | "de" | "fr", Record<string, [types: string[], name: string | null]>> = {
  us: {
    KeyY: [["y", "Y"], "KeyY"], Slash: [["/", "?"], "Slash"], Semicolon: [[";", ":"], "Semicolon"],
  },
  de: {
    KeyY: [["z", "Z"], "KeyZ"], Slash: [["-", "_"], "Minus"], Semicolon: [["ö", "Ö"], null], Period: [[".", ":"], "Period"],
    Digit7: [["7", "/", "{"], "Digit7"], Minus: [["ß", "?", "\\"], null], Backslash: [["#", "'"], null],
    BracketRight: [["+", "*", "~"], null], Equal: [["Dead", "Dead"], null], IntlBackslash: [["<", ">", "|"], null],
  },
  fr: {
    KeyM: [[",", "?"], "Comma"], Semicolon: [["m", "M"], "KeyM"], Digit1: [["&", "1"], "Digit1"], Digit6: [["-", "6", "|"], "Minus"],
  },
};

type Mods = Partial<Pick<KeyboardEvent, "ctrlKey" | "altKey" | "shiftKey" | "metaKey" | "keyCode">>;

function press(code: string, mods: Mods = {}): KeyboardEvent {
  return { code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods } as KeyboardEvent;
}

const trigger = (key: string, mode: TriggerMode = "shortcut", holdMs = 300): Trigger => ({ key, mode, holdMs });
const action = (key: string, label = key): MenuItem => ({ type: "action", key, action: { id: key, label, targets: unavailableTargets() } });

function leader(id: string, key = "", items: MenuItem[] = [], mode: TriggerMode = "shortcut"): Leader {
  return { id, name: `Leader ${id}`, trigger: trigger(key, mode), helpMode: "delayed", helpDelayMs: 2000, items };
}

describe("recordedKey", () => {
  it("records Insert by the name macOS gives it", () => {
    const insert = { code: "Help", key: "Help", keyCode: 45, ctrlKey: true, altKey: true, shiftKey: false, metaKey: false };
    expect(recordedKey(insert, "shortcut", "macos")).toBe("Control+Alt+Insert");
  });

  it("records only bare native keys for tap and hold", () => {
    expect(recordedKey(press("Tab"), "tap", "windows")).toBe("Tab");
    expect(recordedKey(press("F12"), "hold", "windows")).toBe("F12");
    expect(recordedKey(press("MetaRight", { metaKey: true }), "tap", "windows")).toBe("MetaRight");
    expect(recordedKey(press("Space", { metaKey: true }), "tap", "windows")).toBeNull();
    expect(recordedKey(press("Tab", { ctrlKey: true }), "tap", "windows")).toBeNull();
    expect(recordedKey(press("Tab", { altKey: true }), "hold", "windows")).toBeNull();
    expect(recordedKey(press("Tab", { shiftKey: true }), "hold", "windows")).toBeNull();
    expect(recordedKey(press("KeyA"), "tap", "windows")).toBeNull();
    expect(recordedKey(press("F24"), "tap", "windows")).toBe("F24");
    expect(recordedKey(press("F25"), "tap", "windows")).toBeNull();
    expect(recordedKey(press("ControlRight", { ctrlKey: true }), "tap", "windows")).toBe("ControlRight");
    expect(recordedKey(press("AltRight", { altKey: true }), "hold", "windows")).toBe("AltRight");
    expect(recordedKey({ ...press("AltRight", { ctrlKey: true, altKey: true }), key: "AltGraph" }, "tap", "windows")).toBe("AltRight");
  });

  it("records a shortcut with its modifiers, ignoring modifiers alone", () => {
    expect(recordedKey(press("KeyK"), "shortcut", "windows")).toBe("KeyK");
    expect(recordedKey(press("KeyK", { ctrlKey: true, altKey: true, shiftKey: true, metaKey: true }), "shortcut", "windows")).toBe("Hyper+KeyK");
    expect(recordedKey(press("KeyK", { ctrlKey: true, altKey: true, shiftKey: true }), "shortcut", "windows")).toBe("Control+Alt+Shift+KeyK");
    expect(recordedKey(press("CapsLock"), "tap", "windows")).toBe("CapsLock");
    expect(recordedKey(press("Space", { altKey: true }), "shortcut", "windows")).toBe("Alt+Space");
    expect(recordedKey(press("ShiftLeft", { shiftKey: true }), "shortcut", "windows")).toBeNull();
    expect(recordedKey(press("MetaRight", { metaKey: true }), "shortcut", "windows")).toBeNull();
    expect(recordedKey(press("Unidentified"), "shortcut", "windows")).toBeNull();
    expect(recordedKey(press(""), "shortcut", "windows")).toBeNull();
  });

  it("asks for a modifier when a shortcut would take a typing key from every app", () => {
    const problem = (key: string, platform: Platform = "linux") => triggerProblem({ key, mode: "shortcut", holdMs: 300 }, platform);
    expect(problem("KeyK")).toBe("As a shortcut, K would stop working in every app. Hold Ctrl, Alt or Super with it.");
    expect(problem("Space", "windows")).toMatch(/Hold Ctrl, Alt or Win with it\.$/);
    expect(problem("Tab", "macos")).toMatch(/Hold ⌃, ⌥ or ⌘ with it\.$/);
    expect(problem("Shift+KeyK")).toMatch(/would stop working/);
    for (const key of ["F12", "Shift+F5", "Pause", "Numpad5", "PageUp", "Alt+Space", "Control+Alt+KeyK", "Hyper+KeyK", ""]) expect(problem(key), key).toBeNull();
  });

  it("records the key Windows registers when the layout moves it", () => {
    const held = { ctrlKey: true, altKey: true };
    const recorded = (code: string, keyCode: number, platform: Platform = "windows") => recordedKey(press(code, { ...held, keyCode }), "shortcut", platform);
    expect(recorded("KeyY", 90)).toBe("Control+Alt+KeyZ");
    expect(recorded("Semicolon", 77)).toBe("Control+Alt+KeyM");
    expect(recorded("BracketLeft", 186)).toBe("Control+Alt+Semicolon");
    expect(recorded("Digit1", 49)).toBe("Control+Alt+Digit1");
    expect(recorded("Numpad1", 97)).toBe("Control+Alt+Numpad1");
    expect(recorded("F1", 112)).toBe("Control+Alt+F1");
    expect(recorded("KeyY", 229)).toBe("Control+Alt+KeyY");
    expect(recorded("KeyY", 90, "macos")).toBe("Control+Alt+KeyY");
  });

  it("keeps a UK keyboard's backtick apart from its apostrophe on Windows", () => {
    const typed = (code: string, key: string, keyCode: number) => ({ ...press(code, { ctrlKey: true, altKey: true, keyCode }), key });
    const recorded = (code: string, key: string, keyCode: number) => recordedKey(typed(code, key, keyCode), "shortcut", "windows");
    expect(recorded("Quote", "'", 192)).toBe("Control+Alt+Backquote");
    expect(recorded("Backslash", "#", 222)).toBe("Control+Alt+Quote");
    expect(recorded("Backquote", "`", 223)).toBeNull();
    expect(unusableKey(typed("Backquote", "`", 223), "windows")).toBe("Nimble can't use the ` key in a shortcut. Press another key.");
    expect(recorded("Slash", "!", 223)).toBeNull();
  });

  it("records the name Linux grabs a key by", () => {
    const typed = (code: string, key: string) => ({ ...press(code, { ctrlKey: true, altKey: true }), key });
    const recorded = (code: string, key: string) => recordedKey(typed(code, key), "shortcut", "linux");
    rememberRecordedKeys(keyLayouts["x11-de"].recorded);
    expect(recorded("KeyY", "z")).toBe("Control+Alt+KeyZ");
    expect(recorded("Slash", "-")).toBe("Control+Alt+Minus");
    expect(recorded("F5", "F5")).toBe("Control+Alt+F5");
    expect(recorded("Semicolon", "ö")).toBeNull();
    expect(unusableKey(typed("Semicolon", "ö"), "linux")).toBe("Nimble can't use the ö key in a shortcut. Press another key.");
    expect(unusableKey(typed("Equal", "Dead"), "linux")).toBe("Nimble can't use that key in a shortcut. Press another key.");
    expect(unusableKey(typed("KeyY", "z"), "linux")).toBeNull();
    rememberRecordedKeys(keyLayouts["x11-fr"].recorded);
    expect(recorded("Digit1", "&")).toBe("Control+Alt+Digit1");
    expect(recorded("Semicolon", "m")).toBe("Control+Alt+KeyM");
  });

  describe("on Wayland", () => {
    const recorded = (code: string, key: string, mods: Mods = {}) => recordedKey({ ...press(code, { ctrlKey: true, altKey: true, ...mods }), key }, "shortcut", "linux");
    const refusal = (code: string, key: string) => unusableKey({ ...press(code), key }, "linux");
    const use = (...layouts: (keyof typeof TYPED)[]) => rememberRecordedKeys({}, Object.fromEntries(
      Object.keys(TYPED[layouts[0]]).map((code) => [code, layouts.map((layout) => {
        const [types, name] = TYPED[layout][code];
        return { types, name };
      })]),
    ));

    it("records the key a German keyboard types", () => {
      use("de");
      expect(recorded("KeyY", "z")).toBe("Control+Alt+KeyZ");
      expect(recorded("Slash", "-")).toBe("Control+Alt+Minus");
      expect(recorded("Period", ".")).toBe("Control+Alt+Period");
      expect(recorded("Digit7", "7")).toBe("Control+Alt+Digit7");
      expect(recorded("Space", " ")).toBe("Control+Alt+Space");
      expect(recorded("F5", "F5")).toBe("Control+Alt+F5");
      expect(recorded("Numpad1", "1")).toBe("Control+Alt+Numpad1");
    });

    it("records the key itself when Shift changes what it types", () => {
      use("us");
      expect(recorded("Slash", "?", { shiftKey: true })).toBe("Control+Alt+Shift+Slash");
      use("de");
      expect(recorded("Digit7", "/", { shiftKey: true })).toBe("Control+Alt+Shift+Digit7");
      expect(recorded("Slash", "_", { shiftKey: true })).toBe("Control+Alt+Shift+Minus");
    });

    it("says when a key can't be used in a shortcut", () => {
      use("de");
      for (const [code, key] of [["Semicolon", "ö"], ["Minus", "ß"], ["Backslash", "#"], ["BracketRight", "+"], ["IntlBackslash", "<"]]) {
        expect(recorded(code, key)).toBeNull();
        expect(refusal(code, key)).toBe(`Nimble can't use the ${key} key in a shortcut. Press another key.`);
      }
      expect(refusal("Equal", "Dead")).toBe("Nimble can't use that key in a shortcut. Press another key.");
      expect(refusal("KeyY", "z")).toBeNull();
    });

    it("records the keys a French keyboard types, and its digits without Shift", () => {
      use("fr");
      expect(recorded("KeyM", ",")).toBe("Control+Alt+Comma");
      expect(recorded("Semicolon", "m")).toBe("Control+Alt+KeyM");
      expect(recorded("Digit1", "&")).toBe("Control+Alt+Digit1");
      expect(recorded("Digit6", "-")).toBe("Control+Alt+Minus");
    });

    it("follows the layout in use when the keyboard has several", () => {
      use("us", "de");
      expect(recorded("KeyY", "y")).toBe("Control+Alt+KeyY");
      expect(recorded("KeyY", "z")).toBe("Control+Alt+KeyZ");
      expect(recorded("Slash", "/")).toBe("Control+Alt+Slash");
      expect(recorded("Slash", "-")).toBe("Control+Alt+Minus");
      expect(recorded("Semicolon", ";")).toBe("Control+Alt+Semicolon");
      expect(recorded("Semicolon", "ö")).toBeNull();
    });
  });

  it("records the letter typed on Linux when Nimble can't read the keyboard's keys", () => {
    const recorded = (code: string, key: string) => recordedKey({ ...press(code, { altKey: true }), key }, "shortcut", "linux");
    expect(recorded("KeyY", "z")).toBe("Alt+KeyZ");
    expect(recorded("KeyY", "Z")).toBe("Alt+KeyZ");
    expect(recorded("KeyA", "ф")).toBe("Alt+KeyA");
    expect(recorded("Digit1", "&")).toBe("Alt+Digit1");
    expect(recorded("Space", " ")).toBe("Alt+Space");
  });

  it("records Ctrl+Alt when a Windows keyboard reports it as AltGr", () => {
    const typed = { ...press("KeyQ", { keyCode: 81 }), getModifierState: (key: string) => key === "AltGraph" };
    expect(recordedKey(typed, "shortcut", "windows")).toBe("Control+Alt+KeyQ");
    expect(recordedKey(typed, "shortcut", "linux")).toBe("KeyQ");
    expect(holdsCommandModifier("Control+Alt+KeyQ")).toBe(true);
    expect(holdsCommandModifier("Hyper+KeyQ")).toBe(true);
    expect(holdsCommandModifier("Shift+KeyQ")).toBe(false);
    expect(holdsCommandModifier("KeyQ")).toBe(false);
  });
});

describe("triggerPhrase and modeWord", () => {
  it("says how a trigger is pressed on each platform", () => {
    expect(triggerPhrase(trigger(""), "macos")).toBe("No key yet");
    expect(triggerPhrase(trigger("MetaRight", "tap"), "macos")).toBe("Tap Right ⌘");
    expect(triggerPhrase(trigger("MetaRight", "tap"), "windows")).toBe("Tap Right Win");
    expect(triggerPhrase(trigger("Tab", "hold"), "linux")).toBe("Hold Tab");
    expect(triggerPhrase(trigger("MetaRight", "hold"), "macos")).toBe("Tap or hold Right ⌘");
    expect(triggerPhrase(trigger("AltRight", "hold"), "windows")).toBe("Tap or hold Right Alt");
    expect(triggerPhrase(trigger("Control+Alt+Space"), "macos")).toBe("⌃⌥Space");
    expect(triggerPhrase(trigger("Control+Alt+Space"), "windows")).toBe("Ctrl+Alt+Space");
  });

  it("says in a sentence how to use each kind of trigger", () => {
    expect(triggerHelp(trigger(""), "macos")).toBe("Give this leader a key to open its menu.");
    expect(triggerHelp(trigger("MetaRight", "tap"), "macos")).toBe("Tap Right ⌘ on its own to open this menu, then press a key below.");
    expect(triggerHelp(trigger("Tab", "hold", 300), "linux")).toBe("Hold Tab for 0.3 s to open this menu, then press a key below.");
    expect(triggerHelp(trigger("MetaRight", "hold", 300), "macos")).toBe("Tap Right ⌘, or hold it for 0.3 s, to open this menu, then press a key below.");
    expect(triggerHelp(trigger("Control+Alt+Space"), "windows")).toBe("Press Ctrl+Alt+Space to open this menu, then press a key below.");
    const hyper = { ...trigger("", "tap"), mode: "hyper" as const };
    expect(triggerHelp(hyper, "macos")).toBe("Hold Hyper and press a key below to run its shortcut or open its menu.");
    expect(triggerHelp(hyper, "macos", "⇪ Caps Lock")).toMatch(/^Hold ⇪ Caps Lock and press/);
  });

  it("names the mode for a leader's row", () => {
    expect(modeWord(trigger("Tab", "tap"))).toBe("Tap");
    expect(modeWord(trigger("Tab", "hold", 300))).toBe("Hold 0.3 s");
    expect(modeWord(trigger("Tab", "hold", 250))).toBe("Hold 0.25 s");
    expect(modeWord(trigger("ControlRight", "hold", 300))).toBe("Tap or hold");
    expect(modeWord(trigger("KeyK"))).toBe("Shortcut");
  });

  it("explains each mode and sets the fader ranges", () => {
    expect(Object.keys(MODE_HELP).sort()).toEqual(["hold", "hyper", "shortcut", "tap"]);
    expect(HOLD_RANGE.min).toBeLessThan(HOLD_RANGE.max);
    expect(modeHelp(trigger("Tab", "hold"))).toBe(MODE_HELP.hold);
    expect(modeHelp(trigger("MetaRight", "tap"))).toBe(MODE_HELP.tap);
    expect(modeHelp(trigger("MetaRight", "hold"))).toBe("Tap the key, or hold it, to open the menu. Press another key with it straight away and it works as normal.");
    expect(HINT_RANGE.min).toBeLessThan(HINT_RANGE.max);
  });
});

describe("Hyper shortcuts", () => {
  const hyper = (items: MenuItem[]) => leader("hyper", "Hyper", items, "hyper");

  it("describes holding Hyper without requiring a recorded trigger", () => {
    expect(triggerPhrase(trigger("Hyper", "hyper"), "macos")).toBe("Hyper");
    expect(modeWord(trigger("Hyper", "hyper"))).toBe("Hold Hyper + key");
    expect(triggerProblem(trigger("Hyper", "hyper"), "macos")).toBeNull();
    expect(leadersProblem([hyper([action("k")])], "macos")).toBeNull();
  });

  it("detects collisions with ordinary leader shortcuts for either modifier set", () => {
    expect(conflicts([hyper([action("k")]), leader("other", "Hyper+KeyK")])).toEqual(new Set(["hyper", "other"]));
    expect(conflicts([hyper([action("k")]), leader("other", "Control+Alt+Super+KeyK")])).toEqual(new Set(["hyper", "other"]));
    expect(conflicts([hyper([action("k"), action("K")])])).toEqual(new Set(["hyper"]));
    rememberKeyLabels({ Q: "A" }, { A: "Q" });
    expect(conflicts([hyper([action("a")]), leader("other", "Hyper+KeyQ")])).toEqual(new Set(["hyper", "other"]));
    expect(conflicts([hyper([action("a")]), leader("other", "Hyper+KeyA")])).toEqual(new Set());
    expect(leadersProblem([hyper([action("k"), action("K")])], "macos")).toMatch(/already assigned/);
  });

  it("refuses keys that cannot become physical Hyper chords", () => {
    expect(leadersProblem([hyper([action("!")])], "macos")).toMatch(/unshifted punctuation/);
    expect(leadersProblem([hyper([action("é")])], "macos")).toMatch(/named key/);
  });
});

describe("countItems and leaderSummary", () => {
  const items: MenuItem[] = [action("a"), { type: "submenu", key: "s", label: "Sub", items: [action("b"), action("c")] }];

  it("counts every item, submenus included", () => {
    expect(countItems([])).toBe(0);
    expect(countItems(items)).toBe(4);
  });

  it("summarises a leader's mode and size", () => {
    expect(leaderSummary({ ...leader("1", "Tab", items, "tap") })).toBe("Tap · 4 items");
    expect(leaderSummary({ ...leader("1", "Tab", [action("a")], "tap") })).toBe("Tap · 1 item");
    expect(leaderSummary({ ...leader("1", "Tab", [], "hold") })).toBe("Hold 0.3 s · empty");
  });
});

describe("conflicts", () => {
  it("finds leaders sharing a key, however it is spelled", () => {
    const leaders = [leader("1", "Ctrl+Option+K"), leader("2", "Control+Alt+KeyK"), leader("3", "Digit1"), leader("4", "1"), leader("5", "KeyJ"), leader("6"), leader("7")];
    expect(conflicts(leaders)).toEqual(new Set(["1", "2", "3", "4"]));
    expect(conflicts([leader("1", "Cmd+KeyK"), leader("2", "Meta+K"), leader("3", "Command+K"), leader("4", "Super+K")])).toEqual(new Set(["1", "2", "3", "4"]));
    expect(conflicts([])).toEqual(new Set());
    expect(conflicts([leader("1", "Hyper+KeyK"), leader("2", "Control+Alt+Shift+Super+KeyK"), leader("3", "Control+Alt+Shift+KeyK")])).toEqual(new Set(["1", "2"]));
  });
});

describe("triggerProblem", () => {
  it("accepts no key, a shortcut, and a native tap or hold", () => {
    expect(triggerProblem(trigger(""), "macos")).toBeNull();
    expect(triggerProblem(trigger("Control+KeyK"), "macos")).toBeNull();
    expect(triggerProblem(trigger("MetaRight", "tap"), "macos")).toBeNull();
    expect(triggerProblem(trigger("Space", "hold", 300), "linux")).toBeNull();
    expect(triggerProblem(trigger("Space", "hold", 5000), "linux")).toBeNull();
  });

  it("keeps navigation keys for menus", () => {
    expect(triggerProblem(trigger("Escape"), "macos")).toBe("Escape is kept for closing and going back in menus.");
    expect(triggerProblem(trigger("Control+Backspace"), "windows")).toBe("Ctrl+Backspace is kept for closing and going back in menus.");
    expect(triggerProblem(trigger("Esc", "tap"), "linux")).toMatch(/kept/);
  });

  it("allows tap and hold only on native keys", () => {
    expect(triggerProblem(trigger("KeyA", "tap"), "macos")).toMatch(/Use Tab, Space, F1 to F19/);
    expect(triggerProblem(trigger("Control+Space", "hold"), "macos")).toMatch(/Choose Shortcut/);
  });

  it("keeps the platform's key limit and leaves Wayland to shortcuts", () => {
    for (const key of ["MetaRight", "AltRight", "ControlRight", "F19"]) {
      expect(triggerProblem(trigger(key, "hold"), "macos")).toBeNull();
    }
    for (const key of ["F20", "F24", "ContextMenu", "Insert", "Pause", "ScrollLock"]) {
      expect(triggerProblem(trigger(key, "tap"), "macos")).toMatch(/cannot be captured/);
      expect(triggerProblem(trigger(key, "tap"), "windows")).toBeNull();
      expect(triggerProblem(trigger(key, "hold"), "linux")).toBeNull();
      expect(triggerProblem(trigger(key, "hold"), "linux", true)).toMatch(/Choose Shortcut on Wayland/);
    }
    expect(triggerProblem(trigger("Control+Space"), "linux", true)).toBeNull();
    expect(quickKeys("macos")).not.toContain("F20");
    expect(quickKeys("windows")).toContain("F24");
    expect(quickKeys("linux")).toContain("ContextMenu");
  });

  it("reserves the configured Hyper key and opens Caps Lock Tap only without a Quick Press action", () => {
    const hyper = { supported: true, enabled: true, active: true, error: null };
    expect(triggerProblem(trigger("CapsLock", "tap"), "macos", false, hyper)).toBeNull();
    expect(triggerProblem(trigger("CapsLock", "tap"), "windows", false, hyper)).toBeNull();
    expect(triggerProblem(trigger("CapsLock", "tap"), "windows")).toMatch(/set Quick Press to Does Nothing/);
    expect(triggerProblem(trigger("CapsLock", "tap"), "linux", false, { ...hyper, quickPress: "escape" })).toMatch(/set Quick Press to Does Nothing/);
    expect(triggerProblem(trigger("CapsLock", "hold"), "macos", false, hyper)).toMatch(/Caps Lock opens a leader with Tap/);
    expect(triggerProblem(trigger("MetaRight", "tap"), "windows", false, { ...hyper, key: "rightCommand" })).toMatch(/Right Win is reserved for Hyper/);
    expect(triggerProblem(trigger("ControlRight", "hold"), "macos", false, { ...hyper, secureInput: true })).toMatch(/reserved for Hyper/);
    expect(triggerProblem(trigger("ControlRight", "hold"), "windows", false, { ...hyper, secureInput: true })).toBeNull();
  });

  it("checks how long a hold lasts", () => {
    for (const holdMs of [0, 1.5, 5001]) {
      expect(triggerProblem(trigger("Tab", "hold", holdMs), "macos")).toBe("Set how long to hold between 0.1 s and 1 s.");
    }
  });
});

describe("leadersProblem", () => {
  it("accepts leaders that can be saved", () => {
    expect(leadersProblem([], "macos")).toBeNull();
    expect(leadersProblem([leader("1", "F24", [], "tap")], "macos")).toBeNull();
    expect(leadersProblem([leader("1", "Tab", [action("a")], "tap"), leader("2"), leader("3")], "macos")).toBeNull();
  });

  it("needs unique IDs and names", () => {
    expect(leadersProblem([leader("")], "macos")).toBe("Each leader needs its own ID.");
    expect(leadersProblem([leader("1"), leader("1")], "macos")).toBe("Each leader needs its own ID.");
    expect(leadersProblem([{ ...leader("1"), name: "  " }], "macos")).toBe("Name each leader.");
  });

  it("names the leader whose key or menu is wrong", () => {
    expect(leadersProblem([leader("1", "KeyA", [], "tap")], "macos")).toMatch(/^Leader 1: Tap and Hold/);
    expect(leadersProblem([leader("1", "", [action("a"), action("a")])], "macos")).toBe("Leader 1: Two items in one menu use a.");
    const work: MenuItem = { type: "workspace", key: "w", label: "Work", profileId: "gone", mode: "activate" };
    const profiles: Profile[] = [{ id: "work", name: "Work", items: [] }];
    expect(leadersProblem([leader("1", "", [work])], "macos")).toBeNull();
    expect(leadersProblem([leader("1", "", [work])], "macos", profiles)).toBe("Leader 1: Work: its Bench was removed. Choose another one.");
  });

  it("keeps a saved key whose Bench or window layout has gone, but refuses a new one", () => {
    const cut = (profileId: string, mode: "activate" | "restore"): MenuItem => ({ type: "workspace", key: "w", label: "Work", profileId, mode });
    const profiles: Profile[] = [{ id: "work", name: "Work", items: [] }];
    const problem = (item: MenuItem, ...saved: MenuItem[]) => leadersProblem([leader("1", "", [item])], "macos", profiles, [leader("1", "", saved)]);
    expect(problem(cut("gone", "activate"), cut("gone", "activate"))).toBeNull();
    expect(problem({ type: "submenu", key: "m", label: "Moved", items: [cut("gone", "activate")] }, cut("gone", "activate"))).toBeNull();
    expect(problem(cut("other", "activate"), cut("gone", "activate"))).toMatch(/its Bench was removed/);
    expect(problem(cut("work", "restore"), cut("work", "restore"))).toBeNull();
    expect(problem(cut("work", "restore"), cut("work", "activate"))).toMatch(/no window layout/);
  });

  it("asks for a full address in a new link, but keeps an older one that was already saved", () => {
    const link = (url: string): MenuItem => {
      const item = action("l");
      if (item.type !== "action") throw new Error("Expected an action");
      const target = { type: "url" as const, url };
      return { ...item, action: { ...item.action, label: "Local", targets: { windows: target, macos: target, linux: target } } };
    };
    const old = link("localhost:3000");
    expect(leadersProblem([leader("1", "", [old])], "macos")).toMatch(/Local on .*Enter a full address/);
    const menu: MenuItem = { type: "submenu", key: "m", label: "Sites", items: [old] };
    const saved = [leader("1", "", [menu])];
    expect(leadersProblem([{ ...leader("1", "", [old]), name: "Renamed" }], "macos", undefined, saved)).toBeNull();
    expect(leadersProblem([leader("1", "", [menu, link("example.com:8080/x")])], "macos", undefined, saved)).toMatch(/full address/);
    expect(leadersProblem([leader("1", "", [link("example.com")])], "macos", undefined, [leader("1", "", [link("example.com")])])).toMatch(/full address/);
  });

  it("refuses two leaders on one key", () => {
    expect(leadersProblem([leader("1", "Control+KeyK"), leader("2", "Ctrl+K")], "macos")).toBe("Two leaders use ⌃K. Give one of them another key.");
  });
});

describe("workspacePaths", () => {
  it("lists every key path that launches, switches or rearranges a bench", () => {
    const launch: MenuItem = { type: "workspace", key: "w", label: "Work", profileId: "work", mode: "activate" };
    const other: MenuItem = { type: "workspace", key: "h", label: "Home", profileId: "home", mode: "activate" };
    const switchItem: MenuItem = { ...launch, key: "s", mode: "switch" };
    const first = leader("1", "Tab", [launch, switchItem, other, action("a")]);
    const second = leader("2", "", [{ type: "submenu", key: "s", label: "Sub", items: [{ ...launch, key: "r", mode: "restore" }] }]);
    expect(workspacePaths([first, second], "work")).toEqual([
      { leader: first, keys: ["w"], mode: "activate" },
      { leader: first, keys: ["s"], mode: "switch" },
      { leader: second, keys: ["s", "r"], mode: "restore" },
    ]);
    expect(workspacePaths([first, second], "missing")).toEqual([]);
  });
});

describe("menusOf", () => {
  it("lists every menu with its breadcrumb", () => {
    const items: MenuItem[] = [
      action("a"),
      { type: "submenu", key: "o", label: "Open", items: [{ type: "submenu", key: "d", label: "Deep", items: [] }] },
      { type: "submenu", key: "t", label: "Tools", items: [] },
    ];
    expect(menusOf(items)).toEqual([
      { path: [], label: "Top of the menu" },
      { path: ["o"], label: "Open" },
      { path: ["o", "d"], label: "Open › Deep" },
      { path: ["t"], label: "Tools" },
    ]);
    expect(menusOf([])).toEqual([{ path: [], label: "Top of the menu" }]);
  });
});

describe("suggestKey", () => {
  it("prefers the letters of the name, then any free letter or digit", () => {
    expect(suggestKey("Slack", [])).toBe("s");
    expect(suggestKey("Slack", new Set(["s", "l"]))).toBe("a");
    expect(suggestKey("", ["a"])).toBe("b");
    expect(suggestKey("Go 2", [..."go"])).toBe("2");
    expect(suggestKey("x", [..."abcdefghijklmnopqrstuvwxyz0123456789"])).toBeNull();
  });
});

describe("suggestedTriggers", () => {
  it("offers native keys when they work here, then up to three shortcuts", () => {
    expect(suggestedTriggers("macos", true, []).map((t) => `${t.mode} ${t.key}`)).toEqual(["tap MetaRight", "hold Space", "tap F12"]);
    expect(suggestedTriggers("linux", true, ["Control+Space"]).map((t) => `${t.mode} ${t.key}`)).toEqual(["hold Space", "tap F12", "tap MetaRight", "shortcut Control+Space"]);
    const combos = suggestedTriggers("windows", false, ["A", "B", "C", "D"]);
    expect(combos).toEqual([trigger("A"), trigger("B"), trigger("C")]);
  });
});
