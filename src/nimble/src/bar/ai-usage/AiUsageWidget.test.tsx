import { emit } from "@tauri-apps/api/event";
import { mockWindows } from "@tauri-apps/api/mocks";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { applyCss } from "../../test/css";
import { mockCommands } from "../../test/mockCommands";
import { aiUsageEvent } from "./api";
import { AiUsageReadings, AiUsageWidget } from "./AiUsageWidget";
import { limit, noSummary, provider, usage } from "./fixtures";

beforeEach(() => mockWindows("bar-local"));

function ring(onClick = () => {}) {
  render(
    <AiUsageReadings>
      <AiUsageWidget expanded={false} onClick={onClick} />
    </AiUsageReadings>,
  );
}

it("shows the lowest balance as a ring and a percentage", async () => {
  const user = userEvent.setup();
  const calls = mockCommands({ ai_usage: () => usage() });
  const onClick = vi.fn();
  ring(onClick);
  const button = await screen.findByRole("button", { name: "AI usage: 64% left (Claude Weekly)" });
  expect(button).toHaveTextContent("64%");
  expect(button).toHaveAttribute("data-state", "live");
  expect(button).toHaveAttribute("data-tone", "ok");
  expect(button.querySelector(".bar-ai-arc")).not.toBeNull();
  await user.click(button);
  expect(onClick).toHaveBeenCalledTimes(1);
  expect(calls.map(({ cmd }) => cmd)).not.toContain("ai_usage_refresh");
});

it("turns amber below 30% or behind pace and red below 10%, as Rust says", async () => {
  mockCommands({ ai_usage: () => usage() });
  ring();
  const button = await screen.findByRole("button", { name: /^AI usage: 64%/ });
  await act(() => emit(aiUsageEvent("bar-local"), usage({ revision: 2, summary: { ...usage().summary, percent: 64, tone: "warn" } })));
  expect(button).toHaveAttribute("data-tone", "warn");
  await act(() => emit(aiUsageEvent("bar-local"), usage({ revision: 3, summary: { ...usage().summary, percent: 8, tone: "bad" } })));
  expect(button).toHaveAttribute("data-tone", "bad");
  expect(button).toHaveTextContent("8%");
});

it("dims a stale ring and gives its age only to screen readers", async () => {
  mockCommands({ ai_usage: () => usage({ summary: { ...usage().summary, stale: true, ageMinutes: 33 } }) });
  ring();
  const button = await screen.findByRole("button", { name: "AI usage: 64% left (Claude Weekly), 33 min old" });
  expect(button).toHaveAttribute("data-state", "stale");
  expect(button).not.toHaveTextContent("33 min");
});

it("says there is no reading", async () => {
  mockCommands({ ai_usage: () => usage({ summary: noSummary }) });
  ring();
  const button = await screen.findByRole("button", { name: "AI usage: no reading" });
  expect(button).toHaveTextContent("AI —");
  expect(button).toHaveAttribute("data-state", "none");
});

it("ignores an older push", async () => {
  mockCommands({ ai_usage: () => usage({ revision: 5 }) });
  ring();
  await screen.findByRole("button", { name: /64%/ });
  await act(() => emit(aiUsageEvent("bar-local"), usage({ revision: 4, summary: { ...usage().summary, percent: 12 } })));
  expect(screen.getByRole("button", { name: /64%/ })).toBeInTheDocument();
});

const balances = [
  { id: "claude", name: "Claude", percent: 64, tone: "ok", stale: false, ageMinutes: null, limit: "Weekly" },
  { id: "codex", name: "Codex", percent: null, tone: "ok", stale: false, ageMinutes: null, limit: null },
  { id: "gemini", name: "Gemini", percent: 35, tone: "warn", stale: true, ageMinutes: 33, limit: "Daily" },
  { id: "zed-ai", name: "zed", percent: 8, tone: "bad", stale: false, ageMinutes: null, limit: "Monthly" },
] as const;

