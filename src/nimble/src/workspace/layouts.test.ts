import { describe, expect, it } from "vitest";
import { unavailableTargets } from "../runtime/types";
import { rememberWorkspaceIds } from "../live-workspaces/keyBindings";
import type { OpenWindow, OpenWindows, Profile, SavedLayout, WorkspaceDisplay } from "./api";
import {
  appItemsForPlatform,
  ambiguousPlacements,
  benchWorkspaceLayout,
  benchWorkspaces,
  captureAssignmentProblem,
  mergeCapturedWindows,
  buildDisplayPreview,
  canvasDisplays,
  captureItems,
  clampRect,
  connectedSetup,
  closestSetup,
  chooseSetupDisplay,
  matchSetupDisplays,
  previewWindows,
  resolvePreferredDisplay,
  displayLabel,
  layoutProblem,
  layoutTopologyLabel,
  LAYOUT_PRESETS,
  placeFromWindows,
  presetOf,
  profileHasLayoutForPlatform,
  pruneLayoutsForRemovedItem,
  sameAppIdentity,
  sameTopology,
  sameSavedSetup,
  updateRectField,
  withWorkspaceLayout,
  namesFolder,
} from "./layouts";

const liveDisplays: WorkspaceDisplay[] = [
  { id: "eDP-1", name: "Laptop", workArea: { x: 0, y: 0, width: 1440, height: 900 }, primary: true },
  { id: "DP-1", name: "Desk Monitor", workArea: { x: 1440, y: 0, width: 2560, height: 1440 }, primary: false },
];

function profileWithApp(): Profile {
  return {
    id: "work",
    name: "Work",
    items: [
      {
        id: "editor",
        label: "Editor",
        targets: {
          ...unavailableTargets(),
          linux: { type: "app", app: { kind: "desktopId", id: "org.example.Editor.desktop" } },
          windows: { type: "app", app: { kind: "exe", path: "C:\\Apps\\Editor.exe" } },
          macos: { type: "app", app: { kind: "bundleId", id: "com.example.Editor" } },
        },
      },
      {
        id: "browser",
        label: "Browser",
        targets: {
          ...unavailableTargets(),
          linux: { type: "url", url: "https://example.com" },
        },
      },
    ],
    layouts: [],
    waylandCommand: null,
  };
}

