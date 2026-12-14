import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mockCommands } from "../../test/mockCommands";
import { drawPng, prepareWallpaper } from "./wallpaperApi";

beforeEach(() => {
  // jsdom has no image decoding; the bar's WebView does.
  Object.defineProperty(HTMLImageElement.prototype, "decode", { configurable: true, value: async () => undefined });
});

afterEach(() => {
  vi.restoreAllMocks();
  delete (HTMLImageElement.prototype as { decode?: unknown }).decode;
});

const PNG = new Uint8Array([0x89, 0x50, 0x4e, 0x47]);

describe("Wallpaper images", () => {
  it("draws and keeps one image for each display size, largest first", async () => {
    const calls = mockCommands({ theme_wallpaper_write: () => `/data/wallpapers/${calls.length}.png` });
    const draw = vi.fn<typeof drawPng>(async () => PNG);
    const paths = await prepareWallpaper("ember-dusk", { canSet: true, displays: [{ width: 3024, height: 1964 }, { width: 1440, height: 900 }] }, draw);
    expect(draw.mock.calls.map(([svg, width, height]) => [svg.match(/width="(\d+)" height="(\d+)"/)?.slice(1).join("x"), width, height]))
      .toEqual([["3024x1964", 3024, 1964], ["1440x900", 1440, 900]]);
    expect(calls.map((call) => call.cmd)).toEqual(["theme_wallpaper_write", "theme_wallpaper_write"]);
    expect(calls[0].payload).toEqual(PNG);
    expect(paths).toEqual(["/data/wallpapers/1.png", "/data/wallpapers/2.png"]);
  });

  it("draws one at 1920 × 1080 when no display is known", async () => {
    mockCommands({ theme_wallpaper_write: () => "/w/a.png" });
    const draw = vi.fn<typeof drawPng>(async () => PNG);
    await prepareWallpaper("monolith-obsidian", { canSet: false, displays: [] }, draw);
    expect(draw).toHaveBeenCalledWith(expect.stringContaining('width="1920" height="1080"'), 1920, 1080);
  });

  it("draws the SVG into a PNG of the display's size", async () => {
    const drawImage = vi.fn();
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({ drawImage } as never);
    vi.spyOn(HTMLCanvasElement.prototype, "toBlob").mockImplementation(function (this: HTMLCanvasElement, done) {
      expect([this.width, this.height]).toEqual([1440, 900]);
      done(new Blob([PNG], { type: "image/png" }));
    });
    expect(await drawPng("<svg/>", 1440, 900)).toEqual(PNG);
    expect(drawImage).toHaveBeenCalledWith(expect.any(HTMLImageElement), 0, 0, 1440, 900);
  });

  it("says so when it can't draw", async () => {
    const getContext = vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
    await expect(drawPng("<svg/>", 1, 1)).rejects.toThrow("Couldn’t draw the wallpaper");
    getContext.mockReturnValue({ drawImage: vi.fn() } as never);
    vi.spyOn(HTMLCanvasElement.prototype, "toBlob").mockImplementation((done) => done(null));
    await expect(drawPng("<svg/>", 1, 1)).rejects.toThrow("Couldn’t draw the wallpaper");
  });
});
