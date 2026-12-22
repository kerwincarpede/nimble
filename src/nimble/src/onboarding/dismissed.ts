import { forget, remember, remembered } from "../leader/storage";

export const SETUP_DISMISSED_KEY = "nimble.setupDismissed";
const ROUTE_KEY = "nimble.setupRoute";
const RESUME_KEY = "nimble.setupResume";
const TILE_LATER_KEY = "nimble.setupTileLater";
const IN_FRONT_KEY = "nimble.setupInFront";

export function setupDismissed(): boolean {
  return remembered(SETUP_DISMISSED_KEY) === "1";
}

export function dismissSetup() {
  remember(SETUP_DISMISSED_KEY, "1");
  forget(RESUME_KEY);
}

export function resumeAtDone(steps: boolean) {
  remember(RESUME_KEY, steps ? "steps" : "1");
}

export function rememberSetupRoute(route: "quick" | "custom") {
  remember(ROUTE_KEY, route);
}

export function setupRoute(): "quick" | "custom" | null {
  const route = remembered(ROUTE_KEY);
  return route === "quick" || route === "custom" ? route : null;
}

export function setupResumes(): boolean {
  return remembered(RESUME_KEY) !== null;
}

export function resumesWithSteps(): boolean {
  return remembered(RESUME_KEY) === "steps";
}

export function tileLater(wanted: boolean) {
  if (wanted) remember(TILE_LATER_KEY, "1");
  else forget(TILE_LATER_KEY);
}

export function tilesLater(): boolean {
  return remembered(TILE_LATER_KEY) === "1";
}

/** macOS restarts Nimble in the background, so setup brings its window to the front when it opens again. */
export function openInFrontNextTime(wanted: boolean) {
  if (wanted) remember(IN_FRONT_KEY, "1");
  else forget(IN_FRONT_KEY);
}

export function opensInFront(): boolean {
  return remembered(IN_FRONT_KEY) === "1";
}
