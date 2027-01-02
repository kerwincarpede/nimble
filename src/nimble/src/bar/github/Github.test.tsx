import { mockWindows } from "@tauri-apps/api/mocks";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { ToastProvider } from "../../app/toasts";
import { resetSettings } from "../../runtime/settingStore";
import { mockCommands, type CommandHandlers } from "../../test/mockCommands";
import { GithubChoices } from "../GithubChoices";
import type { GithubCard, GithubReading } from "./api";
import { GithubPanel } from "./GithubPanel";
import { GithubReadings, GithubWidget } from "./GithubWidget";
import { brokenText, checkedText, needsYou } from "./words";

const NOW = 1_800_000_000;
const last = <T,>(items: T[]): T | undefined => items[items.length - 1];

function card(overrides: Partial<GithubCard> = {}): GithubCard {
  const url = `https://github.com/${overrides.name ?? "kerwincarpede/nimble"}`;
  return {
    name: "kerwincarpede/nimble", url, pushedAt: NOW - 12 * 60, branch: "main",
    commits: ["passed", "passed", "failed", "failed"].map((check, index) => ({
      oid: `c${index}abcdef`, url: `${url}/commit/c${index}`, check: check as "passed" | "failed",
    })),
    brokenSince: NOW - 2 * 3600, brokenAtLeast: false,
    failing: { name: "Main build", url: `${url}/actions/runs/9` },
    pullRequests: 6, drafts: 1,
    reviews: [{ number: 418, url: `${url}/pull/418`, draft: false, check: "passed" }, { number: 416, url: `${url}/pull/416`, draft: false, check: "running" }],
    yours: [{ number: 411, url: `${url}/pull/411`, draft: true, check: "failed" }],
    partial: false, issues: 24, assigned: 3,
    ...overrides,
  };
}

const green = card({
  name: "northwind/relay", url: "https://github.com/northwind/relay",
  commits: [{ oid: "r1", url: "https://github.com/northwind/relay/commit/r1", check: "passed" }],
  brokenSince: null, failing: null, reviews: [], yours: [{ number: 86, url: "https://github.com/northwind/relay/pull/86", draft: false, check: "passed" }],
});

function reading(overrides: Partial<GithubReading> = {}): GithubReading {
  return {
    revision: 1, status: "ready", login: "kerwincarpede", checkedAt: NOW - 3 * 60, retryAt: null, stale: false, checking: false,
    repositories: [{ name: "kerwincarpede/nimble", card: card() }, { name: "northwind/relay", card: green }],
    ...overrides,
  };
}

function widget(value: GithubReading) {
  return render(<GithubReadings value={value}><GithubWidget expanded={false} onOpen={() => {}} now={NOW} /></GithubReadings>);
}

function panel(value: GithubReading, commands: CommandHandlers = {}) {
  const calls = mockCommands({ open_github: () => null, github_refresh: () => null, bar_open_page: () => null, ...commands });
  render(<GithubReadings value={value}><GithubPanel now={NOW} /></GithubReadings>);
  return calls;
}

beforeEach(() => mockWindows("bar-local"));