describe("layout helpers", () => {
  it("clamps relative rectangles inside 0–100%", () => {
    expect(clampRect({ x: -10, y: 85, width: 50, height: 40 })).toEqual({ x: 0, y: 60, width: 50, height: 40 });
    expect(clampRect({ x: 90, y: 0, width: 0, height: 150 })).toEqual({ x: 90, y: 0, width: 1, height: 100 });
    expect(clampRect({ x: Number.NaN, y: 10, width: 30, height: 30 })).toEqual({ x: 0, y: 10, width: 30, height: 30 });
    expect(updateRectField({ x: 0, y: 0, width: 100, height: 100 }, "x", 20)).toEqual({ x: 20, y: 0, width: 80, height: 100 });
    expect(updateRectField({ x: 50, y: 0, width: 50, height: 100 }, "y", 10)).toEqual({ x: 50, y: 10, width: 50, height: 90 });
    expect(updateRectField({ x: 50, y: 10, width: 50, height: 90 }, "width", 40)).toEqual({ x: 50, y: 10, width: 40, height: 90 });
  });

  it("compares display topologies independent of order and resolves labels", () => {
    expect(sameTopology(["DP-1", "eDP-1"], ["eDP-1", "DP-1"])).toBe(true);
    expect(sameTopology(["DP-1"], ["DP-1", "eDP-1"])).toBe(false);
    expect(sameTopology(["DP-1", "HDMI-1"], ["DP-1", "eDP-1"])).toBe(false);

    const layout: SavedLayout = {
      platform: "linux",
      displays: ["eDP-1", "HDMI-1", "DP-9"],
      displayNames: { "HDMI-1": "Office Screen" },
      placements: [],
    };
    expect(displayLabel("eDP-1", layout, liveDisplays)).toBe("Laptop");
    expect(displayLabel("HDMI-1", layout, liveDisplays)).toBe("Office Screen");
    expect(displayLabel("DP-9", layout, liveDisplays)).toBe("DP-9");
    expect(layoutTopologyLabel(layout, liveDisplays)).toBe("Laptop + Office Screen + DP-9");
    expect(layoutTopologyLabel({ ...layout, displays: [] }, liveDisplays)).toBe("Empty setup");
  });

  it("matches app identities across desktop, exe, bundle, and aumid formats", () => {
    expect(sameAppIdentity({ kind: "desktopId", id: "org.app" }, { kind: "desktopId", id: "org.app.desktop" })).toBe(true);
    expect(sameAppIdentity({ kind: "exe", path: "C:/App/Run.exe" }, { kind: "exe", path: "c:\\app\\run.exe" })).toBe(true);
    expect(sameAppIdentity({ kind: "bundleId", id: "com.a" }, { kind: "bundleId", id: "com.a" })).toBe(true);
    expect(sameAppIdentity({ kind: "aumid", id: "Pkg!App" }, { kind: "aumid", id: "Pkg!Other" })).toBe(false);
    expect(sameAppIdentity({ kind: "bundleId", id: "a" }, { kind: "desktopId", id: "a" })).toBe(false);
  });

  it("treats every version folder of a self-updating app as the same app", () => {
    const chat = { kind: "exe", path: "C:\\Apps\\Chat\\app-1.0.9\\Chat.exe" } as const;
    expect(sameAppIdentity(chat, { kind: "exe", path: "c:/apps/chat/app-1.0.10/chat.exe" })).toBe(true);
    expect(sameAppIdentity(chat, { kind: "exe", path: "C:\\Apps\\Talk\\app-1.0.9\\Chat.exe" })).toBe(false);
    expect(sameAppIdentity(chat, { kind: "exe", path: "C:\\Apps\\Chat\\app-1.0.9\\Helper.exe" })).toBe(false);
  });

  it("validates topologies, placement selectors, rectangles, and Wayland commands", () => {
    const base = profileWithApp();
    expect(appItemsForPlatform(base, "linux")).toHaveLength(1);
    expect(layoutProblem(base)).toBeNull();

    expect(
      layoutProblem({
        ...base,
        waylandCommand: { mode: "shell", script: "  ", cwd: null, env: [], timeoutMs: 1000, maxOutputBytes: 1024 },
      }),
    ).toContain("Wayland command");

    expect(
      layoutProblem({
        ...base,
        layouts: [{ platform: "linux", displays: [" DP-1 "], placements: [] }],
      }),
    ).toContain("distinct set");

    expect(
      layoutProblem({
        ...base,
        layouts: [{ platform: "linux", displays: [], placements: [] }],
      }),
    ).toContain("distinct set");

    expect(
      layoutProblem({
        ...base,
        layouts: [
          { platform: "linux", displays: ["DP-1", "eDP-1"], placements: [] },
          { platform: "linux", displays: ["eDP-1", "DP-1"], placements: [] },
        ],
      }),
    ).toContain("distinct set");

    expect(
      layoutProblem({
        ...base,
        layouts: [
          {
            platform: "linux",
            displays: ["DP-1"],
            placements: [{ id: " ", itemId: "editor", title: "", displayId: "DP-1", rect: { x: 0, y: 0, width: 50, height: 100 } }],
          },
        ],
      }),
    ).toContain("unique ID");

    expect(
      layoutProblem({
        ...base,
        layouts: [
          {
            platform: "linux",
            displays: ["DP-1"],
            placements: [{ id: "p1", itemId: "browser", title: "", displayId: "DP-1", rect: { x: 0, y: 0, width: 50, height: 100 } }],
          },
        ],
      }),
    ).toContain("Bench application");

    expect(
      layoutProblem({
        ...base,
        layouts: [
          {
            platform: "linux",
            displays: ["DP-1"],
            placements: [{ id: "p1", itemId: "editor", title: "", displayId: "DP-1", rect: { x: 0, y: 0, width: 50, height: 100 }, desk: "  " }],
          },
        ],
      }),
    ).toContain("Workspace name");
    expect(
      layoutProblem({
        ...base,
        layouts: [
          {
            platform: "linux",
            displays: ["DP-1"],
            placements: [{ id: "p1", itemId: "editor", title: "", displayId: "DP-1", rect: { x: 0, y: 0, width: 50, height: 100 }, desk: "dev" }],
          },
        ],
      }),
    ).toBeNull();

    expect(
      layoutProblem({
        ...base,
        layouts: [
          {
            platform: "linux",
            displays: ["DP-1"],
            placements: [
              { id: "p1", itemId: "editor", title: "", displayId: "DP-1", rect: { x: 0, y: 0, width: 50, height: 100 } },
              { id: "p2", itemId: "editor", title: "Docs", displayId: "DP-1", rect: { x: 50, y: 0, width: 50, height: 100 } },
            ],
          },
        ],
      }),
    ).toBeNull();

    expect(
      layoutProblem({
        ...base,
        layouts: [
          {
            platform: "linux",
            displays: ["DP-1"],
            placements: [{ id: "p1", itemId: "editor", title: "", displayId: "HDMI-1", rect: { x: 0, y: 0, width: 50, height: 100 } }],
          },
        ],
      }),
    ).toContain("from this setup");

    expect(
      layoutProblem({
        ...base,
        layouts: [
          {
            platform: "linux",
            displays: ["DP-1"],
            placements: [{ id: "p1", itemId: "editor", title: "", displayId: "DP-1", rect: { x: 0, y: 0, width: 0, height: 100 } }],
          },
        ],
      }),
    ).toContain("1–100%");
  });

  it("prunes removed items, checks restorability, and builds proportional display previews", () => {
    const layout: SavedLayout = {
      platform: "linux",
      displays: ["eDP-1", "DP-1"],
      placements: [
        { id: "p1", itemId: "editor", title: "", displayId: "eDP-1", rect: { x: 0, y: 0, width: 50, height: 100 } },
        { id: "p2", itemId: "other", title: "", displayId: "DP-1", rect: { x: 50, y: 0, width: 50, height: 100 } },
      ],
    };
    expect(pruneLayoutsForRemovedItem([layout], "editor")[0].placements).toHaveLength(1);

    const profile: Profile = { ...profileWithApp(), layouts: [layout] };
    expect(profileHasLayoutForPlatform(profile, "linux", false)).toBe(true);
    expect(profileHasLayoutForPlatform(profile, "macos", false)).toBe(false);
    expect(
      profileHasLayoutForPlatform(
        {
          ...profileWithApp(),
          waylandCommand: { mode: "shell", script: "swaymsg ...", cwd: null, env: [], timeoutMs: 1000, maxOutputBytes: 1024 },
        },
        "linux",
        true,
      ),
    ).toBe(true);

    const livePreview = buildDisplayPreview(layout, liveDisplays, true);
    expect(livePreview).toHaveLength(2);
    expect(livePreview[0]).toMatchObject({ id: "eDP-1", connected: true, primary: true, workAreaText: "1440×900" });
    expect(livePreview[1].left).toBeGreaterThan(0);

    const disconnectedPreview = buildDisplayPreview(
      { platform: "linux", displays: ["eDP-1", "MISSING"], displayNames: { MISSING: "Office" }, placements: [] },
      liveDisplays,
      true,
    );
    expect(disconnectedPreview[1]).toMatchObject({ name: "Office", connected: false, workAreaText: null });

    const otherPlatformPreview = buildDisplayPreview(
      { platform: "macos", displays: ["UUID-1"], placements: [] },
      liveDisplays,
      false,
    );
    expect(otherPlatformPreview[0]).toMatchObject({ id: "UUID-1", connected: true, primary: true });
  });
});

const rect = { x: 0, y: 0, width: 50, height: 100 };

describe("presets and rectangle fields", () => {
  it("finds the preset a rectangle matches exactly", () => {
    expect(presetOf({ x: 50, y: 0, width: 50, height: 100 })?.name).toBe("Right half");
    expect(presetOf({ x: 50, y: 50, width: 50, height: 50 })?.name).toBe("Bottom-right quarter");
    expect(presetOf({ x: 50, y: 0, width: 50, height: 99 })).toBeUndefined();
    for (const preset of LAYOUT_PRESETS) expect(presetOf(preset.rect)).toBe(preset);
  });

  it("keeps an edited field inside the work area", () => {
    expect(updateRectField({ x: 0, y: 0, width: 100, height: 100 }, "x", 150)).toEqual({ x: 99, y: 0, width: 1, height: 100 });
    expect(updateRectField({ x: 0, y: 0, width: 100, height: 100 }, "y", -5)).toEqual({ x: 0, y: 0, width: 100, height: 100 });
    expect(updateRectField({ x: 10, y: 10, width: 50, height: 50 }, "height", Number.NaN)).toEqual({ x: 10, y: 10, width: 50, height: 1 });
    expect(updateRectField({ x: 10, y: 10, width: 50, height: 50 }, "x", 12.6)).toEqual({ x: 13, y: 10, width: 50, height: 50 });
  });
});

