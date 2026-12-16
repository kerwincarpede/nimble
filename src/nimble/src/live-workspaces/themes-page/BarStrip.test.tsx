import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { barsFor, HISENSE, ownerSetup } from "../../test/mockBarSettings";
import { mockCommands } from "../../test/mockCommands";
import BarStrip from "./BarStrip";

function strip(position: "top" | "bottom", theme: string) {
  mockCommands({});
  const { container } = render(<BarStrip size={HISENSE.size} bars={barsFor(ownerSetup(), HISENSE, theme, position)} />);
  return container;
}

describe("the strip that shows a display's bar", () => {
  it("draws the real bar at the edge it sits on, hidden from screen readers", () => {
    const container = strip("bottom", "ember");
    const bar = container.querySelector("main.workspace-bar");
    expect(bar).toHaveAttribute("data-side", "bottom");
    expect(bar).toHaveAttribute("data-skin", "ember");
    expect(screen.queryByRole("main")).toBeNull();
  });

  it("draws nothing when the display has no bar", () => {
    const { container } = render(<BarStrip size={HISENSE.size} bars={[]} />);
    expect(container.querySelector(".bar-mini")).toBeNull();
  });
});
