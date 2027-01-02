import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { mockCommands } from "../test/mockCommands";
import type { InstalledApp, OpenWindow } from "./api";
import { APP_ID_HELP, forgetInstalledApps, hasOpenWindow, initials, installedApps, installedFor, manualAppId, onePerProgram, pickedTarget, tileTone, useInstalledApps } from "./apps";
import { healthOf, useHealthChecks } from "./health";

const apps: InstalledApp[] = [{ name: "Figma", app: { kind: "bundleId", id: "com.figma.Desktop" } }];

beforeEach(() => forgetInstalledApps());

describe("apps that share a program", () => {
  const path = "C:\\Windows\\System32\\cmd.exe";
  const cmd = { kind: "exe", path } as const;
  const prompt: InstalledApp = { name: "Command Prompt", app: cmd };
  const conda: InstalledApp = { name: "Anaconda Prompt", app: cmd, args: ["/K", "C:\\conda\\activate.bat"] };
  const list = [conda, prompt];

  it("tells them apart by their arguments, and leaves a program with your own arguments to the plain one", () => {
    const entry = (args?: string[]) => installedFor({ app: { kind: "exe", path: path.toUpperCase() }, ...(args ? { args } : {}) }, list)?.name;
    expect(entry(conda.args)).toBe("Anaconda Prompt");
    expect(entry()).toBe("Command Prompt");
    expect(entry(["/K", "dir"])).toBe("Command Prompt");
    expect(installedFor({ app: cmd }, [conda])).toBeUndefined();
  });

  it("lists one entry per program where arguments cannot be kept", () => {
    expect(onePerProgram(list)).toEqual([prompt]);
    expect(onePerProgram([conda, { ...conda, name: "Other Prompt", args: ["/K", "other"] }])).toEqual([conda]);
  });

  it("drops a listed app's arguments when another app takes its place, and keeps your own", () => {
    const code = { kind: "exe", path: "C:\\Code.exe" } as const;
    expect(pickedTarget({ type: "app", app: cmd, args: conda.args }, { app: code }, list)).toEqual({ type: "app", app: code });
    expect(pickedTarget({ type: "app", app: cmd, args: ["/K", "dir"] }, { app: code }, list)).toEqual({ type: "app", app: code, args: ["/K", "dir"] });
    expect(pickedTarget({ type: "app", app: code, args: ["--new"] }, conda, list)).toEqual({ type: "app", app: cmd, args: conda.args });
  });

  it("calls an app with arguments open only when a window has its name", () => {
    const window = { app: cmd, appName: "Command Prompt" } as OpenWindow;
    expect([hasOpenWindow(prompt, [window]), hasOpenWindow(conda, [window]), hasOpenWindow(conda, [{ ...window, appName: "Anaconda Prompt" }])]).toEqual([true, false, true]);
  });
});

describe("installedApps", () => {
  it("asks the backend once per window", async () => {
    const calls = mockCommands({ workspace_request: () => apps });
    await expect(installedApps()).resolves.toEqual(apps);
    await expect(installedApps()).resolves.toEqual(apps);
    expect(calls).toEqual([{ cmd: "workspace_request", payload: { request: { kind: "apps" } } }]);
  });

  it("asks again after forgetting", async () => {
    const calls = mockCommands({ workspace_request: () => apps });
    await installedApps();
    forgetInstalledApps();
    await installedApps();
    expect(calls).toHaveLength(2);
  });

  it("gives an empty list on failure and asks again next time", async () => {
    let fail = true;
    const calls = mockCommands({
      workspace_request: () => {
        if (fail) throw new Error("no apps");
        return apps;
      },
    });
    await expect(installedApps()).resolves.toEqual([]);
    fail = false;
    await expect(installedApps()).resolves.toEqual(apps);
    expect(calls).toHaveLength(2);
  });
});

