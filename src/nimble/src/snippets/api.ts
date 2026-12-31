import { invoke } from "@tauri-apps/api/core";

export interface Snippet {
  name: string;
  text: string;
  apps: string[];
}

export type SnippetRequest =
  | { kind: "load" }
  | { kind: "save"; previous: string | null; snippet: Snippet }
  | { kind: "delete"; name: string };

export interface SavedSnippets {
  snippets: Snippet[];
  recoveredFrom: string | null;
}

export interface SnippetResults {
  load: SavedSnippets;
  save: SavedSnippets;
  delete: SavedSnippets;
}

export function snippets(request: SnippetRequest): Promise<SavedSnippets> {
  return invoke<SavedSnippets>("snippets_request", { request });
}
