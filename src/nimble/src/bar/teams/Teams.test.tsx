import { emit } from "@tauri-apps/api/event";
import { mockWindows } from "@tauri-apps/api/mocks";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { applyCss } from "../../test/css";
import { mockCommands, type CommandHandlers } from "../../test/mockCommands";
import { teamsReadingEvent, type TeamsReading, type TeamsStatus } from "./api";
import { TeamsPanel } from "./TeamsPanel";
import { TeamsReadings, TeamsWidget } from "./TeamsWidget";

const running: TeamsStatus = { running: true, inCall: false, unread: { any: false, count: null } };
const inCall: TeamsStatus = { ...running, inCall: true };
const off: TeamsStatus = { running: false, inCall: null, unread: null };
const unread: TeamsStatus = { ...running, unread: { any: true, count: 3 } };

function reading(status: TeamsStatus | null, revision = 1): TeamsReading {
  return { revision, status };
}

function showWidget(status: TeamsStatus | null, glyph = false, onOpen = () => {}) {
  return render(
    <TeamsReadings value={reading(status)}><TeamsWidget glyph={glyph} expanded={false} onOpen={onOpen} /></TeamsReadings>,
  );
}

function showPanel(status: TeamsStatus | null, commands: CommandHandlers = {}) {
  const calls = mockCommands(commands);
  render(<TeamsReadings value={reading(status)}><TeamsPanel /></TeamsReadings>);
  return calls;
}

const unreadItems = () => screen.queryByText("Unread items", { selector: "dt" })?.nextElementSibling?.textContent;

beforeEach(() => mockWindows("bar-local"));

describe("Teams widget", () => {
  it.each([
    ["Teams closed", off, "Teams: Not running"],
    ["Teams running", running, "Teams: Running"],
    ["a call", inCall, "Teams: In a call"],
    ["unread items", unread, "Teams: Running, 3 unread"],
    ["a badge without a number", { ...running, unread: { any: true, count: null } }, "Teams: Running, unread items"],
    ["unread items during a call", { ...unread, inCall: true }, "Teams: In a call, 3 unread"],
    ["a system that shares neither", { running: true, inCall: null, unread: null }, "Teams: Running"],
  ] as const)("names %s in every theme", (_, status, name) => {
    for (const glyph of [false, true]) {
      const { unmount } = showWidget(status, glyph);
      expect(screen.getByRole("button", { name })).toHaveAttribute("title", name);
      unmount();
    }
  });

  it.each([[false], [true]])("draws each state its own way (Halo: %s)", (glyph) => {
    const drawings = [off, running, inCall, unread, { ...unread, inCall: true }].map((status) => {
      const { container, unmount } = showWidget(status, glyph);
      const drawing = container.querySelector("svg")!.innerHTML;
      unmount();
      return drawing;
    });
    expect(new Set(drawings).size).toBe(5);
  });

  it("marks unread items with a badge and only then", () => {
    for (const glyph of [false, true]) {
      for (const [status, badges] of [[unread, 1], [running, 0], [off, 0]] as const) {
        const { container, unmount } = showWidget(status, glyph);
        expect(container.querySelectorAll(".bar-glyph-badge")).toHaveLength(badges);
        unmount();
      }
    }
  });

  it("keeps its icon readable on a rail, where other readings shrink theirs", () => {
    const removeCss = applyCss("src/bar/teams/teams.css", "src/bar/device/device.css");
    try {
      const { container } = render(
        <div className="bar-rail">
          <TeamsReadings value={reading(running)}><TeamsWidget expanded={false} onOpen={() => {}} /></TeamsReadings>
        </div>,
      );
      expect(getComputedStyle(container.querySelector("svg")!).width).toBe("16px");
    } finally {
      removeCss();
    }
  });

  it("opens the panel", async () => {
    const onOpen = vi.fn();
    showWidget(running, false, onOpen);
    await userEvent.setup().click(screen.getByRole("button", { name: /^Teams/ }));
    expect(onOpen).toHaveBeenCalledWith(screen.getByRole("button", { name: /^Teams/ }));
  });

  it("stays out of the bar until the system answers, then follows Teams closing mid-call", async () => {
    mockCommands({ teams_reading: () => reading(null) });
    render(<TeamsReadings><TeamsWidget expanded={false} onOpen={() => {}} /></TeamsReadings>);
    await act(async () => {});
    expect(screen.queryByRole("button")).toBeNull();
    await act(() => emit(teamsReadingEvent("bar-local"), reading({ ...unread, inCall: true }, 2)));
    expect(screen.getByRole("button", { name: "Teams: In a call, 3 unread" })).toBeInTheDocument();
    await act(() => emit(teamsReadingEvent("bar-local"), reading(off, 3)));
    expect(screen.getByRole("button", { name: "Teams: Not running" })).toBeInTheDocument();
  });
});

it("reads again when its bar returns, having missed a change while hidden", async () => {
  let now = reading(inCall);
  const calls = mockCommands({ teams_reading: () => now });
  render(<TeamsReadings><TeamsWidget expanded={false} onOpen={() => {}} /></TeamsReadings>);
  await screen.findByRole("button", { name: "Teams: In a call" });
  now = reading(off, 2);
  await act(() => emit("bar://teams-reading/bar-local/again"));
  expect(await screen.findByRole("button", { name: "Teams: Not running" })).toBeInTheDocument();
  expect(calls).toHaveLength(2);
});

describe("Teams panel", () => {
  it.each([
    ["Not running", off, undefined],
    ["Running", running, "None"],
    ["In a call", inCall, "None"],
    ["Running", unread, "3"],
    ["Running", { ...running, unread: { any: true, count: null } }, "Yes"],
    ["Running", { ...running, unread: null }, undefined],
  ] as const)("says %s and gives the unread items it can read", (name, status, items) => {
    showPanel(status);
    expect(screen.getByText(name)).toBeInTheDocument();
    expect(unreadItems()).toBe(items);
    expect(screen.getByRole("button", { name: "Open Teams" })).toBeInTheDocument();
  });

  it("says so when the status cannot be read", () => {
    showPanel(null);
    expect(screen.getByText("Teams status unavailable")).toBeInTheDocument();
  });

  it("opens Teams and reports a failure", async () => {
    const user = userEvent.setup();
    let fails = true;
    const calls = showPanel(off, {
      open_teams: () => {
        if (fails) throw "Could not open Microsoft Teams.";
        return null;
      },
    });
    await user.click(screen.getByRole("button", { name: "Open Teams" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not open Microsoft Teams.");
    fails = false;
    await user.click(screen.getByRole("button", { name: "Open Teams" }));
    expect(screen.queryByRole("alert")).toBeNull();
    expect(calls.filter(({ cmd }) => cmd === "open_teams")).toHaveLength(2);
  });
});
