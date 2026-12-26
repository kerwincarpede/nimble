import { emit } from "@tauri-apps/api/event";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { setting } from "../runtime/settingStore";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext, type Host } from "../app/platform";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { SWAY } from "../test/compositors";
import { mockCommands } from "../test/mockCommands";
import type { LeaderRequest } from "./api";
import MenuSettingsSection from "./MenuSettingsSection";
import { DEFAULT_MENU_SETTINGS, type MenuSettings } from "./menuSettings";

function section({ platform = "macos", wayland = false, waylandSession, compositor, saved = DEFAULT_MENU_SETTINGS, refuse = false, readOnly = false }: Partial<Host> & { saved?: MenuSettings; refuse?: boolean; readOnly?: boolean } = {}) {
  const calls = mockCommands({
    runtime_request: ({ request }) => {
      if (request.kind === "setSetting") {
        if (readOnly) throw "settings.toml is read-only.";
        return null;
      }
      throw new Error(`Unexpected ${request.kind}`);
    },
    leader_request: ({ request }) => {
      if (request.kind === "menuSettings") return saved;
      if (request.kind === "setMenuSettings") {
        if (refuse) throw "Could not save the menu settings.";
        return { ...request.settings, roundness: Math.min(request.settings.roundness, 28) };
      }
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
  render(
    <HostContext.Provider value={{ platform, wayland, waylandSession, compositor }}>
      <MenuSettingsSection />
    </HostContext.Provider>,
  );
  const saves = () =>
    calls
      .map(({ payload }) => (payload as { request?: LeaderRequest } | undefined)?.request)
      .filter((request): request is Extract<LeaderRequest, { kind: "setMenuSettings" }> => request?.kind === "setMenuSettings")
      .map((request) => request.settings);
  return { saves };
}

describe("Settings › Leader menu", () => {
  beforeEach(() => localStorage.removeItem("nimble.leaderCuts.autosave"));

  it("controls Save changes automatically for Leader Cuts and remembers it", async () => {
    const user = userEvent.setup();
    section();
    const toggle = screen.getByRole("switch", { name: "Save changes automatically" });
    expect(toggle).toHaveAttribute("aria-checked", "true");
    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-checked", "false");
    expect(setting("autosave")).toBe(false);
    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-checked", "true");
    expect(setting("autosave")).toBe(true);
  });

  it("says why Save changes automatically went back", async () => {
    const user = userEvent.setup();
    section({ readOnly: true });
    const toggle = screen.getByRole("switch", { name: "Save changes automatically" });
    const before = toggle.getAttribute("aria-checked");
    await user.click(toggle);
    expect(await screen.findByRole("alert")).toHaveTextContent("settings.toml is read-only.");
    expect(toggle).toHaveAttribute("aria-checked", before);
  });

  it("moves through the spots with the arrow keys, with one tab stop", async () => {
    const user = userEvent.setup();
    const { saves } = section();
    const place = await screen.findByRole("radiogroup", { name: "Where the menu opens" });
    const centre = within(place).getByRole("radio", { name: "Centre" });
    expect(within(place).getAllByRole("radio").filter((radio) => radio.tabIndex === 0)).toEqual([centre]);
    centre.focus();
    await user.keyboard("{ArrowDown}");
    expect(within(place).getByRole("radio", { name: "Right" })).toHaveAttribute("aria-checked", "true");
    await waitFor(() => expect(saves()[saves().length - 1]).toMatchObject({ place: "right" }));
  });

  it("opens in the centre of the pointer's screen until changed", async () => {
    section();
    const place = await screen.findByRole("radiogroup", { name: "Where the menu opens" });
    expect(within(place).getAllByRole("radio")).toHaveLength(10);
    expect(screen.queryByRole("radiogroup", { name: "Style" })).not.toBeInTheDocument();
    expect(within(place).getByRole("radio", { name: "Centre" })).toHaveAttribute("aria-checked", "true");
    expect(within(screen.getByRole("radiogroup", { name: "Screen" })).getByRole("radio", { name: "Pointer's screen" })).toHaveAttribute("aria-checked", "true");
    expect(within(screen.getByRole("radiogroup", { name: "Motion" })).getByRole("radio", { name: "Lively" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("slider", { name: "See-through" })).toHaveValue("30");
    expect(screen.getByRole("slider", { name: "Roundness" })).toHaveValue("16");
    expect(screen.getAllByText("Theme")).toHaveLength(2);
  });

  it("hands See-through and Roundness back to the theme", async () => {
    const user = userEvent.setup();
    const { saves } = section({ saved: { ...DEFAULT_MENU_SETTINGS, seeThrough: 55, roundness: 4 } });
    await user.click(await screen.findByRole("button", { name: "See-through: use the theme's" }));
    await user.click(screen.getByRole("button", { name: "Roundness: use the theme's" }));
    await waitFor(() => expect(saves()[saves().length - 1]).toEqual(DEFAULT_MENU_SETTINGS));
    expect(screen.queryByRole("button", { name: /use the theme's/ })).not.toBeInTheDocument();
  });

  it("follows an edit to the file and keeps it when another setting changes", async () => {
    const user = userEvent.setup();
    let stored: MenuSettings = DEFAULT_MENU_SETTINGS;
    mockCommands({
      leader_request: ({ request }) => {
        if (request.kind === "menuSettings") return stored;
        if (request.kind === "setMenuSettings") return (stored = request.settings);
        throw new Error(`Unexpected ${request.kind}`);
      },
    });
    render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><MenuSettingsSection /></HostContext.Provider>);
    await screen.findByRole("slider", { name: "Roundness" });
    stored = { ...stored, roundness: 8, place: "top" };
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-2" }));
    await waitFor(() => expect(screen.getByRole("slider", { name: "Roundness" })).toHaveValue("8"));
    await user.click(screen.getByRole("radio", { name: "Calm" }));
    await waitFor(() => expect(stored).toEqual({ ...DEFAULT_MENU_SETTINGS, roundness: 8, place: "top", motion: "calm" }));
  });

  it("saves each change on this computer", async () => {
    const user = userEvent.setup();
    const { saves } = section();
    await user.click(await screen.findByRole("radio", { name: "Top right" }));
    await waitFor(() => expect(saves()).toHaveLength(1));
    expect(saves()[0]).toEqual({ ...DEFAULT_MENU_SETTINGS, place: "topRight" });
    expect(screen.getByRole("radio", { name: "Top right" })).toHaveAttribute("aria-checked", "true");

    await user.click(screen.getByRole("radio", { name: "At the pointer" }));
    expect(screen.getByText("Centred on the pointer, kept on its screen.")).toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: "Main screen" }));
    fireEvent.change(screen.getByRole("slider", { name: "See-through" }), { target: { value: "55" } });
    fireEvent.change(screen.getByRole("slider", { name: "Roundness" }), { target: { value: "4" } });
    await user.click(screen.getByRole("radio", { name: "Off" }));
    await waitFor(() => expect(saves()[saves().length - 1]).toEqual({ place: "pointer", screen: "main", seeThrough: 55, roundness: 4, motion: "off", toggleApps: true }));
    expect(screen.getByText("55%")).toBeInTheDocument();
    expect(screen.getByText("The menu appears at once.")).toBeInTheDocument();
  });

  it.each(["macos", "windows", "linux"] as const)("saves whether to hide apps already in front on %s", async (platform) => {
    const user = userEvent.setup();
    const { saves } = section({ platform });
    const toggle = await screen.findByRole("switch", { name: "Hide apps already in front" });
    expect(toggle).toHaveAttribute("aria-checked", "true");
    await user.click(toggle);
    await waitFor(() => expect(saves()).toEqual([{ ...DEFAULT_MENU_SETTINGS, toggleApps: false }]));
    expect(toggle).toHaveAttribute("aria-checked", "false");
  });

  it("keeps the app hiding setting out of the Wayland menu", async () => {
    section({ platform: "linux", wayland: true });
    await screen.findByRole("radiogroup", { name: "Motion" });
    expect(screen.queryByRole("switch", { name: "Hide apps already in front" })).not.toBeInTheDocument();
  });

  it("offers where the menu opens on GNOME, and leaves it to the desktop on Sway", async () => {
    section({ platform: "linux", waylandSession: true });
    expect(await screen.findByRole("radiogroup", { name: "Where the menu opens" })).toBeInTheDocument();
    cleanup();
    section(SWAY);
    expect(await screen.findByText(/Your desktop decides where the menu opens/)).toBeInTheDocument();
    expect(screen.queryByRole("radiogroup", { name: "Where the menu opens" })).not.toBeInTheDocument();
  });

  it("hides place and screen on Wayland, with a note", async () => {
    section({ wayland: true });
    expect(await screen.findByText(/Your desktop decides where the menu opens/)).toBeInTheDocument();
    expect(screen.queryByRole("radiogroup", { name: "Where the menu opens" })).not.toBeInTheDocument();
    expect(screen.queryByRole("radiogroup", { name: "Screen" })).not.toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Roundness" })).toBeInTheDocument();
  });

  it("says that the menu appears at once when the system asks for less motion", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({ matches: query.includes("reduce"), media: query }));
    try {
      section();
      expect(await screen.findByText("Your system asks for less motion, so the menu appears at once.")).toBeInTheDocument();
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("shows why a change could not be saved", async () => {
    const user = userEvent.setup();
    section({ refuse: true });
    await user.click(await screen.findByRole("radio", { name: "Calm" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not save the menu settings.");
  });

  it("sends one save at a time, then only the newest change", async () => {
    const replies: (() => void)[] = [];
    const sent: MenuSettings[] = [];
    mockCommands({
      leader_request: ({ request }) => {
        if (request.kind === "menuSettings") return DEFAULT_MENU_SETTINGS;
        if (request.kind === "setMenuSettings") {
          const settings = request.settings;
          sent.push(settings);
          return new Promise<MenuSettings>((resolve) => replies.push(() => resolve(settings)));
        }
        throw new Error(`Unexpected ${request.kind}`);
      },
    });
    render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><MenuSettingsSection /></HostContext.Provider>);
    const slider = await screen.findByRole("slider", { name: "See-through" });
    fireEvent.change(slider, { target: { value: "55" } });
    fireEvent.change(slider, { target: { value: "60" } });
    fireEvent.change(slider, { target: { value: "65" } });
    await waitFor(() => expect(sent).toHaveLength(1));
    await act(async () => {});
    expect(sent.map((settings) => settings.seeThrough)).toEqual([55]);
    expect(slider).toHaveValue("65");
    await act(async () => replies[0]());
    await waitFor(() => expect(sent).toHaveLength(2));
    expect(sent[1].seeThrough).toBe(65);
    expect(slider).toHaveValue("65");
    await act(async () => replies[1]());
    expect(sent).toHaveLength(2);
    expect(screen.getByText("65%")).toBeInTheDocument();
  });

  it("shows the saved value again when a save fails", async () => {
    section({ saved: { ...DEFAULT_MENU_SETTINGS, roundness: 12 }, refuse: true });
    const slider = await screen.findByRole("slider", { name: "Roundness" });
    fireEvent.change(slider, { target: { value: "20" } });
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not save the menu settings.");
    expect(slider).toHaveValue("12");
    expect(screen.getByText("12 px")).toBeInTheDocument();
  });
});
