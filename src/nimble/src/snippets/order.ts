import type { Snippet } from "./api";

export type SnippetOrder = "recent" | "name";

const names = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

export function inOrder(snippets: Snippet[], order: SnippetOrder, recent: string[]): Snippet[] {
  const byName = [...snippets].sort((one, other) => names.compare(one.name, other.name));
  if (order === "name" || !recent.length) return byName;
  const used = new Map(recent.map((name, place) => [name, place]));
  const place = ({ name }: Snippet) => used.get(name) ?? recent.length;
  return byName.sort((one, other) => place(one) - place(other));
}
