import { emit } from "@tauri-apps/api/event";
import userEvent from "@testing-library/user-event";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import type { Leader, LeaderConfig, MenuItem } from "../leader/types";
import { preview } from "../leader/snippetFilter";
import { LeadersContext, type Leaders } from "../leader/useLeaders";
import type { LeaderFocus } from "../leader/LeaderPage";
import type { WorkspaceSnapshot } from "../live-workspaces/api";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import type { Platform } from "../runtime/types";
import { mockCommands } from "../test/mockCommands";
import { forgetInstalledApps } from "../workspace/apps";
import type { SavedSnippets, Snippet, SnippetRequest } from "./api";
import type { SnippetDraft } from "./draft";
import { today } from "./placeholders";
import SnippetsPage from "./SnippetsPage";

vi.mock("../leader/snippetFilter", async (load) => {
  const actual = await load<typeof import("../leader/snippetFilter")>();
  return { ...actual, preview: vi.fn(actual.preview) };
});

const MAIN: Leader = { id: "main", name: "Main", trigger: { key: "MetaRight", mode: "tap", holdMs: 300 }, helpMode: "always", helpDelayMs: 0, items: [] };

function leadersOf(items: MenuItem[], change: Partial<Leader> = {}): Leaders {
  const config: LeaderConfig = { leaders: [{ ...MAIN, ...change, items }] };
  return { config, saved: config, status: null, dirty: false, saving: false, changedOutside: false, error: null, recoveredFrom: null, edit: () => {}, save: async () => true, discard: () => {}, reload: () => {} };
}

const tidied = (snippet: Snippet): Snippet => ({
  ...snippet,
  apps: snippet.apps.filter((app, index, all) => all.findIndex((other) => other.toLowerCase() === app.toLowerCase()) === index),
});

interface Store {
  snippets: Snippet[];
  recoveredFrom: string | null;
  failLoad: string | null;
  refuse: string | null;
  shown: LeaderFocus[];
  hold: Promise<void> | null;
  recent: string[];
  shortcuts: MenuItem[];
  asked: string | null;
  sent: SnippetRequest[];
}

const APPS = ["Slack", "Slack Beta", "Microsoft Teams", "Notes"];

