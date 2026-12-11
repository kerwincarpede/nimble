import type { ReactNode } from "react";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { HostContext, type Host } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import type { Leader, LeaderConfig } from "../leader/types";
import { LeadersContext, type Leaders } from "../leader/useLeaders";
import { type Action, type AppId, type Target } from "../runtime/types";
import { mockCommands } from "../test/mockCommands";
import type { ActivityEntry, Profile, SavedLayout } from "./api";
import { Activity, LeaderCutsSection } from "./Sections";

const OFF: Target = { type: "unavailable" };
const FIGMA: AppId = { kind: "bundleId", id: "com.figma.Desktop" };
const figma: Action = { id: "figma", label: "Figma", targets: { macos: { type: "app", app: FIGMA }, windows: OFF, linux: OFF } };

function layout(ids: string[]): SavedLayout {
  return {
    platform: "macos",
    displays: ids,
    displayNames: { d1: "Built-in", d2: "Studio" },
    placements: [{ id: `p-${ids.join("")}`, itemId: "figma", title: "", displayId: ids[ids.length - 1], rect: { x: 0, y: 0, width: 50, height: 100 } }],
  };
}

const work: Profile = { id: "work", name: "Client work", items: [figma], layouts: [layout(["d1", "d2"]), layout(["d1"])] };

function leader(id: string, name: string, key: string, items: Leader["items"] = []): Leader {
  return { id, name, trigger: { key, mode: "shortcut", holdMs: 300 }, helpMode: "delayed", helpDelayMs: 2000, items };
}

const main = leader("main", "Main", "Control+Space", [
  { type: "workspace", key: "c", label: "Launch Client work", profileId: "work", mode: "activate" },
  {
    type: "submenu",
    key: "w",
    label: "Windows",
    items: [{ type: "workspace", key: "r", label: "Rearrange Client work", profileId: "work", mode: "restore" }],
  },
]);
const second = leader("second", "Second", "F5");

function leaders(config: LeaderConfig | null, edit = vi.fn()): Leaders {
  return {
    config,
    saved: config,
    status: null,
    dirty: false,
    saving: false,
    changedOutside: false,
    error: null,
    recoveredFrom: null,
    edit,
    save: async () => true,
    discard: () => {},
    reload: () => {},
  };
}

function wrap(children: ReactNode, { host = { platform: "macos", wayland: false }, value = leaders(null) }: { host?: Host; value?: Leaders } = {}) {
  return (
    <HostContext.Provider value={host}>
      <LeadersContext.Provider value={value}>
        <ToastProvider>{children}</ToastProvider>
      </LeadersContext.Provider>
    </HostContext.Provider>
  );
}

describe("Activity", () => {
  it("shows all retained runs with their outcome", async () => {
    const at = new Date(2026, 10, 3, 9, 12).getTime();
    const entries: ActivityEntry[] = [
      { at, mode: "activate", state: "finished", total: 3, done: 2, note: "Slack is not installed" },
      { at: at - 1, mode: "activate", state: "cancelled", total: 3, done: 1, note: null },
      { at: at - 2, mode: "restore", state: "finished", total: 2, done: 2, note: null },
      { at: at - 3, mode: "restore", state: "finished", total: 2, done: 1, note: "1 window stayed put" },
      { at: at - 4, mode: "activate", state: "finished", total: 1, done: 1, note: null },
    ];
    const calls = mockCommands({ workspace_request: () => entries });
    render(<Activity profileId="work" profileName="Client work" version={3} onClose={() => {}} />);
    const section = screen.getByRole("dialog", { name: "Recent runs" });
    expect(await within(section).findByText("Launched · 2 of 3 ready · Slack is not installed")).toBeInTheDocument();
    expect(within(section).getByText("Cancelled · 1 of 3 done")).toBeInTheDocument();
    expect(within(section).getByText("Windows rearranged")).toBeInTheDocument();
    expect(within(section).getByText("1 window stayed put")).toBeInTheDocument();
    expect(within(section).getAllByRole("listitem").map((row) => row.lastElementChild?.textContent)).toEqual([
      "Launched · 2 of 3 ready · Slack is not installed", "Cancelled · 1 of 3 done", "Windows rearranged",
      "1 window stayed put", "Launched · 1 of 1 ready",
    ]);
    expect(calls[0].payload).toEqual({ request: { kind: "activity", profileId: "work" } });
  });

  it("says nothing has run yet when the history can't be read", async () => {
    mockCommands({
      workspace_request: () => {
        throw new Error("no history");
      },
    });
    render(<Activity profileId="work" profileName="Client work" version={0} onClose={() => {}} />);
    expect(await screen.findByText("Not run yet. Launches, switches and rearranges show up here.")).toBeInTheDocument();
  });
});

