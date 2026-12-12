import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { workspace, type AppRulesSnapshot, type RuleChange } from "../workspace/api";

export type SaveQueue = <T>(task: () => Promise<T>) => Promise<T>;

type RuleRequest =
  | { kind: "saveAppRule"; change: RuleChange }
  | { kind: "saveBuiltInExclusion"; id: string; on: boolean };

const now: SaveQueue = (task) => task();

export function useAppRules({ queue = now, revision, saved }: {
  queue?: SaveQueue;
  revision?: () => string | undefined;
  saved?: () => Promise<void>;
} = {}) {
  const [rules, setRules] = useState<AppRulesSnapshot | null>(null);
  const [error, setError] = useState<{ message: string; kind: "load" | "save" } | null>(null);
  const [saving, setSaving] = useState(false);
  const generation = useRef(0);
  const current = useRef(rules);
  useEffect(() => {
    current.current = rules;
  }, [rules]);
  const reload = useCallback(async () => {
    const current = ++generation.current;
    try {
      const next = await workspace({ kind: "appRules" });
      if (current === generation.current) {
        setRules(next);
        setError(null);
      }
    } catch (failure) {
      if (current === generation.current) setError({ message: String(failure), kind: "load" });
    }
  }, []);
  useEffect(() => {
    const read = () => void reload();
    read();
    let gone = false;
    let stop: (() => void) | undefined;
    void listen(CONFIG_CHANGED_EVENT, read).then((unlisten) => { if (gone) unlisten(); else stop = unlisten; }).catch(() => {});
    window.addEventListener("focus", read);
    return () => {
      gone = true;
      generation.current += 1;
      stop?.();
      window.removeEventListener("focus", read);
    };
  }, [reload]);
  const send = useCallback((request: RuleRequest) => {
    if (!current.current) return Promise.resolve(false);
    setSaving(true);
    setError(null);
    return queue(async () => {
      const base = current.current;
      if (!base) return false;
      generation.current += 1;
      try {
        const next = await workspace({ ...request, folder: base.folder, basedOn: revision?.() ?? base.revision });
        current.current = next;
        setRules(next);
        await saved?.().catch(() => {});
        return true;
      } catch (failure) {
        setError({ message: String(failure), kind: "save" });
        return false;
      } finally {
        setSaving(false);
      }
    });
  }, [queue, revision, saved]);
  const save = useCallback((change: RuleChange) => send({ kind: "saveAppRule", change }), [send]);
  const switchBuiltIn = useCallback((id: string, on: boolean) => send({ kind: "saveBuiltInExclusion", id, on }), [send]);
  return { rules, error: error?.message ?? null, saveFailed: error?.kind === "save", saving, reload, save, switchBuiltIn };
}

export type AppRulesState = ReturnType<typeof useAppRules>;
