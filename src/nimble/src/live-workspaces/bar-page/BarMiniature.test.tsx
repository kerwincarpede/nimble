import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { barStatus, barsFor, HISENSE, MACBOOK, ownerSetup } from "../../test/mockBarSettings";
import { mockCommands } from "../../test/mockCommands";
import { BarMiniature } from "./BarMiniature";

const status = barStatus(ownerSetup());
const display = (id: string) => status.displays.find((entry) => entry.id === id)!;
const onLeft = barsFor(ownerSetup(), HISENSE, "monolith", "left");

describe("BarMiniature", () => {
  it("draws a preview as the real bar on the display's left edge, at the display's proportions", () => {
    const calls = mockCommands({});
    const { container } = render(<BarMiniature size={HISENSE.size} bars={onLeft} />);
    const miniature = container.querySelector<HTMLElement>(".bar-mini")!;
    expect(miniature).toHaveAttribute("aria-hidden", "true");
    expect(miniature).toHaveAttribute("inert");
    expect(miniature.style.aspectRatio).toBe("3840 / 2160");
    const screen = miniature.querySelector<HTMLElement>(".bar-mini-screen")!;
    expect(screen.style.width).toBe("3840px");
    expect(screen.style.height).toBe("2160px");
    expect(miniature.querySelector("main.workspace-bar")).toHaveAttribute("data-side", "left");
    expect(calls).toEqual([]);
  });

  it("draws the camera on a notched display and splits the Workspaces round it", () => {
    mockCommands({});
    const macbook = display(MACBOOK.id);
    const { container } = render(<BarMiniature size={macbook.size} bars={macbook.bars} />);
    expect(container.querySelector(".bar-mini-notch")).toHaveStyle({ width: "185px", height: "38px" });
    expect(container.querySelector("main.workspace-bar")).toHaveAttribute("data-skin", "monolith");
  });

  it("crops a tile to the bar's edge", () => {
    mockCommands({});
    const { container, rerender } = render(<BarMiniature size={HISENSE.size} bars={onLeft} crop />);
    const miniature = container.querySelector<HTMLElement>(".bar-mini")!;
    expect(miniature.style.aspectRatio).toBe("16 / 10");
    expect(miniature).toHaveAttribute("data-edge", "left");
    rerender(<BarMiniature size={HISENSE.size} bars={barsFor(ownerSetup(), HISENSE, "monolith", "bottom")} crop />);
    expect(miniature).toHaveAttribute("data-edge", "bottom");
  });

  it("draws a tile's bar with the short clock and an icon-only front app, as the narrow bar does", () => {
    mockCommands({});
    const macbook = display(MACBOOK.id);
    const { container } = render(<BarMiniature size={macbook.size} bars={macbook.previews.ember} crop />);
    expect(container.querySelector("main.workspace-bar")).toHaveAttribute("data-narrow");
    expect(container.querySelector(".bar-mini-screen")).toHaveStyle({ width: "720px", height: "450px" });
  });
});
