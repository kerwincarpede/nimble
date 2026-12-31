import { emit } from "@tauri-apps/api/event";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext } from "../app/platform";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import type { Snippet } from "../snippets/api";
import { choose } from "../test/choose";
import { mockCommands } from "../test/mockCommands";
import { replaceText } from "../test/replaceText";
import { ItemSettings } from "./Inspector";
import { OpenSnippetsContext } from "./openSnippets";
import { newLeader, type Leader, type MenuItem } from "./types";
import { forgetSavedSnippets } from "./useSavedSnippets";

type SnippetCut = Extract<MenuItem, { type: "snippet" }>;

const email: Snippet = { name: "Email address", text: "me@example.com", apps: [] };
const reply: Snippet = { name: "Support reply", text: "Hi {cursor},\n\nThanks for writing.", apps: ["Mail"] };
const address: Snippet = { name: "Home address", text: "14 Long Street", apps: [] };
const fresh: SnippetCut = { type: "snippet", key: "a", autoLabel: true, label: "Paste a snippet", snippet: "" };
const cutOf = (snippet: string, label = snippet, autoLabel = true): SnippetCut => ({ ...fresh, snippet, label, autoLabel });

function show(item: MenuItem, { saved = [email, reply, address], openSnippets = null, fail }: { saved?: Snippet[]; openSnippets?: (() => void) | null; fail?: string } = {}) {
  const library = { saved };
  mockCommands({
    snippets_request: () => {
      if (fail) throw fail;
      return { snippets: library.saved, recoveredFrom: null };
    },
  });
  const latest = { item };
  const leader: Leader = { ...newLeader("Main", { key: "MetaRight", mode: "tap" }), items: [item] };
  function Harness() {
    const [current, setCurrent] = useState(item);
    return <ItemSettings item={current} path={[current.key]} leader={leader} siblings={[current]} profiles={[]} onChange={(next) => {
      latest.item = next;
      setCurrent(next);
    }} onDelete={() => {}} onOpen={() => {}} />;
  }
  render(
    <HostContext.Provider value={{ platform: "macos", wayland: false }}>
      <OpenSnippetsContext.Provider value={openSnippets}><Harness /></OpenSnippetsContext.Provider>
    </HostContext.Provider>,
  );
  return { latest, library };
}

const find = () => screen.findByRole("combobox", { name: "Find a snippet" });
const rows = () => within(screen.getByRole("listbox", { name: "Saved snippets" })).queryAllByRole("option").map((row) => row.getAttribute("aria-label"));

