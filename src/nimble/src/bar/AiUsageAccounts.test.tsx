import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import { resetSettings } from "../runtime/settingStore";
import { ToastProvider } from "../app/toasts";
import { mockCommands } from "../test/mockCommands";
import { AiUsageChoices } from "./AiUsageAccounts";
import { distinctName, newId } from "./aiAccounts";
import type { AiAccount, AiConnected } from "./ai-usage/api";
import { provider, usage } from "./ai-usage/fixtures";

const personal = { profile: "/data/ai-usage/codex/codex", identity: "codex:ws-personal", name: "Codex · me@example.com · Plus" } satisfies AiConnected;
const team = { profile: "/data/ai-usage/codex/codex-2", identity: "codex:ws-team", name: "Codex · me@example.com · Team" } satisfies AiConnected;
const last = <T,>(items: T[]): T | undefined => items[items.length - 1];

function saves(calls: { cmd: string; payload?: unknown }[]): AiAccount[][] {
  return calls.flatMap(({ cmd, payload }) => {
    const request = cmd === "runtime_request" ? (payload as { request: { kind: string; value?: { accounts: AiAccount[] } } }).request : null;
    return request?.kind === "setSetting" && request.value ? [request.value.accounts] : [];
  });
}

function setup(answers: { signIn?: (account: string) => AiConnected | Promise<AiConnected>; folder?: string; profile?: AiConnected; signInNeeded?: string[] } = {}) {
  return mockCommands({
    runtime_request: ({ request }) => (request.kind === "pickFolder" ? answers.folder ?? null : { revision: "r1" }) as never,
    ai_usage: () => usage({ providers: (answers.signInNeeded ?? []).map((id) => provider({ id, provider: "codex", signIn: true })) }),
    ai_usage_sign_in: ({ account }) => answers.signIn!(account) as never,
    ai_usage_sign_in_cancel: () => null,
    ai_usage_profile: () => answers.profile!,
    ai_usage_reconnected: () => null,
  });
}

it("adds two Codex workspaces on one email with browser sign-in first", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [] } });
  let signIns = 0;
  const calls = setup({ signIn: () => (signIns += 1) === 1 ? personal : team });
  render(<AiUsageChoices />);

  await user.click(screen.getByRole("button", { name: "Add account" }));
  await user.click(within(screen.getByRole("dialog", { name: "Add account" })).getByRole("button", { name: "Codex" }));
  const setupDialog = screen.getByRole("dialog", { name: "Add a Codex account" });
  const actions = within(setupDialog).getAllByRole("button").map((button) => button.textContent);
  expect(actions.indexOf("Sign in with browser")).toBeLessThan(actions.indexOf("Use an existing profile"));
  expect(within(setupDialog).getByRole("button", { name: "Sign in with browser" })).toHaveFocus();
  await user.click(within(setupDialog).getByRole("button", { name: "Sign in with browser" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());

  await user.click(screen.getByRole("button", { name: "Add account" }));
  await user.click(within(screen.getByRole("dialog", { name: "Add account" })).getByRole("button", { name: "Codex" }));
  await user.click(screen.getByRole("button", { name: "Sign in with browser" }));
  await waitFor(() => expect(last(saves(calls))).toHaveLength(2));
  const ids = calls.filter(({ cmd }) => cmd === "ai_usage_sign_in").map(({ payload }) => (payload as { account: string }).account);
  expect(ids).toHaveLength(2);
  expect(ids[0]).toMatch(/^codex-[a-z0-9]+$/);
  expect(ids[1]).not.toBe(ids[0]);
  expect(last(saves(calls))).toEqual([
    { id: ids[0], provider: "codex", name: personal.name, profile: personal.profile, identity: personal.identity },
    { id: ids[1], provider: "codex", name: team.name, profile: team.profile, identity: team.identity },
  ]);
  expect(screen.getByRole("button", { name: `Configure ${personal.name}` })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: `Configure ${team.name}` })).toBeInTheDocument();
});

