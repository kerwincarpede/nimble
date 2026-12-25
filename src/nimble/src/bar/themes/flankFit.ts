export const GIVES = [
  "space", "app", "date", "figures", "meters", "hot", "low",
  "teams", "github", "bluetooth", "network", "volume", "ai", "memory", "cpu", "battery", "frontApp",
] as const;

export type Given = typeof GIVES[number];

export const BEFORE_WORKSPACES = GIVES.indexOf("hot");

export interface FlankSide {
  room: number;
  needs: (count: number) => number;
  workspaces: (most: number) => number;
}

export interface FlankFit {
  most: number;
  given: number[];
}

const firstThatFits = ({ room, needs, workspaces }: FlankSide, most: number, from: number, to: number) => {
  for (let count = from; count <= to; count += 1) if (needs(count) + workspaces(most) <= room) return count;
  return null;
};

export function flankRoom(sides: readonly FlankSide[], most: number): FlankFit {
  const least = Math.min(2, most);
  for (let shown = most; shown >= least; shown -= 1) {
    const given = sides.map((side) => firstThatFits(side, shown, 0, BEFORE_WORKSPACES));
    if (given.every((count) => count !== null)) return { most: shown, given: given as number[] };
  }
  return { most: least, given: sides.map((side) => firstThatFits(side, least, 0, GIVES.length) ?? GIVES.length) };
}