describe("choosing the snippet a key pastes", () => {
  beforeEach(forgetSavedSnippets);

  it("finds one by typing, chooses it with Enter and names the cut after it", async () => {
    const user = userEvent.setup();
    const { latest } = show(fresh);
    await user.click(await find());
    expect(rows()).toEqual(["Email address", "Support reply", "Home address"]);
    await user.keyboard("address{ArrowDown}");
    expect(rows()).toEqual(["Email address", "Home address"]);
    expect(await find()).toHaveAttribute("aria-activedescendant", screen.getByRole("option", { name: "Home address" }).id);
    await user.keyboard("{Enter}");
    expect(latest.item).toEqual(cutOf("Home address"));
    expect(screen.getByRole("textbox", { name: "Label" })).toHaveValue("Home address");
    expect(screen.getByText("14 Long Street")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Change snippet" })).toHaveFocus();
  });

  it("keeps a label the user wrote when the snippet changes", async () => {
    const user = userEvent.setup();
    const { latest } = show(cutOf("Email address"));
    await replaceText(user, screen.getByRole("textbox", { name: "Label" }), "Mail me");
    await user.click(screen.getByRole("button", { name: "Change snippet" }));
    expect(await find()).toHaveFocus();
    await user.click(screen.getByRole("option", { name: "Support reply" }));
    expect(latest.item).toEqual(cutOf("Support reply", "Mail me", false));
    expect(screen.getByText(/Hi,\s+Thanks for writing\./)).toBeInTheDocument();
  });

  it("puts the snippet back when changing it is cancelled", async () => {
    const user = userEvent.setup();
    const { latest } = show(cutOf("Email address"));
    await screen.findByText("me@example.com");
    await user.click(screen.getByRole("button", { name: "Change snippet" }));
    await user.keyboard("zzz");
    expect(screen.getByText("No snippet matches.")).toBeInTheDocument();
    await user.keyboard("{Enter}{Escape}");
    expect(rows()).toHaveLength(3);
    await user.keyboard("{Escape}");
    expect(screen.getByRole("button", { name: "Change snippet" })).toHaveFocus();
    expect(latest.item).toEqual(cutOf("Email address"));
  });

  it("says when the snippet is gone and offers another", async () => {
    const user = userEvent.setup();
    const { latest, library } = show(cutOf("Email address"));
    await screen.findByText("me@example.com");
    library.saved = [reply];
    await act(() => emit(CONFIG_CHANGED_EVENT));
    expect(await screen.findByText(/There is no snippet named “Email address”, so this key pastes nothing/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Choose a snippet" }));
    await user.click(await screen.findByRole("option", { name: "Support reply" }));
    expect(latest.item).toEqual(cutOf("Support reply"));
    expect(screen.queryByText(/no snippet named/)).toBeNull();
  });

  it("says why a snippet matches when its name does not", async () => {
    const user = userEvent.setup();
    show(fresh, { saved: [{ ...reply, text: "Thanks for writing. Copy it from {clipboard}." }, email] });
    await user.type(await find(), "supp");
    const row = () => screen.getByRole("option", { name: "Support reply" });
    expect(within(row()).getByText("Supp", { selector: "mark" })).toBeInTheDocument();
    expect(within(row()).getByText("Clipboard")).toHaveClass("snippet-tag");
    await user.clear(await find());
    await user.type(await find(), "mail");
    expect(rows()).toEqual(["Email address", "Support reply"]);
    expect(row()).toHaveTextContent("Works in Mail");
    await user.clear(await find());
    await user.type(await find(), "copy");
    expect(within(row()).getByText("Copy", { selector: "mark" })).toBeInTheDocument();
  });

  it("leaves the pane where it was once a snippet is chosen", async () => {
    const user = userEvent.setup();
    show(cutOf("Email address"));
    await screen.findByText("me@example.com");
    const pane = screen.getByRole("textbox", { name: "Label" }).closest("div.field")!.parentElement!.parentElement!;
    pane.classList.add("lc-insp");
    pane.scrollTop = 12;
    await user.click(screen.getByRole("button", { name: "Change snippet" }));
    pane.scrollTop = 90;
    await user.click(await screen.findByRole("option", { name: "Support reply" }));
    expect(pane.scrollTop).toBe(12);
  });

  it("leaves blank lines out of the chosen preview, so its last line always says something", async () => {
    show(cutOf("Email address"), { saved: [{ ...email, text: "Thanks for this!\n\n \n{cursor}\n\nHappy to approve." }] });
    expect((await screen.findByText(/Thanks for this!/)).textContent).toBe("Thanks for this!\nHappy to approve.");
  });

  it("reaches a snippet far down a long list with the keyboard", async () => {
    const user = userEvent.setup();
    const { latest } = show(fresh, { saved: Array.from({ length: 200 }, (_, at) => ({ name: `Note ${at + 1}`, text: "", apps: [] })) });
    await user.click(await find());
    await user.keyboard("{ArrowDown>60/}");
    expect(screen.getByRole("option", { name: "Note 61" })).toHaveAttribute("aria-selected", "true");
    expect(rows().length).toBeLessThan(40);
    await user.keyboard("{Enter}");
    expect(latest.item).toEqual(cutOf("Note 61"));
  });

  it("fades the end of a list that goes on", async () => {
    show(fresh);
    await find();
    const list = screen.getByRole("listbox", { name: "Saved snippets" });
    vi.spyOn(list, "scrollHeight", "get").mockReturnValue(400);
    vi.spyOn(list, "clientHeight", "get").mockReturnValue(100);
    fireEvent.scroll(list, { target: { scrollTop: 40 } });
    expect(list).toHaveAttribute("data-more-above");
    expect(list).toHaveAttribute("data-more-below");
    fireEvent.scroll(list, { target: { scrollTop: 300 } });
    expect(list).not.toHaveAttribute("data-more-below");
  });

  it("points to the Snippets page when nothing is saved", async () => {
    const user = userEvent.setup();
    const openSnippets = vi.fn();
    show(fresh, { saved: [], openSnippets });
    expect(await screen.findByText("No snippets yet")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Open Snippets" }));
    expect(openSnippets).toHaveBeenCalledOnce();
  });

  it("says why the snippets could not be read, without calling the snippet removed", async () => {
    show(cutOf("Email address"), { fail: "settings.toml, line 4: expected text" });
    expect(await screen.findByRole("alert")).toHaveTextContent("settings.toml, line 4: expected text");
    expect(screen.queryByText(/no snippet named/)).toBeNull();
    expect(screen.queryByText("No snippets yet")).toBeNull();
  });

  it("turns another action into one that pastes a snippet", async () => {
    const user = userEvent.setup();
    const { latest } = show({ type: "snippets", key: "a", autoLabel: true, label: "Snippets" });
    await choose(user, screen.getByRole("combobox", { name: "Does" }), "Paste a snippet");
    expect(latest.item).toEqual(fresh);
    await waitFor(() => expect(rows()).toHaveLength(3));
  });
});
