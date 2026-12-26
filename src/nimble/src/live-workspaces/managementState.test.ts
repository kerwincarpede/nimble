import { describe, expect, it } from "vitest";
import type { ManagementStatus } from "./api";
import { ago } from "./events";
import { conflictNotice, stripState } from "./managementState";

const base: ManagementStatus = { ownership: "manager", enabled: true, permission: true, displays: [], tiledWindows: 4, workspaceMode: "focus" };

describe("the management strip", () => {
  it("gives every state one heading, a reason and a safe next step", () => {
    const cases: [Partial<ManagementStatus>, string, string | undefined][] = [
      [{ ownership: "disabled", enabled: false }, "Window management is off", "enable"],
      [{ ownership: "permissionRequired", permission: false }, "Needs Accessibility access", "permissions"],
      [{ ownership: "permissionRequired", permission: false, access: "gnomeExtension", workspaceMode: "recoveryPending" }, "Nimble’s GNOME extension is off", "permissions"],
      [{ ownership: "permissionRequired", permission: false, access: "compositor", workspaceMode: "recoveryPending" }, "Your desktop isn’t answering Nimble", undefined],
      [{ ownership: "permissionRequired", permission: false, access: "accessibility" }, "Needs Accessibility access", "permissions"],
      [{ ownership: "disabled", enabled: false, conflict: "AeroSpace" }, "AeroSpace is running", "enable"],
      [{ ownership: "disabled", enabled: false, conflict: "Cannot determine whether yabai is running" }, "Another window manager may be running", "enable"],
      [{ ownership: "workspaceRecipe" }, "A Bench is placing windows", undefined],
      [{ paused: true }, "Paused", "resume"],
      [{ workspaceMode: "recoveryPending" }, "Waiting for windows to come back", "recover"],
      [{ recoveryError: "Slack “Team” on Chat." }, "Some windows couldn’t come back", "recover"],
      [{ tilingError: "Line 14 isn't valid." }, "The configuration has a problem", "code"],
      [{}, "Managing windows", undefined],
    ];
    for (const [change, heading, primary] of cases) {
      const state = stripState({ ...base, ...change }, false);
      expect(state.heading, heading).toBe(heading);
      expect(state.primary, heading).toBe(primary);
      expect(state.reason, heading).not.toBe("");
    }
  });

  it("names the other window manager only when Nimble found it", () => {
    expect(conflictNotice("yabai")).toBe("Window management is off because yabai is running.");
    expect(conflictNotice("Cannot determine whether yabai is running")).toBe("Window management is off because another window manager may be running.");
    expect(stripState({ ...base, ownership: "disabled", enabled: false, conflict: "yabai" }, false).reason)
      .toBe("Nimble keeps window management off so the two don’t move the same windows. Quit yabai, then turn window management on.");
  });

  it("says why a display tiles as one group and how many windows are hidden", () => {
    expect(stripState(base, true).reason).toContain("one group");
    const parked = stripState({ ...base, workspaceMode: "isolated", workspaces: [
      { name: "Code", displayId: null, fallback: false, active: true, focused: true, members: 2, parked: 0 },
      { name: "Mail", displayId: null, fallback: false, active: false, focused: false, members: 3, parked: 3 },
    ] }, false);
    expect(parked.reason).toBe("3 windows hidden on other Workspaces");
    expect(stripState({ ...base, displays: [{ id: "a", name: "A", primary: true, workArea: { x: 0, y: 0, width: 1, height: 1 } }] }, false).reason)
      .toBe("1 display · 4 windows tiled");
  });
});

describe("hook times", () => {
  it("reads as seconds, minutes or hours ago", () => {
    expect(ago(1000, 3000)).toBe("2 s ago");
    expect(ago(0, 5 * 60_000)).toBe("5 min ago");
    expect(ago(0, 3 * 3_600_000)).toBe("3 h ago");
    expect(ago(5000, 1000)).toBe("0 s ago");
  });

  it("counts one tiled window in the singular", () => {
    expect(stripState({ ...base, tiledWindows: 1 }, false).reason).toContain("1 window tiled");
  });
});
