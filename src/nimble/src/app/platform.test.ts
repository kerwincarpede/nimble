import { expect, it } from "vitest";
import { hasMenuBar, showsBar } from "./platform";

it("shows the Workspace bar where the backend reports support", () => {
  expect(showsBar({ platform: "linux", wayland: false, bar: { showsBar: true, reservesSpace: true } })).toBe(true);
  expect(showsBar({ platform: "macos", wayland: false, bar: { showsBar: false, reservesSpace: false } })).toBe(false);
});

it("assumes only macOS shows the bar until the backend answers", () => {
  expect(showsBar({ platform: "macos", wayland: false })).toBe(true);
  expect(showsBar({ platform: "windows", wayland: false })).toBe(false);
});

it("offers menu bar choices only where the backend has a menu bar", () => {
  expect(hasMenuBar({ platform: "macos", wayland: false })).toBe(true);
  expect(hasMenuBar({ platform: "linux", wayland: false, bar: { showsBar: true, reservesSpace: false, menuBar: false } })).toBe(false);
});
