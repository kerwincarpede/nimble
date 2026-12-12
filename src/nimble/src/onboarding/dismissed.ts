import { forget, remember, remembered } from "../leader/storage";

export const SETUP_DISMISSED_KEY = "nimble.setupDismissed";
const RESUME_KEY = "nimble.setupResume";
const TILE_LATER_KEY = "nimble.setupTileLater";

export function setupDismissed(): boolean {
  return remembered(SETUP_DISMISSED_KEY) === "1";
}

export function dismissSetup() {
  remember(SETUP_DISMISSED_KEY, "1");
  forget(RESUME_KEY);
}

export function resumeAtDone() {
  remember(RESUME_KEY, "1");
}

export function setupResumes(): boolean {
  return remembered(RESUME_KEY) === "1";
}

export function tileLater(wanted: boolean) {
  if (wanted) remember(TILE_LATER_KEY, "1");
  else forget(TILE_LATER_KEY);
}

export function tilesLater(): boolean {
  return remembered(TILE_LATER_KEY) === "1";
}
