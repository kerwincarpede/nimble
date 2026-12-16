import { expect, it } from "vitest";
import { islandFlanks } from "./flanks";

const filled = (zones: [string[], string][]) => islandFlanks(zones).map(([side, islands]) =>
  [side, islands.filter(([ids]) => ids.length > 0).map(([ids, zone]) => [zone, ids])]);

it("hugs the camera with the Workspaces and keeps the clock in an island of its own", () => {
  expect(filled([
    [["frontApp", "ai", "workspaces:left"], "start"], [[], "centre"], [["workspaces:right", "clock", "cpu", "memory"], "end"],
  ])).toEqual([
    ["left", [["start", ["frontApp", "ai"]], ["camera-left", ["workspaces:left"]]]],
    ["right", [["camera-right", ["workspaces:right"]], ["centre", ["clock"]], ["end", ["cpu", "memory"]]]],
  ]);
});

it("leaves a clock among the readings where the user put it, and a lone clock at the end", () => {
  expect(filled([[["workspaces:left"], "start"], [["workspaces:right", "cpu", "clock"], "end"]])[1])
    .toEqual(["right", [["camera-right", ["workspaces:right"]], ["end", ["cpu", "clock"]]]]);
  expect(filled([[["workspaces:left"], "start"], [["workspaces:right", "clock"], "end"]])[1])
    .toEqual(["right", [["camera-right", ["workspaces:right"]], ["end", ["clock"]]]]);
});
