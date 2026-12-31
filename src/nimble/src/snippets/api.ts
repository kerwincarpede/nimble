import { invoke } from "@tauri-apps/api/core";

export const NEW_SNIPPET_EVENT = "snippets://new";

export interface Snippet {
  name: string;
  text: string;
  apps: string[];
}

export type SnippetRequest =
  | { kind: "load" }
  | { kind: "save"; previous: string | null; snippet: Snippet }
  | { kind: "delete"; name: string }
  | { kind: "restore"; undo: unknown };

export interface SavedSnippets {
  snippets: Snippet[];
  recoveredFrom: string | null;
  recent?: string[];
  undo?: unknown;
}

export interface SnippetResults {
  load: SavedSnippets;
  save: SavedSnippets;
  delete: SavedSnippets;
  restore: SavedSnippets;
}

export function snippets(request: SnippetRequest): Promise<SavedSnippets> {
  return invoke<SavedSnippets>("snippets_request", { request });
}
