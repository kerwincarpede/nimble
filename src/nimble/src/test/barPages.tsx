import { render } from "@testing-library/react";
import { HostContext, type Host } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import { usage } from "../bar/ai-usage/fixtures";
import type { HighlightSupport } from "../focus/highlight";
import type { WorkspaceSnapshot } from "../live-workspaces/api";
import type { Page } from "../live-workspaces/page";
import WorkspacesPage from "../live-workspaces/WorkspacesPage";
import { mapDisplays, mockBarSettings, type FakeBarSettings } from "./mockBarSettings";
import { mockCommands } from "./mockCommands";

export const MAC: Host = { platform: "macos", wayland: false };
export const NO_BAR: Host = { platform: "linux", wayland: true, bar: { showsBar: false, menuBar: false, reservesSpace: false } };

function snapshotOf(setup: FakeBarSettings): WorkspaceSnapshot {
  return {
    folder: "/n", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], overlay: "",
    workspaces: [], tiling: { layout: "tiles" }, leaderKeys: [],
    status: { ownership: "manager", enabled: true, permission: true, displays: mapDisplays(setup) },
  };
}

/** The stateful bar settings fake behind the Workspaces window's Themes and Widgets pages. */
export function barBackend(setup: FakeBarSettings, { refuse, support }: { refuse?: string; support?: HighlightSupport } = {}) {
  const bar = mockBarSettings(setup);
  const snapshot = snapshotOf(setup);
  mockCommands({
    live_workspace_request: ({ request }) => request.kind === "status" ? snapshot.status : snapshot,
    bar_settings: (request) => {
      if (refuse && Object.values(request).some((value) => value !== undefined)) throw refuse;
      return bar.handler(request);
    },
    highlight_request: () => (support ?? { backend: "macos", compositor: null, composited: true, autoRadius: 10 }) as never,
    runtime_request: () => ({ revision: "r1" }) as never,
    ai_usage: () => usage(),
  });
  return bar;
}

export type FakeBar = ReturnType<typeof barBackend>;

export function openWorkspaces(start: Page, host: Host = MAC) {
  return render(<HostContext.Provider value={host}><ToastProvider><WorkspacesPage start={start} /></ToastProvider></HostContext.Provider>);
}