describe("LeaderCutsSection", () => {
  it("says why a key can't be added when Leader Cuts can't load", () => {
    render(wrap(<LeaderCutsSection profile={work} onShowLeader={() => {}} />, { value: { ...leaders(null), error: "leaders.toml is broken" } }));
    const add = screen.getByRole("button", { name: "Add a key in Leader Cuts" });
    expect(add).toBeDisabled();
    expect(add).toHaveAccessibleDescription("Leader Cuts couldn't load: leaders.toml is broken");
  });

  it("shows every key that reaches the workspace", async () => {
    const user = userEvent.setup();
    const onShowLeader = vi.fn();
    render(wrap(<LeaderCutsSection profile={work} onShowLeader={onShowLeader} />, { value: leaders({ leaders: [main] }) }));
    expect(screen.getByText("launches it")).toBeInTheDocument();
    expect(screen.getByText("rearranges its windows")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Show in Leader Cuts" }));
    expect(onShowLeader).toHaveBeenCalledWith({ leaderId: "main", keys: ["c"] });
    expect(screen.queryByRole("button", { name: "Add a key in Leader Cuts" })).not.toBeInTheDocument();
  });

  it("prints named and numpad keys as the leader's keyboard does", () => {
    const numpad = leader("num", "Num", "F5", [
      { type: "submenu", key: "PageUp", label: "Up", items: [{ type: "workspace", key: "Numpad5", label: "Launch Client work", profileId: "work", mode: "activate" }] },
    ]);
    render(wrap(<LeaderCutsSection profile={work} onShowLeader={() => {}} />, { value: leaders({ leaders: [numpad] }), host: { platform: "windows", wayland: false } }));
    expect(screen.getByText("PgUp")).toBeInTheDocument();
    expect(screen.getByText("Num 5")).toBeInTheDocument();
    expect(screen.queryByText("Numpad5")).not.toBeInTheDocument();
  });

  it("adds a Launch key on a free key of the first leader, then shows it there", async () => {
    const user = userEvent.setup();
    const edit = vi.fn();
    const onShowLeader = vi.fn();
    const taken = { type: "workspace" as const, key: "o", label: "Other", profileId: "other", mode: "activate" as const };
    render(wrap(<LeaderCutsSection profile={{ ...work, id: "ops", name: "Ops" }} onShowLeader={onShowLeader} />, { value: leaders({ leaders: [{ ...main, items: [taken] }, second] }, edit) }));
    await user.click(screen.getByRole("button", { name: "Add a key in Leader Cuts" }));
    expect(edit).toHaveBeenCalledExactlyOnceWith({ leaders: [{ ...main, items: [taken, { type: "workspace", key: "p", autoLabel: true, label: "Launch Ops", profileId: "ops", mode: "activate" }] }, second] });
    expect(onShowLeader).toHaveBeenCalledWith({ leaderId: "main", keys: ["p"] });
  });

  it("only opens Leader Cuts when there is no leader or no free key", async () => {
    const user = userEvent.setup();
    const edit = vi.fn();
    const onShowLeader = vi.fn();
    const { unmount } = render(wrap(<LeaderCutsSection profile={work} onShowLeader={onShowLeader} />, { value: leaders({ leaders: [] }, edit) }));
    expect(screen.getByText("No key reaches this Bench yet.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Add a key in Leader Cuts" }));
    expect(onShowLeader).toHaveBeenLastCalledWith({ leaderId: null });
    unmount();
    const full = leader("full", "Full", "F5", [..."abcdefghijklmnopqrstuvwxyz0123456789"].map((key) => ({ type: "workspace", key, label: key, profileId: "other", mode: "activate" })));
    render(wrap(<LeaderCutsSection profile={work} onShowLeader={onShowLeader} />, { value: leaders({ leaders: [full] }, edit) }));
    await user.click(screen.getByRole("button", { name: "Add a key in Leader Cuts" }));
    expect(onShowLeader).toHaveBeenLastCalledWith({ leaderId: "full" });
    expect(edit).not.toHaveBeenCalled();
  });
});
