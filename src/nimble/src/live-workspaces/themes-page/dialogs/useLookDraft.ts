import { useCallback, useEffect, useRef, useState } from "react";
import { sameLook, type Look } from "../../../focus/highlight";

const SAVE_DELAY = 300;

export type ChangeLook = (next: Look, dragging?: boolean) => void;

export function useLookDraft(saved: Look, onCommit: (look: Look) => void): [Look, ChangeLook] {
  const [draft, setDraft] = useState<Look | null>(null);
  const pending = useRef<Look | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const commit = useRef(onCommit);
  useEffect(() => {
    commit.current = (look) => {
      if (!sameLook(look, saved)) onCommit(look);
    };
  });
  const settle = useCallback(() => {
    window.clearTimeout(timer.current);
    const next = pending.current;
    pending.current = null;
    setDraft(null);
    if (next) commit.current(next);
  }, []);
  useEffect(() => () => {
    window.clearTimeout(timer.current);
    if (pending.current) commit.current(pending.current);
  }, []);
  const change = useCallback<ChangeLook>((next, dragging = false) => {
    pending.current = next;
    if (!dragging) return settle();
    setDraft(next);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(settle, SAVE_DELAY);
  }, [settle]);
  return [draft ?? saved, change];
}
