import userEvent from "@testing-library/user-event";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { emit } from "@tauri-apps/api/event";
import { mockCommands } from "../test/mockCommands";
import { ERROR_EVENT } from "./api";
import Overlay from "./Overlay";
import type { SnippetSelector } from "./snippetFilter";
import type { Leader, NativeMenuInput } from "./types";

const leader: Leader = {
  id: "main",
  name: "Main",
  trigger: { key: "MetaRight", mode: "tap", holdMs: 300 },
  helpMode: "never",
  helpDelayMs: 2000,
  items: [{ type: "snippets", key: "s", label: "Snippets" }, { type: "snippet", key: "e", label: "Address", snippet: "Address" }],
};
const everywhere = (name: string, text: string) => ({ name, text, apps: [] });
const saved: SnippetSelector = {
  total: 5,
  problem: null,
  groups: [
    { title: "Slack", snippets: [{ name: "Stand-up", text: "Yesterday\nToday", apps: ["Slack"] }] },
    { title: "Everywhere", snippets: [everywhere("Address", "1 Main Road"), everywhere("Sign-off", "Kind regards")] },
  ],
  elsewhere: [{ name: "Docker clean-up", text: "docker system prune", apps: ["Terminal", "iTerm2"] }, { name: "Réponse", text: "Bonjour", apps: ["Mail"] }],
};
const nothing: SnippetSelector = { groups: [], elsewhere: [], total: 0, problem: null };
const many = (count: number): SnippetSelector => ({
  ...nothing, total: count, groups: [{ title: "Everywhere", snippets: Array.from({ length: count }, (_, at) => everywhere(`Snippet ${at + 1}`, `Text ${at + 1}`)) }],
});