it("refuses a subscription that is already tracked", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [{ id: "codex", provider: "codex", name: personal.name, profile: personal.profile, identity: personal.identity }] } });
  const calls = setup({ signIn: () => ({ ...personal, profile: "/data/ai-usage/codex/codex-2" }) });
  render(<AiUsageChoices />);
  await user.click(screen.getByRole("button", { name: "Add account" }));
  await user.click(within(screen.getByRole("dialog", { name: "Add account" })).getByRole("button", { name: "Codex" }));
  await user.click(screen.getByRole("button", { name: "Sign in with browser" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(`This subscription is already tracked as ${personal.name}.`);
  expect(saves(calls)).toEqual([]);
});

it("cancels a browser sign-in that is still waiting", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [] } });
  let connect: (connected: AiConnected) => void = () => {};
  const calls = setup({ signIn: () => new Promise<AiConnected>((resolve) => { connect = resolve; }) });
  render(<AiUsageChoices />);
  await user.click(screen.getByRole("button", { name: "Add account" }));
  await user.click(within(screen.getByRole("dialog", { name: "Add account" })).getByRole("button", { name: "Codex" }));
  await user.click(screen.getByRole("button", { name: "Sign in with browser" }));
  const waiting = await screen.findByRole("button", { name: "Waiting for browser…" });
  expect(waiting).toHaveAttribute("aria-disabled", "true");
  expect(waiting).toHaveFocus();
  await user.click(waiting);
  expect(calls.filter(({ cmd }) => cmd === "ai_usage_sign_in")).toHaveLength(1);
  await user.click(screen.getByRole("button", { name: "Cancel" }));
  const started = calls.find(({ cmd }) => cmd === "ai_usage_sign_in")?.payload;
  expect(calls).toContainEqual({ cmd: "ai_usage_sign_in_cancel", payload: started });
  await act(async () => connect(personal));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(saves(calls)).toEqual([]);
});

it("checks a migrated account once after reconnecting gives it a profile", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { providers: ["codex"] } });
  const calls = setup({ signInNeeded: ["codex"], signIn: () => personal });
  render(<AiUsageChoices />);
  await user.click(await screen.findByRole("button", { name: "Configure Codex" }));
  await user.click(await screen.findByRole("button", { name: "Reconnect" }));
  await user.click(screen.getByRole("button", { name: "Sign in with browser" }));
  await waitFor(() => expect(calls).toContainEqual({ cmd: "ai_usage_reconnected", payload: { account: "codex" } }));
  const saved = last(calls.filter(({ cmd }) => cmd === "runtime_request"));
  expect(saved?.payload).toMatchObject({ request: { value: { accounts: [{ id: "codex", profile: personal.profile }] } } });
  expect(calls.indexOf(saved!)).toBeLessThan(calls.findIndex(({ cmd }) => cmd === "ai_usage_reconnected"));
});

it("uses an existing profile folder as a secondary choice", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [{ id: "codex", provider: "codex" }] } });
  const work: AiConnected = { profile: "/Users/me/.codex-work", identity: "codex:ws-work", name: null };
  const calls = setup({ folder: work.profile, profile: work });
  render(<AiUsageChoices />);
  await user.click(screen.getByRole("button", { name: "Add account" }));
  await user.click(within(screen.getByRole("dialog", { name: "Add account" })).getByRole("button", { name: "Codex" }));
  await user.click(screen.getByRole("button", { name: "Use an existing profile" }));
  await waitFor(() => expect(last(saves(calls))).toHaveLength(2));
  expect(last(saves(calls))?.[1]).toEqual({ id: expect.stringMatching(/^codex-/), provider: "codex", name: "Codex 2", profile: work.profile, identity: work.identity });
});

