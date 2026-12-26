import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { replaceText } from "../test/replaceText";
import { passTime, startClock, stopClock } from "../test/stoppedClock";
import { resetSettings } from "../runtime/settingStore";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../app/toasts";
import { mockCommands } from "../test/mockCommands";
import type { LeaderRequest } from "./api";
import SaveBar from "./SaveBar";
import SaveStatus from "./SaveStatus";
import type { Leader, LeaderStatus, LoadedConfig } from "./types";
import { LeadersContext, useLeaderStore, useLeaders } from "./useLeaders";

const STATUS: LeaderStatus = { error: null, suggestions: [], nativeInput: true, portal: { state: "notUsed" } };

function leader(name: string): Leader {
  return { id: "main", name, trigger: { key: "MetaRight", mode: "tap", holdMs: 300 }, helpMode: "delayed", helpDelayMs: 2000, items: [] };
}

const loaded = (name: string, revision: string): LoadedConfig => ({ config: { leaders: [leader(name)] }, revision, recoveredFrom: null });

function Rename() {
  const { config, edit } = useLeaders();
  const first = config?.leaders[0];
  return (
    <input
      aria-label="Leader name"
      value={first?.name ?? ""}
      onChange={(event) => config && edit({ leaders: config.leaders.map((l, i) => (i === 0 ? { ...l, name: event.target.value } : l)) })}
    />
  );
}

function Window() {
  const store = useLeaderStore();
  return (
    <ToastProvider>
      <LeadersContext.Provider value={store}>
        <aside aria-label="Leaders">
          <Rename />
          <SaveStatus />
        </aside>
        <SaveBar />
      </LeadersContext.Provider>
    </ToastProvider>
  );
}

type Save = (request: Extract<LeaderRequest, { kind: "saveConfig" }>) => { revision: string } | Promise<{ revision: string }>;

