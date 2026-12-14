import { emit, listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { forget, remember, remembered } from "../../leader/storage";
import type { Appearance } from "./themes";
import { themeWallpaper } from "./wallpapers";

const KEY = "nimble.themeWallpaper";
export const WALLPAPER_EVENT = "theme://wallpaper";

/**
 * The appearance of the theme wallpaper last chosen in Nimble, which bar and
 * panel ink follow; undefined when none was chosen, so the system light or
 * dark appearance decides.
 */
export function wallpaperAppearance(): Appearance | undefined {
  return themeWallpaper(remembered(KEY))?.appearance;
}

/** Remembers the wallpaper the user chose and tells every bar. */
export function chooseWallpaper(id: string | null) {
  if (id && themeWallpaper(id)) remember(KEY, id);
  else forget(KEY);
  emit(WALLPAPER_EVENT, id).catch(() => {});
}

/** Follows the chosen wallpaper's appearance, in this window and others. */
export function useWallpaperAppearance(): Appearance | undefined {
  const [appearance, setAppearance] = useState(wallpaperAppearance);
  useEffect(() => {
    const update = () => setAppearance(wallpaperAppearance());
    const unlisten = listen(WALLPAPER_EVENT, update).catch(() => () => {});
    window.addEventListener("storage", update);
    return () => {
      window.removeEventListener("storage", update);
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, []);
  return appearance;
}

/** The ID of the theme wallpaper last chosen in Nimble. */
export function chosenWallpaper(): string | null {
  const id = remembered(KEY);
  return themeWallpaper(id) ? id : null;
}