function open(start: Snippet[] = [], options: { leaders?: Leaders; platform?: Platform } & Partial<Store> = {}) {
  const { leaders = leadersOf([]), platform = "macos", ...rest } = options;
  const store: Store = { snippets: start, recoveredFrom: null, failLoad: null, refuse: null, shown: [], hold: null, recent: [], shortcuts: [], asked: null, sent: [], ...rest };
  const answer = (): SavedSnippets => ({ snippets: store.snippets, recoveredFrom: store.recoveredFrom, recent: store.recent, undo: null });
  mockCommands({
    snippets_request: ({ request }) => {
      store.sent.push(request);
      if (request.kind === "load" && store.failLoad) throw store.failLoad;
      if (request.kind === "save") {
        if (store.refuse) throw store.refuse;
        if (request.previous !== null && !store.snippets.some(({ name }) => name === request.previous)) throw `The snippet "${request.previous}" was removed.`;
        store.snippets = [...store.snippets.filter(({ name }) => name !== request.previous), tidied(request.snippet)];
      } else if (request.kind === "delete") {
        if (store.refuse) throw store.refuse;
        const undo = store.snippets.find(({ name }) => name === request.name);
        store.snippets = store.snippets.filter(({ name }) => name !== request.name);
        return { ...answer(), undo };
      } else if (request.kind === "restore") {
        if (store.refuse) throw store.refuse;
        store.snippets = [...store.snippets, request.undo as Snippet];
      }
      const now = answer();
      return store.hold && request.kind === "save" ? store.hold.then(() => now) : now;
    },
    live_workspace_request: ({ request }) => {
      if (request.kind !== "load") throw new Error(`Unexpected ${request.kind}`);
      return { tiling: { shortcuts: { workspaceLayer: { modifier: "Alt", items: store.shortcuts } } } } as WorkspaceSnapshot;
    },
    workspace_request: ({ request }) => {
      if (request.kind === "apps") return APPS.map((name) => ({ name, app: { kind: "bundleId" as const, id: name }, otherNames: name === "Microsoft Teams" ? ["\u200eMSTeams"] : undefined }));
      if (request.kind === "appIcons") return request.apps.map(() => null);
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
  function Page() {
    const draft = useState<SnippetDraft | null>(null);
    const [away, setAway] = useState(false);
    const [asked, setAsked] = useState(store.asked);
    return (
      <HostContext.Provider value={{ platform, wayland: false }}>
        <LeadersContext.Provider value={leaders}>
          <ToastProvider>
            <button type="button" onClick={() => setAway(!away)}>Other page</button>
            <button type="button" onClick={() => setAsked("From the menu")}>Ask for one</button>
            {!away && <SnippetsPage draftState={draft} onShowLeader={(focus) => store.shown.push(focus)} asked={asked} onAsked={() => setAsked(null)} />}
          </ToastProvider>
        </LeadersContext.Provider>
      </HostContext.Provider>
    );
  }
  render(<Page />);
  return store;
}

const review: Snippet = { name: "PR review", text: "Thanks!\n{cursor}", apps: ["Slack"] };
const address: Snippet = { name: "Address", text: "1 Main Road", apps: [] };
const email: Snippet = { name: "Email", text: "me@example.com", apps: ["Notes", "Slack", "Mail"] };
const row = (name: string) => within(screen.getByRole("list", { name: "Snippet list" })).getByRole("button", { name });
const chips = () => screen.queryAllByRole("button", { name: /^Remove / }).map((button) => button.getAttribute("aria-label")?.replace("Remove ", ""));
const changeFile = async (store: Store, snippets: Snippet[]) => {
  store.snippets = snippets;
  await act(async () => { await emit(CONFIG_CHANGED_EVENT); });
};

beforeEach(() => {
  forgetInstalledApps();
  localStorage.clear();
});

describe("Snippets page", () => {
  it("adds a snippet with a cursor marker for chosen apps", async () => {
    const user = userEvent.setup();
    const store = open();
    expect(await screen.findByText(/Don't store passwords/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "New" }));
    expect(screen.getByLabelText("Name")).toHaveFocus();
    await user.type(screen.getByLabelText("Name"), "Reply");
    const text = screen.getByLabelText<HTMLTextAreaElement>("Text");
    await user.type(text, "Hi , thanks");
    text.setSelectionRange(3, 3);
    await user.click(screen.getByRole("button", { name: "Cursor" }));
    expect(text).toHaveValue("Hi {cursor}, thanks");
    expect(text).toHaveFocus();
    text.setSelectionRange(text.value.length, text.value.length);
    await user.click(screen.getByRole("button", { name: "Cursor" }));
    expect(text).toHaveValue("Hi , thanks{cursor}");
    await user.type(screen.getByLabelText("Works in"), "Slack, Teams,");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets).toEqual([{ name: "Reply", text: "Hi , thanks{cursor}", apps: ["Slack", "Teams"] }]);
    expect(row("Reply")).toHaveAttribute("aria-current", "true");
  });

  it("finds, edits and deletes a snippet", async () => {
    const user = userEvent.setup();
    const store = open([review, address]);
    await user.type(await screen.findByRole("searchbox", { name: "Search snippets" }), "main road");
    expect(screen.queryByRole("button", { name: "PR review" })).not.toBeInTheDocument();
    expect(screen.getByText("1 of 2")).toBeInTheDocument();
    await user.click(row("Address"));
    await user.clear(screen.getByLabelText("Name"));
    await user.type(screen.getByLabelText("Name"), "Home");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets).toEqual([review, { ...address, name: "Home" }]);
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    expect(await screen.findByText("Snippet deleted")).toBeInTheDocument();
    expect(store.snippets).toEqual([review]);
  });

  it("asks before it drops changes and gives the focus back", async () => {
    const user = userEvent.setup();
    open([review, address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(screen.getByLabelText("Text"), "!");
    await user.click(row("PR review"));
    expect(screen.getByRole("button", { name: "Keep" })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(row("PR review")).toHaveFocus();
    expect(screen.getByLabelText("Text")).toHaveValue("1 Main Road!");
    await user.click(row("PR review"));
    await user.click(screen.getByRole("button", { name: "Discard changes" }));
    expect(screen.getByLabelText("Text")).toHaveValue(review.text);
    expect(chips()).toEqual(["Slack"]);
    expect(row("PR review")).toHaveFocus();
  });

  it("asks before Cancel drops a new snippet you typed", async () => {
    const user = userEvent.setup();
    open([address]);
    await user.click(await screen.findByRole("button", { name: "New" }));
    await user.type(screen.getByLabelText("Name"), "Zed");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await user.click(screen.getByRole("button", { name: "Keep" }));
    expect(screen.getByLabelText("Name")).toHaveValue("Zed");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await user.click(screen.getByRole("button", { name: "Discard changes" }));
    expect(screen.queryByLabelText("Name")).not.toBeInTheDocument();
  });

  it("starts the snippet the menu asked for, after asking about changes", async () => {
    const user = userEvent.setup();
    open([address], { asked: "Sign-off" });
    expect(await screen.findByLabelText("Name")).toHaveValue("Sign-off");
    expect(screen.getByLabelText("Text")).toHaveFocus();
    await user.keyboard("Cheers");
    await user.click(screen.getByRole("button", { name: "Ask for one" }));
    expect(screen.getByLabelText("Name")).toHaveValue("Sign-off");
    await user.click(screen.getByRole("button", { name: "Discard changes" }));
    expect(screen.getByLabelText("Name")).toHaveValue("From the menu");
    expect(screen.getByLabelText("Text")).toHaveValue("");
  });

  it("keeps your text when saving fails and shows edits made in the file", async () => {
    const user = userEvent.setup();
    const store = open([address], { refuse: "Nimble can't write settings.toml." });
    await user.click(await screen.findByRole("button", { name: "New" }));
    await user.type(screen.getByLabelText("Name"), "Reply");
    await user.type(screen.getByLabelText("Text"), "x");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Nimble can't write settings.toml.");
    expect(screen.getByLabelText("Text")).toHaveValue("x");
    await user.type(screen.getByLabelText("Text"), "y");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await changeFile(store, [address, review]);
    expect(row("PR review")).toBeInTheDocument();
  });

  it("keeps what you type while a save is on its way", async () => {
    const user = userEvent.setup();
    let release = () => {};
    const store = open([address], { hold: new Promise((resolve) => { release = resolve; }) });
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(screen.getByLabelText("Text"), "!");
    await user.keyboard("{Meta>}s{/Meta}");
    await user.type(screen.getByLabelText("Text"), "?");
    await act(async () => { release(); });
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets).toEqual([{ ...address, text: "1 Main Road!" }]);
    expect(screen.getByLabelText("Text")).toHaveValue("1 Main Road!?");
    expect(screen.getByRole("button", { name: "Save" })).toHaveAttribute("aria-disabled", "false");
  });
});

describe("Pasting from the page", () => {
  const paths: MenuItem[] = [
    { type: "submenu", key: "t", label: "Text", items: [{ type: "snippets", key: "s", label: "Snippets" }, { type: "snippet", key: "a", label: "Address", snippet: "Address" }] },
  ];

  it("shows the keys that open Snippets and paste one snippet, wherever they are", async () => {
    const user = userEvent.setup();
    const store = open([review, address], { leaders: leadersOf(paths) });
    await user.click(await screen.findByRole("button", { name: "Paste with Right ⌘ T S" }));
    await user.click(row("Address"));
    await user.click(screen.getByRole("button", { name: "Paste with Right ⌘ T A" }));
    expect(store.shown).toEqual([{ leaderId: "main", keys: ["t", "s"] }, { leaderId: "main", keys: ["t", "a"] }]);
    expect(screen.queryByRole("button", { name: "Add to leader menu" })).not.toBeInTheDocument();
    await user.click(row("PR review"));
    await user.click(screen.getByRole("button", { name: "Give it a key" }));
    expect(store.shown[store.shown.length - 1]).toEqual({ add: { kind: "snippet", snippet: "PR review" } });
  });

  it("offers to add Snippets when no leader with a key opens them", async () => {
    const user = userEvent.setup();
    const store = open([address], { leaders: leadersOf(paths, { trigger: { key: "", mode: "shortcut", holdMs: 300 } }) });
    await user.click(await screen.findByRole("button", { name: "Add to leader menu" }));
    expect(store.shown).toEqual([{ add: { kind: "snippets" } }]);
  });

  it("says when the leader key is held", async () => {
    open([address], { leaders: leadersOf([{ type: "snippets", key: "s", label: "Snippets" }], { trigger: { key: "Space", mode: "hold", holdMs: 300 } }), platform: "windows" });
    expect(await screen.findByRole("button", { name: "To paste, hold Space S" })).toBeInTheDocument();
  });

  it("keeps a draft while you are away giving it a key", async () => {
    const user = userEvent.setup();
    open([address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(screen.getByLabelText("Text"), "!");
    await user.type(screen.getByLabelText("Works in"), "Sla");
    await user.click(screen.getByRole("button", { name: "Other page" }));
    await user.click(screen.getByRole("button", { name: "Other page" }));
    expect(await screen.findByLabelText("Text")).toHaveValue("1 Main Road!");
    expect(screen.getByLabelText("Works in")).toHaveValue("Sla");
    expect(chips()).toEqual([]);
  });
});

describe("The first snippet", () => {
  it("starts from an example, ready to type over", async () => {
    const user = userEvent.setup();
    const store = open();
    await user.click(await screen.findByRole("button", { name: "Start with Email address" }));
    expect(screen.getByLabelText("Name")).toHaveValue("Email address");
    expect(screen.getByLabelText("Text")).toHaveFocus();
    await user.keyboard("kai@example.com{Meta>}{Enter}{/Meta}");
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets).toEqual([{ name: "Email address", text: "kai@example.com", apps: [] }]);
    expect(screen.getByLabelText("Text")).toHaveFocus();
  });

  it("leaves an example you didn't change without asking", async () => {
    const user = userEvent.setup();
    open();
    await user.click(await screen.findByRole("button", { name: "Start with Quick reply" }));
    await user.click(screen.getByRole("button", { name: "New" }));
    expect(screen.queryByRole("button", { name: "Keep" })).not.toBeInTheDocument();
    expect(screen.getByLabelText("Name")).toHaveValue("");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.getByRole("button", { name: "Start with Quick reply" })).toBeInTheDocument();
  });
});

describe("Works in", () => {
  const field = () => screen.getByRole("combobox", { name: "Works in" });
  const begin = async (snippet = address) => {
    const user = userEvent.setup();
    const store = open([snippet]);
    await user.click(await screen.findByRole("button", { name: snippet.name }));
    return { user, store };
  };

  it("adds an app with Enter, a comma or, when it knows the name, by leaving the field", async () => {
    const { user } = await begin();
    await user.type(field(), "Figma{Enter}");
    expect(chips()).toEqual(["Figma"]);
    await user.type(field(), "Linear, slack");
    expect(chips()).toEqual(["Figma", "Linear"]);
    await user.click(screen.getByLabelText("Text"));
    await waitFor(() => expect(chips()).toEqual(["Figma", "Linear", "Slack"]));
    expect(field()).toHaveValue("");
  });

  it("keeps an unknown name in the field when you leave it, and says so", async () => {
    const { user, store } = await begin();
    await user.type(field(), "Sla");
    expect(screen.queryByText(/doesn't know an app/)).not.toBeInTheDocument();
    await user.click(screen.getByLabelText("Text"));
    expect(field()).toHaveValue("Sla");
    expect(chips()).toEqual([]);
    expect(field()).toHaveAccessibleDescription(/Nimble doesn't know an app called “Sla”/);
    await user.click(screen.getByRole("button", { name: "Clear it" }));
    expect(field()).toHaveValue("");
    expect(field()).toHaveFocus();
    await user.keyboard("Zed");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets[0].apps).toEqual(["Zed"]);
  });

  it("finds an app only another snippet uses as you type", async () => {
    const user = userEvent.setup();
    open([address, { ...review, apps: ["Zed"] }]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(field(), "ze");
    expect((await screen.findAllByRole("option")).map(({ textContent }) => textContent)).toEqual([expect.stringMatching(/Zed$/), "Use “ze”"]);
    await user.keyboard("d");
    await user.click(screen.getByLabelText("Text"));
    expect(chips()).toEqual(["Zed"]);
  });

  it("removes one with its button, or the last with Backspace", async () => {
    const { user } = await begin(email);
    await user.click(screen.getByRole("button", { name: "Remove Notes" }));
    expect(field()).toHaveFocus();
    await user.keyboard("{Backspace}");
    expect(chips()).toEqual(["Slack"]);
  });

  it("suggests installed apps and always takes what you typed", async () => {
    const { user } = await begin();
    await user.type(field(), "sla");
    const list = await screen.findByRole("listbox", { name: "Apps" });
    expect(within(list).getAllByRole("option").map(({ textContent }) => textContent)).toEqual([expect.stringMatching(/Slack$/), expect.stringMatching(/Slack Beta$/), "Use “sla”"]);
    expect(field()).toHaveAttribute("aria-activedescendant", within(list).getByRole("option", { selected: true }).id);
    await user.keyboard("{Enter}");
    expect(chips()).toEqual(["Slack"]);
    await user.type(field(), "teams");
    await user.click(await screen.findByRole("option", { name: /Microsoft Teams/ }));
    await user.type(field(), "not{ArrowDown}{Enter}");
    expect(chips()).toEqual(["Slack", "Microsoft Teams", "not"]);
    await user.type(field(), "slack,");
    expect(chips()).toEqual(["Slack", "Microsoft Teams", "not"]);
  });

  it("drops what you typed on Escape", async () => {
    const { user, store } = await begin();
    await user.type(field(), "x");
    await user.keyboard("{Escape}");
    expect(field()).toHaveValue("");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    await user.type(screen.getByLabelText("Text"), "!");
    await user.keyboard("{Meta>}s{/Meta}");
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets[0].apps).toEqual([]);
  });

  it("lists apps to browse, the ones you already use first", async () => {
    const user = userEvent.setup();
    open([address, { ...review, apps: ["Notes", "Slack"] }]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.click(field());
    const names = () => screen.getAllByRole("option").map(({ textContent }) => textContent?.slice(2));
    await waitFor(() => expect(names()).toEqual(["Notes", "Slack", "Microsoft Teams", "Slack Beta"]));
    expect(screen.queryByRole("option", { selected: true })).not.toBeInTheDocument();
    await user.keyboard("{ArrowDown}{ArrowDown}{Enter}");
    expect(chips()).toEqual(["Slack"]);
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    await user.keyboard("{ArrowDown}");
    expect(names()).toEqual(["Notes", "Microsoft Teams", "Slack Beta"]);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("knows an app by the name it gives itself", async () => {
    const { user } = await begin(review);
    await user.type(field(), "MSTeams{Enter}");
    expect(chips()).toEqual(["Slack", "MSTeams"]);
    expect(screen.queryByText(/can't find/)).not.toBeInTheDocument();
  });

  it("says once when it doesn't know an app you add, and keeps it", async () => {
    const { user, store } = await begin(review);
    expect(screen.queryByText(/can't find/)).not.toBeInTheDocument();
    await user.type(field(), "Slak{Enter}");
    expect(await screen.findByText(/Nimble can't find “Slak” on this computer/)).toBeInTheDocument();
    expect(field()).toHaveAccessibleDescription(/Slak/);
    await user.keyboard("{Meta>}s{/Meta}");
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets[0].apps).toEqual(["Slack", "Slak"]);
    expect(screen.queryByText(/Nimble can't find/)).not.toBeInTheDocument();
    expect(screen.getByTitle("Nimble can't find Slak on this computer")).toBeInTheDocument();
  });

  it("saves an app you were still typing, once each", async () => {
    const { user, store } = await begin(review);
    await user.type(field(), "slack, Teams, Fig");
    await user.keyboard("{Meta>}s{/Meta}");
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets).toEqual([{ ...review, apps: ["Slack", "Teams", "Fig"] }]);
    expect(chips()).toEqual(["Slack", "Teams", "Fig"]);
    expect(field()).toHaveValue("");
    expect(screen.queryByRole("button", { name: "Discard" })).not.toBeInTheDocument();
  });
});

describe("Warnings", () => {
  it("says when the last good copy is open", async () => {
    open([address], { recoveredFrom: "settings.toml, line 4: The snippet has no text." });
    expect(await screen.findByText(/Opened the last good copy of your configuration/)).toHaveTextContent("line 4");
    expect(row("Address")).toBeInTheDocument();
  });

  it("doesn't call unreadable snippets an empty list", async () => {
    const user = userEvent.setup();
    const store = open([address], { failLoad: "settings.toml, line 4: The snippet has no text." });
    expect(await screen.findByRole("alert")).toHaveTextContent("Nimble can't read your snippets");
    expect(screen.queryByRole("button", { name: /^Start with/ })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "New" })).toBeDisabled();
    store.failLoad = null;
    await user.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("button", { name: "Address" })).toBeInTheDocument();
    store.failLoad = "Broken again.";
    await act(async () => { await emit(CONFIG_CHANGED_EVENT); });
    expect(screen.getByText(/Broken again/)).toBeInTheDocument();
    expect(row("Address")).toBeInTheDocument();
  });

  it("refreshes an open snippet you haven't edited", async () => {
    const user = userEvent.setup();
    const store = open([address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await changeFile(store, [{ ...address, text: "2 Main Road" }]);
    expect(screen.getByLabelText("Text")).toHaveValue("2 Main Road");
    expect(screen.queryByRole("button", { name: "Discard" })).not.toBeInTheDocument();
  });

  it("offers the file's version of a snippet you have edited", async () => {
    const user = userEvent.setup();
    const store = open([address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(screen.getByLabelText("Text"), "!");
    await changeFile(store, [{ ...address, text: "2 Main Road" }]);
    expect(screen.getByText(/also changed in the configuration file/)).toBeInTheDocument();
    expect(screen.getByLabelText("Text")).toHaveValue("1 Main Road!");
    await user.click(screen.getByRole("button", { name: "Use the file's version" }));
    expect(screen.getByLabelText("Text")).toHaveValue("2 Main Road");
    expect(screen.queryByText(/also changed/)).not.toBeInTheDocument();
  });

  it("closes an unedited snippet that was removed from the file", async () => {
    const user = userEvent.setup();
    const store = open([review, address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await changeFile(store, [review]);
    expect(await screen.findByText("Choose a snippet to edit")).toBeInTheDocument();
    await user.click(row("PR review"));
    expect(screen.getByLabelText("Name")).toHaveValue("PR review");
  });

  it("offers to add an edited snippet again after it was removed from the file", async () => {
    const user = userEvent.setup();
    const store = open([review, address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(screen.getByLabelText("Text"), "!");
    await changeFile(store, [review]);
    expect(await screen.findByText(/was removed from the configuration file/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Delete…" })).not.toBeInTheDocument();
    await user.type(screen.getByLabelText("Text"), "{Backspace}");
    expect(screen.getByLabelText("Text")).toHaveValue(address.text);
    await user.clear(screen.getByLabelText("Name"));
    await user.type(screen.getByLabelText("Name"), "Home");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets).toEqual([review, { ...address, name: "Home" }]);
    expect(screen.queryByText(/was removed from/)).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Delete…" })).toBeInTheDocument();

    await user.type(screen.getByLabelText("Text"), "!");
    await changeFile(store, [review]);
    await user.click(screen.getByRole("button", { name: "Discard" }));
    expect(screen.getByText("Choose a snippet to edit")).toBeInTheDocument();
  });

  it("marks a name problem until you fix it", async () => {
    const user = userEvent.setup();
    const store = open([review, address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    const name = screen.getByLabelText("Name");
    await user.clear(name);
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(name).toHaveFocus();
    expect(name).toBeInvalid();
    expect(name).toHaveAccessibleDescription("Give the snippet a name.");
    await user.type(name, "PR review{Enter}");
    expect(name).toHaveAccessibleDescription("You already have a snippet with this name.");
    await user.type(name, "s");
    expect(name).toBeValid();
    expect(store.snippets).toEqual([review, address]);
  });

  it("refuses empty text and a second cursor before it saves", async () => {
    const user = userEvent.setup();
    const store = open([review]);
    await user.click(await screen.findByRole("button", { name: "PR review" }));
    const text = screen.getByLabelText("Text");
    await user.type(text, "{{cursor}");
    expect(text).toHaveAccessibleDescription(/Keep only one \{cursor\}/);
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(text).toHaveFocus();
    await user.clear(text);
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(text).toHaveAccessibleDescription(/Give the snippet some text/);
    expect(store.snippets).toEqual([review]);
  });

  it("says when the cursor is too far from the end to move", async () => {
    const user = userEvent.setup();
    open([{ ...address, text: `{cursor}${"a".repeat(5001)}` }]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    expect(screen.getByText(/more than 5,000 characters from the end/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(screen.getByLabelText("Text")).toBeValid();
  });
});

describe("Keyboard", () => {
  it("goes from Search to the list and back", async () => {
    const user = userEvent.setup();
    open([review, address, email]);
    const search = await screen.findByRole("searchbox", { name: "Search snippets" });
    await waitFor(() => expect(search).toHaveFocus());
    await user.keyboard("{ArrowDown}");
    expect(row("Address")).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(row("Email")).toHaveFocus();
    await user.keyboard("{End}{ArrowDown}");
    expect(row("PR review")).toHaveFocus();
    expect(screen.getAllByRole("button").filter((button) => button.matches("li [tabindex='0']"))).toEqual([row("PR review")]);
    await user.keyboard("{Home}{ArrowUp}");
    expect(search).toHaveFocus();
    await user.keyboard("addr{Enter}");
    expect(screen.getByLabelText("Name")).toHaveValue("Address");
    expect(row("Address")).toHaveFocus();
    await user.click(search);
    await user.keyboard("{Escape}");
    expect(search).toHaveValue("");
    await user.type(search, "zzz");
    expect(screen.getByText("No snippet matches.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Clear search" }));
    expect(search).toHaveValue("");
    expect(search).toHaveFocus();
  });

  it("finds and adds with keys from anywhere on the page", async () => {
    const user = userEvent.setup();
    open([address, email]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    const search = screen.getByRole("searchbox");
    await user.keyboard("/");
    expect(search).toHaveFocus();
    expect(search).toHaveValue("");
    await user.type(screen.getByLabelText("Text"), "/");
    expect(screen.getByLabelText("Text")).toHaveValue("1 Main Road/");
    await user.keyboard("{Meta>}f{/Meta}");
    expect(search).toHaveFocus();
    await user.keyboard("{Control>}n{/Control}");
    expect(screen.getByLabelText("Name")).toHaveValue("Address");
    await user.keyboard("{Meta>}n{/Meta}");
    expect(screen.getByText("This snippet has changes you haven't saved.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Discard changes" }));
    expect(screen.getByLabelText("Name")).toHaveValue("");
    expect(screen.getByLabelText("Name")).toHaveFocus();
  });

  it("leaves the focus alone when you are somewhere else by the time snippets arrive", async () => {
    const user = userEvent.setup();
    const store = open([address]);
    await screen.findByRole("searchbox");
    await user.click(screen.getByRole("button", { name: "Other page" }));
    store.failLoad = "Not yet.";
    await user.click(screen.getByRole("button", { name: "Other page" }));
    await screen.findByRole("alert");
    store.failLoad = null;
    act(() => screen.getByRole("button", { name: "Ask for one" }).focus());
    await act(async () => { await emit(CONFIG_CHANGED_EVENT); });
    expect(await screen.findByRole("searchbox")).not.toHaveFocus();
  });

  it("reaches Text before its insert buttons", async () => {
    const user = userEvent.setup();
    open([address]);
    await user.click(await screen.findByRole("button", { name: "New" }));
    await user.tab();
    expect(screen.getByLabelText("Text")).toHaveFocus();
    await user.tab();
    expect(screen.getByRole("button", { name: "Cursor" })).toHaveFocus();
  });

  it("saves with Ctrl+S away from a Mac, and only there", async () => {
    const user = userEvent.setup();
    const store = open([address], { platform: "windows" });
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(screen.getByLabelText("Text"), "!");
    await user.click(screen.getByRole("heading", { name: "Snippets" }));
    await user.keyboard("{Meta>}s{/Meta}");
    expect(store.snippets).toEqual([address]);
    await user.keyboard("{Control>}s{/Control}");
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets).toEqual([{ ...address, text: "1 Main Road!" }]);
  });

  it("saves with Ctrl+S in another script", async () => {
    const user = userEvent.setup();
    const store = open([address], { platform: "linux" });
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(screen.getByLabelText("Text"), "!");
    fireEvent.keyDown(screen.getByLabelText("Text"), { key: "ы", code: "KeyS", ctrlKey: true });
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets).toEqual([{ ...address, text: "1 Main Road!" }]);
  });

  it("goes back to the snippet after you discard, and to Delete after Escape", async () => {
    const user = userEvent.setup();
    open([address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(screen.getByLabelText("Text"), "!");
    await user.click(screen.getByRole("button", { name: "Discard" }));
    expect(screen.getByLabelText("Text")).toHaveValue("1 Main Road");
    expect(row("Address")).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.keyboard("{Escape}");
    expect(screen.getByRole("button", { name: "Delete…" })).toHaveFocus();
  });
});

describe("Inserting", () => {
  it("puts the clipboard, a date or the time at the caret and says what each becomes", async () => {
    const user = userEvent.setup();
    const store = open([address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    const text = screen.getByLabelText<HTMLTextAreaElement>("Text");
    const pick = async (name: RegExp) => {
      await user.click(screen.getByRole("button", { name: "Date or time" }));
      await user.click(screen.getByRole("menuitem", { name }));
    };
    await pick(/^Date/);
    expect(text).toHaveValue("1 Main Road{today}");
    text.setSelectionRange(0, 1);
    await pick(/^Long date/);
    expect(text).toHaveValue("{today:long} Main Road{today}");
    expect(text).toHaveFocus();
    expect(text.selectionStart).toBe("{today:long}".length);
    await pick(/^Time/);
    await user.click(screen.getByRole("button", { name: "Clipboard" }));
    expect(text).toHaveValue("{today:long}{time}{clipboard} Main Road{today}");
    expect(text).toHaveAccessibleDescription(new RegExp(`\\{clipboard\\} is what you copied last. \\{today\\} is ${today()}`));
    await user.keyboard("{Meta>}s{/Meta}");
    await waitFor(() => expect(store.snippets[0].text).toContain("{clipboard}"));
    expect(row("Address")).toHaveTextContent(`Clipboard Main Road${today()}`);
  });

  it("offers the right name for one that is nearly ours, and leaves code alone", async () => {
    const user = userEvent.setup();
    open([{ ...address, text: "const { name } = `${date}`; {{date}} {}" }]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    const text = screen.getByLabelText("Text");
    expect(screen.queryByText(/Did you mean/)).not.toBeInTheDocument();
    await user.clear(text);
    await user.type(text, "By {{TODAY}!");
    expect(screen.getByText("{TODAY} pastes just as it is. Did you mean {today}?")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Use {today}" }));
    expect(text).toHaveValue("By {today}!");
    expect(screen.queryByText(/Did you mean/)).not.toBeInTheDocument();
  });

  describe("in an app window", () => {
    const typed: string[] = [];
    beforeEach(() => {
      typed.length = 0;
      document.execCommand = vi.fn((command: string, _show?: boolean, value?: string) => {
        const field = document.activeElement as HTMLTextAreaElement;
        typed.push(`${command} ${value}`);
        field.setRangeText(value ?? "", field.selectionStart, field.selectionEnd, "end");
        field.dispatchEvent(new Event("input", { bubbles: true }));
        return true;
      });
    });
    afterEach(() => { Reflect.deleteProperty(document, "execCommand"); });

    it("moves the marker as one typed change, so undo takes it back", async () => {
      const user = userEvent.setup();
      open([review]);
      await user.click(await screen.findByRole("button", { name: "PR review" }));
      const text = screen.getByLabelText<HTMLTextAreaElement>("Text");
      await user.click(text);
      text.setSelectionRange(0, 0);
      await user.click(screen.getByRole("button", { name: "Cursor" }));
      expect(text).toHaveValue("{cursor}Thanks!\n");
      expect(typed).toHaveLength(1);
      await user.click(screen.getByRole("button", { name: "Cursor" }));
      expect(text).toHaveValue("{cursor}Thanks!\n");
      expect(typed).toHaveLength(1);
    });
  });
});

describe("Deleting and copying", () => {
  it("brings a deleted snippet back with Undo", async () => {
    const user = userEvent.setup();
    const store = open([review, address, email]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(row("Email")).toHaveFocus());
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    expect(await screen.findByLabelText("Name")).toHaveValue("Address");
    expect(store.snippets).toEqual([review, email, address]);
  });

  it("names the keys it frees before it deletes", async () => {
    const user = userEvent.setup();
    const cut = (key: string): MenuItem => ({ type: "snippet", key, label: "Address", snippet: "Address" });
    const store = open([review, address], { leaders: leadersOf([cut("a"), { type: "submenu", key: "t", label: "Text", items: [cut("d"), cut("e")] }]), shortcuts: [cut("a")] });
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    const keep = screen.getByRole("button", { name: "Keep" });
    expect(keep).toHaveFocus();
    await waitFor(() => expect(keep).toHaveAccessibleDescription(/^Delete “Address”\? This also frees Right ⌘\s?A, Right ⌘\s?T\s?D and 2 more\.$/));
    await user.keyboard("{Escape}");
    await user.click(row("PR review"));
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    expect(screen.getByRole("button", { name: "Keep" })).toHaveAccessibleDescription("Delete “PR review”?");
    expect(store.snippets).toHaveLength(2);
  });

  it("brings back the changes you hadn't saved", async () => {
    const user = userEvent.setup();
    const store = open([review, address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(screen.getByLabelText("Text"), "!");
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    expect(await screen.findByLabelText("Text")).toHaveValue("1 Main Road!");
    expect(screen.getByRole("button", { name: "Discard" })).toBeInTheDocument();
    expect(store.snippets).toEqual([review, address]);
    expect(store.sent[store.sent.length - 1]).toEqual({ kind: "restore", undo: address });
  });

  it("undoes a delete from another page, changes and all", async () => {
    const user = userEvent.setup();
    const store = open([review, address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(screen.getByLabelText("Text"), "!");
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    await user.click(screen.getByRole("button", { name: "Other page" }));
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(store.snippets).toEqual([review, address]));
    await user.click(screen.getByRole("button", { name: "Other page" }));
    expect(await screen.findByLabelText("Text")).toHaveValue("1 Main Road!");
  });

  it("doesn't let Undo replace a snippet you have open, and says when it fails", async () => {
    const user = userEvent.setup();
    const store = open([review, address]);
    const remove = async (name: string) => {
      await user.click(row(name));
      await user.click(screen.getByRole("button", { name: "Delete…" }));
      await user.click(screen.getByRole("button", { name: "Delete" }));
    };
    await screen.findByRole("button", { name: "Address" });
    await remove("Address");
    const undo = await screen.findByRole("button", { name: "Undo" });
    await user.click(row("PR review"));
    await user.click(undo);
    await waitFor(() => expect(row("Address")).toBeInTheDocument());
    expect(screen.getByLabelText("Name")).toHaveValue("PR review");
    await remove("Address");
    store.refuse = "No.";
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    expect(await screen.findByText("Couldn't bring the snippet back: No.")).toBeInTheDocument();
  });

  it("goes to New after the last one, and shows why a delete failed", async () => {
    const user = userEvent.setup();
    const store = open([address], { refuse: "Nimble can't write settings.toml." });
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("can't write");
    store.refuse = null;
    await user.click(screen.getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "New" })).toHaveFocus());
  });

  it("duplicates a snippet under a free name", async () => {
    const user = userEvent.setup();
    const store = open([email, { ...email, name: "Email copy" }]);
    await user.click(await screen.findByRole("button", { name: "Email" }));
    await user.click(screen.getByRole("button", { name: "Duplicate" }));
    const name = screen.getByLabelText<HTMLInputElement>("Name");
    expect(name).toHaveValue("Email copy 2");
    expect(name).toHaveFocus();
    expect(name.selectionEnd).toBe(name.value.length);
    await user.keyboard("Work{Enter}");
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets[store.snippets.length - 1]).toEqual({ ...email, name: "Work" });
  });
});

describe("The list", () => {
  it("shows the first app and how many more", async () => {
    open([email]);
    await screen.findByRole("button", { name: "Email" });
    expect(row("Email")).toHaveTextContent("Notes+2");
    expect(row("Email")).toHaveAccessibleDescription("Notes, Slack, Mail");
  });

  const names = () => within(screen.getByRole("list", { name: "Snippet list" })).getAllByRole("button").map((button) => button.getAttribute("aria-label"));

  it("puts what you used last first, or sorts by name, and remembers which", async () => {
    const user = userEvent.setup();
    open([review, { ...address, name: "address 10" }, { ...address, name: "Address 9" }, email], { recent: ["PR review", "Gone", "Email"] });
    await screen.findByRole("button", { name: "Email" });
    expect(screen.getByText("4 snippets")).toBeInTheDocument();
    expect(names()).toEqual(["PR review", "Email", "Address 9", "address 10"]);
    await user.click(screen.getByRole("combobox", { name: "Order" }));
    await user.click(screen.getByRole("option", { name: "Name" }));
    expect(names()).toEqual(["Address 9", "address 10", "Email", "PR review"]);
    await user.click(screen.getByRole("button", { name: "Other page" }));
    await user.click(screen.getByRole("button", { name: "Other page" }));
    await screen.findByRole("button", { name: "Email" });
    expect(names()).toEqual(["Address 9", "address 10", "Email", "PR review"]);
  });

  it("shows why each snippet matches", async () => {
    const user = userEvent.setup();
    open([review, address, email]);
    await screen.findByRole("button", { name: "Email" });
    const marked = (name: string) => [...row(name).querySelectorAll("mark")].map(({ textContent }) => textContent);
    await user.keyboard("mai");
    expect(names()).toEqual(["Email", "Address"]);
    expect(marked("Email")).toEqual(["mai"]);
    expect(marked("Address")).toEqual(["Mai"]);
    expect(row("Address")).toHaveAccessibleDescription("Everywhere. 1 Main Road");
    await user.clear(screen.getByRole("searchbox"));
    await user.keyboard("notes");
    expect(marked("Email")).toEqual(["Notes"]);
  });

  it("finds a placeholder by the name you wrote, and by what it becomes", async () => {
    const user = userEvent.setup();
    open([address, { name: "Log", text: "Done on {today}", apps: [] }]);
    const search = await screen.findByRole("searchbox");
    await user.type(search, "today");
    expect(row("Log")).toHaveTextContent("Done on {today}");
    expect(screen.queryByRole("button", { name: "Address" })).not.toBeInTheDocument();
    await user.clear(search);
    await user.type(search, today());
    expect(row("Log")).toHaveTextContent(`Done on ${today()}`);
  });

  it("shows an escaped name as it will be pasted, and tints only what is filled in", async () => {
    const user = userEvent.setup();
    open([{ name: "Help", text: "Type {!time} or ${time} at {clipboard}", apps: [] }]);
    await user.click(await screen.findByRole("button", { name: "Help" }));
    expect(row("Help")).toHaveTextContent("Type {time} or ${time} at Clipboard");
    expect([...document.querySelectorAll(".snip-marks mark")].map(({ textContent }) => textContent)).toEqual(["{clipboard}"]);
  });

  it("draws only the rows near what you see, and still reaches every one", async () => {
    const user = userEvent.setup();
    open(Array.from({ length: 1000 }, (_, index) => ({ ...address, name: `Snippet ${index + 1}` })));
    await screen.findByRole("button", { name: "Snippet 1" });
    expect(names().length).toBeLessThan(50);
    await user.keyboard("{ArrowDown}{End}");
    expect(row("Snippet 1000")).toHaveFocus();
    await user.keyboard("{ArrowUp}{Enter}");
    expect(screen.getByLabelText("Name")).toHaveValue("Snippet 999");
    expect(names().length).toBeLessThan(50);
    await user.click(screen.getByRole("button", { name: "New" }));
    await user.type(screen.getByLabelText("Name"), "Snippet 500b");
    await user.type(screen.getByLabelText("Text"), "z{Meta>}s{/Meta}");
    await waitFor(() => expect(row("Snippet 500b")).toHaveAttribute("aria-current", "true"));
    expect(row("Snippet 500b").closest("li")).toHaveAttribute("aria-posinset", "501");
  });

  it("shows a saved snippet the search would hide", async () => {
    const user = userEvent.setup();
    open([address]);
    await user.type(await screen.findByRole("searchbox"), "addr");
    await user.click(screen.getByRole("button", { name: "New" }));
    await user.type(screen.getByLabelText("Name"), "Zed");
    await user.type(screen.getByLabelText("Text"), "z");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(row("Zed")).toBeInTheDocument());
  });

  it("isn't rendered again while you type in the editor", async () => {
    const user = userEvent.setup();
    open([address, review, email]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    vi.mocked(preview).mockClear();
    await user.type(screen.getByLabelText("Text"), " and more");
    expect(screen.getByLabelText("Text")).toHaveValue("1 Main Road and more");
    expect(preview).not.toHaveBeenCalled();
  });
});

describe("A narrow window", () => {
  const width = window.innerWidth;
  beforeEach(() => { window.innerWidth = 480; });
  afterEach(() => { window.innerWidth = width; });

  it("shows the list or the editor, with a way back", async () => {
    const user = userEvent.setup();
    open([address, review]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    expect(screen.queryByRole("list", { name: "Snippet list" })).not.toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Edit Address" })).toHaveFocus();
    expect(screen.getByText(/Don't store passwords/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back to all snippets" }));
    expect(row("Address")).toHaveFocus();
    expect(screen.queryByLabelText("Name")).not.toBeInTheDocument();
  });

  it("comes back to Search with its key", async () => {
    const user = userEvent.setup();
    open([address, review]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.keyboard("{Meta>}f{/Meta}");
    expect(screen.getByRole("searchbox")).toHaveFocus();
  });

  it("asks before going back over changes", async () => {
    const user = userEvent.setup();
    open([address]);
    await user.click(await screen.findByRole("button", { name: "New" }));
    await user.type(screen.getByLabelText("Name"), "Zed");
    await user.click(screen.getByRole("button", { name: "Back to all snippets" }));
    expect(screen.getByText("You haven't saved this snippet.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Discard changes" }));
    expect(row("Address")).toBeInTheDocument();
  });

  it("offers the examples when there is nothing yet", async () => {
    open();
    expect(await screen.findByRole("button", { name: "Start with Meeting link" })).toBeInTheDocument();
    expect(screen.getAllByText(/Don't store passwords/)).toHaveLength(1);
  });
});
