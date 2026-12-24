export interface NamedSlot {
  bare: number;
  name: number;
  current: boolean;
}

export interface NameSide {
  room: number;
  slots: NamedSlot[];
  front: number;
  date: number;
  values: number;
}

export type Dropped = "none" | "date" | "values" | "tight";

export interface NameRoom {
  names: boolean;
  dropped: Dropped;
  lead: number;
  front: number;
}

const LEAST_NAME = 58;
const LEAST_LEAD = 64;
const LEAST_FRONT = 34;
const FAIR_FRONT = 96;
const TIGHTER = 8;
const DROPS: readonly Dropped[] = ["none", "date", "values", "tight"];
const NAMES_DROP: readonly Dropped[] = ["none", "date"];

const total = (numbers: number[]) => numbers.reduce((sum, number) => sum + number, 0);
const bareWidth = (slots: NamedSlot[]) => total(slots.map(({ bare }) => bare));

function saved(side: NameSide, dropped: Dropped) {
  const at = DROPS.indexOf(dropped);
  return (at > 0 ? side.date : 0) + (at > 1 ? side.values : 0) + (at > 2 ? TIGHTER * side.slots.length : 0);
}

export function nameRoom(sides: NameSide[]): NameRoom {
  const holdsNames = (dropped: Dropped) => sides.every((side) => (
    bareWidth(side.slots) + total(side.slots.map(({ name }) => Math.min(name, LEAST_NAME))) + Math.min(side.front, FAIR_FRONT) <= side.room + saved(side, dropped)
  ));
  const longest = Math.max(0, ...sides.flatMap(({ slots }) => slots.map(({ name }) => name)));
  const holdsLead = (dropped: Dropped) => sides.every((side) => (
    bareWidth(side.slots) + (side.slots.length ? Math.min(longest, LEAST_LEAD) : 0) + Math.min(side.front, LEAST_FRONT) <= side.room + saved(side, dropped)
  ));
  const named = NAMES_DROP.find(holdsNames);
  const names = named !== undefined;
  const dropped = named ?? DROPS.find(holdsLead) ?? "tight";
  let lead = 0;
  let front = Infinity;
  for (const side of sides) {
    const room = side.room + saved(side, dropped);
    const shown = names ? total(side.slots.map(({ name }) => name)) : side.slots.find(({ current }) => current)?.name ?? 0;
    const fairFront = Math.min(side.front, names ? FAIR_FRONT : LEAST_FRONT);
    if (side.front) front = Math.max(fairFront, room - bareWidth(side.slots) - shown);
    const current = side.slots.find((slot) => slot.current);
    if (!current) continue;
    const others = names ? total(side.slots.filter((slot) => slot !== current).map(({ name }) => Math.min(name, LEAST_NAME))) : 0;
    const width = Math.min(current.name, Math.max(0, room - bareWidth(side.slots) - others - fairFront));
    lead = current.bare + width - (dropped === "tight" ? TIGHTER : 0);
  }
  return { names, dropped, lead: Math.floor(lead), front: Math.floor(front) };
}
