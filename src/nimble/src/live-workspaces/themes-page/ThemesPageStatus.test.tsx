import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { HostContext } from "../../app/platform";
import { ToastProvider } from "../../app/toasts";
import { usage } from "../../bar/ai-usage/fixtures";
import type { BarSettingsStatus } from "../../bar/api";
import { resetSettings } from "../../runtime/settingStore";
import owner from "../../test/fixtures/bar-status-owner.json";
import { mockCommands } from "../../test/mockCommands";
import type { WorkspaceSnapshot } from "../api";
import type { Page } from "../page";
import WorkspacesPage from "../WorkspacesPage";

const STATUS = owner as unknown as BarSettingsStatus;
const [MACBOOK, HISENSE] = STATUS.displays;

function serve(start: Page = { kind: "themes" }) {
  const snapshot: WorkspaceSnapshot = {
    folder: "/n", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], overlay: "",
    workspaces: [], tiling: { layout: "tiles" }, leaderKeys: [],
    status: {
      ownership: "manager", enabled: true, permission: true,
      displays: [
        { id: MACBOOK.id, name: MACBOOK.name, primary: true, builtIn: true, workArea: { x: 0, y: 0, width: 1512, height: 982 } },
        { id: HISENSE.id, name: HISENSE.name, primary: false, builtIn: false, workArea: { x: 1512, y: 0, width: 3840, height: 2160 } },
      ],
    },
  };
  mockCommands({
    live_workspace_request: ({ request }) => request.kind === "status" ? snapshot.status : snapshot,
    bar_settings: () => STATUS,
    runtime_request: () => ({ revision: "r1" }) as never,
    ai_usage: () => usage(),
  });
  return render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><ToastProvider><WorkspacesPage start={start} /></ToastProvider></HostContext.Provider>);
}

describe("the Themes page with the backend's status for a MacBook and an external display", () => {
  beforeEach(() => {
    localStorage.clear();
    resetSettings({ aiUsage: { accounts: [] }, highlight: { enabled: true } });
  });

  it("shows the backend's themes, window focus and what each display has", async () => {
    const user = userEvent.setup();
    serve();
    const themes = within(await screen.findByRole("radiogroup", { name: "Theme" })).getAllByRole("radio");
    expect(themes.map((card) => card.getAttribute("aria-label"))).toEqual(STATUS.presets.map(({ name }) => name));
    expect(themes.filter((card) => card.getAttribute("aria-checked") === "true")).toHaveLength(1);
    for (const card of themes) {
      // Halo's island numbers only the current Workspace; the others are dots.
      // Folio's bar names every Workspace, and Tide's shows pictures.
      const numbers = { Halo: "2", Folio: "1Draft2Notes3Web", Tide: /^9:41$/ }[card.getAttribute("aria-label")!] ?? "123";
      expect(card.querySelector("svg"), card.getAttribute("aria-label")!).toHaveTextContent(numbers);
    }

    expect(screen.getByRole("group", { name: "Window focus" })).toHaveTextContent("Frame");
    expect(within(screen.getByRole("region", { name: "Your displays" })).getAllByTestId("map-focus")).toHaveLength(2);

    expect(screen.getByRole("group", { name: "Notch" })).toHaveTextContent(`Found a notch on ${MACBOOK.name}.`);

    await user.click(within(screen.getByRole("radiogroup", { name: "Display" })).getByRole("radio", { name: HISENSE.name }));
    expect(screen.getByRole("group", { name: "Notch" })).toHaveTextContent(`No notch found on ${HISENSE.name}.`);
  });

  it("shows each display's widgets on the Widgets page", async () => {
    const user = userEvent.setup();
    serve({ kind: "widgets" });
    const count = (display: typeof MACBOOK) => `${display.whatShows.filter((row) => row.enabled && STATUS.capsules.includes(row.id)).length} shown`;
    const board = await screen.findByRole("region", { name: `Widgets on ${MACBOOK.name}` });
    expect(board).toHaveTextContent(count(MACBOOK));
    expect(board).toHaveTextContent("Left, Centre, Right");

    await user.click(within(screen.getByRole("region", { name: "Your displays" })).getByRole("button", { name: HISENSE.name }));
    const other = await screen.findByRole("region", { name: `Widgets on ${HISENSE.name}` });
    expect(other).toHaveTextContent(count(HISENSE));
    expect(other).toHaveTextContent("Left, Centre, Right");
  });
});
