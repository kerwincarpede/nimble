import { act, cleanup, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { WorkspaceSnapshot } from "../src/live-workspaces/api";
import WorkspacesPage from "../src/live-workspaces/WorkspacesPage";
import { mockCommands } from "../src/test/mockCommands";
import { barSettings, rows, status } from "./fixtures";

const STATUS_EVERY_MS = 1500;

const snapshot: WorkspaceSnapshot = {
  folder: "/bench/nimble", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [],
  workspaces: rows, overlay: "", tiling: null, leaderKeys: [], status,
};

test("Workspaces page status check", async ({ bench }) => {
  let checks = 0;
  mockCommands({
    bar_settings: () => barSettings,
    live_workspace_request: ({ request }) => {
      if (request.kind !== "status") return snapshot;
      checks += 1;
      return structuredClone(status);
    },
    workspace_request: ({ request }) => request.kind === "appRules"
      ? { folder: "/bench/nimble", revision: "r1", problem: null, float: [], exclude: [], builtInExclusions: [], returnReopenedApps: true, unlisted: 0, pendingReleases: [], problems: [] }
      : [],
    runtime_request: () => null as never,
  });
  const timers = vi.spyOn(window, "setInterval");
  render(<WorkspacesPage />);
  expect((await screen.findAllByText("Editor 1 +49")).length).toBeGreaterThan(0);
  const polls = timers.mock.calls.filter(([, every]) => every === STATUS_EVERY_MS);
  const check = polls[polls.length - 1]?.[0] as () => void;
  timers.mockRestore();
  const run = () => act(async () => {
    check();
    await new Promise((resolve) => setImmediate(resolve));
  });
  await run();
  expect(checks).toBe(1);

  await bench("workspaces-page/status-check-200", run).run();
  cleanup();
});