describe("more layout validation", () => {
  const placement = (overrides: Partial<SavedLayout["placements"][number]> = {}) => ({
    id: "p1",
    itemId: "editor",
    title: "",
    displayId: "DP-1",
    rect,
    ...overrides,
  });
  const withLayouts = (layouts: SavedLayout[]): Profile => ({ ...profileWithApp(), layouts });

  it("accepts a valid Wayland command", () => {
    expect(
      layoutProblem({ ...profileWithApp(), waylandCommand: { mode: "shell", script: "swaymsg", cwd: null, env: [], timeoutMs: 1000, maxOutputBytes: 1024 } }),
    ).toBeNull();
  });

  it("refuses blank and repeated displays in one setup", () => {
    expect(layoutProblem(withLayouts([{ platform: "linux", displays: [""], placements: [] }]))).toContain("distinct set");
    expect(layoutProblem(withLayouts([{ platform: "linux", displays: ["DP-1", "DP-1"], placements: [] }]))).toContain("distinct set");
  });

  it("allows the same displays on different platforms", () => {
    expect(
      layoutProblem(
        withLayouts([
          { platform: "linux", displays: ["DP-1"], placements: [] },
          { platform: "windows", displays: ["DP-1"], placements: [] },
        ]),
      ),
    ).toBeNull();
  });

  it("refuses repeated placement IDs and placements for missing items", () => {
    expect(
      layoutProblem(withLayouts([{ platform: "linux", displays: ["DP-1"], placements: [placement(), placement({ title: "Docs" })] }])),
    ).toContain("unique ID");
    expect(layoutProblem(withLayouts([{ platform: "linux", displays: ["DP-1"], placements: [placement({ itemId: "gone" })] }]))).toContain(
      "Bench application",
    );
  });

  it("allows overlapping titles to remain editable while diagnosing them", () => {
    expect(
      layoutProblem(
        withLayouts([
          { platform: "linux", displays: ["DP-1"], placements: [placement({ title: "Docs" }), placement({ id: "p2", title: "Notes" })] },
        ]),
      ),
    ).toBeNull();
    expect(
      layoutProblem(
        withLayouts([
          { platform: "linux", displays: ["DP-1"], placements: [placement({ title: "Docs" }), placement({ id: "p2", title: " Docs " })] },
        ]),
      ),
    ).toBeNull();
    const profile = withLayouts([{ platform: "linux", displays: ["DP-1"], placements: [placement({ title: "Docs" }), placement({ id: "p2", title: " Docs " })] }]);
    expect([...ambiguousPlacements(profile, profile.layouts![0])]).toEqual(["p1", "p2"]);
  });

  it("refuses offsets outside 0–100% and sizes that are not finite", () => {
    for (const bad of [
      { x: 101, y: 0, width: 50, height: 50 },
      { x: 0, y: -1, width: 50, height: 50 },
      { x: 0, y: 0, width: 50, height: 0 },
      { x: 0, y: 0, width: Number.POSITIVE_INFINITY, height: 50 },
    ]) {
      expect(layoutProblem(withLayouts([{ platform: "linux", displays: ["DP-1"], placements: [placement({ rect: bad })] }]))).toContain(
        "1–100%",
      );
    }
  });

  it("knows when there is nothing to rearrange", () => {
    const empty = { ...profileWithApp(), layouts: undefined };
    expect(profileHasLayoutForPlatform(empty, "linux", true)).toBe(false);
    expect(profileHasLayoutForPlatform(withLayouts([{ platform: "linux", displays: ["DP-1"], placements: [] }]), "linux", false)).toBe(false);
  });

  it("previews displays side by side when one has no size", () => {
    const flat: WorkspaceDisplay = { id: "flat", name: "Flat", workArea: { x: 0, y: 0, width: 0, height: 0 }, primary: false };
    const preview = buildDisplayPreview({ platform: "linux", displays: ["flat", "eDP-1"], placements: [] }, [flat, ...liveDisplays], true);
    expect(preview.map(({ left, width, primary, connected }) => ({ left, width, primary, connected }))).toEqual([
      { left: 0, width: 50, primary: false, connected: true },
      { left: 50, width: 50, primary: true, connected: true },
    ]);
    expect(preview[0].workAreaText).toBe("0×0");
    expect(buildDisplayPreview({ platform: "linux", displays: [], placements: [] }, liveDisplays, true)).toEqual([]);
  });
});

describe("canvasDisplays", () => {
  it("draws nothing for a setup without displays", () => {
    expect(canvasDisplays({ displays: [] }, liveDisplays)).toEqual([]);
  });

  it("draws connected displays to scale and in position, centred on the canvas", () => {
    const [laptop, desk] = canvasDisplays({ displays: ["eDP-1", "DP-1"] }, liveDisplays);
    expect(laptop).toMatchObject({ id: "eDP-1", name: "Laptop", connected: true });
    expect(laptop.left).toBeCloseTo(5);
    expect(laptop.top).toBeCloseTo(12.971, 2);
    expect(laptop.width).toBeCloseTo(32.4);
    expect(laptop.height).toBeCloseTo(46.286, 2);
    expect(desk.left).toBeCloseTo(37.4);
    expect(desk.top).toBeCloseTo(laptop.top);
    expect(desk.width).toBeCloseTo(57.6);
    expect(desk.height).toBeCloseTo(74.057, 2);
  });

  it("draws displays side by side when any is not connected", () => {
    const [laptop, missing] = canvasDisplays({ displays: ["eDP-1", "HDMI-1"], displayNames: { "HDMI-1": "Office" } }, liveDisplays);
    expect(laptop).toMatchObject({ connected: true, name: "Laptop" });
    expect(missing).toMatchObject({ connected: false, name: "Office" });
    expect(missing.left).toBeGreaterThan(laptop.left + laptop.width);
    expect(missing.top).toBe(laptop.top);
    expect(missing.width).toBeCloseTo(laptop.width);
  });

  it("draws a display with no size side by side but still connected", () => {
    const flat: WorkspaceDisplay = { id: "flat", name: "Flat", workArea: { x: 0, y: 0, width: 0, height: 100 }, primary: true };
    const [only] = canvasDisplays({ displays: ["flat"] }, [flat]);
    expect(only.connected).toBe(true);
    expect(only.width).toBeGreaterThan(0);
  });
});

describe("connectedSetup", () => {
  it("makes an empty setup for the displays connected now", () => {
    expect(connectedSetup("linux", liveDisplays)).toEqual({
      platform: "linux",
      displays: ["eDP-1", "DP-1"],
      displayNames: { "eDP-1": "Laptop", "DP-1": "Desk Monitor" },
      displayWorkAreas: { "eDP-1": liveDisplays[0].workArea, "DP-1": liveDisplays[1].workArea },
      placements: [],
    });
  });
});

const editorId = { kind: "desktopId" as const, id: "org.example.Editor" };
const openWindow = (id: string, overrides: Partial<OpenWindow> = {}): OpenWindow => ({
  id,
  app: editorId,
  appName: "Editor",
  title: `Window ${id}`,
  displayId: "DP-1",
  rect: { x: 10, y: 10, width: 40, height: 80 },
  ...overrides,
});

