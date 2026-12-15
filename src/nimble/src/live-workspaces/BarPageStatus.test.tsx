import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { HostContext, type Host } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import { usage } from "../bar/ai-usage/fixtures";
import type { BarSettingsStatus } from "../bar/api";
import { resetSettings } from "../runtime/settingStore";
import owner from "../test/fixtures/bar-status-owner.json";
import { mockCommands } from "../test/mockCommands";
import type { WorkspaceSnapshot } from "./api";
import WorkspacesPage from "./WorkspacesPage";

const STATUS = owner as unknown as BarSettingsStatus;
const MAC: Host = { platform: "macos", wayland: false };
const [MACBOOK, HISENSE] = STATUS.displays;
const THEME_NAMES = STATUS.presets.map(({ name }) => name);

function serve() {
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
  return render(<HostContext.Provider value={MAC}><ToastProvider><WorkspacesPage start={{ kind: "bar" }} /></ToastProvider></HostContext.Provider>);
}

const themes = (name: string) => screen.findByRole("radiogroup", { name: `Theme for ${name}` });
const places = (shows: HTMLElement) => within(shows).getAllByRole("heading").map((heading) => heading.textContent);

describe("the Workspace bar page with the backend's status for the owner's displays", () => {
  beforeEach(() => {
    localStorage.clear();
    resetSettings({ aiUsage: { accounts: [] } });
  });

  it("shows both displays on Monolith, the default for each, with their capsules round the notch and beside a centre", async () => {
    const user = userEvent.setup();
    serve();
    expect(await screen.findByRole("button", { name: `${MACBOOK.name}, main display` })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: HISENSE.name })).toBeInTheDocument();
    const macbook = await themes(MACBOOK.name);
    expect(THEME_NAMES).toEqual(["Monolith", "Ember", "Halo"]);
    expect(within(macbook).getByRole("radio", { name: "Monolith" })).toBeChecked();
    expect(within(macbook).getByRole("radio", { name: "Ember" })).not.toBeChecked();
    const place = screen.getByRole("region", { name: "Theme and place" });
    expect(place).toHaveTextContent("Monolith · the default for built-in displays with a notch");
    expect(within(place).queryByRole("switch", { name: "Draw a notch" })).toBeNull();
    expect(screen.getByRole("slider", { name: "Monolith focus opacity" })).toHaveValue("90");
    const list = screen.getByRole("group", { name: `What shows on ${MACBOOK.name}` });
    expect(places(list)).toEqual(["Left", "Right"]);
    const switches = within(list).getAllByRole("switch");
    expect(switches.map((control) => control.getAttribute("aria-label"))).toEqual(
      ["Front app", "AI usage", "Workspaces", "CPU", "Memory", "Battery", "Volume", "Clock"].map((name) => `Show ${name} on ${MACBOOK.name}`));
    for (const control of switches) expect(control).toBeChecked();
    expect(screen.queryByRole("button", { name: "Use Monolith’s capsules" })).toBeNull();
    for (const name of THEME_NAMES) {
      const tile = within(macbook).getByRole("radio", { name });
      expect(tile.querySelector("svg.bp-shape rect"), name).not.toBeNull();
      const sample = tile.querySelector("svg.bp-sample");
      expect(sample, name).toHaveAttribute("aria-hidden", "true");
      expect(sample, name).toHaveAttribute("data-skin", name.toLowerCase());
      expect(sample, name).toHaveAttribute("data-edge", "top");
      expect(sample, name).toHaveTextContent(name === "Halo" ? "2" : "123");
      expect(sample, name).toHaveTextContent("9:41");
    }
    await user.click(screen.getByRole("button", { name: HISENSE.name }));
    const hisense = await themes(HISENSE.name);
    expect(within(hisense).getByRole("radio", { name: "Monolith" })).toBeChecked();
    expect(within(hisense).getByRole("radio", { name: "Monolith" })).toHaveAccessibleDescription("Obsidian and smoked glass Default");
    expect(screen.getByRole("region", { name: "Theme and place" })).toHaveTextContent("Monolith · the default for external displays");
    expect(screen.getByRole("switch", { name: "Draw a notch" })).not.toBeChecked();
    expect(places(screen.getByRole("group", { name: `What shows on ${HISENSE.name}` }))).toEqual(["Left", "Centre", "Right"]);
    for (const name of THEME_NAMES) {
      expect(within(hisense).getByRole("radio", { name }).querySelector("svg.bp-shape rect"), name).not.toBeNull();
    }
  });
});
