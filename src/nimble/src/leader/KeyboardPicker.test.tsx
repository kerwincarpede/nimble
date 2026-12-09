import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import KeyboardPicker from "./KeyboardPicker";

describe("KeyboardPicker", () => {
  afterEach(() => vi.restoreAllMocks());

  it("fits the menu inside a clipping pane and scrolls to show every board", async () => {
    const user = userEvent.setup();
    render(
      <div data-testid="pane" style={{ overflow: "hidden" }}>
        <KeyboardPicker platform="macos" keyboard="sixty-five" onChange={() => {}} />
      </div>,
    );
    const pane = screen.getByTestId("pane");
    vi.spyOn(pane, "getBoundingClientRect").mockReturnValue({ top: 0, bottom: 460, left: 0, right: 800, width: 800, height: 460, x: 0, y: 0, toJSON: () => ({}) });
    await user.click(screen.getByRole("button", { name: "Keyboard: 65%" }));
    const menu = screen.getByRole("menu", { name: "Keyboard" });
    expect(menu.style.maxHeight).toBe("452px");
    expect(menu.style.overflowY).toBe("auto");
    expect(screen.getAllByRole("menuitemradio")).toHaveLength(9);
    expect(screen.getByRole("menuitemradio", { name: /^65%/ })).toHaveFocus();
  });

  it("never shrinks the menu below a usable height", async () => {
    const user = userEvent.setup();
    render(
      <div data-testid="pane" style={{ overflow: "auto" }}>
        <KeyboardPicker platform="linux" keyboard="full" onChange={() => {}} />
      </div>,
    );
    vi.spyOn(screen.getByTestId("pane"), "getBoundingClientRect").mockReturnValue({ top: 0, bottom: 40, left: 0, right: 800, width: 800, height: 40, x: 0, y: 0, toJSON: () => ({}) });
    await user.click(screen.getByRole("button", { name: /^Keyboard:/ }));
    expect(screen.getByRole("menu", { name: "Keyboard" }).style.maxHeight).toBe("160px");
  });
});
