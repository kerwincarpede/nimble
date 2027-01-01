import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import App from "./App";
import type { Leader, MenuItem } from "./leader/types";
import type { NamedWorkspace } from "./live-workspaces/api";
import { resetSettings } from "./runtime/settingStore";
import { applyBarRequest, HISENSE, MACBOOK, ownerSetup } from "./test/mockBarSettings";
import { mockWindow } from "./test/mockWindow";
import type { Profile } from "./workspace/api";

const SAVED = { timeout: 3000 };

beforeEach(() => localStorage.clear());

function workspace(name: string, more: Partial<NamedWorkspace> = {}): NamedWorkspace {
  return { id: name.toLowerCase(), name, color: null, displays: [], enter: [], leave: [], keys: [], benches: [], commands: [], ...more };
}

function leader(items: MenuItem[]): Leader {
  return { id: "main", name: "Main", trigger: { key: "F5", mode: "shortcut", holdMs: 300 }, helpMode: "delayed", helpDelayMs: 2000, items };
}

function bench(id: string, name: string): Profile {
  const off = { type: "unavailable" } as const;
  return { id, name, items: [{ id: `${id}-site`, label: "Site", targets: { macos: { type: "url", url: "https://a.example" }, windows: off, linux: off } }], layouts: [] };
}

function section(name: string) {
  return within(screen.getByRole("navigation", { name: "Sections" })).getByRole("button", { name });
}

async function open(user: UserEvent, name: string) {
  await user.click(section(name));
}

describe("a Bench that has a Leader Cuts key", () => {
  const shop: MenuItem = { type: "workspace", key: "s", label: "Launch Shop", profileId: "shop", mode: "activate" };
  const tools: MenuItem = { type: "submenu", key: "t", label: "Tools", items: [] };

  it("can be deleted, and other Leader Cuts changes are still saved", async () => {
    const user = userEvent.setup();
    const { saved } = mockWindow({ view: "workspaces", benches: [bench("shop", "Shop"), bench("play", "Play")], leaders: [leader([shop, tools])] });
    const { unmount } = render(<App />);
    await user.click(await screen.findByRole("button", { name: "More for Shop" }));
    await user.click(screen.getByRole("menuitem", { name: /Delete/ }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(saved().benches.map(({ name }) => name)).toEqual(["Play"]), SAVED);

    await open(user, "Leader Cuts");
    const node = (label: string) => screen.getByRole("button", { name: label }).closest("li");
    await waitFor(() => expect(node("Launch Shop")).toHaveTextContent("Bench missing"));
    await user.click(screen.getByRole("button", { name: "Tools" }));
    const label = screen.getByRole("textbox", { name: "Label" });
    await user.clear(label);
    await user.type(label, "Utilities");
    await waitFor(() => expect(saved().leaders[0].items).toMatchObject([shop, { ...tools, label: "Utilities" }]), SAVED);

    unmount();
    render(<App />);
    expect(await screen.findByRole("button", { name: "Utilities" }, SAVED)).toBeInTheDocument();
  });
});
