import { mockWindows } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { mockCommands } from "../../test/mockCommands";
import { AiUsageReadings } from "../ai-usage/AiUsageWidget";
import { provider, usage } from "../ai-usage/fixtures";
import { PanelHost } from "./PanelHost";

beforeEach(() => mockWindows("bar-local"));
afterEach(() => vi.unstubAllGlobals());

const panel = { id: "aiUsage", session: 1, width: 400, height: 640, inset: 10, lastStart: 900, overview: null } as const;

function open() {
  render(
    <AiUsageReadings>
      <PanelHost panel={panel} displayId="local" layout="capsules" trigger={null} onSwitch={() => {}} />
    </AiUsageReadings>,
  );
}

it("reports the content's height so the window fits the panel, once per change", async () => {
  const observers: (() => void)[] = [];
  vi.stubGlobal("ResizeObserver", class {
    constructor(callback: () => void) { observers.push(callback); }
    observe() {}
    disconnect() {}
  });
  let height = 412;
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(() => height);
  const calls = mockCommands({
    ai_usage: () => usage({ providers: [provider()] }),
    bar_panel_fit: () => null,
  });
  const sheet = document.createElement("style");
  sheet.textContent = ".bar-panel { border-top: 3px solid; border-bottom: 1px solid; }";
  document.head.append(sheet);
  open();
  await screen.findByRole("region", { name: "Claude" });
  await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_panel_fit", payload: { session: 1, height: 417 } }));
  observers.forEach((notify) => notify());
  expect(calls.filter(({ cmd }) => cmd === "bar_panel_fit")).toHaveLength(1);
  height = 300;
  observers.forEach((notify) => notify());
  await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_panel_fit", payload: { session: 1, height: 305 } }));
  sheet.remove();
  vi.restoreAllMocks();
});

it("stays where it opened when the bar points at the next reading, so the next panel can glide from it", async () => {
  mockCommands({ ai_usage: () => usage({ providers: [provider()] }) });
  const at = (left: number) => {
    const button = document.createElement("button");
    button.getBoundingClientRect = () => new DOMRect(left, 0, 40, 32);
    return button;
  };
  const first = at(600);
  const next = at(800);
  const view = (trigger: HTMLButtonElement) => (
    <div className="workspace-bar">
      <AiUsageReadings>
        <PanelHost panel={panel} displayId="local" layout="full" trigger={trigger} onSwitch={() => {}} />
      </AiUsageReadings>
    </div>
  );
  const { rerender } = render(view(first));
  const dialog = await screen.findByRole("dialog");
  expect(dialog.style.getPropertyValue("--panel-start")).toBe("420px");
  rerender(view(next));
  expect(dialog.style.getPropertyValue("--panel-start")).toBe("420px");
});

it("tells the window where the card sits under its widget", async () => {
  const calls = mockCommands({
    ai_usage: () => usage({ providers: [provider()] }),
    bar_panel_fit: () => null,
    bar_panel_place: () => null,
  });
  render(
    <div className="workspace-bar">
      <AiUsageReadings>
        <PanelHost panel={panel} displayId="local" layout="capsules" trigger={null} onSwitch={() => {}} />
      </AiUsageReadings>
    </div>,
  );
  await screen.findByRole("region", { name: "Claude" });
  await waitFor(() => expect(calls.map(({ cmd }) => cmd)).toContain("bar_panel_place"));
  const place = calls.find(({ cmd }) => cmd === "bar_panel_place");
  expect(place?.payload).toMatchObject({ session: 1 });
  expect((place?.payload as { start: number }).start).toBeGreaterThanOrEqual(panel.inset);
});

it.each([
  ["Alt+Shift+T", "ember", "⌥⇧T"],
  [null, "monolith", null],
  ["Alt+Shift+T", null, null],
] as const)("shows the Choose Workspace layout key %s in the %s Overview header, and nothing without a key or a theme", async (chord, theme, label) => {
  mockCommands({ bar_panel_fit: () => null });
  const overview = {
    layoutChord: chord,
    displays: [{ id: "local", name: "Retina", workspaces: [{ name: "Code", showing: true, windows: 1, chord: null, layout: "tiles" as const }] }],
  };
  render(
    <PanelHost panel={{ ...panel, id: "overview", overview }} displayId="local" layout="capsules" platform="macos" trigger={null} onSwitch={() => {}} theme={theme} />,
  );
  const dialog = await screen.findByRole("dialog", { name: "Workspaces overview" });
  const header = dialog.querySelector(".bar-panel-header")!;
  if (label) expect(header).toHaveTextContent(`Layout ${label}`);
  else expect(header.querySelector(".bar-overview-layout-key")).toBeNull();
});

