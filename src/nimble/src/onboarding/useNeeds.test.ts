import { describe, expect, it } from "vitest";
import type { LeaderStatus } from "../leader/types";
import { HYPER } from "../live-workspaces/keyStyles";
import { neededFor, stateOf, type Granted, type Wants } from "./useNeeds";

const wants = (change: Partial<Wants> = {}): Wants => ({ tile: true, style: "nimble", modifier: "Alt", trigger: { key: "MetaRight", mode: "tap" }, ...change });
const leader = (change: Partial<LeaderStatus> = {}): LeaderStatus => ({ error: null, suggestions: [], nativeInput: false, portal: { state: "notUsed" }, ...change });
const granted = (change: Partial<Granted> = {}): Granted => ({ permissions: null, extension: null, leader: null, status: null, settled: true, ...change });

describe("what the choices need", () => {
  it("lists only what macOS needs for them", () => {
    const mac = { platform: "macos" as const, portal: false, gnome: false };
    const shortcut = { key: "Alt+Space", mode: "shortcut" };
    expect(neededFor(wants(), mac)).toEqual(["accessibility", "inputMonitoring"]);
    expect(neededFor(wants({ trigger: shortcut }), mac)).toEqual(["accessibility"]);
    expect(neededFor(wants({ trigger: shortcut, modifier: HYPER }), mac)).toEqual(["accessibility", "inputMonitoring"]);
    expect(neededFor(wants({ tile: false, style: "none", trigger: shortcut }), mac)).toEqual([]);
  });

  it("needs the extension on GNOME, approval on other Wayland desktops, and nothing elsewhere", () => {
    const shortcut = { key: "Control+Shift+Space", mode: "shortcut" };
    expect(neededFor(wants({ trigger: shortcut }), { platform: "linux", portal: true, gnome: true })).toEqual(["extension", "shortcuts"]);
    expect(neededFor(wants({ trigger: shortcut }), { platform: "linux", portal: true, gnome: false })).toEqual(["shortcuts"]);
    expect(neededFor(wants({ tile: false, style: "none", trigger: shortcut }), { platform: "linux", portal: true, gnome: true })).toEqual(["shortcuts"]);
    expect(neededFor(wants({ tile: false, style: "none", trigger: null }), { platform: "linux", portal: true, gnome: true })).toEqual([]);
    expect(neededFor(wants(), { platform: "linux", portal: false, gnome: true })).toEqual([]);
    expect(neededFor(wants(), { platform: "windows", portal: false, gnome: false })).toEqual([]);
  });

  it("offers a restart only when Input Monitoring is allowed but not active in this copy", () => {
    const allowed = { accessibility: "allowed", inputMonitoring: "allowed" } as const;
    expect(stateOf("inputMonitoring", granted({ permissions: { ...allowed, inputMonitoring: "needed" } })).state).toBe("needed");
    expect(stateOf("inputMonitoring", granted({ permissions: allowed, leader: leader() })).state).toBe("restart");
    expect(stateOf("inputMonitoring", granted({ permissions: allowed, leader: leader(), settled: false })).state).toBe("waiting");
    expect(stateOf("inputMonitoring", granted({ permissions: allowed, leader: leader({ nativeInput: true }) })).state).toBe("allowed");
    expect(stateOf("accessibility", granted({ permissions: allowed })).state).toBe("allowed");
  });

  it("follows the GNOME extension and the shortcut approval", () => {
    expect(stateOf("extension", granted({ extension: { state: "notInstalled" } })).state).toBe("needed");
    expect(stateOf("extension", granted({ extension: { state: "signInNeeded" } })).state).toBe("signIn");
    expect(stateOf("extension", granted({ extension: { state: "ready" } })).state).toBe("allowed");
    expect(stateOf("shortcuts", granted({ leader: leader({ portal: { state: "pending" } }) })).state).toBe("waiting");
    expect(stateOf("shortcuts", granted({ leader: leader({ portal: { state: "bound" } }) })).state).toBe("allowed");
    expect(stateOf("shortcuts", granted({ leader: leader({ portal: { state: "unavailable", reason: "No portal." } }) }))).toEqual({ state: "unavailable", reason: "No portal." });
  });
});
