import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { setting } from "../runtime/settingStore";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext, type Host } from "../app/platform";
import { SWAY } from "../test/compositors";
import { mockCommands } from "../test/mockCommands";
import type { LeaderRequest } from "./api";
import MenuSettingsSection from "./MenuSettingsSection";
import { DEFAULT_MENU_SETTINGS, type MenuSettings } from "./menuSettings";

function section({ platform = "macos", wayland = false, waylandSession, compositor, saved = DEFAULT_MENU_SETTINGS, refuse = false }: Partial<Host> & { saved?: MenuSettings; refuse?: boolean } = {}) {
  const calls = mockCommands({
    runtime_request: ({ request }) => {
      if (request.kind === "setSetting") return null;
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

  it("moves through the styles and spots with the arrow keys, one tab stop each", async () => {
    const user = userEvent.setup();
    const { saves } = section();
    const styles = await screen.findByRole("radiogroup", { name: "Style" });
    const place = screen.getByRole("radiogroup", { name: "Where the menu opens" });
    expect(within(styles).getAllByRole("radio").filter((radio) => radio.tabIndex === 0)).toEqual([within(styles).getByRole("radio", { name: "Glass list" })]);
    expect(within(place).getAllByRole("radio").filter((radio) => radio.tabIndex === 0)).toEqual([within(place).getByRole("radio", { name: "Centre" })]);
    within(styles).getByRole("radio", { name: "Glass list" }).focus();
    await user.keyboard("{ArrowRight}");
    expect(within(styles).getByRole("radio", { name: "Key grid" })).toHaveFocus();
    expect(within(styles).getByRole("radio", { name: "Key grid" })).toHaveAttribute("aria-checked", "true");
    await user.keyboard("{ArrowLeft}{ArrowLeft}");
    expect(within(styles).getByRole("radio", { name: "Ring" })).toHaveAttribute("aria-checked", "true");
    await user.tab();
    expect(within(place).getByRole("radio", { name: "Centre" })).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(within(place).getByRole("radio", { name: "Right" })).toHaveAttribute("aria-checked", "true");
    await waitFor(() => expect(saves()[saves().length - 1]).toMatchObject({ style: "ring", place: "right" }));
  });

  it("opens in the centre of the pointer's screen until changed", async () => {
    section();
    const place = await screen.findByRole("radiogroup", { name: "Where the menu opens" });
    expect(within(place).getAllByRole("radio")).toHaveLength(10);
    expect(within(screen.getByRole("radiogroup", { name: "Style" })).getByRole("radio", { name: "Glass list" })).toHaveAttribute("aria-checked", "true");
    expect(within(place).getByRole("radio", { name: "Centre" })).toHaveAttribute("aria-checked", "true");
    expect(within(screen.getByRole("radiogroup", { name: "Screen" })).getByRole("radio", { name: "Pointer's screen" })).toHaveAttribute("aria-checked", "true");
    expect(within(screen.getByRole("radiogroup", { name: "Motion" })).getByRole("radio", { name: "Lively" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("slider", { name: "See-through" })).toHaveValue("30");
    expect(screen.getByRole("slider", { name: "Roundness" })).toHaveValue("16");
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
    await waitFor(() => expect(saves()[saves().length - 1]).toEqual({ style: "glassList", place: "pointer", screen: "main", seeThrough: 55, roundness: 4, motion: "off", toggleApps: true }));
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
    await screen.findByRole("radiogroup", { name: "Style" });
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

  it("picks one of four styles", async () => {
    const user = userEvent.setup();
    const { saves } = section();
    const styles = await screen.findByRole("radiogroup", { name: "Style" });
    expect(within(styles).getAllByRole("radio").map((radio) => radio.textContent)).toEqual(["Glass list", "Key grid", "Dock", "Ring"]);
    expect(screen.getByText("A row for each key, with its label and type.")).toBeInTheDocument();
    await user.click(within(styles).getByRole("radio", { name: "Ring" }));
    await waitFor(() => expect(saves()).toEqual([{ ...DEFAULT_MENU_SETTINGS, style: "ring" }]));
    expect(within(styles).getByRole("radio", { name: "Ring" })).toHaveAttribute("aria-checked", "true");
    expect(within(styles).getByRole("radio", { name: "Glass list" })).toHaveAttribute("aria-checked", "false");
    expect(screen.getByText("Keys around a hub, spinning open from the centre.")).toBeInTheDocument();
    await user.click(within(styles).getByRole("radio", { name: "Key grid" }));
    await user.click(within(styles).getByRole("radio", { name: "Dock" }));
    await waitFor(() => expect(saves()[saves().length - 1].style).toBe("dock"));
    expect(within(styles).getByRole("radio", { name: "Dock" })).toHaveAttribute("aria-checked", "true");
  });

  it("keeps the style picker on Wayland", async () => {
    section({ wayland: true, saved: { ...DEFAULT_MENU_SETTINGS, style: "keyGrid" } });
    const styles = await screen.findByRole("radiogroup", { name: "Style" });
    expect(within(styles).getByRole("radio", { name: "Key grid" })).toHaveAttribute("aria-checked", "true");
  });

  it("hides place and screen on Wayland, with a note", async () => {
    section({ wayland: true });
    expect(await screen.findByText(/Your desktop decides where the menu opens/)).toBeInTheDocument();
    expect(screen.queryByRole("radiogroup", { name: "Where the menu opens" })).not.toBeInTheDocument();
    expect(screen.queryByRole("radiogroup", { name: "Screen" })).not.toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Roundness" })).toBeInTheDocument();
  });

  it("says when Lively plays as Calm for less motion", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({ matches: query.includes("reduce"), media: query }));
    try {
      section();
      expect(await screen.findByText("Your system asks for less motion, so the menu moves as Calm.")).toBeInTheDocument();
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
