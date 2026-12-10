import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import MapActions from "./MapActions";

it("offers actions for the selected display, Workspace or bar instead of repeating the current pane", async () => {
  const user = userEvent.setup();
  const onSelect = vi.fn();
  const onCreate = vi.fn();
  const props = { macos: true, barOn: true, onSelect, onCreate };
  const display = { name: "Studio", id: "s" };
  const { rerender } = render(<MapActions {...props} display={display} selection={{ kind: "display", display: "s" }} />);
  const nav = within(screen.getByRole("navigation", { name: "Next actions" }));
  const layout = nav.getByRole("button", { name: "Layout and spacing" });
  expect(layout).toHaveAccessibleDescription("Arrange windows on Studio.");
  await user.click(layout);
  expect(onSelect).toHaveBeenCalledWith({ kind: "layout", display: "s" });
  await user.click(nav.getByRole("button", { name: "New Workspace" }));
  expect(onCreate).toHaveBeenCalledWith({ display: "s" });
  rerender(<MapActions {...props} selection={{ kind: "workspace", workspace: "Writing", index: 1 }} />);
  expect(nav.getByRole("heading")).toHaveTextContent("Writing");
  expect(nav.getByRole("button", { name: "Keys" })).toBeVisible();
  expect(nav.queryByRole("button", { name: "New Workspace" })).toBeNull();
  rerender(<MapActions {...props} display={display} selection={{ kind: "bar", display: "s" }} />);
  await user.click(nav.getByRole("button", { name: "Workspace numbers" }));
  expect(onSelect).toHaveBeenLastCalledWith({ kind: "barPart", part: "numbers", display: "s" });
  expect(nav.queryByRole("button", { name: "Workspace bar" })).toBeNull();
});

it("remembers the action panel height and supports pointer, keyboard and reset", async () => {
  const user = userEvent.setup();
  const props = { macos: true, barOn: true, onSelect: vi.fn(), selection: { kind: "desktop" } as const };
  const { unmount } = render(<div><MapActions {...props} /></div>);
  const split = screen.getByRole("separator", { name: "Resize action panel" });
  expect(split).toHaveAttribute("aria-valuenow", "29");
  Object.defineProperty(split.parentElement, "clientHeight", { value: 1000 });
  split.setPointerCapture = () => {};
  fireEvent.pointerDown(split, { button: 0, pointerId: 3, clientY: 700 });
  fireEvent.pointerMove(split, { pointerId: 3, clientY: 600 });
  expect(split).toHaveAttribute("aria-valuenow", "39");
  fireEvent.lostPointerCapture(split);
  split.focus();
  await user.keyboard("{Home}");
  await user.keyboard("{ArrowUp}");
  expect(split).toHaveAttribute("aria-valuenow", "17");
  unmount();
  render(<MapActions {...props} />);
  const restored = screen.getByRole("separator");
  expect(restored).toHaveAttribute("aria-valuenow", "17");
  restored.focus();
  await user.keyboard("{End}");
  await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
  expect(restored).toHaveAttribute("aria-valuenow", "45");
  await user.dblClick(restored);
  expect(restored).toHaveAttribute("aria-valuenow", "29");
});

it("never gets shorter than its cards, up to the most it can grow", () => {
  const observed: Element[] = [];
  vi.stubGlobal("ResizeObserver", class {
    constructor(private readonly report: () => void) {}
    observe(element: Element) { observed.push(element); this.report(); }
    disconnect() {}
  });
  const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue({ height: 150 } as DOMRect);
  try {
    render(<MapActions macos barOn onSelect={vi.fn()} selection={{ kind: "desktop" }} />);
    const panel = screen.getByRole("navigation", { name: "Next actions" });
    expect(observed).toHaveLength(1);
    expect(panel.style.minHeight).toBe("min(158px, 55%)");
    expect(panel).toHaveStyle({ flexBasis: "29%" });
    expect(screen.getByRole("separator", { name: "Resize action panel" })).toBeVisible();
  } finally {
    rect.mockRestore();
    vi.unstubAllGlobals();
  }
});
