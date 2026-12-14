import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { barStatus, barsFor, HISENSE, MACBOOK, ownerSetup } from "../../test/mockBarSettings";
import { mockCommands } from "../../test/mockCommands";
import { BarMiniature } from "./BarMiniature";

const status = barStatus(ownerSetup());
const display = (id: string) => status.displays.find((entry) => entry.id === id)!;
const railOnLeft = barsFor(ownerSetup(), HISENSE, "rail", "left");

describe("BarMiniature", () => {
  it("draws a Rail preview as the real bar on the display's left edge, at the display's proportions", () => {
    const calls = mockCommands({});
    const { container } = render(<BarMiniature size={HISENSE.size} bars={railOnLeft} />);
    const miniature = container.querySelector<HTMLElement>(".bar-mini")!;
    expect(miniature).toHaveAttribute("aria-hidden", "true");
    expect(miniature).toHaveAttribute("inert");
    expect(miniature.style.aspectRatio).toBe("3840 / 2160");
    const screen = miniature.querySelector<HTMLElement>(".bar-mini-screen")!;
    expect(screen.style.width).toBe("3840px");
    expect(screen.style.height).toBe("2160px");
    const bar = miniature.querySelector("main.workspace-bar")!;
    expect(bar).toHaveAttribute("data-side", "left");
    expect(bar.closest<HTMLElement>(".bar-mini-window")!.style).toMatchObject({ left: "0px", top: "0px", width: "44px", height: "2160px" });
    expect(calls).toEqual([]);
  });

  it("draws Nimble's notch sleeve and the camera on a notched display", () => {
    mockCommands({});
    const macbook = display(MACBOOK.id);
    const { container } = render(<BarMiniature size={macbook.size} bars={macbook.bars} />);
    expect(container.querySelector(".bar-mini-notch")).toHaveStyle({ width: "185px", height: "38px" });
    expect(container.querySelector("main.workspace-bar")).toHaveClass("bar-capsules");
    expect(container.querySelector("nav.bar-split")).toBeInTheDocument();
  });

  it("crops a tile to the bar's edge", () => {
    mockCommands({});
    const { container, rerender } = render(<BarMiniature size={HISENSE.size} bars={railOnLeft} crop />);
    const miniature = container.querySelector<HTMLElement>(".bar-mini")!;
    expect(miniature.style.aspectRatio).toBe("16 / 10");
    expect(miniature).toHaveAttribute("data-edge", "left");
    rerender(<BarMiniature size={HISENSE.size} bars={display(HISENSE.id).previews.rail} crop />);
    expect(miniature).toHaveAttribute("data-edge", "right");
  });

  it("draws a tile's bar with the short clock and an icon-only front app, as the narrow bar does", () => {
    mockCommands({});
    const macbook = display(MACBOOK.id);
    const { container } = render(<BarMiniature size={macbook.size} bars={macbook.previews.nimble} crop />);
    expect(container.querySelector("main.workspace-bar")).toHaveClass("bar-narrow");
    expect(container.querySelector(".bar-mini-screen")).toHaveStyle({ width: "720px", height: "450px" });
  });
});