it("names, pauses and reconnects one account without touching the other", async () => {
  const user = userEvent.setup();
  const first = { id: "codex", provider: "codex", name: personal.name, profile: personal.profile, identity: personal.identity };
  const second = { id: "codex-2", provider: "codex", name: team.name, profile: team.profile, identity: team.identity };
  resetSettings({ aiUsage: { accounts: [first, second] } });
  const calls = setup({ signInNeeded: ["codex-2"], signIn: () => team });
  render(<AiUsageChoices />);
  const rows = within(screen.getByRole("list", { name: "Tracked accounts" })).getAllByRole("listitem");
  expect(await within(rows[1]).findByText("Needs sign-in")).toBeInTheDocument();
  expect(within(rows[0]).getByText("Codex")).toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: `Configure ${team.name}` }));
  const dialog = screen.getByRole("dialog", { name: team.name });
  expect(within(dialog).getByText("Connection details").closest("details")).not.toHaveAttribute("open");
  await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Work");
  await user.click(within(dialog).getByRole("switch", { name: `Check usage for ${team.name}` }));
  await waitFor(() => expect(last(saves(calls))?.[1]).toMatchObject({ nickname: "Work", paused: true }));
  expect(last(saves(calls))?.[0]).toEqual(first);

  await user.click(within(screen.getByRole("dialog", { name: "Work" })).getByRole("button", { name: "Reconnect" }));
  await user.click(screen.getByRole("button", { name: "Sign in with browser" }));
  await waitFor(() => expect(calls).toContainEqual({ cmd: "ai_usage_reconnected", payload: { account: "codex-2" } }));
  const order = calls.map(({ cmd, payload }) => cmd === "runtime_request" ? "save" : cmd === "ai_usage_reconnected" ? `check ${(payload as { account: string }).account}` : cmd);
  expect(order.lastIndexOf("save")).toBeLessThan(order.indexOf("check codex-2"));
  expect(order.filter((cmd) => cmd.startsWith("check"))).toEqual(["check codex-2"]);
  await waitFor(() => expect(within(rows[1]).queryByText("Needs sign-in")).not.toBeInTheDocument());
  await user.click(screen.getByRole("button", { name: "Configure Work" }));
  expect(within(screen.getByRole("dialog", { name: "Work" })).queryByText("Sign-in expired")).not.toBeInTheDocument();
});

it("shows each account's provider mark beside its name", async () => {
  resetSettings({ aiUsage: { accounts: [{ id: "claude", provider: "claude" }, { id: "codex", provider: "codex", name: personal.name, profile: personal.profile, identity: personal.identity }] } });
  setup({});
  render(<AiUsageChoices />);
  const rows = within(screen.getByRole("list", { name: "Tracked accounts" })).getAllByRole("listitem");
  for (const row of rows) {
    const mark = row.querySelector("strong > .bar-ai-mark");
    expect(mark).not.toBeNull();
    expect(mark).toHaveAttribute("aria-hidden", "true");
  }
  expect(within(rows[0]).getByText("Claude", { selector: "strong" })).toBeInTheDocument();
});

it("never reuses a removed account's id, so Undo brings it back beside the new one", async () => {
  const user = userEvent.setup();
  const first = { id: "codex", provider: "codex", name: personal.name, profile: personal.profile, identity: personal.identity };
  const second = { id: "codex-2", provider: "codex", name: team.name, profile: team.profile, identity: team.identity };
  resetSettings({ aiUsage: { accounts: [first, second] } });
  const work = { profile: "/data/ai-usage/codex/new", identity: "codex:ws-work", name: "Codex · work@example.com · Team" } satisfies AiConnected;
  const calls = setup({ signIn: () => work });
  render(<ToastProvider><AiUsageChoices /></ToastProvider>);
  await user.click(screen.getByRole("button", { name: `Configure ${team.name}` }));
  await user.click(within(screen.getByRole("dialog", { name: team.name })).getByRole("button", { name: "Remove" }));
  await user.click(screen.getByRole("button", { name: "Add account" }));
  await user.click(within(screen.getByRole("dialog", { name: "Add account" })).getByRole("button", { name: "Codex" }));
  await user.click(screen.getByRole("button", { name: "Sign in with browser" }));
  await waitFor(() => expect(last(saves(calls))).toHaveLength(2));
  const added = calls.find(({ cmd }) => cmd === "ai_usage_sign_in")?.payload as { account: string };
  expect(added.account).not.toBe("codex-2");
  await user.click(screen.getByRole("button", { name: "Undo" }));
  await waitFor(() => expect(last(saves(calls))?.map(({ id }) => id)).toEqual(["codex", "codex-2", added.account]));
});

it("keeps single-account integrations on their provider id and gives Codex fresh ids", () => {
  expect(newId("claude", [])).toBe("claude");
  expect(newId("codex", [{ id: "codex-a", provider: "codex" }], (() => { const left = ["a", "b"]; return () => left.shift()!; })())).toBe("codex-b");
});

it("gives an account without an identity a distinct fallback name", () => {
  const accounts: AiAccount[] = [{ id: "codex", provider: "codex" }, { id: "codex-2", provider: "codex", name: "Codex 2" }];
  expect(distinctName("Codex", accounts)).toBe("Codex 3");
  expect(distinctName("Codex · me@example.com", accounts)).toBe("Codex · me@example.com");
});

