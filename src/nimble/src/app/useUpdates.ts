import { useCallback, useEffect, useRef, useState } from "react";
import { useConfigReload } from "../runtime/usePageEvent";
import { appInfo } from "./api";
import {
  checkForUpdate,
  installUpdate,
  setUpdateChannel,
  updateChannel,
  type AvailableUpdate,
  type InstallProgress,
  type UpdateChannel,
} from "./updates";

export const CHECK_EVERY_MS = 6 * 60 * 60 * 1000;

export const CHANNEL_LOCKED = "You can change the channel when the update finishes installing.";

export type CheckState = "checking" | "done" | "failed";

export interface Updates {
  version: string | null;
  channel: UpdateChannel | null;
  available: AvailableUpdate | null;
  state: CheckState;
  error: string | null;
  installing: InstallProgress | null;
  installError: string | null;
  dialog: boolean;
  check: () => Promise<void>;
  setChannel: (channel: UpdateChannel) => Promise<void>;
  install: () => Promise<void>;
  openDialog: () => void;
  closeDialog: () => void;
}

export function useUpdates(): Updates {
  const [version, setVersion] = useState<string | null>(null);
  const [channel, setChannelState] = useState<UpdateChannel | null>(null);
  const [available, setAvailable] = useState<AvailableUpdate | null>(null);
  const [state, setState] = useState<CheckState>("checking");
  const [error, setError] = useState<string | null>(null);
  const [installing, setInstalling] = useState<InstallProgress | null>(null);
  const [installError, setInstallError] = useState<string | null>(null);
  const [dialog, setDialog] = useState(false);
  const latest = useRef(0);
  const busy = useRef(false);
  const switching = useRef(0);

  const settle = useCallback(() => {
    const id = ++latest.current;
    return checkForUpdate().then(
      (found) => {
        if (id !== latest.current) return;
        setAvailable(found);
        setError(null);
        setInstallError(null);
        setState("done");
      },
      (e: unknown) => {
        if (id !== latest.current) return;
        setError(String(e));
        setState("failed");
      },
    );
  }, []);

  const run = useCallback(() => {
    if (busy.current) return Promise.resolve();
    setState("checking");
    return settle();
  }, [settle]);

  useEffect(() => {
    const checks = latest;
    appInfo().then((info) => setVersion(info.version)).catch(() => {});
    updateChannel().then(setChannelState).catch(() => setChannelState("stable"));
    void settle();
    const timer = window.setInterval(() => void run(), CHECK_EVERY_MS);
    return () => {
      window.clearInterval(timer);
      checks.current++;
    };
  }, [run, settle]);

  const setChannel = useCallback(async (next: UpdateChannel) => {
    if (busy.current) throw CHANNEL_LOCKED;
    switching.current++;
    try {
      await setUpdateChannel(next);
    } finally {
      switching.current--;
    }
    setChannelState(next);
    setAvailable(null);
    await run();
  }, [run]);

  useConfigReload(() => {
    if (busy.current || switching.current) return;
    void updateChannel().then((saved) => {
      if (channel === null || saved === channel || busy.current || switching.current) return;
      setChannelState(saved);
      setAvailable(null);
      return run();
    }).catch(() => {});
  });

  const check = useCallback(() => {
    setDialog(true);
    setInstallError(null);
    return run();
  }, [run]);

  const install = useCallback(async () => {
    if (!available || busy.current || switching.current) return;
    busy.current = true;
    latest.current++;
    setState((current) => (current === "checking" ? "done" : current));
    setDialog(true);
    setInstallError(null);
    setInstalling({ downloaded: 0, total: null });
    try {
      await installUpdate(available, setInstalling);
      setAvailable(null);
      setDialog(false);
    } catch (e) {
      setInstallError(String(e));
      setDialog(true);
    } finally {
      busy.current = false;
      setInstalling(null);
    }
  }, [available]);

  const openDialog = useCallback(() => setDialog(true), []);
  const closeDialog = useCallback(() => setDialog(false), []);

  return { version, channel, available, state, error, installing, installError, dialog, check, setChannel, install, openDialog, closeDialog };
}

export function channelName(channel: UpdateChannel): string {
  return channel === "edge" ? "Edge" : "Stable";
}
