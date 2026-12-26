import { describe, expect, it } from "vitest";
import type { MenuItem } from "../leader/types";
import { setToggle, toggleState } from "./keyBindings";
import { applyStyle, HYPER, NO_LAYOUT, planStyle, type StyleChoice, type StyleContext } from "./keyStyles";
import { resetKeys, undoShortcuts } from "./resetKeys";
import type { TilingSettings } from "./tiling";

const where: StyleContext = { platform: "macos", layout: NO_LAYOUT, portal: false, workspaces: ["Code", "Mail"], labels: ["1", "2"], leaderKeys: [] };
const vim: StyleChoice = { style: "vim", modifier: "Alt" };
const styled = (choice = vim, context = where) => applyStyle(null, planStyle(choice, context), context);
const defaults = styled();
const tools = (key: string): MenuItem => ({ type: "submenu", key, label: `Tools ${key}`, items: [] });
const withKeys = (direct: NonNullable<TilingSettings["shortcuts"]>["direct"], items: MenuItem[] = []): TilingSettings => ({
  ...defaults, shortcuts: { ...defaults.shortcuts, direct: { ...defaults.shortcuts?.direct, ...direct }, workspaceLayer: { enabled: true, modifier: "Alt", items } },
});

describe("resetting keys", () => {
  it("puts every Nimble key back, whoever changed it, and drops the ones added since", () => {
    const changed = withKeys({ "Alt+H": "close-others", "Alt+G": "flatten" });
    delete changed.shortcuts?.direct?.["Alt+V"];
    changed.shortcuts!.service = { X: "pause" };
    const { settings, choice, moved } = resetKeys(changed, where);
    expect(choice).toEqual(vim);
    expect(moved).toEqual([]);
    expect(settings.shortcuts?.direct).toEqual(defaults.shortcuts?.direct);
    expect(settings.shortcuts?.service).toEqual(defaults.shortcuts?.service);
  });

  it("changes nothing when the keys are already the defaults", () => {
    const { settings } = resetKeys(defaults, where);
    expect(settings.shortcuts?.direct).toEqual(defaults.shortcuts?.direct);
    expect(settings.shortcuts?.service).toEqual(defaults.shortcuts?.service);
  });

  it("keeps commands on their keys, and moves one off a key a default needs", () => {
    const { settings, moved } = resetKeys(withKeys({ "Alt+G": { run: "open -a Notes" }, "Alt+H": { run: "echo hi" } }), where);
    expect(settings.shortcuts?.direct).toMatchObject({ "Alt+G": { run: "open -a Notes" }, "Alt+H": "focus left" });
    expect(moved).toEqual([{ label: "Run echo hi", from: "Alt+H", to: expect.any(String) }]);
    expect(settings.shortcuts?.direct?.[moved[0].to!]).toEqual({ run: "echo hi" });
  });

  it("keeps added actions, and moves one off a key a default needs without taking a command's key", () => {
    const { settings, moved } = resetKeys(withKeys({ "Alt+A": { run: "date" } }, [tools("g"), tools("x")]), where);
    const items = settings.shortcuts?.workspaceLayer?.items ?? [];
    expect(settings.shortcuts?.direct).toMatchObject({ "Alt+A": { run: "date" }, "Alt+X": "toggle-float" });
    expect(items.map(({ key }) => key)).toEqual(["g", "d"]);
    expect(moved).toEqual([{ label: "Tools x", from: "Alt+X", to: "Alt+D" }]);
  });

  it("moves a command around the actions no default needs to move", () => {
    const { settings, moved } = resetKeys(withKeys({ "Alt+H": { run: "date" } }, [tools("a")]), where);
    expect(settings.shortcuts?.workspaceLayer?.items).toEqual([tools("a")]);
    expect(moved).toEqual([{ label: "Run date", from: "Alt+H", to: "Alt+D" }]);
  });

  it("never moves an action onto a leader's key", () => {
    const { moved } = resetKeys(withKeys({}, [tools("x")]), { ...where, leaderKeys: [{ name: "Main", key: "Alt+A" }, { name: "Work", key: "Alt+D" }] });
    expect(moved[0].to).toBe("Alt+E");
  });

  it("turns the Workspace shortcuts back on with Alt, and lists the actions that follow", () => {
    const settings: TilingSettings = { shortcuts: { ...defaults.shortcuts, workspaceLayer: { enabled: false, modifier: "Control", items: [tools("g")] } } };
    const reset = resetKeys(settings, where);
    expect(reset.settings.shortcuts?.workspaceLayer).toEqual({ enabled: true, modifier: "Alt", items: [tools("g")] });
    expect(reset.moved).toEqual([{ label: "Tools g", from: "Control+G", to: "Alt+G" }]);
  });

  it("puts Same key again back to Stay", () => {
    const back = setToggle(defaults, true, "macos");
    expect(toggleState(back, "macos")).toBe("back");
    expect(toggleState(resetKeys(back, where).settings, "macos")).toBe("stay");
  });

  it("keeps the style and modifier in use, and falls back to the default style for the layout", () => {
    const hyper: StyleChoice = { style: "scrolling", modifier: HYPER };
    expect(resetKeys(styled(hyper), where).choice).toEqual(hyper);
    expect(resetKeys(null, where).choice).toEqual(vim);
    expect(resetKeys({ layout: "scrolling" }, where).choice).toEqual({ style: "scrolling", modifier: "Alt" });
  });

  it("restores only the keys when it is undone", () => {
    const before = withKeys({ "Alt+G": "flatten" }, [tools("w")]);
    const after = resetKeys(before, where).settings;
    expect(undoShortcuts({ ...after, layout: "accordion" }, { before, after })).toEqual({ ...before, layout: "accordion" });
  });

  it("never puts back a key that something added since already uses", () => {
    const before = withKeys({ "Alt+Shift+G": "flatten", "Alt+Y": "close-others" }, [tools("w")]);
    const after = withKeys({}, [tools("q")]);
    const direct = undoShortcuts({ shortcuts: { ...after.shortcuts, direct: { "Alt+W": "balance" } } }, { before, after });
    expect(direct.shortcuts).toMatchObject({ direct: { "Alt+W": "balance", "Alt+Y": "close-others" }, workspaceLayer: { items: [tools("q")] } });
    const action = undoShortcuts(withKeys({}, [tools("q"), tools("y")]), { before, after });
    expect(action.shortcuts?.direct).not.toHaveProperty("Alt+Y");
    expect(action.shortcuts?.workspaceLayer?.items).toEqual([tools("q"), tools("y")]);
  });
});