describe("named display preferences", () => {
  const [laptop, desk] = liveDisplays;
  const current = { ...desk, id: "HDMI-1" };
  const saved: SavedLayout = {
    platform: "linux", displays: [laptop.id, "old"],
    displayNames: { [laptop.id]: laptop.name, old: desk.name }, placements: [],
  };

  it("prefers exact IDs, recovers unique names one to one, and leaves ties unresolved", () => {
    const live = [laptop, current];
    const exact = { ...saved, displays: live.map(({ id }) => id) };
    expect(closestSetup([saved, exact], live)).toBe(1);
    expect(closestSetup([exact, saved], live)).toBe(0);
    expect(closestSetup([{ ...saved, displays: ["nowhere"] }, saved], live)).toBe(1);
    expect([...matchSetupDisplays(saved, live)]).toEqual([[laptop.id, laptop], ["old", current]]);
    const duplicateSavedName = { ...saved, displays: [...saved.displays, "old2"], displayNames: { ...saved.displayNames, old2: desk.name } };
    expect(matchSetupDisplays(duplicateSavedName, live).has("old")).toBe(false);
    expect(matchSetupDisplays(saved, [...live, desk]).has("old")).toBe(false);
    const generic = { ...saved, displayNames: { old: "DP-1" } };
    expect(matchSetupDisplays(generic, [laptop, { ...current, name: "DP-1" }]).has("old")).toBe(false);
    const equallyGood = { ...saved, displays: [laptop.id, "prior"], displayNames: { prior: desk.name } };
    expect(closestSetup([saved, equallyGood], live)).toBeNull();
  });

  it("never uses a reused connector with another model for a named preference", () => {
    const reused = { ...current, id: "old", name: "Another model" };
    const preference = { id: "old", name: desk.name };
    expect(resolvePreferredDisplay(preference, [reused, current])).toEqual(current);
    expect(resolvePreferredDisplay(preference, [reused, laptop])).toBeUndefined();
    expect(resolvePreferredDisplay(preference, [{ ...reused, name: "HDMI-1" }])?.id).toBe("old");
    expect(resolvePreferredDisplay({ name: desk.name }, [desk, current])).toBeUndefined();
    expect(resolvePreferredDisplay({ id: desk.id, name: desk.name }, [desk, current])).toEqual(desk);
    expect(resolvePreferredDisplay({ id: "old" }, [reused])).toEqual(reused);
  });

  it("previews the first preference in the setup or marks a saved anchor as a preview", () => {
    const position = { id: "one", itemId: "editor", title: "", displayId: laptop.id, rect };
    const preview = previewWindows(saved, [laptop, current]);
    const waiting = { name: "Offline" };
    expect(preview({ ...position, preferredDisplays: [waiting, { id: current.id, name: current.name }] })).toEqual({ id: "old", fallback: false });
    expect(preview({ ...position, preferredDisplays: [waiting] })).toEqual({ id: laptop.id, fallback: true });
    expect(preview({ ...position, displayId: undefined, preferredDisplays: [waiting] })).toEqual({ id: laptop.id, fallback: true });
    expect(preview(position)).toEqual({ id: laptop.id, fallback: false });
  });

  it("recaptures into a uniquely recovered setup and keeps the other preferences in order", () => {
    const profile = { ...profileWithApp(), layouts: [{
      ...saved, displayWorkAreas: { [laptop.id]: laptop.workArea, old: desk.workArea }, placements: [
        { id: "keep-id", itemId: "editor", title: "Notes", displayId: laptop.id, rect, preferredDisplays: [
          { name: "Away" }, { name: desk.name, id: "old" }, { id: laptop.id },
        ] },
        { id: "untouched", itemId: "editor", title: "Other", displayId: "old", rect },
      ],
    }] };
    const windows = [openWindow("w1", { title: "Notes", displayId: current.id })];
    const translated = [laptop, current].map((display) => ({
      ...display, workArea: { ...display.workArea, x: display.workArea.x - 80, y: display.workArea.y + 20 },
    }));
    const next = mergeCapturedWindows(profile, { available: true, reason: null, displays: translated, windows }, new Set(["w1"]), "linux", false);
    expect(next.layouts).toHaveLength(1);
    expect(next.layouts?.[0].displays).toEqual(saved.displays);
    expect(next.layouts?.[0].placements[0]).toMatchObject({
      id: "keep-id", displayId: "old", preferredDisplays: [{ name: desk.name, id: current.id }, { name: "Away" }, { id: laptop.id }],
    });
    expect(next.layouts?.[0].placements[1]).toEqual(profile.layouts[0].placements[1]);
    expect(placeFromWindows(profile, "linux", translated, windows).layouts).toHaveLength(1);
  });

  it("preserves an unplugged same-model alternative when promoting the connected display", () => {
    const right = { ...desk, id: "right" };
    const setup = connectedSetup("linux", [desk, right]);
    const first = { name: desk.name, id: desk.id };
    const second = { name: right.name, id: right.id };
    const spare = { id: "HDMI-2" };
    const slot = { id: "keep", itemId: "editor", title: "Notes", displayId: desk.id, rect,
      preferredDisplays: [second, spare, first] };
    expect(chooseSetupDisplay(setup, [desk], desk.id, slot).preferredDisplays).toEqual([first, second, spare]);

    const laptopSetup = connectedSetup("linux", [desk]);
    const profile = { ...profileWithApp(), layouts: [{ ...laptopSetup, placements: [slot] }] };
    const windows = [openWindow("w1", { title: "Notes", displayId: desk.id })];
    const captured = mergeCapturedWindows(profile, { available: true, reason: null, displays: [desk], windows }, new Set(["w1"]), "linux", false);
    for (const layouts of [captured.layouts!, placeFromWindows(profile, "linux", [desk], windows).layouts]) {
      expect(layouts[0].placements[0].preferredDisplays).toEqual([first, second, spare]);
    }
  });

  it("recaptures into the matching recovered geometry instead of a mismatched exact topology", () => {
    const slot = { id: "keep", itemId: "editor", title: "Notes", displayId: "old", rect,
      preferredDisplays: [{ name: desk.name, id: "old" }, { id: laptop.id }] };
    const landscape = { ...saved, displayWorkAreas: { [laptop.id]: laptop.workArea, old: desk.workArea }, placements: [slot] };
    const portrait = connectedSetup("linux", [laptop, { ...current, workArea: {
      ...current.workArea, width: current.workArea.height, height: current.workArea.width,
    } }]);
    const profile = { ...profileWithApp(), layouts: [portrait, landscape] };
    const displays = [laptop, current];
    const windows = [openWindow("w1", { title: "Notes", displayId: current.id })];
    expect(closestSetup(profile.layouts, displays)).toBe(0);
    const captured = mergeCapturedWindows(profile, { available: true, reason: null, displays, windows }, new Set(["w1"]), "linux", false);
    for (const layouts of [captured.layouts!, placeFromWindows(profile, "linux", displays, windows).layouts]) {
      expect(layouts).toHaveLength(2);
      expect(layouts[0]).toBe(portrait);
      expect(layouts[1].placements[0]).toMatchObject({ id: "keep", displayId: "old",
        preferredDisplays: [{ name: desk.name, id: current.id }, { id: laptop.id }] });
    }
  });

  it("ranks measured geometry after topology and prefers legacy geometry over a known mismatch", () => {
    const full = connectedSetup("linux", [laptop, current]);
    const changed = { ...full, displayWorkAreas: { ...full.displayWorkAreas, [current.id]: { ...current.workArea, y: 500 } } };
    const legacy = { ...full, displayWorkAreas: undefined };
    const recovered = { ...saved, displayWorkAreas: { [laptop.id]: laptop.workArea, old: desk.workArea } };
    expect(closestSetup([changed, legacy, full], [laptop, current])).toBe(2);
    expect(closestSetup([changed, legacy], [laptop, current])).toBe(1);
    expect(closestSetup([recovered, changed], [laptop, current])).toBe(1);
    expect(sameSavedSetup(full, changed)).toBe(false);
    expect(sameSavedSetup(full, legacy)).toBe(false);
  });

  it.each([
    { savedId: "old", reverse: true, resized: false, measured: true },
    { savedId: "old", reverse: false, resized: true, measured: true },
    { savedId: "HDMI-1", reverse: true, resized: false, measured: true },
    { savedId: "HDMI-1", reverse: false, resized: false, measured: false },
  ])("keeps the original setup when capture cannot prove the same geometry ($savedId, $reverse, $resized, $measured)", ({ savedId, reverse, resized, measured }) => {
    const before: SavedLayout = {
      ...saved, displays: [laptop.id, savedId], displayNames: { [savedId]: current.name },
      displayWorkAreas: measured ? { [laptop.id]: laptop.workArea, [savedId]: desk.workArea } : undefined,
      placements: [{ id: "keep", itemId: "editor", title: "Notes", displayId: savedId, rect }],
    };
    const profile = { ...profileWithApp(), layouts: [before] };
    const displays = [laptop, { ...current, workArea: {
      ...current.workArea, x: reverse ? -current.workArea.width : current.workArea.x,
      width: resized ? current.workArea.height : current.workArea.width,
      height: resized ? current.workArea.width : current.workArea.height,
    } }];
    const windows = [openWindow("w1", { title: "Notes", displayId: current.id })];
    const captured = mergeCapturedWindows(profile, { available: true, reason: null, displays, windows }, new Set(["w1"]), "linux", false);
    for (const layouts of [captured.layouts!, placeFromWindows(profile, "linux", displays, windows).layouts]) {
      expect(layouts).toHaveLength(2);
      expect(layouts[0]).toBe(before);
      expect(layouts[1]).toMatchObject({ displays: [laptop.id, current.id], displayWorkAreas: { [current.id]: displays[1].workArea } });
      expect(layoutProblem({ ...profile, layouts })).toBeNull();
      expect(closestSetup(layouts, displays)).toBe(1);
    }
  });
});