function open({ selector = saved, capture, path = [], paste }: { selector?: SnippetSelector | Promise<SnippetSelector>; capture?: number; path?: string[]; paste?: () => null } = {}) {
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
  const native = async (key: string, accent?: boolean) => { await act(async () => rerender(menu({ kind: "key", key, accent }))); };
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

  it("closes the notice after a pasted snippet with Escape", async () => {
    const user = userEvent.setup();
    const { sent } = open({ path: ["s"] });
    await screen.findAllByRole("option");
    await user.keyboard("{Enter}");
    await act(() => emit(ERROR_EVENT, "Copied. Press Ctrl V to paste it."));
    expect(screen.getByRole("status")).toHaveTextContent("Copied. Press Ctrl V to paste it.");
    await user.keyboard("{Escape}");
    expect(sent("dismiss")).toHaveLength(1);
  });

  it("finds a snippet by a letter with an accent while the app in front keeps focus", async () => {
    const { native } = open({ capture: 4, path: ["s"] });
    await screen.findAllByRole("option");
    await native("r");
    await native("´", true);
    await native("e");
    await native("p");
    expect(screen.getByRole("combobox")).toHaveValue("rep");
    expect(chosen()).toHaveAccessibleName("Réponse");
  });

  it.each([["typed", undefined], ["captured", 4]])("offers a new snippet when there are none and keys are %s", async (_, capture) => {
    const { native, sent } = open({ path: ["s"], selector: nothing, capture });
    expect(await screen.findByRole("group", { name: "No snippets yet" })).toBeInTheDocument();
    expect(chosen()).toHaveAccessibleName("New snippet");
    expect(screen.getByRole("combobox")).toHaveAttribute("aria-activedescendant", chosen()?.id);
    expect(screen.getByText("Create")).toBeVisible();
    if (capture === undefined) await userEvent.keyboard("{Enter}");
    else await native("Enter");
    expect(sent("newSnippet")).toEqual([{ kind: "newSnippet", name: "", ...(capture === undefined ? {} : { capture }) }]);
    expect(sent("pasteSnippet")).toEqual([]);
  });

  it.each([["there are none", nothing, "", /^A snippet is text you paste from here/], ["nothing matches", saved, "zzz", /^Opens Nimble so you can write it\.$/]])("explains the new snippet under its row when %s", async (_, selector, filter, about) => {
    open({ path: ["s"], selector });
    await screen.findAllByRole("option");
    if (filter) await userEvent.keyboard(filter);
    expect(chosen()).toHaveAccessibleDescription(about);
    expect(within(screen.getByRole("listbox")).getByText(about)).toBeVisible();
  });

  it("collapses the preview when nothing matches without moving the filter", async () => {
    const user = userEvent.setup();
    const canvas = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(480);
    const height = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) {
      return this.hasAttribute("data-short") ? 170 : 400;
    });
    try {
      open({ path: ["s"] });
      await screen.findAllByRole("option");
      const panel = document.querySelector<HTMLElement>(".ov-panel")!;
      expect(panel.style.top).toBe("40px");
      await user.keyboard("zzz");
      expect(panel).toHaveAttribute("data-short");
      expect(panel.style.top).toBe("40px");
      await user.click(screen.getByRole("button", { name: "Clear" }));
      expect(panel).not.toHaveAttribute("data-short");
      expect(panel.style.top).toBe("40px");
    } finally {
      canvas.mockRestore();
      height.mockRestore();
    }
  });

  it("names the new snippet after a filter that matches nothing", async () => {
    const user = userEvent.setup();
    const { sent } = open({ path: ["s"] });
    await screen.findAllByRole("option");
    await user.keyboard("Invoice note ");
    expect(screen.getByRole("status")).toHaveTextContent("No snippet matches.");
    expect(chosen()).toHaveAccessibleName('New snippet "Invoice note"');
    await user.click(chosen()!);
    expect(sent("newSnippet")).toEqual([{ kind: "newSnippet", name: "Invoice note" }]);
  });

  it("says why Nimble could not open for a new snippet", async () => {
    mockCommands({ leader_request: ({ request }) => {
      if (request.kind === "newSnippet") throw new Error("Nimble couldn't open its window.");
      return request.kind === "snippets" ? nothing : null;
    } });
    render(<Overlay leader={leader} platform="linux" initialPath={["s"]} />);
    await userEvent.click(await screen.findByRole("option", { name: "New snippet" }));
    expect(await screen.findByText(/couldn't open its window/)).toBeInTheDocument();
  });

  it("says it is loading only when the snippets take a while", async () => {
    vi.useFakeTimers();
    try {
      let load: (selector: SnippetSelector) => void = () => {};
      open({ path: ["s"], selector: new Promise((done) => { load = done; }) });
      await act(async () => vi.advanceTimersByTime(150));
      expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
      await act(async () => vi.advanceTimersByTime(100));
      expect(screen.getByText("Loading…")).toBeVisible();
      await act(async () => load(saved));
      expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("moves the choice along when the wheel scrolls it out of view, and keeps the group title", async () => {
    const { sent } = open({ path: ["s"], selector: many(40) });
    await screen.findAllByRole("option");
    const list = screen.getByRole("listbox");
    Object.defineProperty(list, "clientHeight", { value: 260 });
    Object.defineProperty(list, "scrollHeight", { value: 1392 });
    fireEvent.scroll(list, { target: { scrollTop: 10 } });
    expect(chosen()).toHaveAccessibleName("Snippet 1");
    fireEvent.scroll(list, { target: { scrollTop: 400 } });
    expect(chosen()).toHaveAccessibleName("Snippet 14");
    expect(list.scrollTop).toBe(400);
    expect(document.querySelector(".ov-peek")).toHaveTextContent("Text 14");
    expect(list.parentElement).toHaveAttribute("data-title", "Everywhere");
    fireEvent.scroll(list, { target: { scrollTop: 100 } });
    expect(chosen()).toHaveAccessibleName("Snippet 9");
    await userEvent.keyboard("{Enter}");
    expect(sent("pasteSnippet")).toEqual([expect.objectContaining({ name: "Snippet 9" })]);
  });

  it("finds snippets for other apps once you type, and says so when none work here", async () => {
    const user = userEvent.setup();
    const { sent } = open({ path: ["s"], selector: { ...saved, groups: [], total: 2 } });
    expect(await screen.findByText("No snippets for this app.")).toBeInTheDocument();
    expect(screen.getByText("Type to search all your snippets.")).toBeInTheDocument();
    expect(screen.queryByRole("option")).not.toBeInTheDocument();
    await user.keyboard("prune");
    const others = screen.getByRole("group", { name: "Other apps" });
    expect(within(others).getByRole("option", { name: "Docker clean-up" })).toHaveTextContent("Terminal +1");
    expect(chosen()).toHaveAccessibleDescription("Terminal, iTerm2: docker system prune");
    await user.keyboard("zz");
    expect(screen.getByText("No snippet matches.")).toBeInTheDocument();
    await user.keyboard("{Backspace}{Backspace}{Enter}");
    expect(sent("pasteSnippet")).toEqual([expect.objectContaining({ name: "Docker clean-up" })]);
  });

  it("keeps other apps out of the list until you type, then puts them last", async () => {
    const user = userEvent.setup();
    open({ path: ["s"] });
    await screen.findAllByRole("option");
    const titles = () => screen.getAllByRole("group").map((group) => group.getAttribute("aria-label"));
    expect(titles()).toEqual(["Slack", "Everywhere"]);
    await user.keyboard("o");
    expect(titles()).toEqual(["Everywhere", "Other apps", "Other matches"]);
  });

  it("marks the letters that match, accents included, and counts what is left", async () => {
    const user = userEvent.setup();
    open({ path: ["s"] });
    await screen.findAllByRole("option");
    expect(screen.getByText("5 snippets")).toBeVisible();
    await user.keyboard("repo");
    expect(screen.getByRole("option", { name: "Réponse" }).querySelector("mark")).toHaveTextContent(/^Répo$/);
    expect(screen.getByRole("status")).toHaveTextContent("1 of 5 snippets");
    expect(screen.getByText("1 of 5")).toBeVisible();
  });

  it("shows why a snippet matches when its name does not", async () => {
    const user = userEvent.setup();
    open({ path: ["s"] });
    await screen.findAllByRole("option");
    await user.keyboard("regards");
    expect(screen.getByRole("option", { name: "Sign-off" }).querySelector("small mark")).toHaveTextContent(/^regards$/);
    await user.clear(screen.getByRole("combobox"));
    await user.keyboard("slack");
    expect(screen.getByRole("option", { name: "Stand-up" }).querySelector("em mark")).toHaveTextContent("Slack");
  });

  it("draws the clipboard as a tag", async () => {
    open({ path: ["s"], selector: { ...nothing, total: 1, groups: [{ title: "Everywhere", snippets: [everywhere("Reply", "Re {clipboard}: yes")] }] } });
    const option = await screen.findByRole("option");
    expect(within(option).getByText("Clipboard")).toHaveClass("snippet-tag");
    expect(document.querySelector(".ov-peek")).toHaveTextContent("Re Clipboard: yes");
  });

  it("shows and says a placeholder's own words without the mark that keeps them", async () => {
    open({ path: ["s"], selector: { ...nothing, total: 1, groups: [{ title: "Everywhere", snippets: [everywhere("Help", "Type {!time} or ${time}")] }] } });
    const option = await screen.findByRole("option");
    expect(option).toHaveAccessibleDescription("Type {time} or ${time}");
    expect(within(option).getByText("Type {time} or ${time}")).toBeVisible();
    expect(document.querySelector(".ov-peek")).toHaveTextContent("Type {time} or ${time}");
  });

  it("shows the chosen snippet's text on its own lines", async () => {
    const user = userEvent.setup();
    open({ path: ["s"], selector: { ...saved, groups: [{ title: "Slack", snippets: [{ name: "Reply", text: "\nHi\n\n\n\nThanks\n", apps: ["Slack"] }, everywhere("Other", "Bye")] }] } });
    await screen.findAllByRole("option");
    const shown = () => document.querySelector(".ov-peek")?.textContent;
    expect(shown()).toBe("Hi\n\nThanks");
    await user.keyboard("{ArrowDown}");
    expect(shown()).toBe("Bye");
  });

  it.each([["typed", undefined], ["captured", 4]])("moves the choice with every list key when keys are %s", async (_, capture) => {
    const user = userEvent.setup();
    const { native } = open({ path: ["s"], capture, selector: many(40) });
    await screen.findAllByRole("option");
    const press = async (key: string) => {
      if (capture !== undefined) await native(key);
      else await user.keyboard(key === "Shift+Tab" ? "{Shift>}{Tab}{/Shift}" : `{${key}}`);
    };
    for (const [key, name] of [["Tab", 2], ["Shift+Tab", 1], ["Shift+Tab", 40], ["Tab", 1], ["PageDown", 7], ["PageUp", 1], ["PageUp", 1], ["End", 40], ["PageDown", 40], ["PageUp", 34], ["Home", 1]] as const) {
      await press(key);
      expect(chosen(), key).toHaveAccessibleName(`Snippet ${name}`);
      expect(screen.getByRole("combobox")).toHaveAttribute("aria-activedescendant", chosen()?.id);
    }
    if (capture === undefined) expect(screen.getByRole("combobox")).toHaveFocus();
  });

  it("keeps moving while an arrow is held, but takes the key that opened it once", async () => {
    open({ path: ["s"] });
    await screen.findAllByRole("option");
    const filter = screen.getByRole("combobox");
    fireEvent.keyDown(filter, { key: "ArrowDown", code: "ArrowDown" });
    fireEvent.keyDown(filter, { key: "ArrowDown", code: "ArrowDown" });
    expect(chosen()).toHaveAccessibleName("Sign-off");
    fireEvent.keyDown(filter, { key: "s", code: "KeyS" });
    expect(fireEvent.keyDown(filter, { key: "s", code: "KeyS" })).toBe(false);
  });

  it("follows a pointer that moves, not a list that scrolls under it", async () => {
    open({ path: ["s"] });
    const address = await screen.findByRole("option", { name: "Address" });
    fireEvent.pointerMove(address, { clientX: 40, clientY: 90 });
    expect(chosen()).toHaveAccessibleName("Stand-up");
    fireEvent.pointerMove(address, { clientX: 40, clientY: 91 });
    expect(chosen()).toHaveAccessibleName("Address");
    await userEvent.keyboard("{ArrowDown}");
    fireEvent.pointerMove(address, { clientX: 40, clientY: 91 });
    expect(chosen()).toHaveAccessibleName("Sign-off");
    expect(screen.getAllByRole("option", { selected: true })).toHaveLength(1);
  });

  it("keeps the keys pressed before the snippets arrive", async () => {
    const user = userEvent.setup();
    let load: (selector: SnippetSelector) => void = () => {};
    const { sent } = open({ path: ["s"], selector: new Promise((done) => { load = done; }) });
    await user.keyboard("d{ArrowDown}{Enter}x");
    expect(sent("pasteSnippet")).toEqual([]);
    await act(async () => load(saved));
    expect(sent("pasteSnippet")).toEqual([expect.objectContaining({ name: "Address" })]);
  });

  it("does not paste for an early Enter when nothing matches", async () => {
    const user = userEvent.setup();
    let load: (selector: SnippetSelector) => void = () => {};
    const { sent } = open({ path: ["s"], selector: new Promise((done) => { load = done; }) });
    await user.keyboard("zzz{Enter}");
    await act(async () => load(saved));
    expect(screen.getByText("No snippet matches.")).toBeInTheDocument();
    await user.keyboard("{Backspace}{Backspace}{Backspace}");
    expect(chosen()).toHaveAccessibleName("Stand-up");
    expect(sent("pasteSnippet")).toEqual([]);
    expect(sent("newSnippet")).toEqual([]);
  });

  it("draws only the rows near the choice, and still counts them all", async () => {
    const user = userEvent.setup();
    open({ path: ["s"], selector: many(1000) });
    expect((await screen.findAllByRole("option")).length).toBeLessThan(40);
    await user.keyboard("{End}");
    expect(chosen()).toHaveAccessibleName("Snippet 1000");
    expect(chosen()).toHaveAttribute("aria-posinset", "1000");
    expect(chosen()).toHaveAttribute("aria-setsize", "1000");
    expect(screen.getAllByRole("option").length).toBeLessThan(80);
  });

  it("warns in one line when it lists the last good copy", async () => {
    open({ path: ["s"], selector: { ...saved, problem: "Nimble can't read your configuration, so these are the last good snippets." } });
    expect(await screen.findByText("Showing your last good snippets.")).toBeVisible();
    expect(screen.getByRole("combobox")).toHaveAccessibleDescription("Showing your last good snippets.");
  });

  it("leads an error with what is wrong, then the place and the reason", async () => {
    const error = 'The configuration is not valid: /Users/someone/Library/Application Support/com.nimble.app/settings.toml: line 4, column 14: The snippet "Sign off" must be text, or a table with text.';
    open({ path: ["s"], selector: Promise.reject(new Error(error)) });
    expect(await screen.findByText("Nimble can't read your snippets.")).toBeVisible();
    expect(screen.getByText("settings.toml, line 4, column 14")).toBeVisible();
    expect(screen.getByText('The snippet "Sign off" must be text, or a table with text.')).toBeVisible();
    expect(screen.queryByRole("option")).not.toBeInTheDocument();
  });

  it("goes back with its button, and shows the keys it answers", async () => {
    open({ path: ["s"], selector: many(3) });
    await screen.findAllByRole("option");
    for (const hint of ["Choose", "Paste", "Back"]) expect(screen.getByText(hint)).toBeVisible();
    await userEvent.keyboard("s");
    expect(screen.queryByText("Back")).not.toBeInTheDocument();
    expect(screen.getByText("Close")).toBeVisible();
    expect(screen.queryByRole("button", { name: "Back" })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Clear" }));
    expect(screen.getByRole("combobox")).toHaveValue("");
    expect(screen.getByRole("combobox")).toHaveFocus();
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.queryByRole("combobox")).not.toBeInTheDocument();
  });

  it("pastes a named snippet from its own key without the selector", async () => {
    const { sent } = open();
    await userEvent.keyboard("e");
    expect(sent("run")).toEqual([expect.objectContaining({ keys: ["e"] })]);
    expect(sent("snippets")).toEqual([]);
  });

  it("shows why a paste failed", async () => {
    open({ path: ["s"], paste: () => { throw new Error("Nimble couldn't use the clipboard."); } });
    await userEvent.click(await screen.findByRole("option", { name: "Address" }));
    expect(await screen.findByText(/couldn't use the clipboard/)).toBeInTheDocument();
  });
});
