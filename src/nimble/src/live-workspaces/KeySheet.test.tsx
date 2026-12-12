import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { appItem } from "../onboarding/setup";
import { newLeader } from "../leader/types";
import type { KeyLayout } from "../runtime/types";
import KeySheet from "./KeySheet";
import { planStyle } from "./keyStyles";

const layout: KeyLayout = { labels: {}, missing: [], modifierTypes: false, question: null, gnome: false };

function show(leaders = false) {
  const { bound } = planStyle({ style: "nimble", modifier: "Alt" }, { platform: "windows", layout, portal: false, workspaces: ["Code", "Web"], leaderKeys: [] });
  const leader = { ...newLeader("Main"), trigger: { key: "Control+Alt+Space", mode: "shortcut" as const, holdMs: 300 },
    items: [appItem("f", { name: "Firefox", app: { kind: "path", path: "firefox.exe" } as never }, "windows")] };
  render(<KeySheet bound={bound} leaders={leaders ? [leader] : []} platform="windows" layout={layout} modifier="Alt" onClose={() => {}} />);
}

describe("KeySheet", () => {
  it("groups every key and finds one by action, key or Workspace", async () => {
    const user = userEvent.setup();
    show();
    expect(within(screen.getByRole("region", { name: "Workspaces" })).getByText("Go to Code")).toBeVisible();
    await user.type(screen.getByRole("searchbox"), "send web");
    expect(screen.getAllByRole("listitem")).toHaveLength(1);
    await user.clear(screen.getByRole("searchbox"));
    await user.type(screen.getByRole("searchbox"), "nothing at all");
    expect(screen.getByRole("status")).toHaveTextContent("No keys match.");
  });

  it("lists leader menus and their cuts", async () => {
    const user = userEvent.setup();
    show(true);
    await user.type(screen.getByRole("searchbox"), "firefox");
    expect(within(screen.getByRole("region", { name: "Main" })).getByText("Firefox")).toBeVisible();
    expect(screen.queryByRole("region", { name: "Workspaces" })).not.toBeInTheDocument();
  });
});
