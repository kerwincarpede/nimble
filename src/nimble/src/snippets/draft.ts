import { fold } from "../leader/snippetFilter";
import type { Snippet } from "./api";

export const MARKER = "{cursor}";

export function unmarked(text: string): string {
  return text.split(MARKER).join("");
}

export interface SnippetDraft {
  previous: string | null;
  opened: Snippet | null;
  name: string;
  text: string;
  apps: string;
}

export function draftOf(snippet?: Snippet): SnippetDraft {
  return { previous: snippet?.name ?? null, opened: snippet ?? null, name: snippet?.name ?? "", text: snippet?.text ?? "", apps: snippet?.apps.join(", ") ?? "" };
}

export function snippetOf({ name, text, apps }: SnippetDraft): Snippet {
  return { name: name.trim(), text, apps: apps.split(",").map((app) => app.trim()).filter(Boolean) };
}

export function changed(draft: SnippetDraft, saved: Snippet[]): boolean {
  const before = saved.find(({ name }) => name === draft.previous) ?? draft.opened ?? { name: "", text: "", apps: [] };
  return JSON.stringify(snippetOf(draft)) !== JSON.stringify(snippetOf(draftOf(before)));
}

export function withMarker(text: string, start: number, end: number): { text: string; caret: number } {
  const before = unmarked(text.slice(0, start));
  const after = unmarked(text.slice(end));
  return { text: before + MARKER + after, caret: before.length + MARKER.length };
}

export function searched(saved: Snippet[], search: string): Snippet[] {
  const wanted = fold(search.trim());
  if (!wanted) return saved;
  const named = saved.filter(({ name }) => fold(name).includes(wanted));
  return [...named, ...saved.filter((snippet) => !named.includes(snippet) && fold([snippet.text, ...snippet.apps].join("\n")).includes(wanted))];
}