it("returns focus to the button that started a Codex sign-in once its dialog closes", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [{ id: "codex", provider: "codex", name: personal.name, profile: personal.profile, identity: personal.identity }] } });
  setup({ signIn: () => personal });
  render(<AiUsageChoices />);

  const add = screen.getByRole("button", { name: "Add account" });
  await user.click(add);
  await user.click(within(screen.getByRole("dialog", { name: "Add account" })).getByRole("button", { name: "Codex" }));
  await user.click(within(screen.getByRole("dialog", { name: "Add a Codex account" })).getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(add).toHaveFocus();

  const configure = screen.getByRole("button", { name: `Configure ${personal.name}` });
  await user.click(configure);
  await user.click(within(screen.getByRole("dialog", { name: personal.name })).getByRole("button", { name: "Reconnect" }));
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(configure).toHaveFocus();
});

it("says where to sign in again when an account Nimble cannot reconnect needs it", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [{ id: "claude", provider: "claude" }] } });
  mockCommands({
    runtime_request: () => ({ revision: "r1" }) as never,
    ai_usage: () => usage({ providers: [provider({ id: "claude", provider: "claude", signIn: true })] }),
  });
  render(<AiUsageChoices />);
  expect(await screen.findByText("Needs sign-in")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Configure Claude" }));
  const dialog = screen.getByRole("dialog", { name: "Claude" });
  expect(within(dialog).getByText("Sign in to Claude Code again to keep checking this account.")).toBeInTheDocument();
  expect(within(dialog).queryByRole("button", { name: "Reconnect" })).not.toBeInTheDocument();
});

it("starts keyboard focus on the first thing to change in the account dialogs", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [{ id: "codex", provider: "codex", name: personal.name, profile: personal.profile, identity: personal.identity }] } });
  setup();
  render(<AiUsageChoices />);

  await user.click(screen.getByRole("button", { name: `Configure ${personal.name}` }));
  expect(within(screen.getByRole("dialog", { name: personal.name })).getByRole("textbox", { name: "Name" })).toHaveFocus();
  await user.keyboard("{Escape}");

  await user.click(screen.getByRole("button", { name: "Add account" }));
  expect(within(screen.getByRole("dialog", { name: "Add account" })).getByRole("button", { name: "Claude" })).toHaveFocus();
});

it("only mentions a kept profile folder when the removed account had one", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [{ id: "claude", provider: "claude" }, { id: "codex", provider: "codex", name: personal.name, profile: personal.profile, identity: personal.identity }] } });
  setup();
  render(<ToastProvider><AiUsageChoices /></ToastProvider>);

  await user.click(screen.getByRole("button", { name: "Configure Claude" }));
  await user.click(within(screen.getByRole("dialog", { name: "Claude" })).getByRole("button", { name: "Remove" }));
  expect(await screen.findByText("Stopped tracking Claude. Its sign-in in Claude Code is untouched.")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Configure Claude" })).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Add account" })).toHaveFocus();

  await user.click(screen.getByRole("button", { name: `Configure ${personal.name}` }));
  await user.click(within(screen.getByRole("dialog", { name: personal.name })).getByRole("button", { name: "Remove" }));
  expect(await screen.findByText(`Stopped tracking ${personal.name}. Its sign-in and profile folder are kept.`)).toBeInTheDocument();
});

it("saves only the account when Reconnect replaces another computer's path", async () => {
  const user = userEvent.setup();
  const elsewhere = { id: "codex-2", provider: "codex", name: team.name, profile: "/Users/other/Library/ai-usage/codex/codex-2", identity: team.identity };
  resetSettings({ aiUsage: { accounts: [elsewhere] } });
  const calls = setup({ signInNeeded: ["codex-2"], signIn: (account) => ({ ...team, profile: account }) });
  render(<AiUsageChoices />);
  await user.click(await screen.findByRole("button", { name: `Reconnect ${team.name}` }));
  await user.click(screen.getByRole("button", { name: "Sign in with browser" }));
  await waitFor(() => expect(last(saves(calls))).toEqual([{ ...elsewhere, profile: "codex-2" }]));
  await user.click(await screen.findByRole("button", { name: `Configure ${team.name}` }));
  await user.click(screen.getByText("Connection details"));
  expect(screen.getByText("Signed in through Nimble, apart from your Codex CLI.")).toBeInTheDocument();
  expect(screen.queryByText(/^Profile:/)).toBeNull();
});

