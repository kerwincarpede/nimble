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
const PRESET_NAMES = STATUS.presets.map(({ name }) => name);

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

const presets = (name: string) => screen.findByRole("radiogroup", { name: `Theme for ${name}` });

describe("the Workspace bar page with the backend's status for the owner's displays", () => {
  beforeEach(() => {
    localStorage.clear();
    resetSettings({ aiUsage: { accounts: [] } });
  });

  it("shows the MacBook's Nimble as its own choice and HISENSE following the default", async () => {
    const user = userEvent.setup();
    serve();
    expect(await screen.findByRole("button", { name: `${MACBOOK.name}, main display` })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: HISENSE.name })).toBeInTheDocument();
    const macbook = await presets(MACBOOK.name);
    expect(within(macbook).getByRole("radio", { name: "Nimble" })).toBeChecked();
    expect(within(macbook).getByRole("radio", { name: /^Use the default/ })).not.toBeChecked();
    await user.click(screen.getByRole("button", { name: "Choose capsules…" }));
    const list = await screen.findByRole("group", { name: `What shows on ${MACBOOK.name}` });
    const switches = within(list).getAllByRole("switch");
    expect(switches.map((control) => control.getAttribute("aria-label"))).toEqual(
      ["Front app", "AI usage", "Workspaces", "CPU", "Memory", "Battery", "Volume", "Clock"].map((name) => `Show ${name} on ${MACBOOK.name}`));
    for (const control of switches) expect(control).toBeChecked();
    await user.keyboard("{Escape}");
    expect(PRESET_NAMES.length).toBeGreaterThan(0);
    for (const name of PRESET_NAMES) {
      const tile = within(macbook).getByRole("radio", { name });
      expect(tile.querySelector("svg.bp-shape rect"), name).not.toBeNull();
      const sample = tile.querySelector("svg.bp-sample");
      expect(sample, name).toHaveAttribute("aria-hidden", "true");
      expect(sample, name).toHaveTextContent("123");
      if (name === "Rail") expect(sample).toHaveAttribute("data-edge", "left");
      else expect(sample).toHaveTextContent("9:41");
      if (name === "Card") expect(sample).toHaveAttribute("data-marker", "ring");
      if (name === "Pill") expect(sample).toHaveAttribute("data-marker", "dot");
    }
    await user.click(screen.getByRole("button", { name: HISENSE.name }));
    const hisense = await presets(HISENSE.name);
    expect(within(hisense).getByRole("radio", { name: "Use the default · Nimble, Top" })).toBeChecked();
    expect(within(hisense).getByRole("radio", { name: "Nimble" })).not.toBeChecked();
    for (const name of PRESET_NAMES) {
      expect(within(hisense).getByRole("radio", { name }).querySelector("svg.bp-shape rect"), name).not.toBeNull();
    }
  });
});
