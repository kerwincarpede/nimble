/**
 * Theme wallpapers, drawn in code so they need no image files and stay sharp
 * at any size. Each one is the prototype's SVG: Monolith's from
 * `gemini-monolith` (gemini/data.js `wallpaperSvg`), Ember's from
 * `opus-ember` (opus/data.js `WALL`). The art keeps its own viewBox and is
 * cropped to fill the display, as the prototypes' `slice` does.
 */
import { THEMES, type ThemeWallpaper } from "./themes";

interface Art { width: number; height: number; defs: string; body: string }

const grain = (id: string, frequency: number) =>
  `<filter id="${id}" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency="${frequency}" numOctaves="2" stitchTiles="stitch"/><feColorMatrix type="saturate" values="0"/></filter>`;

const stops = (list: [string, string, number?][]) =>
  list.map(([offset, color, opacity]) => `<stop offset="${offset}" stop-color="${color}"${opacity === undefined ? "" : ` stop-opacity="${opacity}"`}/>`).join("");

function obsidian(): Art {
  return {
    width: 1512, height: 982,
    defs: `<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">${stops([["0%", "#06070a"], ["50%", "#11151e"], ["100%", "#080a0f"]])}</linearGradient>`
      + `<linearGradient id="slab1" x1="0" y1="0" x2="0.85" y2="1">${stops([["0%", "#2a303f", 0.78], ["100%", "#090b10", 0.96]])}</linearGradient>`
      + `<linearGradient id="slab2" x1="1" y1="0" x2="0.2" y2="1">${stops([["0%", "#3a4154", 0.58], ["100%", "#0b0d13", 0.94]])}</linearGradient>`
      + `<radialGradient id="shaft" cx="50%" cy="4%" r="66%">${stops([["0%", "#e2e8f6", 0.18], ["46%", "#8b96b0", 0.07], ["100%", "#000000", 0]])}</radialGradient>`
      + grain("grain", 0.8),
    body: `<rect width="1512" height="982" fill="url(#bg)"/><rect width="1512" height="982" fill="url(#shaft)"/>`
      + `<polygon points="0,982 320,140 660,140 440,982" fill="url(#slab1)"/>`
      + `<polygon points="560,982 810,105 1185,105 980,982" fill="url(#slab2)"/>`
      + `<polygon points="1080,982 1280,205 1512,205 1512,982" fill="url(#slab1)" opacity="0.78"/>`
      + `<line x1="320" y1="140" x2="0" y2="982" stroke="#eef2fb" stroke-opacity="0.18" stroke-width="1.3"/>`
      + `<line x1="810" y1="105" x2="560" y2="982" stroke="#eef2fb" stroke-opacity="0.22" stroke-width="1.3"/>`
      + `<line x1="1280" y1="205" x2="1080" y2="982" stroke="#eef2fb" stroke-opacity="0.15" stroke-width="1.1"/>`
      + `<rect width="1512" height="982" filter="url(#grain)" opacity="0.028"/>`,
  };
}

function limestone(): Art {
  const shadow = (points: string, opacity: number) => `<polygon points="${points}" fill="#182032" fill-opacity="${opacity}" filter="url(#sh)"/>`;
  const seam = (x1: number, y1: number, x2: number, y2: number, color: string, opacity: number, width: number) =>
    `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${color}" stroke-opacity="${opacity}" stroke-width="${width}"/>`;
  return {
    width: 1512, height: 982,
    defs: `<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">${stops([["0%", "#eceff4"], ["52%", "#dce1eb"], ["100%", "#cad1df"]])}</linearGradient>`
      + `<linearGradient id="p1" x1="0" y1="0" x2="0.9" y2="1">${stops([["0%", "#ffffff", 0.94], ["68%", "#e4e8f1", 0.82], ["100%", "#c3cbd9", 0.7]])}</linearGradient>`
      + `<linearGradient id="p2" x1="0.1" y1="0" x2="0.85" y2="1">${stops([["0%", "#fafbfd", 0.92], ["65%", "#d8dee9", 0.78], ["100%", "#b5bfcf", 0.65]])}</linearGradient>`
      + `<radialGradient id="sun" cx="22%" cy="10%" r="60%">${stops([["0%", "#ffffff", 0.82], ["100%", "#eceff4", 0]])}</radialGradient>`
      + `<filter id="sh" x="-15%" y="-15%" width="140%" height="140%"><feGaussianBlur stdDeviation="24"/></filter>`
      + grain("grain", 0.85),
    body: `<rect width="1512" height="982" fill="url(#bg)"/><rect width="1512" height="982" fill="url(#sun)"/>`
      + shadow("44,982 324,148 666,148 464,982", 0.08)
      + `<polygon points="0,982 280,120 622,120 420,982" fill="url(#p1)"/>`
      + shadow("602,982 864,108 1254,108 1054,982", 0.085)
      + `<polygon points="560,982 820,80 1212,80 1012,982" fill="url(#p2)"/>`
      + shadow("1126,982 1354,226 1536,226 1536,982", 0.07)
      + `<polygon points="1090,982 1320,200 1512,200 1512,982" fill="url(#p1)" opacity="0.88"/>`
      + seam(280, 120, 0, 982, "#ffffff", 0.95, 1.6)
      + seam(622, 120, 420, 982, "#182032", 0.09, 1.2)
      + seam(820, 80, 560, 982, "#ffffff", 0.95, 1.6)
      + seam(1212, 80, 1012, 982, "#182032", 0.1, 1.2)
      + seam(1320, 200, 1090, 982, "#ffffff", 0.88, 1.4)
      + `<rect width="1512" height="982" filter="url(#grain)" opacity="0.032"/>`,
  };
}

