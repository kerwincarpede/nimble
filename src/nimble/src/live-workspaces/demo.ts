import type { WorkspaceLayout } from "./api";

export type DemoKind = WorkspaceLayout | "free" | "snap";
export type DemoWindow = "notes" | "terminal" | "messages";

export const DEMO_NAMES: Record<DemoWindow, string> = { notes: "Notes", terminal: "Terminal", messages: "Messages" };
export const DEMO_PAGES = ["Field notes", "Budget", "Reading list", "Trip plan"];
