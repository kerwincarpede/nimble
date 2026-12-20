import { useCallback, useEffect, useRef, useState } from "react";
import { useConfigReload } from "../runtime/usePageEvent";
import { workspace, type AppRulesSnapshot, type RuleChange } from "../workspace/api";

export type SaveQueue = <T>(task: () => Promise<T>) => Promise<T>;

type RuleRequest =
  | { kind: "saveAppRule"; change: RuleChange }
  | { kind: "saveBuiltInExclusion"; id: string; on: boolean }
  | { kind: "saveReturnReopenedApps"; on: boolean };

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
    return () => {
      generation.current += 1;
    };
  }, [reload]);
  useConfigReload(() => void reload(), { focus: true });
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
  const switchReturnReopened = useCallback((on: boolean) => send({ kind: "saveReturnReopenedApps", on }), [send]);
  return { rules, error: error?.message ?? null, saveFailed: error?.kind === "save", saving, reload, save, switchBuiltIn, switchReturnReopened };
}

export type AppRulesState = ReturnType<typeof useAppRules>;
