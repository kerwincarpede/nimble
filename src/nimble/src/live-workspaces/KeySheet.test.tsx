import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { appItem } from "../onboarding/setup";
import { newLeader } from "../leader/types";
import type { KeyLayout } from "../runtime/types";
import KeySheet from "./KeySheet";
import { planStyle } from "./keyStyles";

const layout: KeyLayout = { labels: {}, missing: [], modifierTypes: false, question: null, gnome: false, places: {}, recorded: {} };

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

  it("finds a key by any name for its modifier", async () => {
    const user = userEvent.setup();
    const { bound } = planStyle({ style: "nimble", modifier: "Alt" }, { platform: "macos", layout, portal: false, workspaces: ["Code"], leaderKeys: [] });
    render(<KeySheet bound={bound} leaders={[]} platform="macos" layout={layout} modifier="Alt" note="Nimble · Option ⌥" onClose={() => {}} />);
    expect(screen.getByText("Nimble · Option ⌥")).toBeVisible();
    for (const word of ["alt", "option", "opt"]) {
      await user.clear(screen.getByRole("searchbox"));
      await user.type(screen.getByRole("searchbox"), `${word} left`);
      expect(screen.getByText("Focus left"), word).toBeVisible();
    }
    await user.clear(screen.getByRole("searchbox"));
    await user.type(screen.getByRole("searchbox"), "command left");
    expect(screen.getByRole("status")).toHaveTextContent("No keys match.");
  });
});