describe("useInstalledApps", () => {
  it("is null while loading, then the apps", async () => {
    mockCommands({ workspace_request: () => apps });
    const { result } = renderHook(() => useInstalledApps());
    expect(result.current).toBeNull();
    await waitFor(() => expect(result.current).toEqual(apps));
  });

  it("ignores an answer that arrives after unmounting", async () => {
    mockCommands({ workspace_request: () => apps });
    const { result, unmount } = renderHook(() => useInstalledApps());
    unmount();
    await installedApps();
    expect(result.current).toBeNull();
  });
});

describe("coming back to Nimble", () => {
  it("lists an app installed meanwhile, and keeps the list when it can't look again", async () => {
    let answer: () => InstalledApp[] = () => [];
    const calls = mockCommands({ workspace_request: () => answer() });
    const { result } = renderHook(() => [useInstalledApps(), useInstalledApps()]);
    await waitFor(() => expect(result.current).toEqual([[], []]));

    const figma: InstalledApp = { name: "Figma", app: { kind: "bundleId", id: "com.figma.Desktop" } };
    answer = () => [figma];
    act(() => { window.dispatchEvent(new Event("focus")); });
    await waitFor(() => expect(result.current).toEqual([[figma], [figma]]));
    expect(calls).toHaveLength(2);
    await expect(installedApps()).resolves.toEqual([figma]);

    answer = () => { throw new Error("busy"); };
    act(() => { window.dispatchEvent(new Event("focus")); });
    await waitFor(() => expect(calls).toHaveLength(3));
    expect(result.current).toEqual([[figma], [figma]]);
  });

  it("checks again whether a Bench's app is installed", async () => {
    let installed = false;
    mockCommands({ workspace_request: () => [installed] });
    const target = { type: "app", app: { kind: "bundleId", id: "com.figma.Desktop" } } as const;
    const off = { type: "unavailable" } as const;
    const items = [{ id: "figma", label: "Figma", targets: { macos: target, windows: off, linux: off } }];
    const { result } = renderHook(() => healthOf(items[0], "macos", useHealthChecks(items, "macos").installed));
    await waitFor(() => expect(result.current.kind).toBe("missing"));
    installed = true;
    act(() => { window.dispatchEvent(new Event("focus")); });
    await waitFor(() => expect(result.current.kind).toBe("ok"));
  });
});

describe("initials", () => {
  it("takes two letters of one word, or the first letters of two capitalised words", () => {
    expect(initials("Figma")).toBe("Fi");
    expect(initials("Visual Studio Code")).toBe("VS");
    expect(initials("slack")).toBe("Sl");
    expect(initials("iTerm two")).toBe("IT");
    expect(initials("  ")).toBe("?");
  });
});

describe("tileTone", () => {
  it("is 1–6 and the same for the same name in any case", () => {
    const tone = tileTone("Figma");
    expect(tone).toBeGreaterThanOrEqual(1);
    expect(tone).toBeLessThanOrEqual(6);
    expect(tileTone("FIGMA")).toBe(tone);
    expect(tileTone("")).toBe(1);
  });
});

describe("manualAppId", () => {
  it("makes the app ID kind each platform uses", () => {
    expect(manualAppId(" com.figma.Desktop ", "macos")).toEqual({ kind: "bundleId", id: "com.figma.Desktop" });
    expect(manualAppId("org.gnome.Nautilus.desktop", "linux")).toEqual({ kind: "desktopId", id: "org.gnome.Nautilus" });
    expect(manualAppId("C:\\Apps\\Run.EXE", "windows")).toEqual({ kind: "exe", path: "C:\\Apps\\Run.EXE" });
    expect(manualAppId(" \"C:\\My Apps\\run.exe\" ", "windows")).toEqual({ kind: "exe", path: "C:\\My Apps\\run.exe" });
    expect(manualAppId("tools/run", "windows")).toEqual({ kind: "exe", path: "tools/run" });
    expect(manualAppId("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "windows")).toEqual({
      kind: "aumid",
      id: "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
    });
  });

  it("explains the hand-entered ID on each platform", () => {
    expect(APP_ID_HELP.macos).toContain("Bundle ID");
  });
});
