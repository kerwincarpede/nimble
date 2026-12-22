import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const loaded = new Set<string>();

function page(name: string) {
  loaded.add(name);
  return { default: () => <main>{name}</main> };
}

beforeEach(() => {
  loaded.clear();
  vi.resetModules();
  vi.doMock("../App", () => page("manager"));
  vi.doMock("../leader/OverlayWindow", () => page("leader menu"));
  vi.doMock("../dropzone/DropZoneWindow", () => page("drop zones"));
  vi.doMock("../bar/BarWindow", () => page("bar"));
  vi.doMock("../live-workspaces/zones/ZoneOverlayWindow", () => page("zone editor"));
  vi.doMock("./desktopPage", () => {
    loaded.add("desktop styles");
    return {};
  });
});
afterEach(cleanup);

it.each([
  ["overlay", ["leader menu", "desktop styles"]],
  ["dropzone", ["drop zones", "desktop styles"]],
  ["bar", ["bar"]],
  ["zone-overlay", ["zone editor"]],
  [null, ["manager", "desktop styles"]],
  ["unknown", ["manager", "desktop styles"]],
])("the %s window loads only its own page", async (which, pages) => {
  const { default: WindowRoot } = await import("./WindowRoot");
  render(<WindowRoot which={which} />);
  expect((await screen.findByRole("main")).textContent).toBe(pages[0]);
  expect([...loaded].sort()).toEqual([...pages].sort());
});
