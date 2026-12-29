import { useEffect, useState } from "react";
import { leader as request } from "./api";
import { filterGroups, typedBy, type SnippetGroup, type SnippetSelector } from "./snippetFilter";

interface State {
  session: string;
  filter: string;
  at: number;
  selector: SnippetSelector | null;
  error: string | null;
}

export interface SnippetsShown {
  filter: string;
  at: number;
  groups: SnippetGroup[];
  total: number | null;
  error: string | null;
  setFilter: (filter: string) => void;
  press: (key: string) => SnippetPress;
}

export type SnippetPress = { kind: "paste"; name: string } | { kind: "back" } | { kind: "close" } | { kind: "stay" } | { kind: "ignored" };

const blank = (session: string): State => ({ session, filter: "", at: 0, selector: null, error: null });

export function useSnippetSelector(session: string | null): SnippetsShown {
  const [state, setState] = useState<State>(() => blank(""));
  const wanted = session ?? "";
  const now = state.session === wanted ? state : blank(wanted);
  const change = (edit: (current: State) => Partial<State>) =>
    setState((current) => {
      const base = current.session === wanted ? current : blank(wanted);
      return { ...base, ...edit(base) };
    });

  useEffect(() => {
    if (session === null) return;
    let listening = true;
    const settle = (result: Partial<State>) => {
      if (listening) setState((current) => ({ ...(current.session === session ? current : blank(session)), ...result }));
    };
    request({ kind: "snippets" }).then((selector) => settle({ selector }), (error: unknown) => settle({ error: String(error) }));
    return () => { listening = false; };
  }, [session]);

  const groups = filterGroups(now.selector?.groups ?? [], now.filter);
  const found = groups.flatMap(({ snippets }) => snippets);
  const at = Math.min(now.at, Math.max(0, found.length - 1));
  const setFilter = (filter: string) => change(() => ({ filter, at: 0 }));
  const move = (by: number) => {
    if (found.length) change(() => ({ at: (at + by + found.length) % found.length }));
  };

  const press = (key: string): SnippetPress => {
    switch (key) {
      case "Escape":
        return { kind: "close" };
      case "Enter":
      case "NumpadEnter":
        return found[at] ? { kind: "paste", name: found[at].name } : { kind: "stay" };
      case "ArrowDown":
        move(1);
        return { kind: "stay" };
      case "ArrowUp":
        move(-1);
        return { kind: "stay" };
      case "Backspace":
        if (!now.filter) return { kind: "back" };
        change(({ filter }) => ({ filter: [...filter].slice(0, -1).join(""), at: 0 }));
        return { kind: "stay" };
    }
    const typed = typedBy(key);
    if (!typed) return { kind: "ignored" };
    change(({ filter }) => ({ filter: filter + typed, at: 0 }));
    return { kind: "stay" };
  };

  return { filter: now.filter, at, groups, total: now.selector?.total ?? null, error: now.error, setFilter, press };
}
