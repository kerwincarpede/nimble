import type { RuleSource } from "../runtime/api";

export type SharedPage = "layout" | "themes" | "widgets" | "keys" | "rules" | "events" | "mouse";

export type Page =
  | { kind: "displays"; display: string | null; part?: "bar" }
  | { kind: "workspace"; workspace: string; index: number }
  | { kind: Exclude<SharedPage, "themes" | "widgets" | "rules"> }
  | { kind: "rules"; from?: RuleSource }
  | { kind: "themes"; display?: string }
  | { kind: "widgets"; display?: string; open?: WidgetSetup };

/** A widget with its own settings, set up once for every display. */
export type WidgetSetup = "aiUsage" | "github";

export const DISPLAYS: Page = { kind: "displays", display: null };

export const TITLE_ID = "ws-page-title";
export const DISPLAY_BAR_ID = "ws-display-bar";
export const GUIDE_ID = "ws-guide-title";

export function pageKey(page: Page): string {
  return page.kind === "workspace" ? `workspace ${page.workspace}` : page.kind;
}

export function plural(count: number, one: string, many = `${one}s`): string {
  return `${count} ${count === 1 ? one : many}`;
}

export function focusOn(id: string) {
  const element = document.getElementById(id);
  if (id !== TITLE_ID) element?.scrollIntoView?.({ block: "nearest" });
  element?.focus({ preventScroll: true });
}

export function hasUnfinishedWork(): boolean {
  return hasStartedWork() || !!document.querySelector('.ws-page [role="dialog"]');
}

export function hasStartedWork(): boolean {
  return !!document.querySelector("[data-unfinished]");
}

export function leaveOpenPage(page = ".wp-main"): boolean {
  const focused = document.activeElement;
  if (!(focused instanceof HTMLElement) || !focused.closest(page)) return false;
  focused.blur();
  return true;
}
