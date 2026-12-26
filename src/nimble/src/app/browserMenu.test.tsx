import { createEvent, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { hideBrowserMenu } from "./browserMenu";

let stop = () => {};
beforeEach(() => { stop = hideBrowserMenu(window); });
afterEach(() => {
  stop();
  window.getSelection()?.removeAllRanges();
  vi.restoreAllMocks();
});

function browserMenu(target: HTMLElement, at = { clientX: 5, clientY: 5 }): boolean {
  const event = createEvent.contextMenu(target, at);
  fireEvent(target, event);
  return !event.defaultPrevented;
}

it("shows no browser menu on the page, a button, an app icon or a switch", () => {
  render(<><p>Page</p><button type="button">Save</button><img alt="Firefox" /><input type="checkbox" aria-label="On" /></>);
  for (const target of [screen.getByText("Page"), screen.getByRole("button"), screen.getByRole("img"), screen.getByRole("checkbox")]) {
    expect(browserMenu(target)).toBe(false);
  }
});

it("keeps the editing menu in text fields", () => {
  render(<><input aria-label="Name" /><input type="search" aria-label="Search" /><input type="number" aria-label="Gap" /><textarea aria-label="Script" /></>);
  for (const name of ["Name", "Search", "Gap", "Script"]) expect(browserMenu(screen.getByLabelText(name))).toBe(true);
});

it("keeps Copy on selected text, and only there", () => {
  render(<main><p>Could not save</p></main>);
  const text = screen.getByText("Could not save");
  window.getSelection()?.selectAllChildren(text);
  Range.prototype.getClientRects = () => [new DOMRect(0, 0, 80, 16)] as unknown as DOMRectList;
  expect(browserMenu(text)).toBe(true);
  expect(browserMenu(screen.getByRole("main"), { clientX: 200, clientY: 200 })).toBe(false);
});
