import { emit } from "@tauri-apps/api/event";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { mockCommands } from "../test/mockCommands";
import Pairs from "./PairsPanel";
import type { MenuItem } from "./types";
import { forgetSnippetNames } from "./useSnippetNames";

const email: MenuItem = { type: "snippet", key: "e", label: "Email address", snippet: "Email address" };
const old: MenuItem = { type: "snippet", key: "o", label: "Old signature", snippet: "Old signature" };
const find: MenuItem = { type: "snippets", key: "s", label: "Snippets" };

function show(items: MenuItem[], saved: string[] | null) {
  const library = { saved };
  const calls = mockCommands({
    snippets_request: () => {
      if (!library.saved) throw new Error("settings.toml, line 4: expected text");
      return { snippets: library.saved.map((name) => ({ name, text: name, apps: [] })), recoveredFrom: null, recent: [], undo: null };
    },
  });
  const press = vi.fn();
  const menu = () => <Pairs panel={null} items={items} crumbs={["Main"]} feedback={null} waiting={false} helpMode="always" reporting={false} firing={null} skin="monolith" platform="macos" press={press} />;
  const view = render(menu());
  return { library, press, loads: () => calls.filter(({ cmd }) => cmd === "snippets_request").length, reopen: () => { view.unmount(); render(menu()); } };
}

const tile = (name: RegExp) => screen.getByRole("button", { name });

describe("snippet keys in the leader menu", () => {
  beforeEach(forgetSnippetNames);

  it("says which keys paste text and which snippet is missing", async () => {
    const user = userEvent.setup();
    const { press } = show([email, old, find], ["Email address"]);
    expect(tile(/Old signature/)).toHaveAccessibleDescription("Pastes text");
    await vi.waitFor(() => expect(tile(/Old signature/)).toHaveAccessibleDescription("Its snippet is missing"));
    expect(tile(/Old signature/)).toHaveClass("missing");
    expect(tile(/Email address/)).toHaveAccessibleDescription("Pastes text");
    expect(tile(/Snippets/)).not.toHaveAccessibleDescription();
    await user.click(tile(/Old signature/));
    expect(press).toHaveBeenCalledWith("o");
  });

  it("reads the snippets once, and again only after the configuration changes", async () => {
    const { library, loads, reopen } = show([email, old], ["Email address"]);
    await vi.waitFor(() => expect(tile(/Old signature/)).toHaveClass("missing"));
    reopen();
    expect(tile(/Old signature/)).toHaveClass("missing");
    await act(async () => {});
    expect(loads()).toBe(1);
    library.saved = ["Email address", "Old signature"];
    await act(() => emit(CONFIG_CHANGED_EVENT));
    await vi.waitFor(() => expect(tile(/Old signature/)).not.toHaveClass("missing"));
    expect(loads()).toBe(2);
  });

  it("reads nothing for a menu without snippet keys", async () => {
    const { loads } = show([find], []);
    await act(async () => {});
    expect(loads()).toBe(0);
  });

  it("leaves every key available when the snippets cannot be read", async () => {
    const { loads } = show([old], null);
    await act(async () => {});
    expect(loads()).toBe(1);
    expect(tile(/Old signature/)).not.toHaveClass("missing");
  });
});
