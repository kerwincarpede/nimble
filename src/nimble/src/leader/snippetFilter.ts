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
const LEAD_IN = 16;
const EXCERPT_LENGTH = 600;
const SHORTEST_ABBREVIATION = 2;

export function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

interface Word {
  text: string;
  at: number;
}

interface Folded {
  name: string;
  words: Word[];
  text: string;
  apps: string[];
}

const folded = new WeakMap<Searchable, Folded>();

function foldedOf(snippet: Searchable): Folded {
  let known = folded.get(snippet);
  if (!known) {
    const name = fold(snippet.name);
    const words = [...name.matchAll(/[\p{L}\p{N}]+/gu)].map(({ 0: text, index }) => ({ text, at: index }));
    known = { name, words, text: fold(snippet.text), apps: snippet.apps.map(fold) };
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
  Abbreviates,
  PartlyInName,
  Elsewhere,
}

function closeness(snippet: Searchable, whole: string, wanted: string[]): Close | null {
  const { name, words, text, apps } = foldedOf(snippet);
  if (name.startsWith(whole)) return Close.StartsName;
  if (wanted.every((part) => words.some((word) => word.text.startsWith(part)))) return Close.StartsWords;
  if (wanted.every((part) => name.includes(part))) return Close.InName;
  if (wanted.length === 1 && whole.length >= SHORTEST_ABBREVIATION && abbreviated(whole, words)) return Close.Abbreviates;
  if (!wanted.every((part) => name.includes(part) || text.includes(part) || apps.some((app) => app.includes(part)))) return null;
  return wanted.some((part) => name.includes(part)) ? Close.PartlyInName : Close.Elsewhere;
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

const named = (close: Close) => close <= Close.Abbreviates;
const strength = (close: Close) => Math.max(close, Close.StartsWords);

export function searched({ groups, elsewhere }: SnippetSelector, filter: string): SnippetGroup[] {
  const whole = fold(filter.trim());
  if (!whole) return groups;
  const rank = ({ title, snippets }: SnippetGroup) => ({ title, found: ranked(snippets, whole) });
  const here = groups.map(rank);
  const far = rank({ title: "Other apps", snippets: elsewhere });
  const pick = (from: ReturnType<typeof rank>[], wanted: (close: Close) => boolean) => from
    .map(({ title, found }) => ({ title, snippets: found.filter(({ close }) => wanted(close)).map(({ snippet }) => snippet) }))
    .filter(({ snippets }) => snippets.length);
  const best = ({ found }: ReturnType<typeof rank>) => found.length ? strength(found[0].close) : Infinity;
  const byName = pick([...[...here].sort((one, other) => best(one) - best(other) || 0), far], named);
  const others = pick([...here, far], (close) => !named(close));
  if (!byName.length || !others.length) return [...byName, ...others];
  return [...byName, { title: "Other matches", snippets: others.flatMap(({ snippets }) => snippets) }];
}

export type Mark = [from: number, to: number];

function originalPlaces(text: string, units = Infinity): Mark[] {
  const places: Mark[] = [];
  let at = 0;
  for (const letter of text) {
    if (places.length > units) break;
    const end = at + letter.length;
    const count = letter < "\x80" ? 1 : fold(letter).length;
    if (count) for (let unit = 0; unit < count; unit += 1) places.push([at, end]);
    else if (places.length) places[places.length - 1][1] = end;
    at = end;
  }
  return places;
}

function marksIn(text: string, found: Mark[]): Mark[] {
  if (!found.length) return [];
  const places = originalPlaces(text);
  const joined: Mark[] = [];
  for (const [from, to] of [...found].sort(([one], [other]) => one - other)) {
    const start = places[from][0];
    const end = places[to - 1][1];
    const last = joined[joined.length - 1];
    if (last && start <= last[1]) last[1] = Math.max(last[1], end);
    else joined.push([start, end]);
  }
  return joined;
}

const spans = (text: string, parts: string[]) => parts.flatMap((part): Mark[] => {
  const at = text.indexOf(part);
  return at < 0 ? [] : [[at, at + part.length]];
});

function nameSpans({ name, words }: Folded, whole: string, wanted: string[], close: Close): Mark[] {
  if (close === Close.StartsName) return [[0, whole.length]];
  if (close === Close.Abbreviates) return (abbreviated(whole, words) ?? []).map((at) => [at, at + 1]);
  return wanted.flatMap((part): Mark[] => {
    const word = words.find(({ text }) => text.startsWith(part));
    return word ? [[word.at, word.at + part.length]] : spans(name, [part]);
  });
}

function lineAround(text: string, foldedText: string, parts: string[]): string {
  const first = Math.min(...spans(foldedText, parts).map(([from]) => from));
  const at = originalPlaces(text, first)[first][0];
  const before = oneLine(text.slice(0, at));
  if (before.length <= LEAD_IN) return preview(text);
  const lead = text.slice(0, at).slice(-LEAD_IN);
  const word = lead.search(/\s\S/);
  const start = at - lead.length + (word < 0 ? 0 : word + 1);
  return `…${preview(text.slice(start, start + EXCERPT_LENGTH).replace(/^[\uDC00-\uDFFF]/, ""))}`;
}

export interface SnippetMatch {
  name: Mark[];
  app: string | null;
  line: string | null;
  marks: Mark[];
}

export function matchOf(snippet: Searchable, filter: string): SnippetMatch {
  const match: SnippetMatch = { name: [], app: null, line: null, marks: [] };
  const whole = fold(filter.trim());
  if (!whole) return match;
  const wanted = whole.split(/\s+/);
  const close = closeness(snippet, whole, wanted);
  if (close === null) return match;
  const known = foldedOf(snippet);
  match.name = marksIn(snippet.name, nameSpans(known, whole, wanted, close));
  if (named(close)) return match;
  const rest = wanted.filter((part) => !known.name.includes(part));
  const app = known.apps.findIndex((name) => rest.some((part) => name.includes(part)));
  const inText = rest.filter((part) => known.text.includes(part) && !(app >= 0 && known.apps[app].includes(part)));
  if (app >= 0) match.app = snippet.apps[app];
  if (inText.length) {
    match.line = lineAround(snippet.text, known.text, inText);
    match.marks = marksIn(match.line, spans(fold(match.line), inText));
  }
  return match;
}

export function appsLabel(apps: string[]): string {
  return apps.length > 1 ? `${apps[0]} +${apps.length - 1}` : apps[0] ?? "";
}

const oneLine = (text: string) => text
  .replace(/\s*\{cursor\}(?=[,.;:!?)\]])/g, "")
  .replace(/\{cursor\}/g, "")
  .replace(/\s+/g, " ")
  .replace(/(\p{L}) ([,;!?])(?= |$)/gu, "$1$2")
  .trim();

export function preview(text: string): string {
  return oneLine(text).slice(0, PREVIEW_LENGTH);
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
