import type { ThemeAccent } from "./highlight";

export function accentNow(accent: ThemeAccent): string {
  return getComputedStyle(document.documentElement).colorScheme === "dark" ? accent.dark : accent.light;
}
