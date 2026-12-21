import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { HostContext } from "../app/platform";
import { mockCommands } from "../test/mockCommands";
import type { WorkspaceSnapshot } from "./api";
import LiveKeySheet from "./LiveKeySheet";

it("lists the swipes Nimble runs, without the ones Mission Control runs", async () => {
  const snapshot = {
    folder: "/test/nimble", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [],
    workspaces: [], overlay: "", leaderKeys: [], tiling: { pointer: { swipes: true } },
    status: { ownership: "manager", enabled: true, displays: [], swipesKept: ["Swipe4Up", "Swipe4Down"] },
  } as WorkspaceSnapshot;
  mockCommands({
    live_workspace_request: ({ request }) => (request.kind === "status" ? snapshot.status : snapshot),
    runtime_request: ({ request }) => { throw new Error(`Unexpected ${request.kind}`); },
  });
  render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><LiveKeySheet onClose={() => undefined} /></HostContext.Provider>);
  expect(await screen.findByText("4 fingers left")).toBeInTheDocument();
  expect(screen.queryByText("4 fingers up")).not.toBeInTheDocument();
});
