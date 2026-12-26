import { createEvent, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { ignoreStrayDrops } from "./strayDrops";

let stop = () => {};
beforeEach(() => { stop = ignoreStrayDrops(window); });
afterEach(() => stop());

function dragged(kind: "dragOver" | "drop", target: HTMLElement, types: string[]) {
  const event = createEvent[kind](target, { dataTransfer: { types, dropEffect: "copy" } });
  fireEvent(target, event);
  return event;
}

it.each(["dragOver", "drop"] as const)("keeps the page when a file or link reaches it with %s", (kind) => {
  render(<><p>Page</p><input aria-label="Name" /></>);
  expect(dragged(kind, screen.getByText("Page"), ["Files"]).defaultPrevented).toBe(true);
  expect(dragged(kind, screen.getByText("Page"), ["text/uri-list"]).defaultPrevented).toBe(true);
  expect(dragged(kind, screen.getByLabelText("Name"), ["Files"]).defaultPrevented).toBe(true);
});

it("still lets text drop into a field", () => {
  render(<input aria-label="Name" />);
  expect(dragged("dragOver", screen.getByLabelText("Name"), ["text/plain"]).defaultPrevented).toBe(false);
  expect(dragged("drop", screen.getByLabelText("Name"), ["text/plain"]).defaultPrevented).toBe(false);
});

it("leaves a drop the page takes alone", () => {
  render(<div onDragOver={(event) => { event.preventDefault(); event.dataTransfer.dropEffect = "move"; }}>Display</div>);
  const event = dragged("dragOver", screen.getByText("Display"), ["text/plain"]) as DragEvent;
  expect(event.dataTransfer?.dropEffect).toBe("move");
});
