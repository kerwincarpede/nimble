export interface TideSide {
  room: number;
  width: number;
  date: number;
  figures: number;
  alerts: number;
  battery: number;
  dividers: number;
  slots: number;
  message: number;
}

export type Gone = "date" | "figures" | "message" | "space" | "close" | "text" | "alerts" | "battery";

const ORDER: readonly Gone[] = ["date", "figures", "message", "space", "close", "text", "alerts", "battery"];
const LEAST_MESSAGE = 76;
const MESSAGE_ICON = 28;
export const TIGHTER = 4;

function width(side: TideSide, gone: readonly Gone[]) {
  const message = gone.includes("text") ? MESSAGE_ICON : gone.includes("message") ? LEAST_MESSAGE : side.message;
  return side.width + Math.min(side.message, message)
    - (gone.includes("date") ? side.date : 0)
    - (gone.includes("figures") ? side.figures : 0)
    - (gone.includes("space") ? TIGHTER * side.dividers : 0)
    - (gone.includes("close") ? TIGHTER * side.slots : 0)
    - (gone.includes("alerts") ? side.alerts : 0)
    - (gone.includes("battery") ? side.battery : 0);
}

export function tideRoom(sides: readonly TideSide[]): Gone[] {
  for (let count = 0; count < ORDER.length; count += 1) {
    const gone = ORDER.slice(0, count);
    if (sides.every((side) => width(side, gone) <= side.room)) return gone;
  }
  return [...ORDER];
}

export function noticeRoom(side: TideSide, gone: readonly Gone[], workspaces: number, wanted: number) {
  const free = side.room - width(side, gone) + workspaces;
  return Math.max(0, Math.min(wanted, Math.floor(free)));
}
