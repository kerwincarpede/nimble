import { render, screen, within } from "@testing-library/react";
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

it("fits its cards without scrolling and remembers when it is hidden", async () => {
  const user = userEvent.setup();
  const props = { macos: true, barOn: true, onSelect: vi.fn(), selection: { kind: "desktop" } as const };
  const { unmount } = render(<MapActions {...props} />);
  const toggle = screen.getByRole("button", { name: "Next actions" });
  expect(toggle).toHaveAttribute("aria-expanded", "true");
  expect(screen.getByRole("button", { name: "Focus highlight" })).toBeVisible();
  expect(screen.queryByRole("separator")).toBeNull();
  await user.click(toggle);
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("button", { name: "Focus highlight" })).toBeNull();
  unmount();
  render(<MapActions {...props} />);
  const restored = screen.getByRole("button", { name: "Next actions" });
  expect(restored).toHaveAttribute("aria-expanded", "false");
  await user.click(restored);
  expect(screen.getByRole("button", { name: "Focus highlight" })).toBeVisible();
});

