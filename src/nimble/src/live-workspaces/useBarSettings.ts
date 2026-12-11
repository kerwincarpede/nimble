import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useToast } from "../app/toast";
import { barSettings, type BarSettingsRequest, type BarSettingsStatus } from "../bar/api";
import { presetValues, type PresetValues } from "../bar/preset";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";

export interface BarLook {
  name: string;
  readOnly: boolean;
  values: PresetValues;
}

export interface BarSettings {
  status: BarSettingsStatus | null;
  look: BarLook;
  busy: boolean;
  failed: boolean;
  save: (request: BarSettingsRequest) => Promise<BarSettingsStatus | null>;
}

export function activeLook(status: BarSettingsStatus | null): BarLook {
  const name = status?.preset ?? "Default";
  const entry = status?.presets?.find((preset) => preset.name === name);
  return { name, readOnly: entry?.readOnly ?? name === "Default", values: presetValues(entry?.values) };
}

export function afterRequest(status: BarSettingsStatus, { enabled, display, layoutNotice, preset }: BarSettingsRequest): BarSettingsStatus {
  const next = { ...status };
  if (enabled !== undefined) next.enabled = enabled;
  if (display) next.displays = status.displays.map((entry) => (entry.id === display.id ? { ...entry, ...display } : entry));
  if (layoutNotice) next.layoutNotice = layoutNotice;
  if (preset?.select && status.presets?.some(({ name }) => name === preset.select)) next.preset = preset.select;
  return next;
}

export function useBarSettings(shown: boolean, displays: string): BarSettings {
  const toast = useToast();
  const [status, setStatus] = useState<BarSettingsStatus | null>(null);
  const [pending, setPending] = useState(0);
  const [failed, setFailed] = useState(false);
  const request = useRef(0);
  const waiting = useRef(0);
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  const load = useCallback(() => {
    if (waiting.current) return;
    const mine = ++request.current;
    barSettings().then((next) => { if (mine === request.current) setStatus(next); }).catch(() => {});
  }, []);

  useEffect(() => {
    if (!shown) return;
    load();
    window.addEventListener("focus", load);
    const stop = listen<{ file?: string }>(CONFIG_CHANGED_EVENT, ({ payload }) => {
      if (!payload?.file || payload.file === "settings") load();
    });
    return () => {
      window.removeEventListener("focus", load);
      void stop.then((unlisten) => unlisten()).catch(() => {});
    };
  }, [shown, displays, load]);

  const save = useCallback(async (change: BarSettingsRequest) => {
    request.current += 1;
    waiting.current += 1;
    setPending(waiting.current);
    setStatus((current) => current && afterRequest(current, change));
    const write = queue.current.then(() => barSettings(change));
    queue.current = write.catch(() => {});
    let next: BarSettingsStatus | null = null;
    try {
      next = await write;
      setFailed(false);
    } catch (error) {
      setFailed(true);
      toast(String(error), "warn");
    }
    waiting.current -= 1;
    setPending(waiting.current);
    if (!waiting.current) {
      if (next) setStatus(next);
      else load();
    }
    return next;
  }, [load, toast]);

  const look = useMemo(() => activeLook(status), [status]);
  return { status, look, busy: pending > 0, failed, save };
}