describe("placeFromWindows", () => {
  it("finds a window saved with a space at the end of its title", () => {
    const title = "Notes ";
    const existing: SavedLayout = { ...connectedSetup("linux", liveDisplays), placements: [{ id: "p", itemId: "editor", title, displayId: "DP-1", rect }] };
    const open = [openWindow("w1", { title: "Other" }), openWindow("w2", { title })];
    expect(placeFromWindows({ ...profileWithApp(), layouts: [existing] }, "linux", liveDisplays, open, false).placed).toBe(1);
  });

  it("adds a setup for these displays and a placement for each app item with a window", () => {
    const profile = { ...profileWithApp(), layouts: undefined };
    const { layouts, placed } = placeFromWindows(profile, "linux", liveDisplays, [openWindow("w1", { rect: { x: -5, y: 0, width: 120, height: 50 } })]);
    expect(placed).toBe(1);
    expect(layouts).toHaveLength(1);
    expect(layouts[0]).toMatchObject({ platform: "linux", displays: ["eDP-1", "DP-1"], displayNames: { "eDP-1": "Laptop", "DP-1": "Desk Monitor" } });
    expect(layouts[0].placements).toEqual([
      { id: expect.any(String), itemId: "editor", title: "", displayId: "DP-1", preferredDisplays: [{ name: "Desk Monitor", id: "DP-1" }], rect: { x: 0, y: 0, width: 100, height: 50 } },
    ]);
  });

  it("moves existing placements in the matching setup, by title when they have one", () => {
    const existing: SavedLayout = {
      platform: "linux",
      displays: ["DP-1", "eDP-1"],
      displayNames: { old: "Old screen" },
      displayWorkAreas: connectedSetup("linux", liveDisplays).displayWorkAreas,
      placements: [
        { id: "p1", itemId: "editor", title: "Notes", displayId: "eDP-1", rect },
        { id: "p2", itemId: "editor", title: "Missing", displayId: "eDP-1", rect },
        { id: "p3", itemId: "browser", title: "", displayId: "eDP-1", rect },
        { id: "p4", itemId: "gone", title: "", displayId: "eDP-1", rect },
      ],
    };
    const other: SavedLayout = { platform: "windows", displays: ["DP-1", "eDP-1"], placements: [] };
    const profile = { ...profileWithApp(), layouts: [other, existing] };
    const windows = [openWindow("w1", { title: "Docs" }), openWindow("w2", { title: "Notes", displayId: "eDP-1" })];
    const { layouts, placed } = placeFromWindows(profile, "linux", liveDisplays, windows);
    expect(placed).toBe(1);
    expect(layouts[0]).toBe(other);
    const result = layouts[1];
    expect(result.displayNames).toEqual({ old: "Old screen", "eDP-1": "Laptop", "DP-1": "Desk Monitor" });
    expect(result.placements[0]).toMatchObject({ id: "p1", displayId: "eDP-1", rect: { x: 10, y: 10, width: 40, height: 80 } });
    expect(result.placements.slice(1)).toEqual(existing.placements.slice(1));
  });

  it("uses each window once", () => {
    const existing: SavedLayout = {
      ...connectedSetup("linux", liveDisplays),
      placements: [
        { id: "p1", itemId: "editor", title: "", displayId: "eDP-1", rect },
        { id: "p2", itemId: "editor", title: "", displayId: "eDP-1", rect },
      ],
    };
    const { layouts, placed } = placeFromWindows({ ...profileWithApp(), layouts: [existing] }, "linux", liveDisplays, [openWindow("w1")]);
    expect(placed).toBe(1);
    expect(layouts[0].placements[0].displayId).toBe("DP-1");
    expect(layouts[0].placements[1]).toEqual(existing.placements[1]);
  });

  it("adds nothing new when asked only to move", () => {
    const { layouts, placed } = placeFromWindows(profileWithApp(), "linux", liveDisplays, [openWindow("w1")], false);
    expect(placed).toBe(0);
    expect(layouts[0].placements).toEqual([]);
  });

  it("skips app items whose app has no window open", () => {
    const { placed } = placeFromWindows(profileWithApp(), "linux", liveDisplays, [openWindow("w1", { app: { kind: "desktopId", id: "other" } })]);
    expect(placed).toBe(0);
  });

  it("never records frames for excluded windows in capture or placement updates", () => {
    const excludedWindow = openWindow("w-ex", { excluded: true, assignment: { state: "skipped", reason: "Excluded · not positioned" } });
    const { layouts, placed } = placeFromWindows(profileWithApp(), "linux", liveDisplays, [excludedWindow]);
    expect(placed).toBe(0);
    expect(layouts[0].placements).toEqual([]);

    const captured = captureItems(
      { available: true, reason: null, displays: liveDisplays, windows: [excludedWindow] },
      new Set(["w-ex"]),
      "linux",
      true,
    );
    expect(captured.items).toEqual([]);
    expect(captured.layouts[0].placements).toEqual([]);
    expect(captureAssignmentProblem(excludedWindow, [excludedWindow])).toBe("Excluded · not positioned");
  });
});

