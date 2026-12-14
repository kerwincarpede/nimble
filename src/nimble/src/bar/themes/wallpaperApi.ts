import { invoke } from "@tauri-apps/api/core";
import { wallpaperFile, wallpaperSvg } from "./wallpapers";

export interface WallpaperTargets {
  /** Use wallpaper works on this system; otherwise Save image is offered. */
  canSet: boolean;
  /** What Nimble sets lasts until the session restarts (Sway, Hyprland), so Save image is offered too. */
  untilRestart?: boolean;
  /** Each display's size in pixels, largest first. */
  displays: { width: number; height: number }[];
}

export function wallpaperTargets(): Promise<WallpaperTargets> {
  return invoke("theme_wallpaper_targets");
}

/** Keeps a drawn image in Nimble's wallpapers folder and returns its path. */
export function writeWallpaper(file: string, png: Uint8Array): Promise<string> {
  return invoke("theme_wallpaper_write", png, { headers: { "x-nimble-wallpaper": file } });
}

/** Sets the images as the desktop picture, each display taking the one drawn for its size. */
export function setWallpaper(paths: string[]): Promise<null> {
  return invoke("theme_wallpaper_use", { paths });
}

/** Asks where to save a copy; null when the user cancels. */
export function saveWallpaper(path: string, name: string): Promise<string | null> {
  return invoke("theme_wallpaper_save", { path, name });
}

/** Draws an SVG into a PNG at its own pixel size. */
export async function drawPng(svg: string, width: number, height: number): Promise<Uint8Array> {
  const image = new Image(width, height);
  image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("Couldn’t draw the wallpaper");
  context.drawImage(image, 0, 0, width, height);
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/png"));
  if (!blob) throw new Error("Couldn’t draw the wallpaper");
  return new Uint8Array(await blob.arrayBuffer());
}

/**
 * Draws the wallpaper once for each display size and keeps the images,
 * largest first. Without any display it draws one at 1920 × 1080.
 */
export async function prepareWallpaper(id: string, targets: WallpaperTargets, draw = drawPng): Promise<string[]> {
  const sizes = targets.displays.length ? targets.displays : [{ width: 1920, height: 1080 }];
  const paths: string[] = [];
  for (const { width, height } of sizes) {
    const png = await draw(wallpaperSvg(id, width, height), width, height);
    paths.push(await writeWallpaper(wallpaperFile(id, width, height), png));
  }
  return paths;
}
