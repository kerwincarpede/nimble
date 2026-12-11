import { cleanup, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import DesktopMap from "../src/live-workspaces/map/DesktopMap";
import { mapBar } from "../src/live-workspaces/map/readings";
import { rows, status } from "./fixtures";

test("Desktop map render", async ({ bench }) => {
  const mount = () => {
    render(<DesktopMap status={status} rows={rows} tiling={null} selected="main"
      bar={mapBar(null)} onOpen={() => {}} />);
  };
  mount();
  expect(screen.getAllByText("Editor 1 +49")).toHaveLength(2);
  expect(screen.getAllByText("Editor 2 +49")).toHaveLength(2);
  cleanup();

  await bench("desktop-map/200", { afterEach: cleanup }, mount).run();
});
