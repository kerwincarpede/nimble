export interface SnippetChoice {
  name: string;
  text: string;
}

export interface SnippetGroup {
  title: string;
  snippets: SnippetChoice[];
}

export interface SnippetSelector {
  groups: SnippetGroup[];
  total: number;
}

const PREVIEW_LENGTH = 120;

export function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

export function filterGroups(groups: SnippetGroup[], filter: string): SnippetGroup[] {
  const wanted = fold(filter.trim());
  if (!wanted) return groups;
  return groups.flatMap(({ title, snippets }) => {
    const named = snippets.filter(({ name }) => fold(name).includes(wanted));
    const holding = snippets.filter((snippet) => !named.includes(snippet) && fold(snippet.text).includes(wanted));
    const found = [...named, ...holding];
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
