import { forget, remember, remembered } from "../leader/storage";
import type { NamedWorkspace } from "./api";
import { chordsFor } from "./keyBindings";
import type { Page } from "./page";
import type { TilingSettings } from "./tiling";

const HIDDEN_KEY = "nimble.workspaces.guideHidden";
const FOCUS_KEY = "nimble.workspaces.guideFocus";

export function guideHidden() {
  return remembered(HIDDEN_KEY) === "true";
}

export function setGuideHidden(hidden: boolean) {
  if (hidden) remember(HIDDEN_KEY, "true");
  else forget(HIDDEN_KEY);
}

export function noteFocusSeen() {
  remember(FOCUS_KEY, "true");
}

export interface GuideStep { title: string; done: boolean; open: Page | "create" }

export function guideSteps(rows: NamedWorkspace[], tiling: TilingSettings | null, macos: boolean, barOn: boolean, bar = macos, highlightOn = false): GuideStep[] {
  const first = rows[0];
  return [
    { title: "Make a Workspace", done: rows.length > 0, open: "create" },
    ...(macos ? [{ title: "Give it keys", done: rows.some((row) => chordsFor(tiling, { kind: "switch", workspace: row.name }).length > 0), open: { kind: "keys" } as Page }] : []),
    { title: "Choose its display", done: rows.some((row) => row.displays.length > 0), open: first ? { kind: "workspace", workspace: first.name, index: 0 } : "create" },
    ...(bar ? [{ title: "Show the bar", done: barOn, open: { kind: "themes" } as Page }] : []),
    { title: "Pick a theme and window focus", done: highlightOn || remembered(FOCUS_KEY) === "true", open: { kind: "themes" } },
  ];
}
