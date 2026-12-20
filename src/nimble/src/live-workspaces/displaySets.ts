import type { DisplaySet } from "./api";

/** The name a set of displays shows: its own, or the displays it holds. */
export function displaySetName(set: DisplaySet): string {
  return set.name?.trim() || set.displays.map((display) => display.name).join(" and ");
}
