import type { BarDisplayRequest, BarDisplayStatus, BarSide, CapsuleId, CapsuleZone, WhatShows } from "../../bar/api";

export interface Column {
  zone: CapsuleZone;
  label: string;
  rows: WhatShows[];
}

export type Widgets = NonNullable<BarDisplayRequest["widgets"]>;

const ZONES: CapsuleZone[] = ["start", "centre", "end"];
const ORDINALS = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"];

export function ordinal(index: number): string {
  return ORDINALS[index] ?? `number ${index + 1}`;
}

export function zonesOf(row: WhatShows): CapsuleZone[] {
  return row.zones ?? [row.zone];
}

function zonesHere(display: BarDisplayStatus): CapsuleZone[] {
  if (display.zones?.length) return display.zones;
  return ZONES.filter((zone) => display.whatShows.some((row) => row.zone === zone));
}

export function zoneLabel(zone: CapsuleZone, side: BarSide): string {
  if (side === "left" || side === "right") return { start: "Top", centre: "Middle", end: "Bottom" }[zone];
  return { start: "Left", centre: "Centre", end: "Right" }[zone];
}

export function columnsOf(display: BarDisplayStatus, list: WhatShows[], shown: CapsuleId[]): Column[] {
  return zonesHere(display).map((zone) => ({
    zone,
    label: zoneLabel(zone, display.using.side),
    rows: list.filter((row) => row.zone === zone && shown.includes(row.id)),
  }));
}

export function moved(list: WhatShows[], id: CapsuleId, zone: CapsuleZone, index: number, shown: CapsuleId[], zones: CapsuleZone[]): WhatShows[] {
  const moving = list.find((row) => row.id === id);
  if (!moving) return list;
  const rest = list.filter((row) => row.id !== id);
  const there = rest.filter((row) => row.zone === zone && shown.includes(row.id));
  const before = there[Math.max(0, index)];
  const at = before ? rest.indexOf(before) : rest.length;
  const next = [...rest.slice(0, at), zone === moving.zone ? moving : { ...moving, zone, saved: zone }, ...rest.slice(at)];
  const rank = (row: WhatShows) => {
    const found = zones.indexOf(row.zone);
    return found < 0 ? zones.length : found;
  };
  return next.map((row, position) => ({ row, position })).sort((a, b) => rank(a.row) - rank(b.row) || a.position - b.position).map(({ row }) => row);
}

export function neighbour(columns: Column[], row: WhatShows, step: -1 | 1): Column | null {
  const from = columns.findIndex((column) => column.zone === row.zone);
  for (let index = from + step; index >= 0 && index < columns.length; index += step) {
    if (zonesOf(row).includes(columns[index].zone)) return columns[index];
  }
  return null;
}

export function sameOrder(a: WhatShows[], b: WhatShows[]): boolean {
  return a.map(({ id, zone }) => `${id}:${zone}`).join() === b.map(({ id, zone }) => `${id}:${zone}`).join();
}

export function widgetsOf(list: WhatShows[]): Widgets {
  return list.map(({ id, enabled, saved }) => ({ id, enabled, ...(saved && { zone: saved }) }));
}