/** One ridge of dune: the sum of two sines across the 1600-wide art. */
export function dune(y: number, amp: number, phase: number, fill: string, k = 1): string {
  let d = `M0 ${y}`;
  for (let x = 0; x <= 1600; x += 40) {
    const yy = y + Math.sin((x / 1600) * Math.PI * 2 * k + phase) * amp + Math.sin((x / 1600) * Math.PI * 5.3 + phase * 2) * amp * 0.28;
    d += ` L${x} ${yy.toFixed(1)}`;
  }
  return `<path d="${d} L1600 1000 L0 1000Z" fill="${fill}"/>`;
}

const streaks = (opacity: string, fill: string) =>
  `<g transform="skewX(-14)" opacity="${opacity}" fill="${fill}">${[0, 1, 2, 3, 4, 5].map((i) => `<rect x="${380 + i * 190}" y="0" width="${18 + (i % 3) * 14}" height="1000"/>`).join("")}</g>`;

const ridges = (fills: string[]) =>
  dune(600, 34, 0.4, fills[0], 1.2) + dune(680, 40, 2.2, fills[1], 0.9) + dune(760, 30, 4.1, fills[2], 1.4)
  + dune(850, 36, 1.3, fills[3], 1.1) + dune(930, 22, 3.2, fills[4], 1.6);

function dusk(): Art {
  return {
    width: 1600, height: 1000,
    defs: `<linearGradient id="sky" x1="0" x2="0" y1="0" y2="1">${stops([["0", "#140c09"], [".45", "#2a130b"], [".7", "#5a2414"], ["1", "#2a120a"]])}</linearGradient>`
      + `<radialGradient id="sun" cx=".45" cy=".4">${stops([["0", "#ffc27a"], [".7", "#f4a259"], ["1", "#e76f51"]])}</radialGradient>`
      + `<radialGradient id="glow">${stops([["0", "#f4a259", 0.35], ["1", "#e76f51", 0]])}</radialGradient>`,
    body: `<rect width="1600" height="1000" fill="url(#sky)"/><circle cx="1120" cy="620" r="420" fill="url(#glow)"/><circle cx="1120" cy="620" r="150" fill="url(#sun)"/>`
      + streaks(".06", "#ffd2a1") + ridges(["#3d1d10", "#2c140b", "#1f0e08", "#160a06", "#0f0705"]),
  };
}

function sandstone(): Art {
  return {
    width: 1600, height: 1000,
    defs: `<linearGradient id="sky" x1="0" x2="0" y1="0" y2="1">${stops([["0", "#fcf6ee"], [".6", "#f7e6d0"], ["1", "#f1d4b4"]])}</linearGradient>`
      + `<radialGradient id="sun">${stops([["0", "#fffaf2"], ["1", "#f7c894"]])}</radialGradient>`
      + `<radialGradient id="glow">${stops([["0", "#fbd7aa", 0.7], ["1", "#fbd7aa", 0]])}</radialGradient>`,
    body: `<rect width="1600" height="1000" fill="url(#sky)"/><circle cx="1120" cy="300" r="380" fill="url(#glow)"/><circle cx="1120" cy="300" r="120" fill="url(#sun)"/>`
      + streaks(".18", "#fff") + ridges(["#efd3b2", "#e8c299", "#ddae7f", "#d39a66", "#c9854f"]),
  };
}

const ART: Record<string, () => Art> = {
  "monolith-obsidian": obsidian,
  "monolith-limestone": limestone,
  "ember-dusk": dusk,
  "ember-noon": sandstone,
};

/** Every theme's wallpapers, by ID. */
export function themeWallpaper(id: unknown): ThemeWallpaper | null {
  if (typeof id !== "string") return null;
  for (const theme of Object.values(THEMES)) {
    const found = theme.wallpapers.find((wallpaper) => wallpaper.id === id);
    if (found) return found;
  }
  return null;
}

/**
 * The wallpaper as a standalone SVG of `width` by `height` pixels: the
 * display's own resolution, so it is drawn for that display rather than
 * scaled from another.
 */
export function wallpaperSvg(id: string, width: number, height: number): string {
  const draw = ART[id];
  if (!draw) throw new Error(`No wallpaper called ${id}`);
  const art = draw();
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${art.width} ${art.height}" preserveAspectRatio="xMidYMid slice"><defs>${art.defs}</defs>${art.body}</svg>`;
}

/** A data URL for an `<img>`, such as a picker thumbnail. */
export function wallpaperUrl(id: string, width: number, height: number): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(wallpaperSvg(id, width, height))}`;
}

/** The file name the image for one display is kept under. */
export function wallpaperFile(id: string, width: number, height: number): string {
  return `${id}-${Math.round(width)}x${Math.round(height)}`;
}
