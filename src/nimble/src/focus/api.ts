import { invoke } from "@tauri-apps/api/core";
import type { HighlightSupport } from "./highlight";

export type HighlightRequest = { kind: "support" };

export interface HighlightResults {
  support: HighlightSupport;
}

export function highlight<K extends HighlightRequest["kind"]>(request: Extract<HighlightRequest, { kind: K }>): Promise<HighlightResults[K]> {
  return invoke<HighlightResults[K]>("highlight_request", { request });
}
