export interface SnippetChoice {
  name: string;
  text: string;
  apps: string[];
}

export interface SnippetGroup {
  title: string;
  snippets: SnippetChoice[];
  elsewhere?: boolean;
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
const EXCERPT_LENGTH = 600;
const SHORTEST_ABBREVIATION = 2;

export function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

interface Word {
  text: string;
  at: number;
}

const folded = new WeakMap<Searchable, { name: string; words: Word[]; everything: string }>();

function foldedOf(snippet: Searchable) {
  let known = folded.get(snippet);
  if (!known) {
    const name = fold(snippet.name);
    const words = [...name.matchAll(/[\p{L}\p{N}]+/gu)].map(({ 0: text, index }) => ({ text, at: index }));
    known = { name, words, everything: [name, fold(snippet.text), ...snippet.apps.map(fold)].join("\n") };
    folded.set(snippet, known);
  }
  return known;
}

function abbreviated(wanted: string, words: Word[]): number[] | null {
  for (const [first, word] of words.entries()) {
    if (word.text[0] !== wanted[0]) continue;
    const letters: number[] = [];
    for (const { text, at } of words.slice(first)) {
      for (let index = 0; index < text.length; index += 1) if (text[index] === wanted[letters.length]) letters.push(at + index);
    }
    if (letters.length >= wanted.length) return letters;
  }
  return null;
}

enum Close {
  StartsName,
  StartsWords,
  InName,
  InText,
  Abbreviates,
}

function closeness(snippet: Searchable, whole: string, wanted: string[]): Close | null {
  const { name, words, everything } = foldedOf(snippet);
  if (name.startsWith(whole)) return Close.StartsName;
  if (wanted.every((part) => words.some((word) => word.text.startsWith(part)))) return Close.StartsWords;
  if (wanted.every((part) => name.includes(part))) return Close.InName;
  if (wanted.every((part) => everything.includes(part))) return Close.InText;
  if (wanted.length === 1 && whole.length >= SHORTEST_ABBREVIATION && abbreviated(whole, words)) return Close.Abbreviates;
  return null;
}

function ranked<T extends Searchable>(snippets: T[], whole: string): { snippet: T; close: Close }[] {
  const wanted = whole.split(/\s+/);
  return snippets
    .flatMap((snippet) => {
      const close = closeness(snippet, whole, wanted);
      return close === null ? [] : [{ snippet, close }];
    })
    .sort((one, other) => one.close - other.close);
}

export function matching<T extends Searchable>(snippets: T[], filter: string): T[] {
  const whole = fold(filter.trim());
  return whole ? ranked(snippets, whole).map(({ snippet }) => snippet) : snippets;
}

const strength = (close: Close) => Math.max(close, Close.StartsWords);

export function filterGroups(groups: SnippetGroup[], filter: string): SnippetGroup[] {
  const whole = fold(filter.trim());
  if (!whole) return groups;
  return groups
    .flatMap(({ title, snippets }) => {
      const found = ranked(snippets, whole);
      return found.length ? [{ title, found }] : [];
    })
    .sort((one, other) => strength(one.found[0].close) - strength(other.found[0].close))
    .map(({ title, found }) => ({ title, snippets: found.map(({ snippet }) => snippet) }));
}

export function searched({ groups, elsewhere }: SnippetSelector, filter: string): SnippetGroup[] {
  const here = filterGroups(groups, filter);
  const others = fold(filter.trim()) ? matching(elsewhere, filter) : [];
  return others.length ? [...here, { title: "Other apps", snippets: others, elsewhere: true }] : here;
}

export type Mark = [from: number, to: number];

function originalPlaces(name: string): Mark[] {
  const places: Mark[] = [];
  let at = 0;
  for (const letter of name) {
    const end = at + letter.length;
    const units = fold(letter).length;
    if (units) for (let unit = 0; unit < units; unit += 1) places.push([at, end]);
    else if (places.length) places[places.length - 1][1] = end;
    at = end;
  }
  return places;
}

function foldedMarks(snippet: Searchable, whole: string): Mark[] {
  const wanted = whole.split(/\s+/);
  const { name, words } = foldedOf(snippet);
  const close = closeness(snippet, whole, wanted);
  if (close === null) return [];
  if (close === Close.StartsName) return [[0, whole.length]];
  if (close === Close.Abbreviates) return (abbreviated(whole, words) ?? []).map((at) => [at, at + 1]);
  return wanted.flatMap((part): Mark[] => {
    const at = words.find(({ text }) => text.startsWith(part))?.at ?? name.indexOf(part);
    return at < 0 ? [] : [[at, at + part.length]];
  });
}

export function marksOf(snippet: Searchable, filter: string): Mark[] {
  const whole = fold(filter.trim());
  if (!whole) return [];
  const found = foldedMarks(snippet, whole);
  if (!found.length) return [];
  const places = originalPlaces(snippet.name);
  const joined: Mark[] = [];
  for (const [from, to] of found.sort(([one], [other]) => one - other)) {
    const start = places[from][0];
    const end = places[to - 1][1];
    const last = joined[joined.length - 1];
    if (last && start <= last[1]) last[1] = Math.max(last[1], end);
    else joined.push([start, end]);
  }
  return joined;
}

export function appsLabel(apps: string[]): string {
  return apps.length > 1 ? `${apps[0]} +${apps.length - 1}` : apps[0] ?? "";
}

export function preview(text: string): string {
  return text.replace(/\s+/g, " ").trim().slice(0, PREVIEW_LENGTH);
}

export function excerpt(text: string): string {
  return text.slice(0, EXCERPT_LENGTH).replace(/\s+$/, "").replace(/^\s*\n/, "").replace(/\n(\s*\n){2,}/g, "\n\n");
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