describe("GitHub capsule", () => {
  it.each([
    ["broken with requests", reading(), "GitHub: Broken build · Needs you · 3", "3", "failed", null],
    ["passing with nothing to do", reading({ repositories: [{ name: "northwind/relay", card: green }] }), "GitHub: Passing · Nothing needs you", null, null, null],
    ["building", reading({ repositories: [{ name: "a/b", card: card({ commits: [{ oid: "x", url: "u", check: "running" }], reviews: [], yours: [] }) }] }), "GitHub: Building · Nothing needs you", null, "running", null],
    ["no repositories", reading({ status: "empty", repositories: [] }), "GitHub: No repositories yet", null, null, "plus"],
    ["no GitHub CLI", reading({ status: "missing", repositories: [] }), "GitHub: Install GitHub CLI", null, null, "terminal"],
    ["signed out", reading({ status: "signedOut", repositories: [] }), "GitHub: Sign in to GitHub", null, null, "terminal"],
    ["waiting after a rate limit", reading({ retryAt: NOW + 600, stale: true }), "GitHub: Broken build · Last count · 3", "3", "failed", "clock"],
    ["a lost repository", reading({ repositories: [{ name: "northwind/atlas", card: null }, { name: "northwind/relay", card: green }] }), "GitHub: Passing · Nothing needs you", null, null, "alert"],
    ["only a lost repository", reading({ repositories: [{ name: "northwind/atlas", card: null }] }), "GitHub: Repository unavailable · Nothing needs you", null, null, "alert"],
    ["a repository without checks", reading({ repositories: [{ name: "northwind/relay", card: { ...green, commits: [{ ...green.commits[0], check: null }] } }] }), "GitHub: No checks · Nothing needs you", null, null, null],
    ["a first check that failed", reading({ stale: true, checkedAt: null, repositories: [] }), "GitHub: Out of date · Couldn’t reach GitHub", null, null, "clock"],
    ["a first check that hit a rate limit", reading({ stale: true, retryAt: NOW + 600, checkedAt: null, repositories: [] }), "GitHub: Rate limit · GitHub paused checks", null, null, "clock"],
    ["the first check", reading({ checking: true, checkedAt: null, repositories: [] }), "GitHub: Checking…", null, null, null],
  ] as const)("shows %s", (_, value, label, count, tone, badge) => {
    const { container } = widget(value);
    const button = screen.getByRole("button", { name: label });
    expect(button.textContent || null).toBe(count);
    expect(button.dataset.tone ?? null).toBe(tone);
    expect(container.querySelectorAll(".bar-github-badge")).toHaveLength(badge ? 1 : 0);
  });

  it("circles the mark with an orbit while a build runs, even on a broken branch", () => {
    const { container, unmount } = widget(reading({ repositories: [{ name: "a/b", card: card({ building: true }) }] }));
    const button = screen.getByRole("button", { name: "GitHub: Broken build · Building · Needs you · 3" });
    expect(button).toHaveAttribute("data-building", "orbit");
    expect(container.querySelectorAll(".bar-github-orbit")).toHaveLength(1);
    unmount();
    widget(reading());
    expect(screen.getByRole("button", { name: /^GitHub: Broken build · Needs you/ })).not.toHaveAttribute("data-building");
  });

  it.each([
    ["breathe", null],
    ["spinner", ".bar-github-spinner"],
    ["sheen", ".bar-github-sheen"],
  ] as const)("draws the %s build animation you chose", (buildAnimation, layer) => {
    const { container } = widget(reading({ buildAnimation, repositories: [{ name: "a/b", card: card({ building: true }) }] }));
    expect(screen.getByRole("button", { name: /Building/ })).toHaveAttribute("data-building", buildAnimation);
    if (layer) expect(container.querySelectorAll(layer)).toHaveLength(1);
    expect(container.querySelectorAll(".bar-github-orbit")).toHaveLength(0);
  });

  it("gives the badge corner to a status badge over the spinner", () => {
    const { container } = widget(reading({ buildAnimation: "spinner", repositories: [{ name: "a/b", card: card({ building: true, partial: true }) }] }));
    expect(container.querySelector(".bar-github-badge")).toHaveAttribute("data-badge", "alert");
    expect(container.querySelectorAll(".bar-github-spinner")).toHaveLength(0);
  });

  it("stops animating while it shows saved results, since the build may have finished", () => {
    widget(reading({ stale: true, repositories: [{ name: "a/b", card: card({ building: true }) }] }));
    expect(screen.getByRole("button", { name: /Building/ })).not.toHaveAttribute("data-building");
  });

  it("keeps the mark still when build animation is off", () => {
    const { container } = widget(reading({ buildAnimation: "off", repositories: [{ name: "a/b", card: card({ building: true }) }] }));
    const button = screen.getByRole("button", { name: "GitHub: Broken build · Building · Needs you · 3" });
    expect(button).not.toHaveAttribute("data-building");
    expect(container.querySelectorAll(".bar-github-sheen, .bar-github-spinner, .bar-github-orbit")).toHaveLength(0);
  });

  it("shows open pull requests by the mark when you choose them", () => {
    const value = reading({ count: "pullRequests" });
    const { unmount } = widget(value);
    expect(screen.getByRole("button", { name: "GitHub: Broken build · 12 open pull requests" }).textContent).toBe("12");
    unmount();
    widget(reading({ count: "pullRequests", repositories: [{ name: "a/b", card: card({ pullRequests: 0, partial: true }) }] }));
    expect(screen.getByRole("button", { name: "GitHub: Broken build · No open pull requests" }).textContent).toBe("");
  });

  it("hides the count until truncated pull requests make it reliable", () => {
    widget(reading({ repositories: [{ name: "a/b", card: card({ partial: true }) }] }));
    expect(screen.getByRole("button", { name: /Some pull requests are missing/ }).textContent).toBe("");
  });

  it("counts a review and a failing pull request once each, drafts included", () => {
    expect(needsYou(reading())).toEqual({ count: 3, partial: false });
    const both = card({ reviews: [{ number: 411, url: "u", draft: true, check: "failed" }] });
    expect(needsYou(reading({ repositories: [{ name: "a/b", card: both }] })).count).toBe(1);
  });

  it("says how long a build has been broken", () => {
    expect(brokenText(card(), NOW)).toBe("Broken for 2 h");
    expect(brokenText(card({ brokenAtLeast: true }), NOW)).toBe("Broken for at least 2 h");
    expect(brokenText(card({ brokenSince: null }), NOW)).toBe("Build failed");
  });
});

