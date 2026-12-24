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

function fitSide(side: StopSide, mostPinch: number): StopFit & { pinch: number } {
  const gave: Gave[] = [];
  let over = side.bare + side.date + side.figures + side.hot + side.low - side.room;
  let squeeze = 0;
  let pinch = 0;
  const give = (name: Gave) => {
    if (over <= 0) return;
    gave.push(name);
    over -= side[name];
  };
  give("date");
  give("figures");
  if (over > 0 && side.squeezed) {
    squeeze = inHalves(over / side.squeezed, MOST_SQUEEZE);
    over -= squeeze * side.squeezed;
  }
  give("hot");
  if (over > 0 && side.pinched) {
    pinch = inHalves(over / side.pinched, mostPinch);
    over -= pinch * side.pinched;
  }
  give("low");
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
