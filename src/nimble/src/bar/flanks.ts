export type IslandZone = "start" | "camera-left" | "camera-right" | "centre" | "end";

/**
 * Round a camera, islands stand either side of it: the Workspaces hug the
 * housing, the rest keep to the display's corners, and a clock that leads the
 * readings keeps the island it has without a camera.
 */
export function islandFlanks(zones: [string[], string][]): [string, [string[], IslandZone][]][] {
  const ids = (name: string) => zones.find(([, zone]) => zone === name)?.[0] ?? [];
  const rest = (all: string[]) => all.filter((id) => !id.startsWith("workspaces:"));
  const start = rest(ids("start"));
  const end = rest(ids("end"));
  const clockLeads = end[0] === "clock" && end.length > 1;
  const left: [string[], IslandZone][] = [[start, "start"], [["workspaces:left"], "camera-left"]];
  const right: [string[], IslandZone][] = [
    [["workspaces:right"], "camera-right"],
    [clockLeads ? ["clock"] : [], "centre"],
    [clockLeads ? end.slice(1) : end, "end"],
  ];
  return [["left", left], ["right", right]];
}