it("shows each provider's mark and lowest balance in provider-id order By provider", async () => {
  const user = userEvent.setup();
  const onClick = vi.fn();
  mockCommands({ ai_usage: () => usage({ display: "byProvider", summary: { ...usage().summary, balances: [...balances] } }) });
  ring(onClick);
  const button = await screen.findByRole("button", {
    name: "AI usage: Claude: 64% left (Weekly); Codex: no reading; Gemini: 35% left (Daily), 33 min old; zed: 8% left (Monthly)",
  });
  expect(button).not.toHaveAttribute("title");
  const items = Array.from(button.querySelectorAll<HTMLElement>(".bar-ai-provider-balance"));
  expect(items.map((item) => item.dataset.provider)).toEqual(["claude", "codex", "gemini", "zed-ai"]);
  expect(items.map((item) => item.querySelector(".bar-ai-value")?.textContent)).toEqual(["64%", "—", "35%", "8%"]);
  expect(items.map((item) => item.dataset.state)).toEqual(["live", "none", "stale", "live"]);
  expect(items[2]).not.toHaveTextContent("33 min");
  expect(items[0].querySelector("svg.bar-ai-mark")).not.toBeNull();
  expect(items[3].querySelector(".bar-ai-monogram")).toHaveTextContent("Z");
  expect(button.querySelector(".bar-ai-ring")).toBeNull();
  await user.click(button);
  expect(onClick).toHaveBeenCalledTimes(1);
});

it("keeps the lowest balance ring By provider until a provider is listed, and by default", async () => {
  mockCommands({ ai_usage: () => usage({ display: "byProvider" }) });
  ring();
  expect(await screen.findByRole("button", { name: "AI usage: 64% left (Claude Weekly)" })).toBeInTheDocument();
  await act(() => emit(aiUsageEvent("bar-local"), usage({ revision: 2, summary: { ...usage().summary, balances: [...balances] } })));
  expect(screen.getByRole("button", { name: "AI usage: 64% left (Claude Weekly)" }).querySelector(".bar-ai-ring")).not.toBeNull();
});

it("lets By provider grow to fit its providers on a rail", async () => {
  const removeCss = applyCss("src/bar/bar.css", "src/bar/ai-usage/ai-usage.css");
  try {
    mockCommands({ ai_usage: () => usage({ display: "byProvider", summary: { ...usage().summary, balances: [...balances] } }) });
    render(
      <main className="workspace-bar bar-rail bar-rail-left">
        <AiUsageReadings>
          <AiUsageWidget expanded={false} onClick={() => {}} />
        </AiUsageReadings>
      </main>,
    );
    const button = await screen.findByRole("button", { name: /^AI usage: Claude/ });
    const shape = getComputedStyle(button);
    expect(shape.height).toBe("auto");
    expect(shape.flexDirection).toBe("column");
    expect(button.querySelectorAll(".bar-ai-provider-balance")).toHaveLength(4);
    expect(button.querySelector(".bar-ai-more")).toBeNull();
    expect(getComputedStyle(button.querySelector(".bar-ai-provider-balance") as Element).flexDirection).toBe("column");
  } finally {
    removeCss();
  }
});

it("shows a +N cue By provider when the bar has room for fewer accounts, and keeps all of them in the label", async () => {
  mockCommands({ ai_usage: () => usage({ display: "byProvider", summary: { ...usage().summary, balances: [...balances] } }) });
  render(
    <AiUsageReadings>
      <AiUsageWidget expanded={false} most={2} onClick={() => {}} />
    </AiUsageReadings>,
  );
  const button = await screen.findByRole("button", { name: /^AI usage: Claude: 64% left.*zed: 8% left/ });
  expect(button.querySelectorAll(".bar-ai-provider-balance")).toHaveLength(2);
  expect(button.querySelector(".bar-ai-more")).toHaveTextContent("+2");
  expect(button.title).toContain("zed: 8% left");
});

it("names two Codex accounts apart in both display modes", async () => {
  const balance = (id: string, name: string, percent: number) => ({ id, provider: "codex", name, percent, tone: "ok" as const, stale: false, ageMinutes: null, limit: "5-hour" });
  const balances = [balance("codex", "Codex · me@example.com · Plus", 70), balance("codex-2", "Work", 20)];
  const summary = { ...noSummary, percent: 20, provider: "Work", limit: "5-hour", balances };
  mockCommands({ ai_usage: () => usage({ display: "byProvider", summary }) });
  ring();
  const button = await screen.findByRole("button", {
    name: "AI usage: Codex · me@example.com · Plus: 70% left (5-hour); Work: 20% left (5-hour)",
  });
  const marks = [...button.querySelectorAll("[data-provider]")];
  expect(marks.map((mark) => [mark.getAttribute("data-provider"), mark.getAttribute("data-account")])).toEqual([["codex", "codex"], ["codex", "codex-2"]]);
  expect(button.querySelectorAll("svg.bar-ai-mark")).toHaveLength(2);
  await act(() => emit(aiUsageEvent("bar-local"), usage({ revision: 2, display: "lowest", summary })));
  expect(await screen.findByRole("button", { name: "AI usage: 20% left (Work 5-hour)" })).toBeInTheDocument();
});

