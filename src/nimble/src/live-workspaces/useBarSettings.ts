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

export function useBarSettings(shown: boolean, displays: string): BarSettings {
  const toast = useToast();
  const [status, setStatus] = useState<BarSettingsStatus | null>(null);
  const [pending, setPending] = useState(0);
  const [failed, setFailed] = useState(false);
  const request = useRef(0);

  const load = useCallback(() => {
    const mine = ++request.current;
    barSettings().then((next) => { if (mine === request.current) setStatus(next); }).catch(() => {});
  }, []);

  useEffect(() => {
    if (!shown) return;
    load();
    const requests = request;
    window.addEventListener("focus", load);
    const stop = listen<{ file?: string }>(CONFIG_CHANGED_EVENT, ({ payload }) => {
      if (!payload?.file || payload.file === "settings") load();
    });
    return () => {
      requests.current += 1;
      window.removeEventListener("focus", load);
      void stop.then((unlisten) => unlisten()).catch(() => {});
    };
  }, [shown, displays, load]);

  const save = useCallback(async (change: BarSettingsRequest) => {
    const mine = ++request.current;
    setPending((count) => count + 1);
    try {
      const next = await barSettings(change);
      if (mine === request.current) setStatus(next);
      setFailed(false);
      return next;
    } catch (error) {
      setFailed(true);
      toast(String(error), "warn");
      return null;
    } finally {
      setPending((count) => count - 1);
    }
  }, [toast]);

  const look = useMemo(() => activeLook(status), [status]);
  return { status, look, busy: pending > 0, failed, save };
}
