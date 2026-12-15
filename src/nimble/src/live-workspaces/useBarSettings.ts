import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import { useToast } from "../app/toast";
import { barSettings, type BarDisplayRequest, type BarDisplayStatus, type BarSettingsRequest, type BarSettingsStatus, type CapsuleId, type CapsuleZone, type FocusOpacities, type PresetSummary } from "../bar/api";
import { focusDefault } from "../bar/themes/themes";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";

export interface BarSettings {
  status: BarSettingsStatus | null;
  busy: boolean;
  failed: boolean;
  save: (request: BarSettingsRequest) => Promise<BarSettingsStatus | null>;
}

function changed(entry: BarDisplayStatus, { preset, position, widgets, drawnNotch }: BarDisplayRequest, presets: PresetSummary[]): BarDisplayStatus {
  let next = entry;
  if (widgets) {
    const placed: { id: CapsuleId; enabled: boolean; zone?: CapsuleZone }[] = widgets;
    const listed = placed.flatMap(({ id, enabled, zone }) => next.whatShows.filter((row) => row.id === id).map((row) => ({ ...row, enabled, ...(zone && { zone }) })));
    next = { ...next, whatShows: [...listed, ...next.whatShows.filter((row) => !widgets.some(({ id }) => id === row.id))] };
  }
  if (drawnNotch !== undefined) next = { ...next, drawnNotch };
  if (preset === "") return { ...next, own: undefined, using: { ...next.using, ...next.defaultChoice, explicit: false } };
  if (preset === undefined && position === undefined) return next;
  const id = preset ?? next.using.preset;
  const at = position ?? (preset === undefined ? next.using.position : presets.find((entry) => entry.id === id)?.defaultPosition ?? next.using.position);
  return { ...next, own: { preset: id, position: at }, using: { ...next.using, preset: id, position: at, explicit: true } };
}

export function afterRequest(status: BarSettingsStatus, { enabled, display, layoutNotice, palette, focusOpacity }: BarSettingsRequest): BarSettingsStatus {
  const next = { ...status };
  if (enabled !== undefined) next.enabled = enabled;
  if (display) next.displays = status.displays.map((entry) => (entry.id === display.id ? changed(entry, display, status.presets) : entry));
  if (palette) next.palettes = { monolith: "", ember: "", halo: "", ...status.palettes, [palette.skin]: palette.name, focus: palette.skin };
  if (layoutNotice) next.layoutNotice = layoutNotice;
  if (focusOpacity) {
    const defaults = (appearance: "dark" | "light"): FocusOpacities => ({
      monolith: focusDefault("monolith", null, appearance), ember: focusDefault("ember", null, appearance), halo: focusDefault("halo", null, appearance),
    });
    next.focusOpacity = { ...defaults("dark"), ...status.focusOpacity, [focusOpacity.skin]: focusOpacity.opacity };
    next.focusOpacityLight = { ...defaults("light"), ...status.focusOpacityLight, [focusOpacity.skin]: focusOpacity.opacity };
  }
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
      if (!payload?.file || payload.file === "settings" || payload.file === "presets") load();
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

  return { status, busy: pending > 0, failed, save };
}
