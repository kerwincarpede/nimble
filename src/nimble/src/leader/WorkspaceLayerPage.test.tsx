import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { HostContext } from "../app/platform";
import type { WorkspaceSnapshot } from "../live-workspaces/api";
import type { TilingSettings } from "../live-workspaces/tiling";
import type { Platform } from "../runtime/types";
import { mockCommands } from "../test/mockCommands";
import { useWorkspaceSnapshot } from "../live-workspaces/useWorkspaceSnapshot";
import WorkspaceLayerPage, { type WorkspaceLayerDraft } from "./WorkspaceLayerPage";

function backend(saveError?: string) {
  const snapshot: WorkspaceSnapshot = {
    folder: "/test/nimble", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [],
    workspaces: [{ name: "Mail", color: null, display: "", keys: [], benches: [], commands: [], enter: [], leave: [] }], overlay: "",
    tiling: { shortcuts: { direct: { "Alt+4": "workspace-switch Mail", "Alt+Shift+4": "workspace-send-and-follow Mail", "Super+8": "workspace-back" } } },
    leaderKeys: [{ name: "Launcher", key: "Alt+L" }], status: { ownership: "manager", displays: [] },
  };
  const saves: TilingSettings[] = [];
  const recording: string[] = [];
  const calls = mockCommands({
    live_workspace_request: ({ request }) => {
      if (request.kind === "recordKeys") {
        recording.push(`workspace:${request.recording}`);
        return null;
      }
      return snapshot;
    },
    leader_request: ({ request }) => {
      if (request.kind === "recordTrigger") recording.push(`leader:${request.enabled}`);
      return null;
    },
    runtime_request: ({ request }) => {
      if (request.kind !== "saveNamespace") throw new Error(`Unexpected ${request.kind}`);
      expect(request).toMatchObject({ namespace: "tiling", basedOn: "r1", checkLeaderRevision: true });
      if (saveError) throw saveError;
      saves.push(request.value as TilingSettings);
      return { revision: "r2" };
    },
  });
  return { saves, calls, recording };
}

function Editor({ platform }: { platform: Platform }) {
  const draft = useState<WorkspaceLayerDraft | null>(null);
  const workspaces = useWorkspaceSnapshot(platform === "macos");
  return <HostContext.Provider value={{ platform, wayland: platform === "linux" }}>
    <WorkspaceLayerPage leaders={[]} workspaces={workspaces} draftState={draft} />
  </HostContext.Provider>;
}

async function open() {
  render(<Editor platform="macos" />);
  await screen.findByRole("heading", { name: "Workspace shortcuts" });
}

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const save = () => fireEvent.click(button("Save Workspace shortcuts"));

async function capture(use: () => void) {
  await act(async () => { use(); });
}

afterEach(() => localStorage.clear());

describe("Workspace shortcuts in Leader Cuts", () => {
  it("shows the live keyboard and records and saves an existing Workspace binding from it", async () => {
    const { recording, saves } = backend();
    await open();
    expect(button(/Goes back to the last Workspace/)).toBeVisible();
    fireEvent.click(button(/^4, Switches to Mail/));
    const dialog = within(screen.getByRole("dialog", { name: "Switches to Mail" }));
    await capture(() => fireEvent.click(dialog.getByRole("button", { name: /^Change shortcut/ })));
    fireEvent.keyDown(dialog.getByRole("button", { name: "Press keys…" }), { code: "Digit2", key: "™", altKey: true });
    await waitFor(() => expect(recording).toEqual(["workspace:true", "leader:true", "workspace:false", "leader:false"]));
    fireEvent.click(dialog.getByRole("button", { name: "Close" }));
    expect(button(/^2, Switches to Mail/)).toBeVisible();
    save();
    await waitFor(() => expect(saves[0]?.shortcuts?.direct).toEqual({
      "Alt+2": "workspace-switch Mail", "Alt+Shift+4": "workspace-send-and-follow Mail", "Super+8": "workspace-back",
    }));
  });

  it("turns off the built-in layer, records a replacement modifier, and previews reset", async () => {
    const { saves } = backend();
    await open();
    expect(screen.getByRole("checkbox", { name: "Enable Workspace shortcuts" })).toBeChecked();
    fireEvent.click(screen.getByRole("checkbox", { name: "Enable Workspace shortcuts" }));
    await capture(() => fireEvent.click(button(/^Change modifier/)));
    fireEvent.keyDown(button(/^Press Option/), { key: "Control", code: "ControlRight", ctrlKey: true });
    await waitFor(() => expect(button(/^Change modifier/)).toHaveTextContent("⌃"));
    save();
    await waitFor(() => expect(saves[0]?.shortcuts).toMatchObject({
      direct: { "Control+4": "workspace-switch Mail", "Control+Shift+4": "workspace-send-and-follow Mail", "Super+8": "workspace-back" },
      workspaceLayer: { modifier: "Control", enabled: false },
    }));
    fireEvent.click(button("Restore Workspace defaults…"));
    fireEvent.click(within(screen.getByRole("dialog", { name: "Restore Workspace defaults?" })).getByRole("button", { name: "Restore defaults" }));
    expect(button(/^1, Switches to Mail/)).toBeVisible();
    expect(screen.getByRole("checkbox", { name: "Enable Workspace shortcuts" })).toBeChecked();
    expect(screen.queryByRole("button", { name: /Remove leader/ })).not.toBeInTheDocument();
  });

  it("adds ordinary Leader Cuts actions and refuses an occupied key", async () => {
    const { saves } = backend();
    await open();
    fireEvent.click(button("L, free"));
    fireEvent.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: "Open website" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Launcher");
    fireEvent.click(button("T, free"));
    fireEvent.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: "Previous Bench" }));
    const editor = within(screen.getByRole("dialog", { name: "Edit shortcut" }));
    fireEvent.change(editor.getByLabelText("Label"), { target: { value: "Last Bench" } });
    fireEvent.click(editor.getByRole("button", { name: "Close" }));
    expect(button(/T,.*Last Bench/)).toBeVisible();
    save();
    await waitFor(() => expect(saves[0]?.shortcuts?.workspaceLayer?.items).toMatchObject([{ key: "t", type: "bench", label: "Last Bench", run: "back" }]));
  });

  it("does not offer live Workspace bindings on an unsupported desktop", () => {
    const { calls } = backend();
    render(<Editor platform="linux" />);
    expect(screen.getByText(/Workspace shortcuts run on macOS/)).toBeVisible();
    expect(calls).toHaveLength(0);
  });
});