function start(save: Save, loads: LoadedConfig[] = [loaded("Main", "rev-1")]) {
  let loadCount = 0;
  const calls = mockCommands({
    leader_request: ({ request }) => {
      if (request.kind === "status") return STATUS;
      if (request.kind === "load") return loads[Math.min(loadCount++, loads.length - 1)];
      if (request.kind === "saveConfig") return save(request);
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
  render(<Window />);
  const requests = () => calls.filter(({ cmd }) => cmd === "leader_request").map(({ payload }) => (payload as { request: LeaderRequest }).request);
  return { requests };
}

const bar = () => screen.queryByRole("region", { name: "Unsaved changes" });

async function rename(user: UserEvent, name: string) {
  const input = await screen.findByDisplayValue("Main");
  await replaceText(user, input, name);
}

describe("SaveBar with autosave off", () => {
  beforeEach(() => resetSettings({ autosave: false }));

  it("stays hidden until an edit, then saves it against the loaded revision", async () => {
    const user = userEvent.setup();
    const { requests } = start(() => ({ revision: "rev-2" }));
    await screen.findByDisplayValue("Main");
    expect(bar()).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    await rename(user, "Code");
    expect(bar()).toBeInTheDocument();
    expect(screen.getByText("Unsaved changes to Leader Cuts")).toBeInTheDocument();
    expect(screen.getByText("Your Leader Cuts changes are not saved yet.")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Leader Cuts saved")).toBeInTheDocument();
    expect(requests()).toContainEqual({ kind: "saveConfig", config: { leaders: [leader("Code")] }, basedOn: "rev-1" });
    expect(bar()).not.toBeInTheDocument();
  });

  it("says what blocks saving, and Discard goes back to what is saved", async () => {
    const user = userEvent.setup();
    start(() => ({ revision: "rev-2" }));
    await rename(user, "");
    expect(screen.getByRole("alert")).toHaveTextContent("Name each leader.");
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();

    await user.click(screen.getByRole("button", { name: "Discard" }));
    expect(screen.getByLabelText("Leader name")).toHaveValue("Main");
    expect(bar()).not.toBeInTheDocument();
  });

  it("shows Saving… while the save runs", async () => {
    const user = userEvent.setup();
    let finish: (value: { revision: string }) => void = () => {};
    start(() => new Promise((resolve) => (finish = resolve)));
    await rename(user, "Code");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByRole("button", { name: "Saving…" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Discard" })).toBeDisabled();
    await act(async () => finish({ revision: "rev-2" }));
    expect(bar()).not.toBeInTheDocument();
  });

  it("shows a failed save's reason and keeps the edits", async () => {
    const user = userEvent.setup();
    start(() => {
      throw new Error("The disk is full.");
    });
    await rename(user, "Code");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The disk is full.");
    expect(screen.getByRole("button", { name: "Save" })).toBeEnabled();
    expect(screen.queryByText("Leader Cuts saved")).not.toBeInTheDocument();
  });

  it("offers Reload after the file changed outside Nimble", async () => {
    const user = userEvent.setup();
    const { requests } = start(() => {
      throw new Error("The configuration changed outside Nimble.");
    }, [loaded("Main", "rev-1"), loaded("Outside", "rev-5")]);
    await rename(user, "Code");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The configuration changed outside Nimble. Reload to get the latest");
    expect(screen.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Reload" }));
    expect(await screen.findByDisplayValue("Outside")).toBeInTheDocument();
    await waitFor(() => expect(bar()).not.toBeInTheDocument());
    expect(requests().filter(({ kind }) => kind === "load")).toHaveLength(2);
  });
});

describe("SaveBar with autosave on", () => {
  beforeEach(() => {
    resetSettings();
    stopClock();
  });
  afterEach(startClock);

  const saves = (requests: () => LeaderRequest[]) => requests().filter(({ kind }) => kind === "saveConfig");
  const leaders = () => within(screen.getByRole("complementary", { name: "Leaders" }));
  const saveState = () => leaders().queryByRole("status");

  it("saves once, 600 ms after the last edit, staying quiet with no bar or idle Saved text", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    const { requests } = start(() => ({ revision: "rev-2" }));
    await screen.findByDisplayValue("Main");
    expect(saveState()).toBeNull();
    expect(screen.queryByText("Saved")).not.toBeInTheDocument();
    await rename(user, "Co");
    await replaceText(user, screen.getByLabelText("Leader name"), "Code");
    expect(saveState()).toBeNull();
    expect(screen.queryByText("Saving…")).not.toBeInTheDocument();
    expect(bar()).not.toBeInTheDocument();
    await passTime(599);
    expect(saves(requests)).toHaveLength(0);
    await passTime(1);
    expect(saves(requests)).toHaveLength(1);
    expect(saves(requests)[0]).toEqual({ kind: "saveConfig", config: { leaders: [leader("Code")] }, basedOn: "rev-1" });
    expect(saveState()).toBeNull();
    expect(screen.queryByText("Saved")).not.toBeInTheDocument();
    expect(screen.queryByText("Leader Cuts saved")).not.toBeInTheDocument();
    expect(bar()).not.toBeInTheDocument();
  });

  it("saves another edit beside an older link without https", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    const target = { type: "url" as const, url: "localhost:3000" };
    const items: Leader["items"] = [{ type: "action", key: "l", action: { id: "local", label: "Local", targets: { windows: target, macos: target, linux: target } } }];
    const { requests } = start(() => ({ revision: "rev-2" }), [{ config: { leaders: [{ ...leader("Main"), items }] }, revision: "rev-1", recoveredFrom: null }]);
    await rename(user, "Code");
    await passTime(600);
    expect(saves(requests)).toEqual([{ kind: "saveConfig", config: { leaders: [{ ...leader("Code"), items }] }, basedOn: "rev-1" }]);
  });

  it("waits while a problem blocks saving and says why", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    const { requests } = start(() => ({ revision: "rev-2" }));
    await rename(user, "");
    expect(saveState()).toHaveTextContent("Not saved: Name each leader.");
    expect(within(leaders().getByRole("status")).getByText("Not saved: Name each leader.")).toHaveClass("save-why");
    expect(bar()).not.toBeInTheDocument();
    await passTime(900);
    expect(saves(requests)).toHaveLength(0);

    await replaceText(user, screen.getByLabelText("Leader name"), "Code");
    await waitFor(() => expect(saves(requests)).toHaveLength(1));
    await waitFor(() => expect(saveState()).toBeNull());
  });

  it("stops after a failed save until the next edit", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    let fail = true;
    const { requests } = start(() => {
      if (fail) throw new Error("The disk is full.");
      return { revision: "rev-2" };
    });
    await rename(user, "Code");
    await waitFor(() => expect(saveState()).toHaveTextContent("The disk is full."));
    expect(bar()).not.toBeInTheDocument();
    await passTime(900);
    expect(saves(requests)).toHaveLength(1);

    fail = false;
    await replaceText(user, screen.getByLabelText("Leader name"), "Coder");
    await waitFor(() => expect(saves(requests)).toHaveLength(2));
    await waitFor(() => expect(saveState()).toBeNull());
  });

  it("keeps the refusal short when the last good copy's notice already says where leaders.toml is broken", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    start(() => {
      throw new Error("leaders.toml has a mistake on line 20, column 10: invalid string. Fix it in your editor; Nimble saves nothing to it until then.");
    }, [{ ...loaded("Main", "rev-1"), recoveredFrom: "leaders.toml has a mistake on line 20, column 10: invalid string." }]);
    await rename(user, "Code");
    await waitFor(() => expect(saveState()).toHaveTextContent("Not saved: fix leaders.toml in your editor first."));
    expect(within(leaders().getByRole("status")).getByText("leaders.toml", { selector: "code" })).toBeInTheDocument();
  });

  it.each([
    ["The configuration is not valid: /Users/me/.config/nimble/settings.toml: TOML parse error at line 20, column 10.", "settings.toml"],
    ["The configuration is not valid: C:\\Users\\me\\dotfiles\\my keys.toml: line 3, column 9: unknown variant `left`.", "my keys.toml"],
    ["The configuration is not valid.", "the configuration"],
  ])("names the file that has the mistake: %s", async (problem, file) => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    start(() => {
      throw new Error(`${problem} Fix it in your editor; Nimble saves nothing to it until then.`);
    }, [{ ...loaded("Main", "rev-1"), recoveredFrom: problem }]);
    await rename(user, "Code");
    await waitFor(() => expect(saveState()).toHaveTextContent(`Not saved: fix ${file} in your editor first.`));
  });

  it("offers Reload by the status after the file changed outside Nimble", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    const { requests } = start(() => {
      throw new Error("The configuration changed outside Nimble.");
    }, [loaded("Main", "rev-1"), loaded("Outside", "rev-5")]);
    await rename(user, "Code");
    await waitFor(() => expect(saveState()).toHaveTextContent("Not saved: The configuration changed outside Nimble."));
    await passTime(900);
    expect(saves(requests)).toHaveLength(1);
    expect(bar()).not.toBeInTheDocument();

    await user.click(within(leaders().getByRole("status")).getByRole("button", { name: "Reload" }));
    expect(await screen.findByDisplayValue("Outside")).toBeInTheDocument();
    await waitFor(() => expect(saveState()).toBeNull());
  });

  it("keeps typing done while a save runs, then saves it too", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    let finish: (value: { revision: string }) => void = () => {};
    const { requests } = start(() => new Promise((resolve) => (finish = resolve)));
    await rename(user, "Code");
    await waitFor(() => expect(saves(requests)).toHaveLength(1));
    await replaceText(user, screen.getByLabelText("Leader name"), "Coder");
    await act(async () => finish({ revision: "rev-2" }));
    expect(screen.getByLabelText("Leader name")).toHaveValue("Coder");

    await waitFor(() => expect(saves(requests)).toHaveLength(2));
    expect(saves(requests)[1]).toEqual({ kind: "saveConfig", config: { leaders: [leader("Coder")] }, basedOn: "rev-2" });
    await act(async () => finish({ revision: "rev-3" }));
    expect(saveState()).toBeNull();
  });
});