it("refuses a folder Nimble made for an account saved with its full path", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [{ id: "codex-2", provider: "codex", name: "Work", profile: team.profile }] } });
  const calls = setup({ folder: team.profile, profile: { profile: "codex-2", identity: null, name: null } });
  render(<AiUsageChoices />);
  await user.click(screen.getByRole("button", { name: "Add account" }));
  await user.click(within(screen.getByRole("dialog", { name: "Add account" })).getByRole("button", { name: "Codex" }));
  await user.click(screen.getByRole("button", { name: "Use an existing profile" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("This subscription is already tracked as Work.");
  expect(saves(calls)).toEqual([]);
});

it("says a chosen profile folder is yours and a browser sign-in is Nimble's", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [
    { id: "codex-2", provider: "codex", name: "Own", profile: "/data/ai-usage/codex/codex-2" },
    { id: "codex-4", provider: "codex", name: "Shared", profile: "codex-4" },
    { id: "codex-3", provider: "codex", name: "Chosen", profile: "/Users/me/.codex-work" },
  ] } });
  setup();
  render(<AiUsageChoices />);
  for (const [name, text] of [["Shared", "Signed in through Nimble, apart from your Codex CLI."], ["Own", "Signed in through Nimble, apart from your Codex CLI."], ["Chosen", "Uses the Codex profile folder you chose."]]) {
    await user.click(screen.getByRole("button", { name: `Configure ${name}` }));
    await user.click(screen.getByText("Connection details"));
    expect(screen.getByText(text)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Done" }));
  }
});

it("says Paused for a paused account whose sign-in has expired", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [{ id: "codex", provider: "codex", name: "Work" }] } });
  setup({ signInNeeded: ["codex"] });
  render(<AiUsageChoices />);
  const row = screen.getByRole("listitem");
  expect(await within(row).findByText("Needs sign-in")).toBeInTheDocument();
  await user.click(within(row).getByRole("button", { name: "Configure Work" }));
  await user.click(screen.getByRole("switch", { name: "Check usage for Work" }));
  await user.click(screen.getByRole("button", { name: "Done" }));
  expect(await within(row).findByText("Paused")).toBeInTheDocument();
  expect(within(row).queryByText("Needs sign-in")).not.toBeInTheDocument();
  expect(within(row).queryByRole("button", { name: "Reconnect Work" })).not.toBeInTheDocument();
});

it("keeps settings changed while a browser sign-in is open", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [{ id: "claude", provider: "claude" }], intervalMinutes: 5 } });
  let connect: (connected: AiConnected) => void = () => {};
  const calls = setup({ signIn: () => new Promise<AiConnected>((resolve) => { connect = resolve; }) });
  render(<AiUsageChoices />);
  await user.click(screen.getByRole("button", { name: "Add account" }));
  await user.click(within(screen.getByRole("dialog", { name: "Add account" })).getByRole("button", { name: "Codex" }));
  await user.click(screen.getByRole("button", { name: "Sign in with browser" }));
  const edited = [{ id: "claude", provider: "claude", nickname: "Home", paused: true }, { id: "copilot", provider: "copilot" }];
  act(() => resetSettings({ aiUsage: { accounts: edited, intervalMinutes: 30, display: "numbers" } }));
  await act(async () => connect(team));
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  const request = last(calls.filter(({ cmd }) => cmd === "runtime_request"));
  expect(request?.payload).toMatchObject({ request: { value: {
    accounts: [...edited, { provider: "codex", identity: team.identity }], intervalMinutes: 30, display: "numbers",
  } } });
});

it("refuses a subscription added to the settings while its browser sign-in was open", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { accounts: [] } });
  let connect: (connected: AiConnected) => void = () => {};
  const calls = setup({ signIn: () => new Promise<AiConnected>((resolve) => { connect = resolve; }) });
  render(<AiUsageChoices />);
  await user.click(screen.getByRole("button", { name: "Add account" }));
  await user.click(within(screen.getByRole("dialog", { name: "Add account" })).getByRole("button", { name: "Codex" }));
  await user.click(screen.getByRole("button", { name: "Sign in with browser" }));
  act(() => resetSettings({ aiUsage: { accounts: [{ id: "codex", provider: "codex", nickname: "Team", identity: team.identity }] } }));
  await act(async () => connect(team));
  expect(screen.getByRole("alert")).toHaveTextContent("This subscription is already tracked as Team.");
  expect(saves(calls)).toEqual([]);
});
