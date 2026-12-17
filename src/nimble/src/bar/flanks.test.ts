import { expect, it } from "vitest";
import { cameraZones, islandFlanks, type WorkspacesAtCamera } from "./flanks";

const shape = (centre: string[], start = ["frontApp"], end = ["cpu"]) => ({ start, centre, end });
const beside = (centre: string[], workspaces: WorkspacesAtCamera = "split") =>
  cameraZones(shape(centre), workspaces).filter(([, zone]) => zone.startsWith("camera")).map(([ids]) => ids);
const flanks = (centre: string[], start: string[], end: string[]) => islandFlanks(cameraZones(shape(centre, start, end), "split"))
  .map(([side, islands]) => [side, islands.filter(([ids]) => ids.length > 0).map(([ids, zone]) => [zone, ids])]);

it("turns the centre round the camera at the Workspaces, in order", () => {
  expect(beside(["workspaces"])).toEqual([["workspaces:left"], ["workspaces:right"]]);
  expect(beside(["clock", "workspaces", "battery", "volume"])).toEqual([["clock", "workspaces:left"], ["workspaces:right", "battery", "volume"]]);
  expect(beside(["clock", "workspaces", "battery"], "sleeve")).toEqual([["clock"], ["battery"]]);
});

it("shares the centre between both sides of the camera without the Workspaces there", () => {
  expect(beside(["clock"], "placed")).toEqual([["clock"], []]);
  expect(beside(["ai", "clock", "battery"], "placed")).toEqual([["ai", "clock"], ["battery"]]);
  expect(cameraZones(shape([], ["workspaces", "ai"]), "placed")[0]).toEqual([["workspaces", "ai"], "start"]);
});

it("hugs the camera with the centre and keeps the clock in an island of its own", () => {
  expect(flanks(["workspaces", "battery"], ["frontApp", "ai"], ["clock", "cpu", "memory"])).toEqual([
    ["left", [["start", ["frontApp", "ai"]], ["camera-left", ["workspaces:left"]]]],
    ["right", [["camera-right", ["workspaces:right", "battery"]], ["centre", ["clock"]], ["end", ["cpu", "memory"]]]],
  ]);
});

it("leaves a clock among the readings where the user put it, and a lone clock at the end", () => {
  expect(flanks(["workspaces"], [], ["cpu", "clock"])[1]).toEqual(["right", [["camera-right", ["workspaces:right"]], ["end", ["cpu", "clock"]]]]);
  expect(flanks(["workspaces"], [], ["clock"])[1]).toEqual(["right", [["camera-right", ["workspaces:right"]], ["end", ["clock"]]]]);
});
