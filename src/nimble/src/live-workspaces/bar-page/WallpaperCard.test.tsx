import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ToastContext } from "../../app/toast";
import { THEMES } from "../../bar/themes/themes";
import { chosenWallpaper, wallpaperAppearance } from "../../bar/themes/wallpaperInk";
import { mockCommands, type CommandHandlers } from "../../test/mockCommands";
import WallpaperCard from "./WallpaperCard";

const DISPLAYS = [{ width: 3024, height: 1964 }, { width: 1440, height: 900 }];

beforeEach(() => {
  localStorage.clear();
  Object.defineProperty(HTMLImageElement.prototype, "decode", { configurable: true, value: async () => undefined });
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({ drawImage: vi.fn() } as never);
  vi.spyOn(HTMLCanvasElement.prototype, "toBlob").mockImplementation((done) => done(new Blob([new Uint8Array([0x89, 0x50])])));
});

afterEach(() => {
  vi.restoreAllMocks();
  delete (HTMLImageElement.prototype as { decode?: unknown }).decode;
});

function show(handlers: CommandHandlers, theme = THEMES.ember) {
  let written = 0;
  const calls = mockCommands({
    theme_wallpaper_write: () => `/data/wallpapers/${++written}.png`,
    ...handlers,
  });
  const toast = vi.fn();
  render(<ToastContext value={toast}><WallpaperCard theme={theme} size={[1512, 982]} /></ToastContext>);
  return { calls, toast };
}

const tile = (name: string) => screen.getByText(name).closest("li")!;

describe("Theme wallpapers on the Workspace bar page", () => {
  it("shows each of the theme's wallpapers with its name and description", async () => {
    show({ theme_wallpaper_targets: () => ({ canSet: true, displays: DISPLAYS }) }, THEMES.monolith);
    const list = screen.getByRole("list", { name: "Monolith wallpapers" });
    expect(within(list).getAllByRole("listitem")).toHaveLength(2);
    expect(within(tile("Obsidian Monolith")).getByText(/deep slate obsidian/)).toBeInTheDocument();
    expect(within(tile("Limestone Gallery")).getByText("Light")).toBeInTheDocument();
    expect(await within(tile("Obsidian Monolith")).findByRole("button", { name: "Use wallpaper" })).toBeEnabled();
    expect(within(tile("Obsidian Monolith")).queryByRole("button", { name: "Save image" })).toBeNull();
  });

  it("waits for the display sizes before offering Use wallpaper", async () => {
    let found: (targets: { canSet: boolean; displays: typeof DISPLAYS }) => void = () => {};
    show({ theme_wallpaper_targets: () => new Promise((done) => { found = done; }) });
    const use = within(tile("Sandstone")).getByRole("button", { name: "Use wallpaper" });
    expect(use).toBeDisabled();
    found({ canSet: true, displays: DISPLAYS });
    await vi.waitFor(() => expect(use).toBeEnabled());
  });

  it("sets the wallpaper on every display, drawn for each one, and the bar ink follows it", async () => {
    const user = userEvent.setup();
    const { calls, toast } = show({ theme_wallpaper_targets: () => ({ canSet: true, displays: DISPLAYS }), theme_wallpaper_use: () => null });
    await user.click(await within(tile("Sandstone")).findByRole("button", { name: "Use wallpaper" }));
    await vi.waitFor(() => expect(toast).toHaveBeenCalledWith("Sandstone is the wallpaper on every display.", "ok"));
    expect(calls.filter((call) => call.cmd === "theme_wallpaper_write")).toHaveLength(2);
    expect(calls.find((call) => call.cmd === "theme_wallpaper_use")?.payload).toEqual({ paths: ["/data/wallpapers/1.png", "/data/wallpapers/2.png"] });
    expect(chosenWallpaper()).toBe("ember-noon");
    expect(wallpaperAppearance()).toBe("light");
    expect(tile("Sandstone")).toHaveAttribute("data-checked", "true");
  });

  it("offers Save image when setting fails, and keeps the ink as it was", async () => {
    const user = userEvent.setup();
    const { calls, toast } = show({
      theme_wallpaper_targets: () => ({ canSet: true, displays: DISPLAYS }),
      theme_wallpaper_use: () => { throw new Error("hyprctl failed: hyprpaper isn't running."); },
      theme_wallpaper_save: () => "/Users/a/Pictures/Dusk dunes 3024x1964.png",
    });
    await user.click(await within(tile("Dusk dunes")).findByRole("button", { name: "Use wallpaper" }));
    expect(await within(tile("Dusk dunes")).findByRole("status")).toHaveTextContent(/^Couldn’t set it: hyprctl failed: hyprpaper isn't running\. Save the image/);
    expect(chosenWallpaper()).toBeNull();
    await user.click(within(tile("Dusk dunes")).getByRole("button", { name: "Save image" }));
    await vi.waitFor(() => expect(toast).toHaveBeenCalledWith("Saved Dusk dunes. Set it as your wallpaper in your system settings.", "ok"));
    expect(calls.find((call) => call.cmd === "theme_wallpaper_save")?.payload).toEqual({ path: "/data/wallpapers/3.png", name: "Dusk dunes" });
    expect(wallpaperAppearance()).toBe("dark");
  });

  it("offers Save image beside Use wallpaper where the wallpaper lasts until the session restarts", async () => {
    const user = userEvent.setup();
    const { toast } = show({ theme_wallpaper_targets: () => ({ canSet: true, untilRestart: true, displays: DISPLAYS }), theme_wallpaper_use: () => null });
    await user.click(await within(tile("Sandstone")).findByRole("button", { name: "Use wallpaper" }));
    await vi.waitFor(() => expect(toast).toHaveBeenCalledWith(
      "Sandstone is the wallpaper on every display until the session restarts. Save the image to keep it.", "ok"));
    expect(within(tile("Sandstone")).getByRole("button", { name: "Save image" })).toBeEnabled();
  });

  it("offers only Save image where Nimble can't set the wallpaper", async () => {
    const user = userEvent.setup();
    const { toast } = show({
      theme_wallpaper_targets: () => ({ canSet: false, displays: [{ width: 1920, height: 1080 }] }),
      theme_wallpaper_save: () => null,
    });
    const save = await within(tile("Sandstone")).findByRole("button", { name: "Save image" });
    expect(within(tile("Sandstone")).queryByRole("button", { name: "Use wallpaper" })).toBeNull();
    await user.click(save);
    await vi.waitFor(() => expect(save).toBeEnabled());
    expect(toast).not.toHaveBeenCalled();
    expect(chosenWallpaper()).toBeNull();
  });

  it("says why it couldn't save", async () => {
    const user = userEvent.setup();
    const { toast } = show({
      theme_wallpaper_targets: () => { throw new Error("no displays"); },
      theme_wallpaper_save: () => { throw new Error("disk full"); },
    });
    await user.click(await within(tile("Sandstone")).findByRole("button", { name: "Save image" }));
    await vi.waitFor(() => expect(toast).toHaveBeenCalledWith("Couldn’t save Sandstone: disk full", "warn"));
  });
});
