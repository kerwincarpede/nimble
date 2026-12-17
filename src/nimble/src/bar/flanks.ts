export type IslandZone = "start" | "camera-left" | "camera-right" | "centre" | "end";

export type ZoneIds = [string[], IslandZone];

const sides = (ids: string[]) => {
  const workspaces = ids.indexOf("workspaces");
  const middle = workspaces < 0 ? Math.ceil(ids.length / 2) : workspaces;
  return [ids.slice(0, middle), ids.slice(middle)].map((side) => side.filter((id) => id !== "workspaces"));
};

export type WorkspacesAtCamera = "split" | "sleeve" | "placed";

export function cameraZones(shape: { start: string[]; centre: string[]; end: string[] }, workspaces: WorkspacesAtCamera): ZoneIds[] {
  const halves = workspaces === "split";
  const others = (ids: string[]) => workspaces === "placed" ? ids : ids.filter((id) => id !== "workspaces");
  const [left, right] = sides(shape.centre);
  return [
    [others(shape.start), "start"],
    [halves ? [...left, "workspaces:left"] : left, "camera-left"],
    [halves ? ["workspaces:right", ...right] : right, "camera-right"],
    [others(shape.end), "end"],
  ];
}

export function islandFlanks(zones: ZoneIds[]): ["left" | "right", ZoneIds[]][] {
  const ids = (name: IslandZone) => zones.find(([, zone]) => zone === name)?.[0] ?? [];
  const end = ids("end");
  const clockLeads = end[0] === "clock" && end.length > 1;
  return [
    ["left", [[ids("start"), "start"], [ids("camera-left"), "camera-left"]]],
    ["right", [
      [ids("camera-right"), "camera-right"],
      [clockLeads ? ["clock"] : [], "centre"],
      [clockLeads ? end.slice(1) : end, "end"],
    ]],
  ];
}
