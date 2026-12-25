import { render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { BarPosition, BarPreview } from "../../bar/api";
import * as face from "../../bar/BarFace";
import { THEMES } from "../../bar/themes/themes";
import { barsFor, HISENSE, MACBOOK, ownerSetup } from "../../test/mockBarSettings";
import { mockCommands } from "../../test/mockCommands";
import { BarMiniature } from "./BarMiniature";

const size: [number, number] = [1512, 945];
const named = (bars: BarPreview[], name: string) => bars.map((bar) => ({ ...bar, display: { ...bar.display, barPreset: name } }));
const draw = (bars: BarPreview[]) => render(<BarMiniature size={size} bars={bars} />);
const barsIn = (container: HTMLElement) => Array.from(container.querySelectorAll("main.workspace-bar"), (bar) => bar.outerHTML);

const looks = Object.keys(THEMES).flatMap((theme) => (["top", "bottom", "left", "right"] as BarPosition[]).flatMap((position) =>
  [MACBOOK, HISENSE].map((display) => ({ theme, position, display, name: display.name }))));

describe("StillBar", () => {
  afterEach(() => { vi.restoreAllMocks(); });

  it.each(looks)("shows $theme at the $position of $name again exactly as it was first drawn", ({ theme, position, display }) => {
    mockCommands({});
    const bars = barsFor(ownerSetup(), display, theme, position);
    const first = draw(bars);
    const drawn = barsIn(first.container);
    expect(drawn).toHaveLength(1);
    first.unmount();
    const ids = /halo-rim-[\w-]+/g;
    expect(barsIn(draw(structuredClone(bars)).container).map((bar) => bar.replace(ids, ""))).toEqual(drawn.map((bar) => bar.replace(ids, "")));
  });

  it("shows a drawn bar again without rendering it, in as many places as ask for it", () => {
    mockCommands({});
    const rendered = vi.spyOn(face, "BarFace");
    const bars = named(barsFor(ownerSetup(), HISENSE, "monolith", "top"), "again");
    const first = draw(bars);
    const [drawn] = barsIn(first.container);
    expect(rendered).toHaveBeenCalled();
    first.unmount();
    rendered.mockClear();
    const places = [draw(bars), draw(bars), draw(bars)];
    for (const { container } of places) expect(barsIn(container)).toEqual([drawn]);
    places[0].unmount();
    expect(barsIn(places[1].container)).toEqual([drawn]);
    expect(barsIn(draw(bars).container)).toEqual([drawn]);
    expect(rendered).not.toHaveBeenCalled();
  });

  it("draws a crowded bar as it was fitted when the look comes back", () => {
    mockCommands({});
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function width(this: HTMLElement) {
      return this.matches(".bar-preset-zone") ? 20 : 40;
    });
    const transit = named(barsFor(ownerSetup(), MACBOOK, "transit", "top"), "fitted");
    const ember = named(barsFor(ownerSetup(), MACBOOK, "ember", "top"), "fitted");
    const view = draw(transit);
    const gave = () => Array.from(view.container.querySelectorAll<HTMLElement>(".bar-preset-zone"), (zone) => zone.dataset.gave);
    const first = gave();
    expect(first.join(" ")).toContain("date");
    view.rerender(<BarMiniature size={size} bars={ember} />);
    view.rerender(<BarMiniature size={size} bars={transit} />);
    expect(gave()).toEqual(first);
  });

  it("fits a bar again when the look comes back at another size", () => {
    mockCommands({});
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function width(this: HTMLElement) {
      const room = Number.parseFloat(this.closest<HTMLElement>(".bar-mini-window")?.style.width ?? "");
      return this.matches(".bar-preset-zone") ? room / 2 : 40;
    });
    const transit = named(barsFor(ownerSetup(), MACBOOK, "transit", "top"), "resized");
    const small = transit.map((bar) => ({ ...bar, frame: [0, 0, 40, bar.frame[3]] as BarPreview["frame"] }));
    const gave = (container: HTMLElement) => Array.from(container.querySelectorAll<HTMLElement>(".bar-preset-zone"), (zone) => zone.dataset.gave ?? "").join(" ");
    const first = draw(small);
    expect(gave(first.container)).toContain("date");
    first.unmount();
    expect(gave(draw(transit).container)).not.toContain("date");
  });

  it("follows a bar that changes to a new look and back", () => {
    mockCommands({});
    const monolith = named(barsFor(ownerSetup(), HISENSE, "monolith", "top"), "change");
    const ember = named(barsFor(ownerSetup(), HISENSE, "ember", "top"), "change");
    const view = draw(monolith);
    const [first] = barsIn(view.container);
    for (const [bars, skin] of [[ember, "ember"], [monolith, "monolith"], [ember, "ember"]] as const) {
      view.rerender(<BarMiniature size={size} bars={bars} />);
      expect(barsIn(view.container)).toHaveLength(1);
      expect(view.container.querySelector("main")).toHaveAttribute("data-skin", skin);
    }
    view.rerender(<BarMiniature size={size} bars={monolith} />);
    expect(barsIn(view.container)).toEqual([first]);
  });
});