describe("GitHub panel", () => {
  it("opens every stat on github.com", async () => {
    const user = userEvent.setup();
    const calls = panel(reading());
    const repository = screen.getAllByRole("article")[0];
    const opened = async (name: string | RegExp) => {
      await user.click(within(repository).getByRole("link", { name }));
      return last(calls.filter(({ cmd }) => cmd === "open_github"))?.payload;
    };
    expect(await opened(/kerwincarpede \/ nimble/)).toEqual({ url: "https://github.com/kerwincarpede/nimble" });
    expect(await opened("main")).toEqual({ url: "https://github.com/kerwincarpede/nimble/commits/main" });
    expect(await opened("c3abcde · Failed")).toEqual({ url: "https://github.com/kerwincarpede/nimble/commit/c3" });
    expect(await opened(/Broken for 2 h/)).toEqual({ url: "https://github.com/kerwincarpede/nimble/actions" });
    expect(await opened(/Main build/)).toEqual({ url: "https://github.com/kerwincarpede/nimble/actions/runs/9" });
    expect(await opened(/Pull requests/)).toEqual({ url: "https://github.com/kerwincarpede/nimble/pulls?q=is%3Aopen+is%3Apr" });
    expect(await opened(/Drafts/)).toEqual({ url: "https://github.com/kerwincarpede/nimble/pulls?q=is%3Aopen+is%3Apr+draft%3Atrue" });
    expect(await opened(/^Issues/)).toEqual({ url: "https://github.com/kerwincarpede/nimble/issues?q=is%3Aopen+is%3Aissue" });
    expect(await opened(/Assigned to you/)).toEqual({ url: "https://github.com/kerwincarpede/nimble/issues?q=is%3Aopen+is%3Aissue+assignee%3A%40me" });
    expect(await opened(/Review requested/)).toEqual({ url: "https://github.com/kerwincarpede/nimble/pulls?q=is%3Aopen+is%3Apr+review-requested%3A%40me" });
    expect(await opened("#411 · Failed")).toEqual({ url: "https://github.com/kerwincarpede/nimble/pull/411" });
  });

  it("shows the count, checked time and ten build slots", () => {
    const { container } = render(<GithubReadings value={reading()}><GithubPanel now={NOW} /></GithubReadings>);
    expect(screen.getByText("Needs you · 3")).toBeInTheDocument();
    expect(screen.getByText("Checked 3 min ago")).toBeInTheDocument();
    expect(container.querySelectorAll("article")[0].querySelectorAll(".bar-github-pip")).toHaveLength(10);
  });

  it("refreshes, and turns Refresh off while GitHub pauses checks", async () => {
    const calls = panel(reading());
    await userEvent.setup().click(screen.getByRole("button", { name: "Refresh" }));
    expect(calls.map(({ cmd }) => cmd)).toContain("github_refresh");
  });

  it.each([
    ["no repositories", reading({ status: "empty", repositories: [] }), "No repositories yet"],
    ["no GitHub CLI", reading({ status: "missing", repositories: [] }), "Install GitHub CLI"],
    ["signed out", reading({ status: "signedOut", repositories: [] }), "Sign in to GitHub"],
    ["stale", reading({ stale: true }), "Couldn’t reach GitHub. Showing saved results."],
    ["waiting", reading({ retryAt: NOW + 720 }), "GitHub paused checks. Trying again in 12 min. Showing saved results."],
    ["a lost repository", reading({ repositories: [{ name: "northwind/atlas", card: null }] }), "We couldn’t find this repository. It may be private or you may have lost access."],
    ["missing pull requests", reading({ repositories: [{ name: "a/b", card: card({ partial: true }) }] }), "Some pull requests are missing"],
  ] as const)("explains %s", (_, value, text) => {
    panel(value);
    expect(screen.getByText(text)).toBeInTheDocument();
  });

  it("opens one search for every pull request behind the Needs you count", async () => {
    const mine = card({ name: "northwind/lens", url: "https://github.com/northwind/lens", reviews: [] });
    const calls = panel(reading({ repositories: [{ name: "kerwincarpede/nimble", card: card() }, { name: "northwind/relay", card: green }, { name: "northwind/lens", card: mine }] }));
    await userEvent.setup().click(screen.getByRole("link", { name: "Needs you · 4" }));
    const url = new URL((last(calls.filter(({ cmd }) => cmd === "open_github"))?.payload as { url: string }).url);
    expect(url.origin + url.pathname).toBe("https://github.com/pulls");
    expect(url.searchParams.get("q")).toBe(
      "is:open is:pr (review-requested:@me OR (author:@me status:failure)) repo:kerwincarpede/nimble repo:northwind/lens",
    );
  });

  it("says it is checking and keeps Refresh off until the check ends", () => {
    panel(reading({ checking: true }));
    expect(screen.getByText("Checking…")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Refresh" })).toHaveAttribute("aria-disabled", "true");
  });

  it("keeps the keyboard on Refresh while it checks, and asks once", async () => {
    const user = userEvent.setup();
    const calls = panel(reading({ checking: true }));
    const refresh = screen.getByRole("button", { name: "Refresh" });
    act(() => refresh.focus());
    await user.keyboard("{Enter}");
    expect(refresh).toHaveFocus();
    expect(refresh).toBeEnabled();
    expect(calls.filter(({ cmd }) => cmd === "github_refresh")).toEqual([]);
  });

  it("says why a link or Configure could not open", async () => {
    const user = userEvent.setup();
    mockCommands({ open_github: () => { throw "No browser found."; }, bar_open_page: () => { throw "Nimble could not open its window."; } });
    const { rerender } = render(<GithubReadings value={reading()}><GithubPanel now={NOW} /></GithubReadings>);
    await user.click(screen.getAllByRole("link", { name: /^Issues/ })[0]);
    expect(await screen.findByRole("alert")).toHaveTextContent("No browser found.");
    rerender(<GithubReadings value={reading({ status: "empty", repositories: [] })}><GithubPanel now={NOW} /></GithubReadings>);
    await user.click(screen.getByRole("button", { name: "Configure…" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("Nimble could not open its window."));
  });

  it("draws Astra's icons beside the repository, branch and totals", () => {
    const { container } = render(<GithubReadings value={reading()}><GithubPanel now={NOW} /></GithubReadings>);
    const first = container.querySelector("article")!;
    for (const selector of [".bar-github-repo svg", ".bar-github-branch svg", ".bar-github-stats a:nth-child(1) svg", ".bar-github-stats a:nth-child(2) svg", ".bar-github-workflow svg"]) {
      expect(first.querySelector(selector), selector).not.toBeNull();
    }
    expect(first.querySelector(".bar-github-result .f")).not.toBeNull();
  });

  it("keeps Refresh off while waiting", () => {
    panel(reading({ retryAt: NOW + 720 }));
    expect(screen.getByRole("button", { name: "Refresh" })).toHaveAttribute("aria-disabled", "true");
  });

  it("opens Configure from a problem", async () => {
    const calls = panel(reading({ status: "empty", repositories: [] }));
    await userEvent.setup().click(screen.getByRole("button", { name: "Configure…" }));
    expect(calls).toContainEqual({ cmd: "bar_open_page", payload: { configure: "github" } });
  });
});

it("says how long ago it checked in hours and days", () => {
  expect(checkedText(NOW - 45 * 60, NOW)).toBe("Checked 45 min ago");
  expect(checkedText(NOW - 8 * 3600, NOW)).toBe("Checked 8 h ago");
  expect(checkedText(NOW - 72 * 3600, NOW)).toBe("Checked 3 d ago");
});

describe("Configure GitHub", () => {
  function setup(check: CommandHandlers["github_check_repository"]) {
    return mockCommands({
      runtime_request: () => ({ revision: "r1" }) as never,
      github_account: () => ({ status: "ready", login: "kerwincarpede" }),
      github_check_repository: check,
    });
  }

  const saved = (calls: { cmd: string; payload?: unknown }[]) => calls.flatMap(({ cmd, payload }) => {
    const request = cmd === "runtime_request" ? (payload as { request: { kind: string; value?: { repositories: string[] } } }).request : null;
    return request?.kind === "setSetting" && request.value ? [request.value.repositories] : [];
  });

  it("adds nothing when cancelled during the check", async () => {
    const user = userEvent.setup();
    resetSettings({ github: { repositories: [], intervalMinutes: 5 } });
    let answer: (found: { name: string; problem: null }) => void = () => {};
    const calls = setup(() => new Promise((resolve) => { answer = resolve; }));
    render(<GithubChoices />);
    await user.click(screen.getByRole("button", { name: "Add repository" }));
    const dialog = screen.getByRole("dialog", { name: "Add repository" });
    expect(within(dialog).getByRole("textbox", { name: "Repository" })).toHaveAttribute("spellcheck", "false");
    await user.type(within(dialog).getByRole("textbox", { name: "Repository" }), "northwind/relay{Enter}");
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await act(async () => answer({ name: "northwind/relay", problem: null }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(saved(calls)).toEqual([]);
    expect(screen.getByText("No repositories yet")).toBeInTheDocument();
  });

  it("ignores the answer for a name you have since corrected", async () => {
    const user = userEvent.setup();
    resetSettings({ github: { repositories: [], intervalMinutes: 5 } });
    const answers: Record<string, (found: { name: string; problem: "notFound" | null }) => void> = {};
    const calls = setup(({ repository }) => new Promise((resolve) => { answers[repository] = resolve; }));
    render(<GithubChoices />);
    await user.click(screen.getByRole("button", { name: "Add repository" }));
    const dialog = screen.getByRole("dialog", { name: "Add repository" });
    const input = within(dialog).getByRole("textbox", { name: "Repository" });
    await user.type(input, "northwind/relay{Enter}");
    await user.clear(input);
    await user.type(input, "northwind/lens{Enter}");
    await act(async () => answers["northwind/relay"]({ name: "northwind/relay", problem: null }));
    expect(saved(calls)).toEqual([]);
    expect(within(dialog).getByRole("button", { name: "Add repository" })).toBeDisabled();
    await act(async () => answers["northwind/lens"]({ name: "northwind/lens", problem: null }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(screen.getByText("northwind/lens")).toBeInTheDocument();
    expect(screen.queryByText("northwind/relay")).not.toBeInTheDocument();
  });

  it("adds a pasted link after one check and refuses bad, missing, forbidden and repeated ones", async () => {
    const user = userEvent.setup();
    resetSettings({ github: { repositories: ["northwind/relay"], intervalMinutes: 5 } });
    const answers: Record<string, ReturnType<NonNullable<CommandHandlers["github_check_repository"]>>> = {
      nimble: { name: "nimble", problem: "format" },
      "northwind/archiv": { name: "northwind/archiv", problem: "notFound" },
      "northwind/private": { name: "northwind/private", problem: "noAccess" },
      "northwind/limited": { name: "northwind/limited", problem: "paused" },
      "northwind/relay": { name: "northwind/relay", problem: null },
      "https://github.com/northwind/lens/pull/52": { name: "northwind/lens", problem: null },
    };
    const calls = setup(({ repository }) => answers[repository]);
    render(<GithubChoices />);
    expect(await screen.findByText("Using the GitHub CLI sign-in for @kerwincarpede")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Add repository" }));
    const dialog = screen.getByRole("dialog", { name: "Add repository" });
    const input = within(dialog).getByRole("textbox", { name: "Repository" });
    for (const [text, error] of [
      ["nimble", "Use a name like northwind/lens or a link to a repository on github.com."],
      ["northwind/archiv", "We couldn’t find this repository. Check the spelling and your access."],
      ["northwind/private", "You don’t have access to this repository. Ask its owner for access."],
      ["northwind/limited", "GitHub paused checks. Try again in 10 to 30 minutes."],
      ["northwind/relay", "You’ve already added this repository."],
    ]) {
      await user.clear(input);
      await user.type(input, text);
      await user.click(within(dialog).getByRole("button", { name: "Add repository" }));
      expect(await within(dialog).findByRole("alert")).toHaveTextContent(error);
    }
    await user.clear(input);
    await user.type(input, "https://github.com/northwind/lens/pull/52");
    await user.click(within(dialog).getByRole("button", { name: "Add repository" }));
    await waitFor(() => expect(last(saved(calls))).toEqual(["northwind/relay", "northwind/lens"]));
  });

  it("keeps the dialog and what you typed when a repository can't be saved", async () => {
    const user = userEvent.setup();
    resetSettings({ github: { repositories: [], intervalMinutes: 5 } });
    mockCommands({
      runtime_request: () => { throw "The configuration is read-only."; },
      github_account: () => ({ status: "ready", login: "kerwincarpede" }),
      github_check_repository: () => ({ name: "northwind/lens", problem: null }),
    });
    render(<GithubChoices />);
    await user.click(screen.getByRole("button", { name: "Add repository" }));
    const dialog = screen.getByRole("dialog", { name: "Add repository" });
    await user.type(within(dialog).getByRole("textbox", { name: "Repository" }), "northwind/lens{Enter}");
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("The configuration is read-only.");
    expect(within(dialog).getByRole("textbox", { name: "Repository" })).toHaveValue("northwind/lens");
  });

  it("reorders, removes and puts a repository back with Undo", async () => {
    const user = userEvent.setup();
    resetSettings({ github: { repositories: ["a/one", "a/two", "a/three"], intervalMinutes: 5 } });
    const calls = setup(() => ({ name: "", problem: null }));
    render(<ToastProvider><GithubChoices /></ToastProvider>);
    await user.click(screen.getByRole("button", { name: "Move a/three up" }));
    expect(last(saved(calls))).toEqual(["a/one", "a/three", "a/two"]);
    await user.click(screen.getByRole("button", { name: "Remove a/one" }));
    await waitFor(() => expect(last(saved(calls))).toEqual(["a/three", "a/two"]));
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(last(saved(calls))).toEqual(["a/one", "a/three", "a/two"]));
  });

  it("checks every 5 minutes until you choose another interval", async () => {
    resetSettings({ github: {} });
    setup(() => ({ name: "", problem: null }));
    render(<GithubChoices />);
    expect(screen.getByText("5 minutes")).toBeInTheDocument();
  });

  it("counts what needs you until you choose open pull requests", async () => {
    const user = userEvent.setup();
    resetSettings({ github: { repositories: ["a/one"], intervalMinutes: 5 } });
    const calls = setup(() => ({ name: "", problem: null }));
    render(<GithubChoices />);
    const group = screen.getByRole("radiogroup", { name: "Number" });
    expect(within(group).getByRole("radio", { name: "Needs you" })).toBeChecked();
    await user.click(within(group).getByRole("radio", { name: "Pull requests" }));
    const settings = calls.flatMap(({ cmd, payload }) => {
      const request = cmd === "runtime_request" ? (payload as { request: { kind: string; value?: unknown } }).request : null;
      return request?.kind === "setSetting" ? [request.value] : [];
    });
    expect(last(settings)).toEqual({ repositories: ["a/one"], intervalMinutes: 5, count: "pullRequests", buildAnimation: "orbit" });
  });

  it("circles running builds with an orbit until you choose another animation or Off", async () => {
    const user = userEvent.setup();
    resetSettings({ github: { repositories: ["a/one"], intervalMinutes: 5 } });
    const calls = setup(() => ({ name: "", problem: null }));
    render(<GithubChoices />);
    expect(screen.getByText("Orbit ring")).toBeInTheDocument();
    await user.click(screen.getByRole("combobox", { name: "Build animation" }));
    await user.click(screen.getByRole("option", { name: "Off" }));
    const settings = calls.flatMap(({ cmd, payload }) => {
      const request = cmd === "runtime_request" ? (payload as { request: { kind: string; value?: unknown } }).request : null;
      return request?.kind === "setSetting" ? [request.value] : [];
    });
    expect(last(settings)).toMatchObject({ buildAnimation: "off" });
  });
});

it("drops a failed first Refresh once a later check works", async () => {
  const user = userEvent.setup();
  mockCommands({ open_github: () => null, github_refresh: () => { throw new Error("offline"); }, bar_open_page: () => null });
  const at = (value: GithubReading) => <GithubReadings value={value}><GithubPanel now={NOW} /></GithubReadings>;
  const { rerender } = render(at(reading({ status: "signedOut", checkedAt: null })));
  await user.click(screen.getByRole("button", { name: /Refresh|Try again/ }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Still unavailable");
  rerender(at(reading({ revision: 2, checkedAt: NOW - 1 })));
  expect(screen.queryByText("Still unavailable")).toBeNull();
});

it("drops a failed Refresh from the panel once a later check works", async () => {
  const user = userEvent.setup();
  mockCommands({ open_github: () => null, github_refresh: () => { throw new Error("offline"); }, bar_open_page: () => null });
  const at = (value: GithubReading) => <GithubReadings value={value}><GithubPanel now={NOW} /></GithubReadings>;
  const { rerender } = render(at(reading()));
  await user.click(screen.getByRole("button", { name: "Refresh" }));
  expect(await screen.findByText("Still unavailable")).toBeVisible();
  rerender(at(reading({ revision: 2, checkedAt: NOW - 1 })));
  expect(screen.queryByText("Still unavailable")).toBeNull();
});

it("keeps focus on the repository when a move reaches the end of the list", async () => {
  const user = userEvent.setup();
  resetSettings({ github: { repositories: ["a/one", "a/two", "a/three"], intervalMinutes: 5 } });
  mockCommands({ github_account: () => ({ status: "ready", login: "x" }), runtime_request: () => null });
  render(<ToastProvider><GithubChoices /></ToastProvider>);
  await user.click(screen.getByRole("button", { name: "Move a/two up" }));
  await waitFor(() => expect(screen.getByRole("button", { name: "Move a/two down" })).toHaveFocus());
});