describe("captureItems", () => {
  const otherId = { kind: "desktopId" as const, id: "org.example.Chat" };
  const open: OpenWindows = {
    available: true,
    reason: null,
    displays: liveDisplays,
    windows: [
      openWindow("w1", { title: "Docs" }),
      openWindow("w2", { title: "Notes", displayId: "eDP-1", app: { kind: "desktopId", id: "org.example.Editor.desktop" } }),
      openWindow("w3", { app: otherId, appName: "Chat", title: "General", rect: { x: 90, y: 0, width: 30, height: 100 } }),
      openWindow("w4", { app: otherId, appName: "Chat", title: "Not chosen" }),
    ],
  };

  it("makes one item per app and a placement per chosen window", () => {
    const { items, layouts } = captureItems(open, new Set(["w1", "w2", "w3"]), "linux");
    expect(items.map(({ label }) => label)).toEqual(["Editor", "Chat"]);
    expect(items[0].targets).toEqual({
      windows: { type: "unavailable" },
      macos: { type: "unavailable" },
      linux: { type: "app", app: editorId },
    });
    expect(layouts).toHaveLength(1);
    expect(layouts[0]).toMatchObject({ platform: "linux", displays: ["eDP-1", "DP-1"] });
    expect(layouts[0].placements.map(({ itemId, title, displayId, rect: r }) => ({ itemId, title, displayId, rect: r }))).toEqual([
      { itemId: items[0].id, title: "Docs", displayId: "DP-1", rect: { x: 10, y: 10, width: 40, height: 80 } },
      { itemId: items[0].id, title: "Notes", displayId: "eDP-1", rect: { x: 10, y: 10, width: 40, height: 80 } },
      { itemId: items[1].id, title: "General", displayId: "DP-1", rect: { x: 70, y: 0, width: 30, height: 100 } },
    ]);
    expect(layoutProblem({ id: "new", name: "New", items, layouts })).toBeNull();
  });

  it("makes items but no setup when no displays are known", () => {
    const { items, layouts } = captureItems({ ...open, displays: [] }, new Set(["w3"]), "windows");
    expect(items).toHaveLength(1);
    expect(items[0].targets.windows).toEqual({ type: "app", app: otherId });
    expect(layouts).toEqual([]);
  });

  it("makes nothing when no window is chosen", () => {
    expect(captureItems(open, new Set(), "linux")).toEqual({ items: [], layouts: [{ ...connectedSetup("linux", liveDisplays) }] });
  });

  it("captures chosen tree order across apps only when opted in", () => {
    const managed: OpenWindows = { ...open, windows: open.windows.slice(0, 3).map((window, i) => ({ ...window, assignment: { state: "managed", desk: "Code", order: 2 - i } })) };
    const chosen = new Set(["w1", "w2", "w3"]);
    expect(captureItems(managed, chosen, "linux").layouts[0].placements.map((p) => p.desk)).toEqual([undefined, undefined, undefined]);
    const captured = captureItems(managed, chosen, "linux", true);
    expect(captured.layouts[0].placements.map((p) => [p.title, p.desk])).toEqual([["", "Code"], ["Notes", "Code"], ["Docs", "Code"]]);
    expect(captured.items).toHaveLength(2);
  });

  it("keeps an app's only window untitled when its Workspace is captured, now and on a later update", () => {
    const only: OpenWindows = { ...open, windows: [{ ...open.windows[2], assignment: { state: "managed", desk: "Code", order: 0 } }] };
    const saved = mergeCapturedWindows({ id: "work", name: "Work", items: [] }, only, new Set(["w3"]), "linux", true);
    expect(saved.layouts![0].placements.map((p) => [p.title, p.desk])).toEqual([["", "Code"]]);
    const later: OpenWindows = { ...only, windows: [{ ...only.windows[0], title: "Another page", assignment: { state: "managed", desk: "Mail", order: 0 } }] };
    const updated = mergeCapturedWindows(saved, later, new Set(["w3"]), "linux", true);
    expect(updated.layouts![0].placements.map((p) => [p.id, p.title, p.desk])).toEqual([[saved.layouts![0].placements[0].id, "", "Mail"]]);
  });

  it("saves a captured Workspace by ID", () => {
    rememberWorkspaceIds([{ id: "code", name: "Deep work" }]);
    const managed: OpenWindows = { ...open, windows: [{ ...open.windows[0], assignment: { state: "managed", desk: "Deep work", order: 0 } }] };
    const chosen = new Set([managed.windows[0].id]);
    expect(captureItems(managed, chosen, "windows", true).layouts[0].placements[0].desk).toBe("code");
    const merged = mergeCapturedWindows({ id: "work", name: "Work", items: [] }, managed, chosen, "windows", true);
    expect(merged.layouts![0].placements[0].desk).toBe("code");
    rememberWorkspaceIds([]);
  });

  it("keeps a Workspace's layout, and lists it once, when only some windows are captured again by ID", () => {
    rememberWorkspaceIds([{ id: "code", name: "Code" }, { id: "post", name: "Mail" }]);
    const managed: OpenWindows = { ...open, windows: open.windows.slice(0, 3).map((window, i) => ({ ...window, assignment: { state: "managed", desk: "Code", order: i } })) };
    const all = new Set(managed.windows.map(({ id }) => id));
    const saved = mergeCapturedWindows({ id: "work", name: "Work", items: [] }, managed, all, "macos", true);
    for (const placement of saved.layouts![0].placements) placement.desk = "Code";
    const bench: Profile = { ...saved, landingDesk: "Mail", workspaceLayouts: { Code: "tiles", Mail: "zones" } };
    const merged = mergeCapturedWindows(bench, managed, new Set([managed.windows[0].id]), "macos", true);
    expect(merged.layouts![0].placements.map(({ desk }) => desk).sort()).toEqual(["Code", "Code", "code"]);
    expect(benchWorkspaces(merged, "macos")).toEqual(["code", "post"]);
    expect(benchWorkspaces(merged, "macos").map((name) => benchWorkspaceLayout(merged, name))).toEqual(["tiles", "zones"]);
    expect(withWorkspaceLayout(merged, "code", "accordion").workspaceLayouts).toEqual({ code: "accordion", Mail: "zones" });
    rememberWorkspaceIds([]);
  });

  it("keeps a renamed Workspace's layout from a new Workspace that takes its old name", () => {
    rememberWorkspaceIds([{ id: "mail", name: "Post" }, { id: "mail-2", name: "mail" }, { id: "deep-work", name: "Deep work" }]);
    const bench: Profile = { id: "work", name: "Work", items: [], workspaceLayouts: { mail: "accordion", "Deep work": "zones" } };
    expect(benchWorkspaceLayout(bench, "mail")).toBe("accordion");
    expect(benchWorkspaceLayout(bench, "mail-2")).toBe("unchanged");
    expect(benchWorkspaceLayout(bench, "deep-work")).toBe("zones");
    expect(withWorkspaceLayout(bench, "mail-2", "tiles").workspaceLayouts).toEqual({ mail: "accordion", "Deep work": "zones", "mail-2": "tiles" });
    rememberWorkspaceIds([]);
  });

  it("reports unmanaged, unavailable, blank and duplicate same-app rows without assigning them", () => {
    const duplicate = { ...open.windows[0], id: "duplicate" };
    expect(captureAssignmentProblem(open.windows[0], [...open.windows, duplicate])).toContain("distinct");
    expect(captureAssignmentProblem({ ...duplicate, title: " " }, [...open.windows, { ...duplicate, title: " " }])).toContain("distinct");
    expect(captureAssignmentProblem(open.windows[0], open.windows)).toContain("unavailable");
    const skipped: OpenWindow = { ...open.windows[0], assignment: { state: "skipped", reason: "Manager disabled" } };
    expect(captureAssignmentProblem(skipped, [skipped])).toBe("Manager disabled");
    const result = captureItems({ ...open, windows: [skipped, duplicate] }, new Set([skipped.id, duplicate.id]), "linux", true);
    expect(result.layouts[0].placements.every((p) => !p.desk)).toBe(true);
    expect(layoutProblem({ id: "new", name: "New", ...result })).toBeNull();
  });

  it("merges only chosen placements and orders selected slots without touching unticked rows", () => {
    const selected = new Set(["w1", "w2"]);
    const baseCapture = captureItems(open, new Set(["w1", "w2", "w3"]), "linux");
    const profile: Profile = { id: "work", name: "Work", ...baseCapture, landingDesk: "Mail" };
    const [first, second, untouched] = profile.layouts![0].placements;
    profile.layouts![0].placements = [first, untouched, second];
    first.desk = "Old";
    const managed: OpenWindows = { ...open, windows: open.windows.map((window, i) => ({ ...window, assignment: { state: "managed", desk: "Code", order: 3 - i } })) };
    const next = mergeCapturedWindows(profile, managed, selected, "linux", true);
    expect(next.landingDesk).toBe("Mail");
    expect(next.items).toEqual(profile.items);
    expect(next.layouts![0].placements.map((p) => p.title)).toEqual(["Notes", "General", "Docs"]);
    expect(next.layouts![0].placements[1]).toBe(untouched);
    expect(next.layouts![0].placements[2].desk).toBe("Code");
    const skipped = mergeCapturedWindows(profile, open, new Set(["w1"]), "linux", true);
    expect(skipped.layouts![0].placements[0].desk).toBe("Old");
    expect(skipped.layouts![0].placements[1]).toBe(untouched);
  });

  it("keeps skipped rows in their saved order when enumeration is reversed", () => {
    const base = captureItems(open, new Set(["w1", "w2", "w3"]), "linux");
    const profile: Profile = { id: "work", name: "Work", ...base };
    const reversed = { ...open, windows: [...open.windows].reverse() };
    const next = mergeCapturedWindows(profile, reversed, new Set(["w1", "w2", "w3"]), "linux", true);
    expect(next.layouts![0].placements.map((p) => p.id)).toEqual(profile.layouts![0].placements.map((p) => p.id));
  });

  it("uses exact selectors for one chosen window while preserving its unticked same-app peer", () => {
    const base = captureItems(open, new Set(["w2"]), "linux");
    const profile: Profile = { id: "work", name: "Work", ...base };
    const untouched = profile.layouts![0].placements[0];
    const next = mergeCapturedWindows(profile, open, new Set(["w1"]), "linux", false);
    expect(next.layouts![0].placements[0]).toBe(untouched);
    expect(next.layouts![0].placements.map((p) => p.title)).toEqual(["Notes", "Docs"]);
    expect(ambiguousPlacements(next, next.layouts![0]).size).toBe(0);
    const closedPeer = { ...open, windows: [open.windows[0]] };
    const afterClose = mergeCapturedWindows(profile, closedPeer, new Set(["w1"]), "linux", false);
    expect(afterClose.layouts![0].placements).toMatchObject([{ id: untouched.id, title: "", rect: open.windows[0].rect }]);
    const bothSaved = mergeCapturedWindows(next, { ...open, windows: [{ ...open.windows[0], title: "Renamed" }] }, new Set(["w1"]), "linux", false);
    expect(bothSaved.layouts![0].placements.map((p) => p.title)).toEqual(["Notes", "Docs", "Renamed"]);
  });

  it("gives an app's untitled place to one of its windows when it gains a second one", () => {
    const single = { ...open, windows: [open.windows[0]] };
    const saved = mergeCapturedWindows({ id: "work", name: "Work", items: [] }, single, new Set(["w1"]), "linux", false);
    const [untitled] = saved.layouts![0].placements;
    expect(untitled.title).toBe("");
    for (const [chosen, titles] of [[["w1", "w2"], ["Docs", "Notes"]], [["w1"], ["Docs"]], [["w2"], ["Notes"]]]) {
      for (const assignments of [false, true]) {
        const { layouts } = mergeCapturedWindows(saved, open, new Set(chosen), "linux", assignments);
        expect(layouts![0].placements.map(({ title }) => title)).toEqual(titles);
        expect(layouts![0].placements[0].id).toBe(untitled.id);
        expect(ambiguousPlacements(saved, layouts![0]).size).toBe(0);
      }
    }
    const broken = mergeCapturedWindows(saved, open, new Set(["w1", "w2"]), "linux", false);
    broken.layouts![0].placements.unshift({ ...untitled, id: "left-over" });
    const mended = mergeCapturedWindows(broken, open, new Set(["w1", "w2"]), "linux", false);
    expect(mended.layouts![0].placements.map(({ title }) => title)).toEqual(["Docs", "Notes"]);
  });

  it("moves an app's only place to its only window after the title changes", () => {
    const profile: Profile = { id: "work", name: "Work", ...captureItems(open, new Set(["w2"]), "linux") };
    const [saved] = profile.layouts![0].placements;
    const update = (windows: OpenWindow[]) => placeFromWindows(profile, "linux", open.displays, windows);
    const moved = { ...open.windows[0], title: "Renamed", rect: { x: 10, y: 10, width: 40, height: 40 } };
    const alone = update([moved]);
    expect(alone.placed).toBe(1);
    expect(alone.layouts[0].placements).toMatchObject([{ id: saved.id, title: saved.title, rect: moved.rect }]);
    expect(update([moved, { ...moved, id: "w9", title: "Other" }]).placed).toBe(0);
    expect(update([{ ...moved, excluded: true }]).placed).toBe(0);
  });

  it("adds chosen apps and setups, reuses a unique wildcard and handles absent displays", () => {
    const profile = profileWithApp();
    const next = mergeCapturedWindows(profile, open, new Set(["w3"]), "linux", false);
    expect(next.items).toHaveLength(3);
    expect(next.layouts![0].placements).toHaveLength(1);
    const single = { ...open, windows: [open.windows[0]] };
    const first = mergeCapturedWindows(profile, single, new Set(["w1"]), "linux", false);
    const placement = first.layouts![0].placements[0];
    const second = mergeCapturedWindows(first, single, new Set(["w1"]), "linux", false);
    expect(second.layouts![0].placements[0].id).toBe(placement.id);
    expect(second.layouts![0].placements).toHaveLength(1);
    expect(mergeCapturedWindows(profile, { ...open, displays: [] }, new Set(["w3"]), "linux", false).layouts).toEqual([]);
  });
});

