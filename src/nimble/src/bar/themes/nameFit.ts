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
  hot: number;
}

export type Dropped = "tight" | "date" | "values" | "hot";

export interface NameFit {
  names: boolean;
  dropped: Dropped[];
}

export interface NameRoom {
  sides: NameFit[];
  lead: number;
  front: number;
}

const LEAST_NAME = 58;
const LEAST_LEAD = 64;
const LEAST_FRONT = 34;
const FAIR_FRONT = 96;
const TIGHTER = 8;
const DROPS: readonly Dropped[] = ["tight", "date", "values", "hot"];
const FOR_NAMES = DROPS.indexOf("values");

const total = (numbers: number[]) => numbers.reduce((sum, number) => sum + number, 0);
const bareWidth = (slots: NamedSlot[]) => total(slots.map(({ bare }) => bare));

function saved(side: NameSide, dropped: readonly Dropped[]) {
  return total(dropped.map((name) => name === "tight" ? TIGHTER * side.slots.length : side[name]));
}

function fitSide(side: NameSide): NameFit {
  const bare = bareWidth(side.slots);
  const named = bare + total(side.slots.map(({ name }) => Math.min(name, LEAST_NAME))) + Math.min(side.front, FAIR_FRONT);
  const led = bare + Math.min(Math.max(0, ...side.slots.map(({ name }) => name)), LEAST_LEAD) + Math.min(side.front, LEAST_FRONT);
  for (let count = 0; count <= FOR_NAMES; count += 1) {
    const dropped = DROPS.slice(0, count);
    if (named <= side.room + saved(side, dropped)) return { names: true, dropped };
  }
  for (let count = 0; count < DROPS.length; count += 1) {
    const dropped = DROPS.slice(0, count);
    if (led <= side.room + saved(side, dropped)) return { names: false, dropped };
  }
  return { names: false, dropped: [...DROPS] };
}

export function nameRoom(sides: NameSide[]): NameRoom {
  const fits = sides.map(fitSide);
  let lead = 0;
  let front = Infinity;
  sides.forEach((side, index) => {
    const { names, dropped } = fits[index];
    const room = side.room + saved(side, dropped);
    const shown = names ? total(side.slots.map(({ name }) => name)) : side.slots.find(({ current }) => current)?.name ?? 0;
    const fairFront = Math.min(side.front, names ? FAIR_FRONT : LEAST_FRONT);
    if (side.front) front = Math.max(fairFront, room - bareWidth(side.slots) - shown);
    const current = side.slots.find((slot) => slot.current);
    if (!current) return;
    const others = names ? total(side.slots.filter((slot) => slot !== current).map(({ name }) => Math.min(name, LEAST_NAME))) : 0;
    const width = Math.min(current.name, Math.max(0, room - bareWidth(side.slots) - others - fairFront));
    lead = current.bare + width - (dropped.includes("tight") ? TIGHTER : 0);
  });
  return { sides: fits, lead: Math.floor(lead), front: Math.floor(front) };
}
