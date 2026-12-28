import userEvent from "@testing-library/user-event";
import { act, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { mockCommands } from "../test/mockCommands";
import Overlay from "./Overlay";
import type { SnippetSelector } from "./snippetFilter";
import type { Leader, NativeMenuInput } from "./types";

const leader: Leader = {
  id: "main",
  name: "Main",
  trigger: { key: "MetaRight", mode: "tap", holdMs: 300 },
  helpMode: "never",
  helpDelayMs: 2000,
  items: [{ type: "snippets", key: "s", label: "Snippets" }],
};
const saved: SnippetSelector = {
  total: 3,
  groups: [
    { title: "Slack", snippets: [{ name: "Stand-up", text: "Yesterday\nToday" }] },
    { title: "Everywhere", snippets: [{ name: "Address", text: "1 Main Road" }, { name: "Sign-off", text: "Kind regards" }] },
  ],
};

function open({ selector = saved, capture, path = [], paste }: { selector?: SnippetSelector; capture?: number; path?: string[]; paste?: () => null } = {}) {
  const calls = mockCommands({
    leader_request: ({ request }) => {
      if (request.kind === "snippets") return selector;
      if (request.kind === "pasteSnippet" && paste) return paste();
      return null;
    },
  });
  const menu = (nativeInput?: NativeMenuInput) => <Overlay leader={leader} platform="linux" capture={capture} initialPath={path} nativeInput={nativeInput} />;
  const { rerender } = render(menu());
  const sent = (kind: string) => calls.map(({ payload }) => (payload as { request?: { kind: string } }).request).filter((request) => request?.kind === kind);
  const native = async (key: string) => { await act(async () => rerender(menu({ kind: "key", key }))); };
  return { sent, native };
}

const chosen = () => screen.getAllByRole("option").find((option) => option.getAttribute("aria-selected") === "true");

describe("the Snippets selector", () => {
  it("opens from its key, filters as you type and pastes the chosen snippet", async () => {
    const user = userEvent.setup();
    const { sent } = open();
    await user.keyboard("s");
    const filter = await screen.findByRole("combobox", { name: "Find a snippet" });
    expect(filter).toHaveFocus();
    expect(filter).toHaveValue("");
    const here = await screen.findByRole("group", { name: "Slack" });
    expect(within(here).getByRole("option", { name: "Stand-up" })).toHaveAccessibleDescription("Yesterday Today");
    expect(chosen()).toHaveAccessibleName("Stand-up");
    await user.keyboard("{ArrowUp}");
    expect(chosen()).toHaveAccessibleName("Sign-off");
    await user.keyboard("{ArrowDown}{ArrowDown}");
    expect(chosen()).toHaveAccessibleName("Address");
    await user.keyboard("regards");
    expect(screen.getAllByRole("option")).toHaveLength(1);
    await user.keyboard("{Enter}");
    expect(sent("pasteSnippet")).toEqual([expect.objectContaining({ name: "Sign-off" })]);
  });

  it("stays centred when the snippets load while the panel is still changing size", async () => {
    let load: (selector: SnippetSelector) => void = () => {};
    mockCommands({ leader_request: ({ request }) => request.kind === "snippets" ? new Promise<SnippetSelector>((done) => { load = done; }) : null });
    let resizing = false;
    const size = (name: "clientHeight" | "offsetHeight", value: () => number) => vi.spyOn(HTMLElement.prototype, name, "get").mockImplementation(value);
    const canvas = size("clientHeight", () => 528);
    const panel = size("offsetHeight", () => !resizing && screen.queryAllByRole("option").length ? 320 : 120);
    const animate = (frames: Keyframe[]) => {
      const changesSize = "height" in frames[0];
      if (changesSize) resizing = true;
      const move = { playState: "running", cancel: () => { move.playState = "idle"; if (changesSize) resizing = false; } };
      return move;
    };
    Object.defineProperty(HTMLElement.prototype, "animate", { value: animate, configurable: true, writable: true });
    try {
      render(<Overlay leader={{ ...leader, helpMode: "always" }} platform="linux" />);
      await userEvent.keyboard("s");
      expect(resizing).toBe(true);
      await act(async () => load(saved));
      expect(document.querySelector<HTMLElement>(".ov-panel")!.style.top).toBe(`${(528 - 320) / 2}px`);
    } finally {
      canvas.mockRestore();
      panel.mockRestore();
      Reflect.deleteProperty(HTMLElement.prototype, "animate");
    }
  });

  it("deletes the filter with Backspace, then goes back, and closes with Escape", async () => {
    const user = userEvent.setup();
    const { sent } = open({ path: ["s"] });
    const filter = await screen.findByRole("combobox");
    await user.type(filter, "ab");
    await user.keyboard("{Backspace}");
    expect(filter).toHaveValue("a");
    await user.keyboard("{Backspace}");
    expect(filter).toBeInTheDocument();
    await user.keyboard("{Backspace}");
    expect(screen.queryByRole("combobox")).not.toBeInTheDocument();
    await user.keyboard("s");
    await user.keyboard("{Escape}");
    expect(sent("dismiss")).toHaveLength(1);
  });

  it("pastes the snippet you click", async () => {
    const { sent } = open({ path: ["s"] });
    await userEvent.click(await screen.findByRole("option", { name: "Address" }));
    expect(sent("pasteSnippet")).toEqual([expect.objectContaining({ name: "Address" })]);
  });

  it("takes captured keys while the app in front keeps focus", async () => {
    const { native, sent } = open({ capture: 4, path: ["s"] });
    await screen.findAllByRole("option");
    await native("k");
    await native("i");
    await native("Numpad1");
    expect(screen.getByRole("combobox")).toHaveValue("ki1");
    await native("Backspace");
    expect(chosen()).toHaveAccessibleName("Sign-off");
    await native("NumpadEnter");
    expect(sent("pasteSnippet")).toEqual([expect.objectContaining({ name: "Sign-off", capture: 4 })]);
  });

  it("says when there is nothing to choose", async () => {
    open({ path: ["s"], selector: { groups: [], total: 0 } });
    expect(await screen.findByText(/No snippets yet/)).toBeInTheDocument();
  });

  it("says when no snippet works here or matches", async () => {
    open({ path: ["s"], selector: { groups: [], total: 2 } });
    expect(await screen.findByText("No snippets for this app.")).toBeInTheDocument();
    await userEvent.type(screen.getByRole("combobox"), "z");
    expect(screen.getByText("No snippet matches.")).toBeInTheDocument();
  });

  it("shows why a paste failed", async () => {
    open({ path: ["s"], paste: () => { throw new Error("Nimble couldn't use the clipboard."); } });
    await userEvent.click(await screen.findByRole("option", { name: "Address" }));
    expect(await screen.findByText(/couldn't use the clipboard/)).toBeInTheDocument();
  });
});
