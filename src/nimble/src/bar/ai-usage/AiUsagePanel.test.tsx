import { mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";
import { HostContext } from "../../app/platform";
import type { Platform } from "../../runtime/types";
import { mockCommands } from "../../test/mockCommands";
import { PanelHost } from "../panels/PanelHost";
import { aiUsageEvent } from "./api";
import { AiUsageReadings } from "./AiUsageWidget";
import { limit, provider, usage } from "./fixtures";

beforeEach(() => mockWindows("bar-local"));

function panel(platform?: Platform) {
  const readings = (
    <AiUsageReadings>
      <PanelHost panel={{ id: "aiUsage", session: 1, width: 380, height: 520, inset: 24, lastStart: 900, overview: null }}
        displayId="local" layout="full" trigger={null} onSwitch={() => {}} />
    </AiUsageReadings>
  );
  render(platform ? <HostContext value={{ platform, wayland: false }}>{readings}</HostContext> : readings);
}

it("lists each provider's limits with balance, reset time and pace line", async () => {
  const calls = mockCommands({
    ai_usage: () => usage({
      providers: [provider({
        detail: "Max",
        limits: [limit({ name: "Weekly", remaining: 64, resetsInMinutes: 130, pace: 50, resetsAt: 1 })],
      })],
    }),
  });
  panel();
  const claude = await screen.findByRole("region", { name: "Claude" });
  const dialog = screen.getByRole("dialog", { name: "AI usage" });
  expect(within(dialog).getByRole("heading", { name: "AI usage" }).parentElement).toHaveTextContent("AI usageChecked 1 min ago");
  expect(within(claude).getByText("Max")).toBeInTheDocument();
  expect(within(claude).getByText("64%")).toBeInTheDocument();
  expect(within(claude).getByText("2 h 10 min")).toBeInTheDocument();
  expect(within(claude).getByRole("img", { name: "Weekly: 64% left" })).toBeInTheDocument();
  expect(within(claude).getByTestId("pace")).toHaveStyle({ insetInlineStart: "50%" });
  expect(screen.queryByRole("region", { name: "Lowest balance" })).not.toBeInTheDocument();
  expect(within(dialog).queryByText("Even use until the reset")).not.toBeInTheDocument();
  const commands = calls.map(({ cmd }) => cmd);
  expect(commands).toContain("ai_usage");
  expect(commands).not.toContain("ai_usage_refresh");
});

it("warns when a limit is behind pace and says when it runs out before the reset", async () => {
  const now = new Date();
  const at = (hours: number, minutes: number) => new Date(now.getFullYear(), now.getMonth(), now.getDate(), hours, minutes).getTime() / 1000;
  const time = (seconds: number) => new Date(seconds * 1000).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
  const runsOutAt = at(23, 20);
  const resetsAt = at(23, 51);
  mockCommands({
    ai_usage: () => usage({
      providers: [provider({
        limits: [
          limit({ name: "5-hour", remaining: 58, tone: "ok", pace: 70, behind: 12, resetsAt, resetsInMinutes: 130 }),
          limit({ name: "Weekly", remaining: 72, pace: 45, resetsInMinutes: 4560 }),
        ],
        warning: { limit: "5-hour", behind: 12, runsOutAt },
      })],
    }),
  });
  panel();
  const meter = await screen.findByRole("img", { name: "5-hour: 58% left, 12% behind pace" });
  expect(meter.closest("li")).toHaveAttribute("data-behind", "true");
  const note = screen.getByRole("note");
  expect(note).toHaveTextContent(`12% behind pace`);
  expect(note).toHaveTextContent(`Runs out at ${time(runsOutAt)}, 31 min before the ${time(resetsAt)} reset.`);
  expect(meter.closest("li")?.nextElementSibling).toBe(note);
  expect(screen.getByText(`Closest · Claude 5 h · 58% left · resets ${time(resetsAt)}`)).toBeInTheDocument();
  expect(screen.getByText("Even pace")).toBeInTheDocument();
});

it("shows no pace warning while every limit keeps pace", async () => {
  mockCommands({ ai_usage: () => usage({ providers: [provider({ limits: [limit({ remaining: 80, pace: 50 })] })] }) });
  panel();
  await screen.findByRole("region", { name: "Claude" });
  expect(screen.queryByRole("note")).not.toBeInTheDocument();
  expect(screen.getByText("Closest · Claude Weekly · 80% left")).toBeInTheDocument();
});

it("asks an account that needs signing in to reconnect on the Workspace bar page", async () => {
  const user = userEvent.setup();
  const calls = mockCommands({
    ai_usage: () => usage({
      providers: [provider({ status: "none", limits: [], signIn: true, ageMinutes: null, message: "Sign in with Claude Code to check limits." })],
    }),
    bar_open_page: () => null,
  });
  panel();
  const claude = await screen.findByRole("region", { name: "Claude" });
  expect(within(claude).getByText("Needs sign-in")).toBeInTheDocument();
  expect(within(claude).getByText("No reading. Sign in with Claude Code to check limits.")).toBeInTheDocument();
  expect(screen.queryByText(/^Closest/)).not.toBeInTheDocument();
  await user.click(within(claude).getByRole("button", { name: "Open Workspace bar page ↗" }));
  expect(calls.map(({ cmd }) => cmd)).toContain("bar_open_page");
});

it("says when a provider that is limiting checks is tried again", async () => {
  const retryAt = Date.UTC(2026, 11, 5, 14, 20) / 1000;
  mockCommands({ ai_usage: () => usage({ providers: [provider({ id: "claude", name: "Claude", status: "stale", message: "Claude is limiting usage checks, so Nimble is waiting.", retryAt })] }) });
  panel();
  const time = new Date(retryAt * 1000).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
  expect(await screen.findByText(`Claude is limiting usage checks, so Nimble is waiting. Next check at ${time}.`)).toBeInTheDocument();
});

it("colours each provider's bars", async () => {
  mockCommands({ ai_usage: () => usage({ providers: [provider({ id: "codex", name: "Codex" })] }) });
  panel();
  const codex = await screen.findByRole("region", { name: "Codex" });
  expect(codex).toHaveAttribute("data-provider", "codex");
});

it("dims a stale provider and shows its age, and says a provider has no reading", async () => {
  mockCommands({
    ai_usage: () => usage({
      summary: { percent: 35, tone: "ok", stale: true, ageMinutes: 33, provider: "Gemini", limit: "Daily", balances: [] },
      providers: [
        provider({ id: "gemini", name: "Gemini", status: "stale", ageMinutes: 33, message: "Gemini is rate limiting usage checks.",
          limits: [limit({ name: "Daily", group: "Pro models", remaining: 35 })] }),
        provider({ id: "codex", name: "Codex", status: "none", ageMinutes: null, limits: [], message: "Signed out" }),
      ],
    }),
  });
  panel();
  const gemini = await screen.findByRole("region", { name: "Gemini" });
  expect(gemini).toHaveAttribute("data-status", "stale");
  expect(within(gemini).getByText("Stale")).toHaveAttribute("title", "Checked 33 min ago");
  expect(within(gemini).getByRole("img", { name: "Pro models · Daily: 35% left" })).toBeInTheDocument();
  expect(within(gemini).getByText("Gemini is rate limiting usage checks.")).toBeInTheDocument();
  expect(within(gemini).queryByText(/Next check at/)).not.toBeInTheDocument();
  expect(screen.getByRole("region", { name: "Codex" })).toHaveTextContent("No reading. Signed out");
});

it("runs Refresh only when asked, and shows why it could not start", async () => {
  const user = userEvent.setup();
  const calls = mockCommands({
    ai_usage: () => usage({ providers: [provider()] }),
    ai_usage_refresh: () => { throw "Could not start the AI usage check."; },
  });
  panel();
  const refresh = await screen.findByRole("button", { name: "Refresh" });
  expect(calls.map(({ cmd }) => cmd)).not.toContain("ai_usage_refresh");
  await user.click(refresh);
  expect(await screen.findByRole("alert")).toHaveTextContent("Could not start the AI usage check.");
  expect(calls.filter(({ cmd }) => cmd === "ai_usage_refresh")).toHaveLength(1);
});

it("offers to open the Workspace bar page instead of Refresh with no providers", async () => {
  const user = userEvent.setup();
  let fail = false;
  const calls = mockCommands({
    ai_usage: () => usage({ providers: [], refresh: { configured: false, running: false } }),
    bar_open_page: () => { if (fail) throw "This window has no Workspace bar."; return null; },
  });
  panel();
  const link = await screen.findByRole("button", { name: "Workspace bar page" });
  expect(screen.queryByRole("button", { name: "Refresh" })).not.toBeInTheDocument();
  expect(screen.getByText(/Add accounts to check/)).toHaveTextContent("Add accounts to check on the Workspace bar page.");
  await user.click(link);
  await waitFor(() => expect(calls.map(({ cmd }) => cmd)).toContain("bar_open_page"));
  fail = true;
  await user.click(screen.getByRole("button", { name: "Workspace bar page" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("This window has no Workspace bar.");
});

it.each([
  ["windows", "Add accounts to check on the Workspace bar page. Nimble uses your sign-ins on Windows, not in WSL."],
  ["linux", "Add accounts to check on the Workspace bar page. Nimble uses your sign-ins on this computer."],
] as const)("says which sign-ins are used on %s", async (platform, text) => {
  mockCommands({ ai_usage: () => usage({ providers: [], refresh: { configured: false, running: false } }) });
  panel(platform);
  expect((await screen.findByText(/Add accounts to check/)).textContent).toBe(text);
});

it("shows that a check is already running and keeps focus on Refresh while it runs", async () => {
  const user = userEvent.setup();
  const calls = mockCommands({
    ai_usage: () => usage({ providers: [provider()] }),
    ai_usage_refresh: () => null,
  });
  panel();
  const refresh = await screen.findByRole("button", { name: "Refresh" });
  refresh.focus();
  await act(() => emit(aiUsageEvent("bar-local"), usage({ providers: [provider()], refresh: { configured: true, running: true } })));
  const checking = screen.getByRole("button", { name: "Checking…" });
  expect(checking).toBe(refresh);
  expect(checking).toHaveAttribute("aria-disabled", "true");
  expect(checking).toHaveFocus();
  await user.keyboard("{Enter}");
  expect(calls.map(({ cmd }) => cmd)).not.toContain("ai_usage_refresh");
});

it("shows a resets chip only when a provider reports resets", async () => {
  mockCommands({
    ai_usage: () => usage({
      providers: [
        provider({ id: "claude", name: "Claude", resets: 2 }),
        provider({ id: "codex", name: "Codex" }),
      ],
    }),
  });
  panel();
  const claude = await screen.findByRole("region", { name: "Claude" });
  expect(within(claude).getByText("2 resets available")).toBeInTheDocument();
  expect(within(screen.getByRole("region", { name: "Codex" })).queryByText(/available$/)).not.toBeInTheDocument();
});

it("lists providers in the studio order with a Session label for five-hour limits", async () => {
  mockCommands({
    ai_usage: () => usage({
      providers: [
        provider({ id: "antigravity", name: "Antigravity", limits: [limit({ name: "5-hour", group: null })] }),
        provider({ id: "copilot", name: "Copilot" }),
        provider({ id: "claude", name: "Claude", limits: [limit({ name: "5-hour" }), limit({ name: "Weekly" })] }),
        provider({ id: "codex", name: "Codex" }),
      ],
    }),
  });
  panel();
  await screen.findByRole("region", { name: "Claude" });
  expect(screen.getAllByRole("region").map((section) => section.getAttribute("aria-label")))
    .toEqual(["Claude", "Codex", "Copilot", "Antigravity"]);
  const claude = screen.getByRole("region", { name: "Claude" });
  expect(within(claude).getByText("Session")).toBeInTheDocument();
  expect(within(claude).getByText("5 h")).toBeInTheDocument();
  expect(within(claude).getByText("Weekly")).toBeInTheDocument();
});

it("says No resets when a provider reports none", async () => {
  mockCommands({ ai_usage: () => usage({ providers: [provider({ resets: 0 })] }) });
  panel();
  expect(await screen.findByText("No resets")).toBeInTheDocument();
});
