import { emit } from "@tauri-apps/api/event";
import userEvent from "@testing-library/user-event";
import { act, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { ToastProvider } from "../app/toasts";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { mockCommands } from "../test/mockCommands";
import type { Snippet } from "./api";
import type { SnippetDraft } from "./draft";
import SnippetsPage from "./SnippetsPage";

function Page() {
  const draft = useState<SnippetDraft | null>(null);
  return <ToastProvider><SnippetsPage draftState={draft} /></ToastProvider>;
}

const tidied = (snippet: Snippet): Snippet => ({
  ...snippet,
  apps: snippet.apps.filter((app, index, all) => all.findIndex((other) => other.toLowerCase() === app.toLowerCase()) === index),
});

function open(start: Snippet[] = [], refuse?: string) {
  const store = { snippets: start };
  mockCommands({
    snippets_request: ({ request }) => {
      if (request.kind === "save") {
        if (refuse) throw refuse;
        if (request.previous !== null && !store.snippets.some(({ name }) => name === request.previous)) throw `The snippet "${request.previous}" was removed.`;
        store.snippets = [...store.snippets.filter(({ name }) => name !== request.previous), tidied(request.snippet)];
      } else if (request.kind === "delete") store.snippets = store.snippets.filter(({ name }) => name !== request.name);
      return { snippets: store.snippets };
    },
  });
  render(<Page />);
  return store;
}

const review: Snippet = { name: "PR review", text: "Thanks!\n{cursor}", apps: ["Slack"] };
const address: Snippet = { name: "Address", text: "1 Main Road", apps: [] };
const row = (name: string) => within(screen.getByRole("list", { name: "Snippet list" })).getByRole("button", { name });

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
    await user.click(screen.getByRole("button", { name: "Insert cursor" }));
    expect(text).toHaveValue("Hi {cursor}, thanks");
    expect(text).toHaveFocus();
    text.setSelectionRange(text.value.length, text.value.length);
    await user.click(screen.getByRole("button", { name: "Insert cursor" }));
    expect(text).toHaveValue("Hi , thanks{cursor}");
    await user.type(screen.getByLabelText("Works in"), "Slack, Teams,");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets).toEqual([{ name: "Reply", text: "Hi , thanks{cursor}", apps: ["Slack", "Teams"] }]);
    expect(row("Reply")).toHaveAttribute("aria-current", "true");
  });

  it("shows the apps as they were saved and has nothing left to save", async () => {
    const user = userEvent.setup();
    const store = open([review, address]);
    await user.click(await screen.findByRole("button", { name: "PR review" }));
    await user.clear(screen.getByLabelText("Works in"));
    await user.type(screen.getByLabelText("Works in"), "Slack, slack , Teams,");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets).toContainEqual({ ...review, apps: ["Slack", "Teams"] });
    expect(screen.getByLabelText("Works in")).toHaveValue("Slack, Teams");
    expect(screen.queryByRole("button", { name: "Discard" })).not.toBeInTheDocument();
    await user.click(row("Address"));
    expect(screen.getByLabelText("Name")).toHaveValue("Address");
  });

  it("finds, edits and deletes a snippet", async () => {
    const user = userEvent.setup();
    const store = open([review, address]);
    await user.type(await screen.findByRole("searchbox", { name: "Search snippets" }), "main road");
    expect(screen.queryByRole("button", { name: "PR review" })).not.toBeInTheDocument();
    await user.click(row("Address"));
    await user.clear(screen.getByLabelText("Name"));
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Give the snippet a name.");
    await user.type(screen.getByLabelText("Name"), "Home");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Snippet saved")).toBeInTheDocument();
    expect(store.snippets).toEqual([review, { ...address, name: "Home" }]);
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    expect(await screen.findByText("Snippet deleted")).toBeInTheDocument();
    expect(store.snippets).toEqual([review]);
  });

  it("asks before it drops changes", async () => {
    const user = userEvent.setup();
    open([review, address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(screen.getByLabelText("Text"), "!");
    await user.click(row("PR review"));
    await user.click(screen.getByRole("button", { name: "Keep" }));
    expect(screen.getByLabelText("Text")).toHaveValue("1 Main Road!");
    await user.click(row("PR review"));
    await user.click(screen.getByRole("button", { name: "Discard changes" }));
    expect(screen.getByLabelText("Text")).toHaveValue(review.text);
    expect(screen.getByLabelText("Works in")).toHaveValue("Slack");
  });

  it("keeps your text when saving fails and shows edits made in the file", async () => {
    const user = userEvent.setup();
    const store = open([address], "You already have a snippet with that name.");
    await user.click(await screen.findByRole("button", { name: "New" }));
    await user.type(screen.getByLabelText("Name"), "Address");
    await user.type(screen.getByLabelText("Text"), "x");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("already have");
    expect(screen.getByLabelText("Text")).toHaveValue("x");
    store.snippets = [address, review];
    await act(async () => { await emit(CONFIG_CHANGED_EVENT); });
    expect(row("PR review")).toBeInTheDocument();
  });

  it("closes an unedited snippet that was removed from the file", async () => {
    const user = userEvent.setup();
    const store = open([review, address]);
    await user.click(await screen.findByRole("button", { name: "Address" }));
    store.snippets = [review];
    await act(async () => { await emit(CONFIG_CHANGED_EVENT); });
    expect(await screen.findByText("Choose a snippet to edit")).toBeInTheDocument();
    await user.click(row("PR review"));
    expect(screen.getByLabelText("Name")).toHaveValue("PR review");
  });

  it("offers to add an edited snippet again after it was removed from the file", async () => {
    const user = userEvent.setup();
    const store = open([review, address]);
    const remove = async () => {
      store.snippets = [review];
      await act(async () => { await emit(CONFIG_CHANGED_EVENT); });
      expect(await screen.findByText(/was removed from the configuration file/)).toBeInTheDocument();
    };
    await user.click(await screen.findByRole("button", { name: "Address" }));
    await user.type(screen.getByLabelText("Text"), "!");
    await remove();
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
    await remove();
    await user.click(screen.getByRole("button", { name: "Discard" }));
    expect(screen.getByText("Choose a snippet to edit")).toBeInTheDocument();
  });
});
