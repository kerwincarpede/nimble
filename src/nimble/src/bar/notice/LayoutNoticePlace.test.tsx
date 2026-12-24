import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { BarShape, BarState, LayoutNotice } from "../api";
import { BarFace } from "../BarFace";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { SampleReadings } from "../SampleReadings";
import type { ThemeId } from "../themes/themes";

const BAR = { left: 0, right: 1512, top: 0, bottom: 38 };
const LEFT_HALF = { left: 550, right: 660, top: 4, bottom: 34 };
const RIGHT_HALF = { left: 852, right: 962, top: 4, bottom: 34 };
const LENGTHS = { monolith: "floating", ember: "full", halo: "fit", capsule: "fit", overdrive: "full", orchid: "islands", folio: "full", transit: "full", tide: "floating" } as const;
const CARD_WIDTH = 572;

const rect = ({ left, right, top, bottom }: typeof BAR) =>
  ({ left, right, top, bottom, x: left, y: top, width: right - left, height: bottom - top, toJSON: () => null });

function layOut(surface = BAR, readings = { left: 1200, right: 1500, top: 4, bottom: 34 }) {
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(CARD_WIDTH);
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1512);
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    if (this.matches(".bar-preset-surface")) return rect(surface);
    if (this.matches(".bar-theme-sleeve")) return rect({ left: 560, right: 952, top: 0, bottom: 38 });
    if (this.matches(".bar-cap:not(.bar-preset-workspaces)")) return rect(readings);
    if (this.matches(".bar-preset-workspaces:not([data-half])")) return rect({ left: 667, right: 845, top: 4, bottom: 34 });
    if (this.matches(".bar-preset-zone")) return rect({ ...LEFT_HALF, right: RIGHT_HALF.right });
    const half = this.getAttribute("data-half") ?? this.querySelector("[data-half]")?.getAttribute("data-half");
    if (this.matches(".bar-preset-workspaces, .bar-preset-island") && half) return rect(half === "left" ? LEFT_HALF : RIGHT_HALF);
    return rect(BAR);
  });
}

function draw(skin: ThemeId, { notch = 0, side = "top", style = "all" }: { notch?: number; side?: BarShape["side"]; style?: LayoutNotice["style"] }) {
  const shape: BarShape = {
    side, length: LENGTHS[skin], thickness: 30, margin: 4, radius: 0, align: "centre", finish: "plain",
    start: [], centre: ["workspaces"], end: ["clock"],
  };
  const state: BarState = {
    revision: 1, frontApp: null, panel: null, platform: "macos",
    display: {
      id: "local", notchWidth: notch ? 185 : 0, notchHeight: notch, notchOffset: 0, narrow: false, shape, widgets: [],
      layout: side === "bottom" ? "bottom" : LENGTHS[skin] === "full" ? "full" : "capsules", preset: { ...storedPreset(DEFAULT_PRESET), skin },
    },
    workspaces: { managing: true, rows: ["1", "2", "3", "4", "5", "6"].map((name) => ({ name, displayId: "local", showing: name === "1", windows: 1 })) },
  };
  const shown: LayoutNotice = {
    previous: "zones", layout: "tiles", zoneLayoutName: null, style, stayMs: 1200,
    cycle: ["tiles", "split", "main-and-stack", "accordion", "scrolling", "zones"],
  };
  render(<SampleReadings><BarFace state={state} notice={{ shown, open: true }} /></SampleReadings>);
  return screen.getByRole("img", { name: "Layout: Tiles" });
}

afterEach(() => vi.restoreAllMocks());

describe("where a layout notice sits", () => {
  it("centres on the camera when Overdrive splits the Workspaces round it", () => {
    layOut();
    expect(draw("overdrive", { notch: 38 }).style.getPropertyValue("--notice-x")).toBe("");
  });

  it("centres on the camera between Orchid's islands", () => {
    layOut();
    expect(draw("orchid", { notch: 38 }).style.getPropertyValue("--notice-x")).toBe("756px");
  });

  it.each([["ember", 0], ["overdrive", 0], ["ember", 38]] as const)("hangs up from a full-width bottom bar in %s with a %i point notch", (skin, notch) => {
    layOut({ left: 0, right: 1512, top: 4, bottom: 34 });
    const notice = draw(skin, { side: "bottom", notch });
    expect(notice).toHaveAttribute("data-edge", "bottom");
    expect(notice).toHaveAttribute("data-join", "hang");
    expect(notice.style.getPropertyValue("--notice-top")).toBe("34px");
  });

  it.each(["monolith", "halo", "capsule"] as const)("floats clear of a bar too narrow to hang from in %s", (skin) => {
    layOut({ left: 500, right: 1012, top: 4, bottom: 34 });
    const top = draw(skin, {});
    expect(top).toHaveAttribute("data-join", "island");
    expect(top.style.getPropertyValue("--notice-top")).toBe("40px");
    cleanup();
    const bottom = draw(skin, { side: "bottom" });
    expect(bottom).toHaveAttribute("data-edge", "bottom");
    expect(bottom.style.getPropertyValue("--notice-top")).toBe("40px");
  });

  it.each(["top", "bottom"] as const)("floats clear of Tide's card on the %s edge even where it is wide enough to hang from", (side) => {
    layOut({ left: 6, right: 1506, top: 4, bottom: 34 });
    const notice = draw("tide", { side });
    expect(notice).toHaveAttribute("data-join", "island");
    expect(notice.style.getPropertyValue("--notice-top")).toBe("40px");
  });

  it("floats above Monolith's bottom bar when its Workspaces are at the camera", () => {
    layOut({ left: 6, right: 1506, top: 4, bottom: 34 });
    const notice = draw("monolith", { side: "bottom", notch: 38 });
    expect(notice).toHaveAttribute("data-join", "island");
    expect(notice.style.getPropertyValue("--notice-top")).toBe("40px");
  });

  it("hangs from Halo at the camera, where its bar is wide enough", () => {
    layOut({ left: 300, right: 1212, top: 0, bottom: 38 });
    expect(draw("halo", { notch: 38 })).toHaveAttribute("data-join", "hang");
  });

  it("keeps a notice in the bar where a bottom bar draws its Workspaces", () => {
    layOut();
    expect(draw("ember", { side: "bottom", style: "bar" })).not.toHaveAttribute("data-edge");
  });

  it("grows out of Monolith's camera tab until it would reach the readings", () => {
    layOut();
    expect(draw("monolith", { notch: 38 })).toHaveAttribute("data-join", "slab");
    cleanup();
    vi.restoreAllMocks();
    layOut(BAR, { left: 1000, right: 1500, top: 4, bottom: 34 });
    expect(draw("monolith", { notch: 38 })).toHaveAttribute("data-join", "island");
  });

  it("floats below Dynamic Capsule's two pieces at the camera", () => {
    layOut({ left: 0, right: 1512, top: 0, bottom: 44 });
    const notice = draw("capsule", { notch: 38 });
    expect(notice).toHaveAttribute("data-join", "island");
    expect(notice.style.getPropertyValue("--notice-top")).toBe("50px");
  });
});
