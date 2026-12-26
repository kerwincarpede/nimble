import { waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { mockCommands } from "../../test/mockCommands";
import type { LiveWorkspaceRequest, ManagementStatus, NamedWorkspace, WorkspaceSnapshot } from "../api";
import { ruleFor } from "../tiling";
import { awayDisplays, forgetRule, keptIds, notConnected } from "./remembered";

const builtIn = { id: "1", name: "Built-in", primary: true, builtIn: true, workArea: { x: 0, y: 0, width: 1512, height: 945 } };
const hisense = { id: "H1", name: "HISENSE", primary: false, workArea: { x: 1512, y: 0, width: 3840, height: 2160 } };
const row = (name: string, display: string): NamedWorkspace =>
  ({ name, color: null, displays: display ? [display] : [], enter: [], leave: [], keys: [], benches: [], commands: [] });
const rows = [row("Code", "H1"), row("Mail", "")];
const tiling = { displays: [{ id: "H1", layout: "accordion" as const, inner: 4 }] };
const unplugged: ManagementStatus = { ownership: "manager", displays: [builtIn] };
const EARLIER = "nimble.workspaces.knownDisplays";

async function fresh() {
  vi.resetModules();
  return import("./remembered");
}

function backend() {
  const actions: LiveWorkspaceRequest[] = [];
  const calls = mockCommands({
    live_workspace_request: ({ request }) => {
      actions.push(request);
      return {} as WorkspaceSnapshot;
    },
  });
  return { actions, calls };
}

describe("remembered displays", () => {
  beforeEach(() => localStorage.clear());

  it("lists the names Nimble saved on this Mac with the connected ones, and forgets through the backend", async () => {
    const { knownDisplays, noteDisplays, forgetKnownDisplay } = await fresh();
    const { actions } = backend();
    const saved: ManagementStatus = { ...unplugged, knownDisplays: [{ id: "1", name: "Built-in" }, { id: "H1", name: "HISENSE 55" }] };
    expect(knownDisplays(saved)).toEqual(saved.knownDisplays);
    expect(knownDisplays(unplugged)).toEqual([]);
    expect(noteDisplays({ ownership: "manager", displays: [{ ...builtIn, name: "Retina" }, hisense] })).toEqual([
      { id: "1", name: "Retina" }, { id: "H1", name: "HISENSE" },
    ]);
    expect(noteDisplays({ ...saved, displays: [builtIn, { ...hisense, id: "LG", name: "LG" }] })).toEqual([
      { id: "1", name: "Built-in" }, { id: "H1", name: "HISENSE 55" }, { id: "LG", name: "LG" },
    ]);
    expect(notConnected(knownDisplays(saved), { ownership: "manager", displays: [builtIn, hisense] }, tiling, rows)).toEqual([]);
    const away = notConnected(noteDisplays(saved), unplugged, tiling, rows);
    expect(away).toEqual([{ id: "H1", name: "HISENSE 55", workspaces: ["Code"], layout: true, gaps: true, bar: false }]);
    expect(notConnected(knownDisplays(saved), unplugged, null, [], ["H1", "LG-7"])).toEqual([
      { id: "H1", name: "HISENSE 55", workspaces: [], layout: false, gaps: false, bar: true },
      { id: "LG-7", name: "LG-7", workspaces: [], layout: false, gaps: false, bar: true },
    ]);
    expect(notConnected(knownDisplays(saved), unplugged, null, [row("Mail", "")])).toEqual([]);
    expect(forgetRule(tiling, away[0], knownDisplays(saved))).toEqual({});
    expect(forgetRule({ displays: [...tiling.displays, { name: "LG", inner: 2 }] }, away[0], knownDisplays(saved))).toEqual({ displays: [{ name: "LG", inner: 2 }] });
    await forgetKnownDisplay("H1");
    expect(actions).toEqual([{ kind: "manage", action: { forgetDisplay: "H1" } }]);
  });

  it("keeps a reconnected monitor's name rule when its former ID is forgotten", () => {
    const known = [{ id: "H1", name: "HISENSE" }, { id: "H2", name: "HISENSE" }];
    const settings = { displays: [{ name: "HISENSE", inner: 4 }, { id: "H1", inner: 2 }] };
    const status = { ...unplugged, displays: [builtIn, { ...hisense, id: "H2" }] };
    expect(notConnected(known, status, { displays: [settings.displays[0]] }, [row("Code", "HISENSE")])).toEqual([]);
    expect(forgetRule(settings, known[0], known)).toEqual({ displays: [{ name: "HISENSE", inner: 4 }] });
    expect(notConnected(known, unplugged, settings, [row("Code", "HISENSE")])).toEqual([
      { id: "H1", name: "HISENSE", workspaces: [], layout: false, gaps: true, bar: false },
    ]);
  });

  it("lists a monitor with two IDs once, with everything saved under either", () => {
    const known = [{ id: "H2", name: "HISENSE", otherIds: ["H1"] }];
    const zones = { ...row("Mail", ""), displayLayouts: { H1: { layout: "zones" as const } } };
    const [away, ...others] = awayDisplays(known, unplugged, tiling, [row("Code", "HISENSE"), zones], ["H1"]);
    expect(others).toEqual([]);
    expect(away).toEqual({ ...known[0], workspaces: ["Code"], layout: true, gaps: true, zones: true, bar: true });
    expect(forgetRule(tiling, away, known)).toEqual({});
    const back = { ...unplugged, displays: [builtIn, { ...hisense, id: "H2", otherIds: ["H1"] }] };
    expect(awayDisplays(known, back, tiling, [row("Code", "HISENSE"), zones], ["H1"])).toEqual([]);
    expect(ruleFor(tiling.displays, back.displays[1], back.displays)).toBe(0);
    const both = { displays: [...tiling.displays, { id: "H2", inner: 8 }] };
    expect(awayDisplays(known, back, both, [])).toEqual([]);
    expect(awayDisplays(known, unplugged, both, []).map(({ id }) => id)).toEqual(["H2"]);
    expect(keptIds(away, ["H1", "LG"])).toEqual(["H1"]);
  });

  it("moves names kept in this browser to the backend once and keeps showing them meanwhile", async () => {
    const { noteDisplays, moveEarlierDisplays, forgetKnownDisplay } = await fresh();
    const { actions } = backend();
    localStorage.setItem(EARLIER, JSON.stringify([{ id: "H1", name: "HISENSE" }, { id: 2 }]));
    expect(noteDisplays(unplugged)).toEqual([{ id: "H1", name: "HISENSE" }, { id: "1", name: "Built-in" }]);
    noteDisplays(unplugged);
    await moveEarlierDisplays();
    await waitFor(() => expect(localStorage.getItem(EARLIER)).toBeNull());
    expect(actions).toEqual([{ kind: "manage", action: { rememberDisplays: [{ id: "H1", name: "HISENSE" }] } }]);
    void forgetKnownDisplay("H1");
    expect(noteDisplays(unplugged)).toEqual([{ id: "1", name: "Built-in" }]);
  });

  it("drops a broken earlier list and tries again after a failed move", async () => {
    const { moveEarlierDisplays } = await fresh();
    const { actions } = backend();
    localStorage.setItem(EARLIER, "{");
    expect(await moveEarlierDisplays()).toBeNull();
    expect(localStorage.getItem(EARLIER)).toBeNull();
    expect(await moveEarlierDisplays()).toBeNull();
    expect(actions).toEqual([]);

    let fail = true;
    mockCommands({
      live_workspace_request: ({ request }) => {
        actions.push(request);
        if (fail) throw new Error("Window management is starting.");
        return {} as WorkspaceSnapshot;
      },
    });
    localStorage.setItem(EARLIER, JSON.stringify([{ id: "H1", name: "HISENSE" }]));
    expect(await moveEarlierDisplays()).toBeNull();
    expect(localStorage.getItem(EARLIER)).not.toBeNull();
    fail = false;
    expect(await moveEarlierDisplays()).toEqual({});
    expect(localStorage.getItem(EARLIER)).toBeNull();
    expect(actions).toHaveLength(2);
  });

  it("puts a closed MacBook's waiting Workspaces and settings on the one built-in display", () => {
    const known = [{ id: "UUID-1", name: "Built-in Retina Display" }, { id: "H1", name: "HISENSE" }];
    const settings = { displays: [{ name: "Built-in Retina Display", inner: 12 }] };
    const closed = { ...unplugged, displays: [hisense] };
    expect(awayDisplays(known, closed, settings, [row("Code", "built-in"), row("Mail", "HISENSE")])).toEqual([
      { id: "UUID-1", name: "Built-in Retina Display", workspaces: ["Code"], layout: false, gaps: true, bar: false },
    ]);
  });

  it("lists a display that only has its own main area", () => {
    const status = { ownership: "manager" as const, displays: [] };
    const known = [{ id: "H", name: "HISENSE" }];
    expect(awayDisplays(known, status, { displays: [{ id: "H", mainAndStack: { size: 70 } }] }, [])).toMatchObject([{ id: "H", mainAndStack: true }]);
    expect(awayDisplays(known, status, { displays: [{ id: "H", mainAndStack: {} }] }, [])).toEqual([]);
  });

  it("lists displays only the configuration names, so each can still be opened and forgotten", () => {
    const settings = { displays: [{ name: "SAMSUNG", outer: { top: 40 } }, { name: "Built-in", inner: 2 }] };
    const away = awayDisplays([{ id: "1", name: "Built-in" }], unplugged, settings, [row("Code", "DELL"), row("Mail", "built-in"), row("Docs", "SAMSUNG")]);
    expect(away).toEqual([
      { id: "SAMSUNG", name: "SAMSUNG", workspaces: ["Docs"], layout: false, gaps: true, bar: false },
      { id: "DELL", name: "DELL", workspaces: ["Code"], layout: false, gaps: false, bar: false },
    ]);
    expect(forgetRule(settings, away[0], [{ id: "1", name: "Built-in" }])).toEqual({ displays: [{ name: "Built-in", inner: 2 }] });
  });
});
