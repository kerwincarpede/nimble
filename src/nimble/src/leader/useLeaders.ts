import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { runtime } from "../runtime/api";
import { useConfigReload, useLatestReply, usePageEvent } from "../runtime/usePageEvent";
import { leader, TRIGGER_STATUS_EVENT } from "./api";
import { draftAfter, leadersAfter, type DeletedFrom, type SnippetChange } from "./snippetCuts";
import type { LeaderConfig, LeaderStatus, LoadedConfig } from "./types";

export function stable(value: unknown): string {
  return JSON.stringify(value, (_, inner: unknown) =>
    inner && typeof inner === "object" && !Array.isArray(inner)
      ? Object.fromEntries(Object.entries(inner as Record<string, unknown>).sort(([a], [b]) => a.localeCompare(b)))
      : inner,
  );
}

const CHANGED_OUTSIDE = "changed outside Nimble";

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
  const snippetChanges = useRef<SnippetChange[]>([]);
  const deletedSnippet = useRef<DeletedFrom<LeaderConfig> | null>(null);
  const replies = useLatestReply();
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

  const followSnippets = useCallback(() => {
    const changes = snippetChanges.current;
    snippetChanges.current = [];
    const [before, draft] = [savedRef.current, configRef.current];
    if (!changes.length || !before || !draft) return;
    const after = changes.reduce(leadersAfter, before);
    setSaved(after);
    setConfig(draft === before ? after : changes.reduce((next, change) => draftAfter(next, change, leadersAfter, deletedSnippet), draft));
  }, [setConfig, setSaved]);

  const keepEdits = useCallback((loaded: LoadedConfig) => {
    const known = loaded.revision === revision.current;
    setRecoveredFrom(loaded.recoveredFrom);
    const expected = savedRef.current && snippetChanges.current.reduce(leadersAfter, savedRef.current);
    if (stable(loaded.config) !== stable(expected)) {
      if (!known) setChangedOutside(true);
      return;
    }
    followSnippets();
    revision.current = loaded.revision;
    setChangedOutside(false);
    setError((current) => (known && !current?.includes(CHANGED_OUTSIDE) ? current : null));
  }, [followSnippets]);

  const reload = useCallback(() => {
    const configBefore = configRef.current;
    const current = replies.ask();
    leader({ kind: "load" })
      .then((loaded) => {
        if (!current()) return;
        if (revision.current && hasEdits() && configRef.current !== configBefore) {
          keepEdits(loaded);
          return;
        }
        revision.current = loaded.revision;
        snippetChanges.current = [];
        setSaved(loaded.config);
        setConfig(loaded.config);
        setRecoveredFrom(loaded.recoveredFrom);
        setChangedOutside(false);
        setError(null);
      })
      .catch((reason: unknown) => { if (current()) setError(String(reason)); });
  }, [hasEdits, keepEdits, replies, setConfig, setSaved]);

  const follow = useCallback(() => {
    const current = replies.ask();
    leader({ kind: "load" })
      .then((loaded) => { if (current()) keepEdits(loaded); })
      .catch(() => { if (current()) setChangedOutside(true); });
  }, [keepEdits, replies]);

  const refreshStatus = useCallback(() => {
    leader({ kind: "status" }).then(setStatus).catch(() => {});
  }, []);

  useEffect(() => {
    reload();
    refreshStatus();
  }, [reload, refreshStatus]);
  usePageEvent(TRIGGER_STATUS_EVENT, refreshStatus);
  const catchUp = useCallback((now: string | undefined) => {
    if (revision.current ? now === revision.current && !changedOutside : !error) return;
    if (hasEdits()) follow();
    else reload();
  }, [changedOutside, error, follow, hasEdits, reload]);
  useConfigReload((change) => {
    if (change?.snippet && hasEdits()) {
      snippetChanges.current.push(change.snippet);
      follow();
      return;
    }
    if (change) {
      catchUp(change.revision);
      return;
    }
    refreshStatus();
    if (!revision.current) {
      catchUp(undefined);
      return;
    }
    runtime({ kind: "revision" }).then(catchUp).catch(() => {});
  }, { focus: true });

  const save = useCallback(async (next?: LeaderConfig) => {
    const target = next ?? config;
    if (!target || !revision.current) return false;
    setSaving(true);
    try {
      const result = await leader({ kind: "saveConfig", config: target, basedOn: revision.current });
      revision.current = result.revision;
      replies.settle();
      setSaved(target);
      if (configRef.current === config) setConfig(target);
      followSnippets();
      setError(null);
      setChangedOutside(false);
      return true;
    } catch (reason) {
      const message = String(reason);
      setError(message);
      if (message.includes(CHANGED_OUTSIDE)) setChangedOutside(true);
      return false;
    } finally {
      setSaving(false);
    }
  }, [config, followSnippets, replies, setConfig, setSaved]);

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
