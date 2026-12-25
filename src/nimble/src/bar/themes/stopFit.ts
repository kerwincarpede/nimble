export type Gave = "date" | "figures" | "hot" | "low";

export interface StopSide {
  room: number;
  bare: number;
  date: number;
  figures: number;
  hot: number;
  low: number;
  squeezed: number;
  pinched: number;
}

export interface StopFit {
  gave: Gave[];
  squeeze: number;
}

export interface MessagePlace {
  side: "left" | "right";
  room: number;
  makeWay: boolean;
}

export const MOST_SQUEEZE = 3;

const inHalves = (length: number, most: number) => Math.min(most, Math.ceil(length * 2) / 2);

const GIVES: readonly Gave[] = ["date", "figures", "hot", "low"];

function fitSide(side: StopSide, mostPinch: number): StopFit & { pinch: number } {
  let gave: Gave[] = [];
  let squeeze = 0;
  let pinch = 0;
  for (let count = 0; count <= GIVES.length; count += 1) {
    gave = GIVES.slice(0, count);
    let over = side.bare - side.room;
    for (const name of GIVES.slice(count)) over += side[name];
    squeeze = over > 0 && side.squeezed ? inHalves(over / side.squeezed, MOST_SQUEEZE) : 0;
    over -= squeeze * side.squeezed;
    pinch = over > 0 && count > 0 && side.pinched ? inHalves(over / side.pinched, mostPinch) : 0;
    if (over - pinch * side.pinched <= 0) break;
  }
  return { gave, squeeze, pinch };
}

export function stopRoom(sides: StopSide[], mostPinch: number): { fits: StopFit[]; pinch: number } {
  const fits = sides.map((side) => fitSide(side, mostPinch));
  return { fits: fits.map(({ gave, squeeze }) => ({ gave, squeeze })), pinch: Math.max(0, ...fits.map(({ pinch }) => pinch)) };
}

export function placeMessage(need: number, room: { left: number; right: number }, spare: { left: number; right: number }): MessagePlace {
  const sides = ["right", "left"] as const;
  const free = sides.find((side) => room[side] >= need);
  if (free) return { side: free, room: room[free], makeWay: false };
  const whole = (side: "left" | "right") => room[side] + spare[side];
  const side = sides.find((name) => whole(name) >= need) ?? (whole("left") > whole("right") ? "left" : "right");
  return { side, room: whole(side), makeWay: spare[side] > 0 };
}
