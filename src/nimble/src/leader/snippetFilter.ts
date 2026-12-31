export interface SnippetChoice {
  name: string;
  text: string;
  apps: string[];
}

export interface SnippetGroup {
  title: string;
  snippets: SnippetChoice[];
}

export interface SnippetSelector {
  groups: SnippetGroup[];
  elsewhere: SnippetChoice[];
  total: number;
  problem: string | null;
}

interface Searchable {
  name: string;
  text: string;
  apps: string[];
}

const PREVIEW_LENGTH = 120;
const SHORTEST_ABBREVIATION = 2;

export function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

const folded = new WeakMap<Searchable, { name: string; words: string[]; everything: string }>();

function foldedOf(snippet: Searchable) {
  let known = folded.get(snippet);
  if (!known) {
    const name = fold(snippet.name);
    known = { name, words: name.split(/[^\p{L}\p{N}]+/u).filter(Boolean), everything: [name, fold(snippet.text), ...snippet.apps.map(fold)].join("\n") };
    folded.set(snippet, known);
  }
  return known;
}

function abbreviates(wanted: string, words: string[]): boolean {
  return words.some((word, first) => {
    if (word[0] !== wanted[0]) return false;
    const letters = words.slice(first).join("");
    let at = 0;
    for (const letter of letters) if (letter === wanted[at]) at += 1;
    return at >= wanted.length;
  });
}

function closeness(snippet: Searchable, whole: string, wanted: string[]): number | null {
  const { name, words, everything } = foldedOf(snippet);
  if (name.startsWith(whole)) return 0;
  if (wanted.every((part) => words.some((word) => word.startsWith(part)))) return 1;
  if (wanted.every((part) => name.includes(part))) return 2;
  if (wanted.every((part) => everything.includes(part))) return 3;
  if (wanted.length === 1 && whole.length >= SHORTEST_ABBREVIATION && abbreviates(whole, words)) return 4;
  return null;
}

export function matching<T extends Searchable>(snippets: T[], filter: string): T[] {
  const whole = fold(filter.trim());
  if (!whole) return snippets;
  const wanted = whole.split(/\s+/);
  return snippets
    .flatMap((snippet) => {
      const close = closeness(snippet, whole, wanted);
      return close === null ? [] : [{ snippet, close }];
    })
    .sort((one, other) => one.close - other.close)
    .map(({ snippet }) => snippet);
}

export function filterGroups(groups: SnippetGroup[], filter: string): SnippetGroup[] {
  if (!filter.trim()) return groups;
  return groups.flatMap(({ title, snippets }) => {
    const found = matching(snippets, filter);
    return found.length ? [{ title, snippets: found }] : [];
  });
}

export function preview(text: string): string {
  return text.replace(/\s+/g, " ").trim().slice(0, PREVIEW_LENGTH);
}

const TYPED: Record<string, string> = {
  Space: " ",
  NumpadDecimal: ".",
  NumpadAdd: "+",
  NumpadSubtract: "-",
  NumpadMultiply: "*",
  NumpadDivide: "/",
  NumpadEqual: "=",
};

export function typedBy(key: string): string | null {
  if (TYPED[key]) return TYPED[key];
  const digit = /^Numpad(\d)$/.exec(key);
  if (digit) return digit[1];
  return [...key].length === 1 ? key : null;
}