it.each([
  [false, "Default layout", false],
  [true, "", true],
])("labels Ember's layout picker for the current Workspace and says when it is the default (override %s)", async (override, status, restore) => {
  mockCommands({ bar_panel_fit: () => null });
  const overview = {
    displays: [{ id: "local", name: "Retina", workspaces: [
      { name: "Code", showing: true, windows: 1, chord: null, layout: "tiles" as const, layoutOverride: override },
    ] }],
  };
  render(
    <PanelHost panel={{ ...panel, id: "overview", overview }} displayId="local" layout="capsules" platform="macos" trigger={null}
      onSwitch={() => {}} onLayout={() => {}} theme="ember" />,
  );
  const picker = await screen.findByRole("group", { name: "Layout for Code" });
  expect(within(picker).getByRole("button", { name: "Tiles" })).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByText("Layout for Code")).toBeInTheDocument();
  expect(screen.getByRole("status")).toHaveTextContent(status, { normalizeWhitespace: true });
  if (!status) expect(screen.getByRole("status")).toBeEmptyDOMElement();
  expect(screen.queryByRole("button", { name: "Use default layout" }) !== null).toBe(restore);
});

it("names the next Undo and Redo step and jumps straight to a step chosen from its list", async () => {
  mockCommands({ bar_panel_fit: () => null });
  const user = userEvent.setup();
  const onStep = vi.fn();
  const overview = {
    displays: [{ id: "local", name: "Retina", workspaces: [{
      name: "Code", showing: true, windows: 3, chord: null, layout: "tiles" as const,
      undoSteps: ["Move left", "Swap windows", "Join right"], redoSteps: [],
    }] }],
  };
  render(
    <PanelHost panel={{ ...panel, id: "overview", overview }} displayId="local" layout="capsules" platform="macos" trigger={null}
      onSwitch={() => {}} onLayout={() => {}} onStep={onStep} theme="ember" />,
  );
  const steps = await screen.findByRole("group", { name: "Undo and redo for Code" });
  expect(within(steps).getByRole("button", { name: "Redo" })).toBeDisabled();
  expect(within(steps).getByRole("button", { name: "Redo steps" })).toBeDisabled();

  await user.click(within(steps).getByRole("button", { name: "Undo Move left" }));
  expect(onStep).toHaveBeenLastCalledWith("Code", "undo", 1);

  const more = within(steps).getByRole("button", { name: "Undo steps" });
  await user.click(more);
  expect(more).toHaveAttribute("aria-expanded", "true");
  const list = within(steps).getByRole("menu", { name: "Undo steps" });
  expect(within(list).getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Move left", "Swap windows", "Join right"]);
  expect(within(list).getByRole("menuitem", { name: "Move left" })).toHaveFocus();
  await user.keyboard("{ArrowDown}");
  expect(within(list).getByRole("menuitem", { name: "Swap windows" })).toHaveFocus();
  await user.keyboard("{Enter}");
  expect(onStep).toHaveBeenLastCalledWith("Code", "undo", 2);
  expect(within(steps).queryByRole("menu")).toBeNull();

  await user.click(more);
  await user.keyboard("{Escape}");
  expect(within(steps).queryByRole("menu")).toBeNull();
  expect(more).toHaveFocus();
});

it("leaves the Undo and Redo buttons out where the overview cannot step a Workspace", async () => {
  mockCommands({ bar_panel_fit: () => null });
  const overview = {
    displays: [{ id: "local", name: "Retina", workspaces: [{ name: "Code", showing: true, windows: 1, chord: null, layout: "tiles" as const }] }],
  };
  render(
    <PanelHost panel={{ ...panel, id: "overview", overview }} displayId="local" layout="capsules" platform="macos" trigger={null}
      onSwitch={() => {}} onLayout={() => {}} theme="ember" />,
  );
  await screen.findByRole("group", { name: "Layout for Code" });
  expect(screen.queryByRole("group", { name: "Undo and redo for Code" })).toBeNull();
});
