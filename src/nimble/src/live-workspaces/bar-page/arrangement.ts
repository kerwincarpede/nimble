import type { BarDisplayStatus, BarSide, CapsuleId, CapsuleZone, WhatShows } from "../../bar/api";

export type Placed = WhatShows & { zones?: CapsuleZone[] };
export type ZonedDisplay = BarDisplayStatus & { zones?: CapsuleZone[]; whatShows: Placed[] };

export interface Column {
  zone: CapsuleZone;
  label: string;
  axis: "across" | "down" | "tab";
  rows: Placed[];
}

const ZONES: CapsuleZone[] = ["start", "centre", "end"];
const ORDINALS = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"];

export function ordinal(index: number): string {
  return ORDINALS[index] ?? `number ${index + 1}`;
}

export function zonesOf(row: Placed): CapsuleZone[] {
  return row.zones ?? [row.zone];
}

function zonesHere(display: ZonedDisplay): CapsuleZone[] {
  if (display.zones?.length) return display.zones;
  return ZONES.filter((zone) => display.whatShows.some((row) => row.zone === zone));
}

function across(side: BarSide): boolean {
  return side === "top" || side === "bottom";
}

export function zoneLabel(zone: CapsuleZone, { preset, side, notched }: { preset: string; side: BarSide; notched: boolean }): string {
  if (preset === "nimble" && !across(side)) return { start: "Top", centre: "Tab at the top", end: "Bottom" }[zone];
  if (!across(side)) return { start: "Top", centre: "Middle", end: "Bottom" }[zone];
  return { start: "Left", centre: preset === "nimble" && notched && side === "top" ? "At the notch" : "Centre", end: "Right" }[zone];
}

export function columnsOf(display: ZonedDisplay, list: Placed[], drawn: CapsuleId[]): Column[] {
  const { preset, side } = display.using;
  const zones = zonesHere(display);
  const tabFirst = preset === "nimble" && !across(side) && zones.includes("centre");
  const ordered = tabFirst ? ["centre" as const, ...zones.filter((zone) => zone !== "centre")] : zones;
  return ordered.map((zone) => ({
    zone,
    label: zoneLabel(zone, { preset, side, notched: display.notched }),
    axis: tabFirst && zone === "centre" ? "tab" : across(side) ? "across" : "down",
    rows: list.filter((row) => row.zone === zone && drawn.includes(row.id)),
  }));
}

export function moved(list: Placed[], id: CapsuleId, zone: CapsuleZone, index: number, drawn: CapsuleId[], zones: CapsuleZone[]): Placed[] {
  const moving = list.find((row) => row.id === id);
  if (!moving) return list;
  const rest = list.filter((row) => row.id !== id);
  const there = rest.filter((row) => row.zone === zone && drawn.includes(row.id));
  const before = there[Math.max(0, index)];
  const at = before ? rest.indexOf(before) : rest.length;
  const next = [...rest.slice(0, at), { ...moving, zone }, ...rest.slice(at)];
  const rank = (row: Placed) => {
    const found = zones.indexOf(row.zone);
    return found < 0 ? zones.length : found;
  };
  return next.map((row, position) => ({ row, position })).sort((a, b) => rank(a.row) - rank(b.row) || a.position - b.position).map(({ row }) => row);
}

export function neighbour(columns: Column[], row: Placed, step: -1 | 1): Column | null {
  const from = columns.findIndex((column) => column.zone === row.zone);
  for (let index = from + step; index >= 0 && index < columns.length; index += step) {
    if (zonesOf(row).includes(columns[index].zone)) return columns[index];
  }
  return null;
}

export function sameOrder(a: Placed[], b: Placed[]): boolean {
  return a.map(({ id, zone }) => `${id}:${zone}`).join() === b.map(({ id, zone }) => `${id}:${zone}`).join();
}

export function widgetsOf(list: Placed[]): { id: CapsuleId; enabled: boolean; zone: CapsuleZone }[] {
  return list.map(({ id, enabled, zone }) => ({ id, enabled, zone }));
}
