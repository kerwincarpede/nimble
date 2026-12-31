import { useEffect, useMemo, useState } from "react";
import { leader as request } from "./api";
import { searched, typedBy, type SnippetChoice, type SnippetGroup, type SnippetSelector } from "./snippetFilter";
import { PAGE } from "./snippetRoom";

interface State {
  session: string;
  filter: string;
  at: number;
  selector: SnippetSelector | null;
  error: string | null;
  early: string[];
  due: string | null;
}

export interface SnippetsShown {
  filter: string;
  at: number;
  groups: SnippetGroup[];
  chosen: SnippetChoice | undefined;
  making: string | null;
  selector: SnippetSelector | null;
  error: string | null;
  due: string | null;
  setFilter: (filter: string) => void;
  choose: (at: number) => void;
  press: (key: string) => SnippetPress;
}

export type SnippetPress = { kind: "paste" | "new"; name: string } | { kind: "back" } | { kind: "close" } | { kind: "stay" } | { kind: "ignored" };

export const MOVES = new Set(["ArrowDown", "ArrowUp", "Tab", "Shift+Tab", "Home", "End", "PageDown", "PageUp"]);

const blank = (session: string): State => ({ session, filter: "", at: 0, selector: null, error: null, early: [], due: null });

const entered = (early: string[]) => early.includes("Enter");

function moved(at: number, key: string, count: number): number {
  switch (key) {
    case "ArrowDown":
    case "Tab":
      return (at + 1) % count;
    case "ArrowUp":
    case "Shift+Tab":
      return (at - 1 + count) % count;
    case "Home":
      return 0;
    case "End":
      return count - 1;
    case "PageDown":
      return Math.min(count - 1, at + PAGE);
    case "PageUp":
      return Math.max(0, at - PAGE);
  }
  return at;
}

function arrived(state: State, selector: SnippetSelector): State {
  const found = searched(selector, state.filter).flatMap(({ snippets }) => snippets);
  const at = found.length ? state.early.reduce((place, key) => moved(place, key, found.length), 0) : 0;
  return { ...state, selector, at, early: [], due: entered(state.early) ? found[at]?.name ?? null : null };
}

export function useSnippetSelector(session: string | null): SnippetsShown {
  const [state, setState] = useState<State>(() => blank(""));
  const wanted = session ?? "";
  const now = state.session === wanted ? state : blank(wanted);
  const change = (edit: (current: State) => Partial<State>) =>
    setState((current) => {
      const base = current.session === wanted ? current : blank(wanted);
      return entered(base.early) ? base : { ...base, ...edit(base) };
    });

  useEffect(() => {
    if (session === null) return;
    let listening = true;
    const settle = (result: (state: State) => State) => {
      if (listening) setState((current) => result(current.session === session ? current : blank(session)));
    };
    request({ kind: "snippets" }).then(
      (selector) => settle((current) => arrived(current, selector)),
      (error: unknown) => settle((current) => ({ ...current, error: String(error), early: [] })),
    );
    return () => { listening = false; };
  }, [session]);

  const { selector, filter } = now;
  const groups = useMemo(() => selector ? searched(selector, filter) : [], [selector, filter]);
  const found = useMemo(() => groups.flatMap(({ snippets }) => snippets), [groups]);
  const at = Math.min(now.at, Math.max(0, found.length - 1));
  const loading = !selector && !now.error;
  const making = selector && !found.length && (filter.trim() || !selector.total) ? filter.trim() : null;
  const retype = (edit: (filter: string) => string) => change((current) => ({ filter: edit(current.filter), at: 0, early: [] }));

  const press = (key: string): SnippetPress => {
    if (key === "Escape") return { kind: "close" };
    if (key === "Enter" || key === "NumpadEnter") {
      if (loading) change(({ early }) => ({ early: [...early, "Enter"] }));
      if (making !== null) return { kind: "new", name: making };
      return found[at] ? { kind: "paste", name: found[at].name } : { kind: "stay" };
    }
    if (MOVES.has(key)) {
      if (loading) change(({ early }) => ({ early: [...early, key] }));
      else if (found.length) change((current) => ({ at: moved(Math.min(current.at, found.length - 1), key, found.length) }));
      return { kind: "stay" };
    }
    if (key === "Backspace") {
      if (!filter) return { kind: "back" };
      retype((typed) => [...typed].slice(0, -1).join(""));
      return { kind: "stay" };
    }
    const typed = typedBy(key);
    if (!typed) return { kind: "ignored" };
    retype((before) => before + typed);
    return { kind: "stay" };
  };

  return {
    filter,
    at,
    groups,
    chosen: found[at],
    making,
    selector,
    error: now.error,
    due: now.due,
    setFilter: (text) => retype(() => text),
    choose: (place) => change(() => ({ at: place })),
    press,
  };
}
