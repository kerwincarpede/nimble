import { describe, expect, it } from "vitest";
import { assess, workspaceLayer } from "../live-workspaces/keyBindings";
import type { TilingSettings } from "../live-workspaces/tiling";
import { changeWorkspaceModifier, deskCommand, freeKeyProblem, itemKeyProblem, moveWorkspaceKey, physicalMenuKey, rebindWorkspaceShortcut, restoreWorkspaceDefaults, setShortcut, shortcutName, workspaceBindings, workspaceSetLabels } from "./workspaceLayerModel";

const configured: TilingSettings = { shortcuts: {
  direct: {
    "Option+Digit2": "workspace-switch Mail", "Alt+Shift+2": "workspace-send-and-follow Mail", "Alt+J": "focus down",
    "Control+9": "desk-switch Mail", "Alt+Period": "workspace-next --no-wrap",
  },
  workspaceLayer: { enabled: false, items: [{ key: "t", type: "submenu", label: "Tools", items: [] }] },
} };

function settings(result: ReturnType<typeof changeWorkspaceModifier>): TilingSettings {
  if ("problem" in result) throw new Error(result.problem);
  return result.settings;
}

const direct = (value: TilingSettings) => value.shortcuts?.direct;

describe("Workspace shortcut layer", () => {
  it.each([
    ["macos", [["⌥ Option", "⌥⇧ with Shift"], ["⌃ Control", "⌃⇧ with Shift"], ["⌘ Command", "⌘⇧ with Shift"]]],
    ["windows", [["Alt", "Alt + Shift"], ["Ctrl", "Ctrl + Shift"], ["Win", "Win + Shift"]]],
    ["linux", [["Alt", "Alt + Shift"], ["Ctrl", "Ctrl + Shift"], ["Super", "Super + Shift"]]],
  ] as const)("names both sets for each Workspace key on %s", (platform, labels) => {
    expect((["Alt", "Control", "Super"] as const).map((modifier) => workspaceSetLabels(modifier, platform)))
      .toEqual(labels.map(([primary, shift]) => ({ primary, shift })));
  });

  it("projects the configured keys onto primary, shifted and independent views", () => {
    expect(workspaceLayer(null)).toEqual({ enabled: true, modifier: "Alt", items: [] });
    expect(workspaceBindings(configured)).toMatchObject([
      { key: "2", grouped: true, shifted: false },
      { key: "2", grouped: true, shifted: true },
      { key: "j", grouped: true, workspace: false, name: "Focus down" },
      { key: "9", grouped: false },
      { key: ".", grouped: true },
    ]);
    expect(["KeyZ", "Numpad5", "Backslash", "ShiftLeft", "Escape"].map(physicalMenuKey)).toEqual(["z", "Numpad5", "\\", null, null]);
  });

  it("moves only grouped Workspace bindings and retains the custom actions and off state", () => {
    const next = settings(changeWorkspaceModifier(configured, "Control", [], "macos"));
    expect(direct(next)).toEqual({
      "Control+Digit2": "workspace-switch Mail", "Control+Shift+2": "workspace-send-and-follow Mail", "Alt+J": "focus down",
      "Control+9": "desk-switch Mail", "Control+Period": "workspace-next --no-wrap",
    });
    expect(workspaceLayer(next)).toMatchObject({ enabled: false, modifier: "Control", items: workspaceLayer(configured).items });
    expect(changeWorkspaceModifier(configured, "Control", [{ name: "My menu", key: "Ctrl+2" }], "macos")).toEqual({ problem: "Control+Digit2: My menu in Leader Cuts already uses this key." });
  });

  it("keeps individual aliases and rejects conflicts in either editor", () => {
    expect(direct(settings(rebindWorkspaceShortcut(configured, "Option+Digit2", "Super+9", [], "macos")))).toMatchObject({ "Super+9": "workspace-switch Mail", "Control+9": "desk-switch Mail" });
    expect(direct(settings(rebindWorkspaceShortcut(configured, "Alt+Shift+2", null, [], "macos")))).not.toHaveProperty("Alt+Shift+2");
    expect(rebindWorkspaceShortcut(configured, "Alt+Shift+2", "Alt+T", [], "macos")).toHaveProperty("problem", "A Workspace shortcut action already uses this key.");
    expect(assess(configured, { kind: "back" }, "Option+KeyT", [], "macos").kind).toBe("refused");
    expect(itemKeyProblem(configured, "j", [], [], "macos")).toMatch(/direct shortcut/);
    expect(itemKeyProblem(configured, "`", [], [], "macos")).toMatch(/show or hide/);
    expect(itemKeyProblem(configured, "T", [], [], "macos")).toMatch(/unshifted/);
    expect(itemKeyProblem(configured, "t", [], workspaceLayer(configured).items, "macos")).toMatch(/Another action/);
  });

  it("checks keys against the platform Nimble runs on", () => {
    expect(rebindWorkspaceShortcut(configured, "Alt+J", "Alt+F4", [], "windows")).toEqual({ problem: "Windows keeps Alt+F4. Pick another." });
    expect(rebindWorkspaceShortcut(configured, "Alt+J", "J", [], "linux")).toEqual({ problem: "Hold a modifier, such as Alt, while pressing the key." });
    expect(rebindWorkspaceShortcut(configured, "Alt+J", "J", [], "macos")).toEqual({ problem: "Hold a modifier, such as Option, while pressing the key." });
    expect(itemKeyProblem(configured, "`", [], [], "windows")).toBeNull();
    expect(direct(settings(restoreWorkspaceDefaults({}, ["Mail"], [], "windows")))).not.toHaveProperty("Alt+Tab");
  });

  it("keeps a shortcut whose default is taken and leaves commands without defaults alone", () => {
    const current = { shortcuts: { direct: {
      "Alt+1": "focus left", "Alt+4": "workspace-switch Mail", "Alt+J": "workspace-send Mail",
      "Alt+Shift+4": "workspace-send-and-follow Mail",
    } } };
    const restored = restoreWorkspaceDefaults(current, ["Mail"], [], "macos");
    expect(direct(settings(restored))).toMatchObject({
      "Alt+1": "focus left", "Alt+4": "workspace-switch Mail", "Alt+J": "workspace-send Mail",
      "Alt+Shift+1": "workspace-send-and-follow Mail",
    });
    expect(direct(settings(restored))).not.toHaveProperty("Alt+Shift+4");
    expect(restored).toMatchObject({ skipped: [expect.stringContaining("focuses the window")] });
  });

  it("can restore digits that were swapped with each other", () => {
    const current = { shortcuts: { direct: { "Alt+2": "workspace-switch Mail", "Alt+1": "workspace-switch Web" } } };
    expect(direct(settings(restoreWorkspaceDefaults(current, ["Mail", "Web"], [], "macos")))).toMatchObject({
      "Alt+1": "workspace-switch Mail", "Alt+2": "workspace-switch Web",
    });
  });

  it("checks the destination default without needing an intermediate Alt chord", () => {
    const current: TilingSettings = { shortcuts: {
      direct: { "Control+2": "workspace-switch Mail", "Alt+2": "focus left" },
      workspaceLayer: { modifier: "Control" },
    } };
    const restored = settings(restoreWorkspaceDefaults(current, ["Mail"], [], "macos"));
    expect(direct(restored)).toMatchObject({ "Alt+1": "workspace-switch Mail", "Alt+2": "focus left" });
    expect(direct(restored)).not.toHaveProperty("Control+2");
  });

  it("restores Alt without overwriting custom actions, other bindings or existing leader triggers", () => {
    const changed = settings(changeWorkspaceModifier(configured, "Super", [], "macos"));
    const result = restoreWorkspaceDefaults(changed, ["Mail"], [{ name: "Main", key: "Alt+Shift+1" }], "macos");
    expect(direct(settings(result))).toEqual({
      "Alt+J": "focus down", "Control+9": "desk-switch Mail", "Alt+1": "workspace-switch Mail",
      "Alt+Comma": "workspace-previous --no-wrap", "Alt+Period": "workspace-next --no-wrap", "Alt+Tab": "workspace-back",
      "Super+Shift+2": "workspace-send-and-follow Mail",
    });
    expect(result).toMatchObject({ skipped: [expect.stringContaining("Main")] });
    expect(workspaceLayer(settings(result))).toEqual({ enabled: true, modifier: "Alt", items: workspaceLayer(configured).items });
  });

  it("moves keys to free places and swaps shortcuts with actions", () => {
    const moved = settings(moveWorkspaceKey(configured, "2", ",", false, [], "macos"));
    expect(direct(moved)).toMatchObject({ "Alt+Comma": "workspace-switch Mail", "Alt+Shift+2": "workspace-send-and-follow Mail" });
    const swapped = settings(moveWorkspaceKey(configured, "t", "j", false, [], "macos"));
    expect(direct(swapped)).toMatchObject({ "Alt+T": "focus down" });
    expect(workspaceLayer(swapped).items).toMatchObject([{ key: "j", label: "Tools" }]);
    const shifted = settings(moveWorkspaceKey(configured, "2", "t", true, [], "macos"));
    expect(direct(shifted)).toMatchObject({ "Alt+Shift+T": "workspace-send-and-follow Mail", "Option+Digit2": "workspace-switch Mail" });
    expect(workspaceLayer(shifted).items).toMatchObject([{ key: "t" }]);
    expect(moveWorkspaceKey(configured, "2", "l", false, [{ name: "Launcher", key: "Alt+L" }], "macos")).toEqual({ problem: "Launcher in Leader Cuts already uses this key." });
    expect(freeKeyProblem(configured, "2", true, [], "macos")).toBe("Another direct shortcut already uses this key.");
    expect(freeKeyProblem(configured, "Escape", true, [], "macos")).toMatch("Choose an unshifted letter");
  });

  it("names every action and keeps a command's prefix and wrapping", () => {
    expect(["workspace-switch Mail", "desk-send Mail", "workspace-send-and-follow Mail", "workspace-move-all-then-switch Mail", "workspace-back", "resize grow", "reload", { run: "date" }, { run: "" }].map(shortcutName)).toEqual([
      "Switch to Mail", "Send window to Mail", "Send window to Mail and follow", "Move all windows to Mail", "Last Workspace", "Grow", "Reloads the tiling rules", "Run date", "Run a command",
    ]);
    const labels = workspaceBindings({ shortcuts: { direct: { "Alt+1": "desk-send Mail", "Alt+2": "workspace-move-all-then-switch Mail", "Alt+3": { run: "date" }, "Alt+4": "workspace-switch Mail" } } }).map(({ label }) => label);
    expect(labels).toEqual(["Send to Mail", "All to Mail", "date", "Mail"]);
    expect(deskCommand({}, "next", "")).toBe("workspace-next --no-wrap");
    expect(deskCommand({}, "next", "", "desk-previous")).toBe("desk-next");
    expect(deskCommand({}, "back", "")).toBe("workspace-back");
    expect(deskCommand({}, "switch", "Mail", "workspace-switch --toggle Code")).toBe("workspace-switch --toggle Mail");
    expect(deskCommand({}, "send-and-follow", "Mail", "workspace-switch --toggle Code")).toBe("workspace-send-and-follow Mail");
    expect(deskCommand({}, "send", "Mail", "desk-switch Code")).toBe("desk-send Mail");
    expect(direct(setShortcut(configured, "Alt+J", null))).not.toHaveProperty("Alt+J");
  });
});