describe("folder windows", () => {
  const app = { kind: "bundleId" as const, id: "com.microsoft.VSCode" };
  const off = { type: "unavailable" as const };
  const item = (id: string, folder?: string) => ({ id, label: id, targets: { macos: { type: "app" as const, app, ...(folder ? { folder } : {}) }, windows: off, linux: off } });
  const place = (id: string, title = "") => ({ id, itemId: id, title, displayId: "d1", rect: { x: 0, y: 0, width: 50, height: 100 } });

  it("match editor titles, clash only when they can't be told apart, and update by folder", () => {
    for (const title of ["mod.rs — nimble", "nimble", "● mod.rs — nimble"]) expect(namesFolder(title, "/dev/nimble")).toBe(true);
    expect(namesFolder("main.rs — Caf\u00e9", "/Users/me/Cafe\u0301")).toBe(true);
    expect(namesFolder("mod.rs — nimble-docs", "/dev/nimble")).toBe(false);
    for (const title of ["main.rs (nimble) - Sublime Text", "main.rs • (docs, nimble) - Sublime Text (UNREGISTERED)", "untitled (nimble, docs) — Sublime Text"]) {
      expect(namesFolder(title, "/dev/nimble"), title).toBe(true);
    }
    expect(namesFolder("a.rs (site (old)) - Sublime Text", "/dev/site (old)")).toBe(true);
    for (const title of ["nimble (docs) - Sublime Text", "a.rs (nimble-docs) - Sublime Text", "a (nimble).rs (docs) - Sublime Text", "a(nimble) - Sublime Text", "main.rs (nimble)"]) {
      expect(namesFolder(title, "/dev/nimble"), title).toBe(false);
    }
    const layout = { platform: "macos" as const, displays: ["d1"], displayWorkAreas: { d1: { x: 0, y: 0, width: 100, height: 100 } },
      placements: [place("one"), place("two")] };
    const bench = { id: "b", name: "B", items: [item("one", "/dev/one"), item("two", "/dev/two")], layouts: [layout] };
    expect(ambiguousPlacements(bench, layout).size).toBe(0);
    expect(ambiguousPlacements({ ...bench, items: [item("one", "/dev/one"), item("two", "/x/one")] }, layout).size).toBe(2);
    expect(ambiguousPlacements({ ...bench, items: [item("one"), item("two", "/dev/two")] }, layout).size).toBe(2);
    const open = { available: true, reason: null, displays: [{ id: "d1", name: "Main", primary: true, workArea: { x: 0, y: 0, width: 100, height: 100 } }],
      windows: [{ id: "w1", app, appName: "Code", title: "b — two", displayId: "d1", rect: { x: 50, y: 0, width: 50, height: 100 } }, { id: "w2", app, appName: "Code", title: "a — one", displayId: "d1", rect: { x: 0, y: 0, width: 100, height: 100 } }] };
    const merged = mergeCapturedWindows(bench, open, new Set(["w1", "w2"]), "macos", false);
    expect(merged.items).toHaveLength(2);
    expect(merged.layouts?.[0].placements.map(({ id, title, rect }) => [id, title, rect.x, rect.width])).toEqual([["one", "", 0, 100], ["two", "", 50, 50]]);
  });

  it("drop the editor's own untitled place when its only window belongs to a folder", () => {
    const layout = { platform: "macos" as const, displays: ["d1"], displayWorkAreas: { d1: { x: 0, y: 0, width: 100, height: 100 } }, placements: [place("editor")] };
    const bench = { id: "b", name: "B", items: [item("editor"), item("two", "/dev/two")], layouts: [layout] };
    const open = { available: true, reason: null, displays: [{ id: "d1", name: "Main", primary: true, workArea: { x: 0, y: 0, width: 100, height: 100 } }],
      windows: [{ id: "w1", app, appName: "Code", title: "b — two", displayId: "d1", rect: { x: 50, y: 0, width: 50, height: 100 } }] };
    const alone = mergeCapturedWindows(bench, open, new Set(["w1"]), "macos", false);
    expect(alone.layouts![0].placements.map(({ itemId }) => itemId)).toEqual(["two"]);
    expect(ambiguousPlacements(alone, alone.layouts![0]).size).toBe(0);
  });
});
