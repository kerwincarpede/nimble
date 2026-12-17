import { listen } from "@tauri-apps/api/event";
import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { CONFIG_CHANGED_EVENT, runtime } from "../runtime/api";
import { leader, TRIGGER_STATUS_EVENT } from "./api";
import type { LeaderConfig, LeaderStatus, LoadedConfig } from "./types";

export function stable(value: unknown): string {
  return JSON.stringify(value, (_, inner: unknown) =>
    inner && typeof inner === "object" && !Array.isArray(inner)
      ? Object.fromEntries(Object.entries(inner as Record<string, unknown>).sort(([a], [b]) => a.localeCompare(b)))
      : inner,
  );
}

export interface Leaders {
  config: LeaderConfig | null;
  saved: LeaderConfig | null;
  status: LeaderStatus | null;
  dirty: boolean;
  saving: boolean;
  changedOutside: boolean;
  error: string | null;
  recoveredFrom: string | null;
  edit: (next: LeaderConfig) => void;
  save: (next?: LeaderConfig) => Promise<boolean>;
  discard: () => void;
  reload: () => void;
}

export function useLeaderStore(): Leaders {
  const [saved, setSavedState] = useState<LeaderConfig | null>(null);
  const [config, setConfigState] = useState<LeaderConfig | null>(null);
  const [status, setStatus] = useState<LeaderStatus | null>(null);
  const [saving, setSaving] = useState(false);
  const [changedOutside, setChangedOutside] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [recoveredFrom, setRecoveredFrom] = useState<string | null>(null);
  const revision = useRef<string | null>(null);
  const savedRef = useRef<LeaderConfig | null>(null);
  const configRef = useRef<LeaderConfig | null>(null);
  const saves = useRef(0);
  const dirty = !!config && config !== saved;

  const setSaved = useCallback((next: LeaderConfig | null) => {
    savedRef.current = next;
    setSavedState(next);
  }, []);

  const setConfig = useCallback((next: LeaderConfig | null) => {
    configRef.current = next;
    setConfigState(next);
  }, []);

  const hasEdits = useCallback(() => !!configRef.current && configRef.current !== savedRef.current, []);

  const keepEdits = useCallback((loaded: LoadedConfig) => {
    if (loaded.revision === revision.current) return;
    setRecoveredFrom(loaded.recoveredFrom);
    if (stable(loaded.config) === stable(savedRef.current)) {
      revision.current = loaded.revision;
      setError(null);
    } else setChangedOutside(true);
  }, []);

  const reload = useCallback(() => {
    const configBefore = configRef.current;
    const savesBefore = saves.current;
    leader({ kind: "load" })
      .then((loaded) => {
        if (saves.current !== savesBefore) return;
        if (revision.current && hasEdits() && configRef.current !== configBefore) {
          keepEdits(loaded);
          return;
        }
        revision.current = loaded.revision;
        setSaved(loaded.config);
        setConfig(loaded.config);
        setRecoveredFrom(loaded.recoveredFrom);
        setChangedOutside(false);
        setError(null);
      })
      .catch((reason: unknown) => setError(String(reason)));
  }, [hasEdits, keepEdits, setConfig, setSaved]);

  const follow = useCallback(() => {
    leader({ kind: "load" })
      .then(keepEdits)
      .catch(() => setChangedOutside(true));
  }, [keepEdits]);

  const refreshStatus = useCallback(() => {
    leader({ kind: "status" }).then(setStatus).catch(() => {});
  }, []);

  useEffect(() => {
    reload();
    refreshStatus();
    const stops = [
      listen(TRIGGER_STATUS_EVENT, refreshStatus),
      listen<{ revision: string }>(CONFIG_CHANGED_EVENT, (event) => {
        if (!revision.current || event.payload?.revision === revision.current) return;
        if (hasEdits()) follow();
        else reload();
      }),
    ];
    const focus = () => {
      refreshStatus();
      if (!revision.current) return;
      runtime({ kind: "revision" })
        .then((now) => {
          if (!revision.current || now === revision.current) return;
          if (hasEdits()) follow();
          else reload();
        })
        .catch(() => {});
    };
    window.addEventListener("focus", focus);
    return () => {
      window.removeEventListener("focus", focus);
      for (const stop of stops) void stop.then((unlisten) => unlisten()).catch(() => {});
    };
  }, [reload, refreshStatus, follow, hasEdits]);

  const save = useCallback(async (next?: LeaderConfig) => {
    const target = next ?? config;
    if (!target || !revision.current) return false;
    setSaving(true);
    try {
      const result = await leader({ kind: "saveConfig", config: target, basedOn: revision.current });
      revision.current = result.revision;
      saves.current++;
      setSaved(target);
      if (configRef.current === config) setConfig(target);
      setError(null);
      setChangedOutside(false);
      return true;
    } catch (reason) {
      const message = String(reason);
      setError(message);
      if (message.includes("changed outside Nimble")) setChangedOutside(true);
      return false;
    } finally {
      setSaving(false);
    }
  }, [config, setConfig, setSaved]);

  const edit = useCallback((next: LeaderConfig) => {
    setConfig(next);
    setError(null);
  }, [setConfig]);

  const discard = useCallback(() => {
    setConfig(saved);
    setError(null);
  }, [saved, setConfig]);

  return { config, saved, status, dirty, saving, changedOutside, error, recoveredFrom, edit, save, discard, reload };
}

export const LeadersContext = createContext<Leaders>({
  config: null,
  saved: null,
  status: null,
  dirty: false,
  saving: false,
  changedOutside: false,
  error: null,
  recoveredFrom: null,
  edit: () => {},
  save: async () => false,
  discard: () => {},
  reload: () => {},
});

export function useLeaders(): Leaders {
  return useContext(LeadersContext);
}
