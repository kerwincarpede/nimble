import { cleanup, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import type { BarSettingsStatus } from "../src/bar/api";
import DesktopMap from "../src/live-workspaces/map/DesktopMap";
import { barSettings, rows, status } from "./fixtures";

function draw(bar: BarSettingsStatus) {
  render(<DesktopMap status={status} rows={rows} tiling={null} selected="main" bar={bar} onOpen={() => {}} />);
}

test("Desktop map render", async ({ bench }) => {
  const mount = () => { draw(barSettings); };
  mount();
  expect(screen.getAllByText("Editor 1 +49")).toHaveLength(2);
  expect(screen.getAllByText("Editor 2 +49")).toHaveLength(2);
  expect(document.querySelectorAll("main.workspace-bar")).toHaveLength(2);
  cleanup();

  await bench("desktop-map/200", { afterEach: cleanup }, mount).run();
});

test("Desktop map draws its bars for the first time", async ({ bench }) => {
  let looks = 0;
  let unseen = barSettings;
  // The map keeps the bars it has drawn, so each run gets bars with a new name.
  const change = () => {
    looks += 1;
    unseen = {
      ...barSettings,
      displays: barSettings.displays.map((entry) => ({
        ...entry, bars: entry.bars.map((bar) => ({ ...bar, display: { ...bar.display, barPreset: `unseen-${looks}` } })),
      })),
    };
  };
  const mount = () => { draw(unseen); };
  change();
  mount();
  expect(document.querySelectorAll("main.workspace-bar")).toHaveLength(2);
  cleanup();

  await bench("desktop-map/first-200", { beforeEach: change, afterEach: cleanup }, mount).run();
});
