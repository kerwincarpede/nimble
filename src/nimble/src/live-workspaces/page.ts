export type SharedPage = "layout" | "bar" | "focus" | "keys" | "rules" | "events";

export type Page =
  | { kind: "displays"; display: string | null; part?: "bar" }
  | { kind: "workspace"; workspace: string; index: number }
  | { kind: SharedPage };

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