it("flags a balance behind pace with an arrow and hints when the lowest one resets, By provider", async () => {
  mockCommands({
    ai_usage: () => usage({
      display: "byProvider",
      summary: { ...usage().summary, balances: [
        { id: "claude", provider: "claude", name: "Claude", percent: 58, tone: "ok", stale: false, ageMinutes: 1, limit: "5-hour" },
        { id: "codex", provider: "codex", name: "Codex", percent: 81, tone: "ok", stale: false, ageMinutes: 1, limit: "Weekly" },
      ] },
      providers: [
        provider({ limits: [limit({ name: "5-hour", remaining: 58, behind: 12, pace: 70, resetsInMinutes: 130 })], warning: { limit: "5-hour", behind: 12, runsOutAt: null } }),
        provider({ id: "codex", name: "Codex", limits: [limit({ remaining: 81, resetsInMinutes: 7320 })] }),
      ],
    }),
  });
  ring();
  const button = await screen.findByRole("button", { name: "AI usage: Claude: 58% left (5-hour), 12% behind pace; Codex: 81% left (Weekly)" });
  const [claude, codex] = Array.from(button.querySelectorAll<HTMLElement>(".bar-ai-provider-balance"));
  expect(claude).toHaveAttribute("data-behind", "true");
  expect(claude).toHaveAttribute("data-tone", "ok");
  expect(claude.querySelector(".bar-ai-behind")).toHaveTextContent("↘");
  expect(claude.querySelector(".bar-ai-hint")).toHaveTextContent("5 h · 2h 10m");
  expect(codex.querySelector(".bar-ai-behind")).toBeNull();
  expect(codex.querySelector(".bar-ai-hint")).toBeNull();
});

it("names the lowest balance's account and hints its reset in Lowest balance mode", async () => {
  mockCommands({
    ai_usage: () => usage({
      summary: { ...usage().summary, percent: 7, tone: "bad", limit: "Weekly" },
      providers: [provider({ limits: [limit({ remaining: 7, resetsInMinutes: 42 })] })],
    }),
  });
  ring();
  const button = await screen.findByRole("button", { name: "AI usage: 7% left (Claude Weekly)" });
  expect(button).toHaveAttribute("data-tone", "bad");
  expect(button.querySelector(".bar-ai-name")).toHaveTextContent("Claude");
  expect(button.querySelector(".bar-ai-hint")).toHaveTextContent("Weekly · 42m");
  expect(button).not.toHaveAttribute("data-behind");
});

const twoAccounts = (display: "lowest" | "byProvider") => usage({
  display,
  summary: { ...noSummary, percent: 50, provider: "Codex", limit: "5-hour", balances: [
    { id: "claude", provider: "claude", name: "Claude", percent: 80, tone: "ok", stale: false, ageMinutes: null, limit: "5-hour" },
    { id: "codex", provider: "codex", name: "Codex · Work", percent: 50, tone: "ok", stale: false, ageMinutes: null, limit: "5-hour" },
  ] },
  providers: [
    provider({
      limits: [limit({ name: "5-hour", remaining: 80, behind: 5, pace: 85, resetsInMinutes: 100 }), limit({ name: "Weekly", remaining: 20, behind: 20, pace: 40, resetsInMinutes: 4560 })],
      warning: { limit: "Weekly", behind: 20, runsOutAt: 1 },
    }),
    provider({ id: "codex", name: "Codex · Work", limits: [limit({ name: "5-hour", remaining: 50, resetsInMinutes: 42 })] }),
  ],
});

it("describes the limit the backend shows, session first, across accounts with several limits", async () => {
  mockCommands({ ai_usage: () => twoAccounts("lowest") });
  ring();
  const button = await screen.findByRole("button", { name: "AI usage: 50% left (Codex 5-hour)" });
  expect(button.querySelector(".bar-ai-name")).toHaveTextContent(/^Codex$/);
  expect(button.querySelector(".bar-ai-hint")).toHaveTextContent("5 h · 42m");
  expect(button).not.toHaveAttribute("data-behind");
  expect(button.querySelector(".bar-ai-pip")).toBeNull();
});

