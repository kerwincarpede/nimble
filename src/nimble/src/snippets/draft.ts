import type { Snippet } from "./api";

export const MARKER = "{cursor}";
export const TODAY = "{today}";
export const FURTHEST_CURSOR = 5000;

const BLANK: Snippet = { name: "", text: "", apps: [] };

export interface SnippetDraft {
  id: number;
  previous: string | null;
  opened: Snippet | null;
  name: string;
  text: string;
  apps: string[];
  typing: string;
}

let counter = 0;

export function draftOf(snippet?: Snippet): SnippetDraft {
  counter += 1;
  const { name, text, apps } = snippet ?? BLANK;
  return { id: counter, previous: snippet?.name ?? null, opened: snippet ?? null, name, text, apps, typing: "" };
}

export function newDraft(start: Snippet): SnippetDraft {
  return { ...draftOf(start), previous: null };
}

export function unmarked(text: string): string {
  return text.split(MARKER).join("");
}

export function today(now = new Date()): string {
  const two = (part: number) => String(part).padStart(2, "0");
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
}

export function pasted(text: string): string {
  return unmarked(text).split(TODAY).join(today());
}

const sameApp = (one: string, other: string) => one.trim().toLowerCase() === other.trim().toLowerCase();

export function withApps(apps: string[], added: string[]): string[] {
  return added.reduce((all, app) => {
    const name = app.trim();
    return !name || all.some((other) => sameApp(other, name)) ? all : [...all, name];
  }, apps);
}

export function snippetOf({ name, text, apps, typing }: SnippetDraft): Snippet {
  return { name: name.trim(), text, apps: withApps([], [...apps, ...typing.split(",")]) };
}

export function sameSnippet(one: Snippet, other: Snippet): boolean {
  return one.name === other.name && one.text === other.text && one.apps.join("\n") === other.apps.join("\n");
}

export function edited(draft: SnippetDraft): boolean {
  const start = draft.opened ?? BLANK;
  return !sameSnippet(snippetOf(draft), { ...start, name: start.name.trim(), apps: withApps([], start.apps) });
}

export function blank(draft: SnippetDraft): boolean {
  return sameSnippet(snippetOf(draft), BLANK);
}

export function withMarker(text: string, start: number, end: number): { text: string; caret: number } {
  const before = unmarked(text.slice(0, start));
  const after = unmarked(text.slice(end));
  return { text: before + MARKER + after, caret: before.length + MARKER.length };
}

export function markers(text: string): number {
  return text.split(MARKER).length - 1;
}

export function cursorTooFar(text: string): boolean {
  if (markers(text) !== 1) return false;
  const after = text.slice(text.indexOf(MARKER) + MARKER.length).split(TODAY).join(today());
  return after.length > FURTHEST_CURSOR && [...after.normalize("NFC").replace(/\p{M}/gu, "")].length > FURTHEST_CURSOR;
}

export function copyName(name: string, saved: Snippet[]): string {
  const taken = new Set(saved.map((snippet) => snippet.name));
  const start = `${name} copy`;
  let copy = start;
  for (let number = 2; taken.has(copy); number += 1) copy = `${start} ${number}`;
  return copy;
}

export function nameProblem(draft: SnippetDraft, saved: Snippet[]): string | null {
  const name = draft.name.trim();
  if (!name) return "Give the snippet a name.";
  if (name !== draft.previous && saved.some((snippet) => snippet.name === name)) return "You already have a snippet with this name.";
  return null;
}

export function textProblem({ text }: SnippetDraft): string | null {
  return pasted(text).trim() ? null : "Give the snippet some text.";
}

export function reconciled(draft: SnippetDraft, saved: Snippet[]): SnippetDraft | null {
  if (draft.previous === null) return draft;
  const found = saved.find(({ name }) => name === draft.previous);
  if (!found) return edited(draft) ? draft : null;
  if (draft.opened && sameSnippet(found, draft.opened)) return draft;
  if (!edited(draft) || sameSnippet(snippetOf(draft), found)) return { ...draftOf(found), id: draft.id };
  return draft;
}
