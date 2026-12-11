import type { MainZones, PeekSide, SideAmounts, SidePlacement } from "./scrolling";

export const SIDE_PLACEMENTS: { value: SidePlacement; label: string; text: string }[] = [
  { value: "leading", label: "Show their left side", text: "Tucked on the left, off the edge on the right." },
  { value: "edge", label: "Run off the edge", text: "The left window shows its right side." },
  { value: "fit", label: "Fit the space", text: "Resized so you see all of them." },
];

const PORTRAIT_TEXT: Partial<Record<SidePlacement, string>> = {
  leading: "Tucked above, off the edge below, so both show their top.",
  edge: "The window above still tucks, so nothing goes off the top.",
};

export function sidePlacementText(sides: SidePlacement, portrait: boolean): string | undefined {
  return (portrait ? PORTRAIT_TEXT[sides] : undefined) ?? SIDE_PLACEMENTS.find(({ value }) => value === sides)?.text;
}

export const MAIN_AREAS: { value: MainZones; label: string }[] = [
  { value: "whole", label: "One window" },
  { value: "top-and-bottom", label: "Top and bottom" },
  { value: "halves", label: "Halves" },
  { value: "main-and-two", label: "Main and two" },
];

export const PEEK_SIDES: PeekSide[] = ["left", "right"];

export function sideName(side: PeekSide, portrait: boolean): string {
  if (portrait) return side === "left" ? "Above" : "Below";
  return side === "left" ? "Left" : "Right";
}

export function peekText({ left, right }: SideAmounts, portrait = false): string {
  if (left === right) return `${left}% on each side`;
  return portrait ? `${left}% above, ${right}% below` : `${left}% on the left, ${right}% on the right`;
}
