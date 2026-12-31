import { useCallback, useEffect, useState } from "react";
import { keepUnchanged } from "../app/keepUnchanged";
import { useConfigReload, useLatestReply } from "../runtime/usePageEvent";
import { snippets, type Snippet } from "../snippets/api";

interface SavedSnippetList {
  saved: Snippet[] | null;
  error: string | null;
}

let lastSeen: Snippet[] | null = null;

export function forgetSavedSnippets(): void {
  lastSeen = null;
}

export function useSavedSnippets(enabled = true): SavedSnippetList {
  const [list, setList] = useState<SavedSnippetList>(() => ({ saved: lastSeen, error: null }));
  const replies = useLatestReply();
  const load = useCallback(() => {
    if (!enabled) return;
    const current = replies.ask();
    snippets({ kind: "load" })
      .then(({ snippets: next }) => {
        if (!current()) return;
        lastSeen = keepUnchanged(lastSeen, next);
        setList({ saved: lastSeen, error: null });
      })
      .catch((reason: unknown) => { if (current()) setList({ saved: null, error: String(reason) }); });
  }, [enabled, replies]);
  useEffect(load, [load]);
  useConfigReload(load, { focus: true, enabled });
  return list;
}
