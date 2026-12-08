export interface NotchOutline {
  width: number;
  height: number;
  corner: number;
  flare: number;
}

const ARC = 0.4477;

export function notchPath(canvasWidth: number, outline: NotchOutline, rise = 0): string {
  const { width, height } = outline;
  const corner = Math.min(outline.corner, width / 2, height);
  const flare = Math.min(outline.flare, height - corner);
  const left = (canvasWidth - width) / 2;
  const right = left + width;
  const bottom = rise + height;
  const at = (...points: number[]) => points.map((point) => +point.toFixed(2)).join(" ");
  return `path("${[
    `M${at(left - flare, 0)}`,
    `L${at(left - flare, rise)}`,
    `C${at(left - flare * ARC, rise, left, rise + flare * ARC, left, rise + flare)}`,
    `L${at(left, bottom - corner)}`,
    `C${at(left, bottom - corner * ARC, left + corner * ARC, bottom, left + corner, bottom)}`,
    `L${at(right - corner, bottom)}`,
    `C${at(right - corner * ARC, bottom, right, bottom - corner * ARC, right, bottom - corner)}`,
    `L${at(right, rise + flare)}`,
    `C${at(right, rise + flare * ARC, right + flare * ARC, rise, right + flare, rise)}`,
    `L${at(right + flare, 0)}`,
    "Z",
  ].join(" ")}")`;
}