it("flags only the shown limit's own pace By provider, with no run-out from another limit", async () => {
  mockCommands({ ai_usage: () => twoAccounts("byProvider") });
  ring();
  const button = await screen.findByRole("button", { name: "AI usage: Claude: 80% left (5-hour), 5% behind pace; Codex · Work: 50% left (5-hour)" });
  const [claude, codex] = Array.from(button.querySelectorAll<HTMLElement>(".bar-ai-provider-balance"));
  expect(claude.querySelector(".bar-ai-behind")).not.toBeNull();
  expect(claude.querySelector(".bar-ai-hint")).toBeNull();
  expect(codex.querySelector(".bar-ai-hint")).toHaveTextContent("5 h · 42m");
  expect(claude.querySelector(".bar-ai-health > i")).toHaveStyle({ inlineSize: "80%" });
});

it("keeps the ring's tone by threshold and marks behind pace with a pip", async () => {
  mockCommands({
    ai_usage: () => usage({
      summary: { ...usage().summary, percent: 58, tone: "ok", limit: "5-hour" },
      providers: [provider({ limits: [limit({ name: "5-hour", remaining: 58, behind: 12, pace: 70, resetsInMinutes: 130 })], warning: { limit: "5-hour", behind: 12, runsOutAt: null } })],
    }),
  });
  ring();
  const button = await screen.findByRole("button", { name: "AI usage: 58% left (Claude 5-hour), 12% behind pace" });
  expect(button).toHaveAttribute("data-tone", "ok");
  expect(button.querySelector(".bar-ai-pip")).not.toBeNull();
});

it("tells a 429 wait and a lost sign-in apart from stale", async () => {
  mockCommands({
    ai_usage: () => usage({
      display: "byProvider",
      summary: { ...usage().summary, balances: [
        { id: "claude", provider: "claude", name: "Claude", percent: 40, tone: "ok", stale: true, ageMinutes: 12, limit: "Weekly" },
        { id: "codex", provider: "codex", name: "Codex", percent: null, tone: "ok", stale: true, ageMinutes: null, limit: null },
      ] },
      providers: [
        provider({ status: "stale", retryAt: 1, message: "Claude is limiting usage checks, so Nimble is waiting.", limits: [limit({ remaining: 40 })] }),
        provider({ id: "codex", name: "Codex", status: "none", signIn: true, limits: [] }),
      ],
    }),
  });
  ring();
  const button = await screen.findByRole("button", { name: /waiting to check again.*needs sign-in/ });
  const [claude, codex] = Array.from(button.querySelectorAll<HTMLElement>(".bar-ai-provider-balance"));
  expect(claude).toHaveAttribute("data-state", "waiting");
  expect(codex).toHaveAttribute("data-state", "signin");
});

it("hides the hint, name and health bars on a narrow preset bar", () => {
  const removeCss = applyCss("src/bar/ai-usage/ai-usage.css");
  try {
    const { container } = render(<main className="workspace-bar bar-preset" data-narrow><small className="bar-ai-hint">5 h</small><span className="bar-ai-name">Claude</span></main>);
    expect(getComputedStyle(container.querySelector(".bar-ai-hint")!).display).toBe("none");
    expect(getComputedStyle(container.querySelector(".bar-ai-name")!).display).toBe("none");
  } finally {
    removeCss();
  }
});

it("keeps the ring's reading during a 429 wait and dots only its empty track", async () => {
  const removeCss = applyCss("src/bar/ai-usage/ai-usage.css");
  try {
    mockCommands({
      ai_usage: () => usage({
        summary: { ...usage().summary, percent: 40, stale: true, balances: [{ id: "claude", provider: "claude", name: "Claude", percent: 40, tone: "ok", stale: true, ageMinutes: 12, limit: "Weekly" }] },
        providers: [provider({ status: "stale", retryAt: 1, message: "Claude is limiting usage checks, so Nimble is waiting.", limits: [limit({ remaining: 40 })] })],
      }),
    });
    ring();
    const button = await screen.findByRole("button", { name: /waiting to check again/ });
    expect(button).toHaveAttribute("data-state", "waiting");
    expect(button.querySelector(".bar-ai-value")).toHaveTextContent("40%");
    const arc = button.querySelector(".bar-ai-arc")!;
    expect(arc.getAttribute("stroke-dasharray")).toMatch(/^15\.\d+ /);
    expect(getComputedStyle(arc).strokeDasharray).not.toBe("1 2");
    expect(getComputedStyle(button.querySelector(".bar-ai-track")!).strokeDasharray).toBe("1 2");
  } finally {
    removeCss();
  }
});
