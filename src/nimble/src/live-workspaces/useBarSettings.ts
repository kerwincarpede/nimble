import { useCallback, useEffect, useRef, useState } from "react";
import { useToast } from "../app/toast";
import { stable } from "../leader/useLeaders";
import { barSettings, type BarDisplayRequest, type BarDisplayStatus, type BarPreview, type BarSettingsRequest, type BarSettingsStatus, type CapsuleId, type CapsuleZone } from "../bar/api";
import { useConfigReload } from "../runtime/usePageEvent";

export interface BarSettings {
  status: BarSettingsStatus | null;
  busy: boolean;
  failed: boolean;
  outsideChanges: number;
  save: (request: BarSettingsRequest) => Promise<BarSettingsStatus | null>;
}

function changed(entry: BarDisplayStatus, { position, widgets, notch }: BarDisplayRequest, topOnly: boolean): BarDisplayStatus {
  const next = { ...entry };
  if (widgets) {
    const placed: { id: CapsuleId; enabled: boolean; zone?: CapsuleZone }[] = widgets;
    const listed = placed.flatMap(({ id, enabled, zone }) => entry.whatShows.filter((row) => row.id === id).map((row) => (
      { ...row, enabled, saved: zone, zone: zone && (row.zones ?? [zone]).includes(zone) ? zone : row.zone }
    )));
    next.whatShows = [...listed, ...entry.whatShows.filter((row) => !widgets.some(({ id }) => id === row.id))];
  }
  if (notch) next.notch = notch;
  if (position) next.using = { position, side: topOnly || position === "outer" ? entry.using.side : position };
  return next;
}

function withPercentages(bars: BarPreview[], widget: CapsuleId, shown: boolean): BarPreview[] {
  return bars.map((bar) => {
    const others = (bar.display.hiddenPercentages ?? []).filter((id) => id !== widget);
    const hiddenPercentages = shown ? others : [...others, widget];
    return { ...bar, display: { ...bar.display, hiddenPercentages: hiddenPercentages.length ? hiddenPercentages : undefined } };
  });
}

export function afterRequest(status: BarSettingsStatus, { theme, palette, focus, enabled, display, layoutNotice, widgetPercentages }: BarSettingsRequest): BarSettingsStatus {
  const next = { ...status };
  if (enabled !== undefined) next.enabled = enabled;
  if (theme !== undefined) {
    next.theme = theme;
    next.displays = next.displays.map((entry) => ({ ...entry, bars: entry.previews[theme] ?? entry.bars }));
  }
  if (palette) next.palettes = { ...status.palettes, [palette.theme]: palette.name };
  if (focus && status.focus[focus.theme]) next.focus = { ...status.focus, [focus.theme]: { ...status.focus[focus.theme], overrides: focus.overrides } };
  if (display) next.displays = next.displays.map((entry) => (entry.id === display.id ? changed(entry, display, status.topOnly) : entry));
  if (layoutNotice) next.layoutNotice = layoutNotice;
  if (widgetPercentages) {
    const { widget, shown } = widgetPercentages;
    next.widgetPercentages = { ...status.widgetPercentages, [widget]: shown };
    next.displays = next.displays.map((entry) => ({
      ...entry,
      bars: withPercentages(entry.bars, widget, shown),
      previews: Object.fromEntries(Object.entries(entry.previews).map(([id, bars]) => [id, withPercentages(bars, widget, shown)])),
    }));
  }
  return next;
}

function changedOutside(before: BarSettingsStatus, now: BarSettingsStatus): boolean {
  const both = before.displays.map(({ id }) => id).filter((id) => now.displays.some((display) => display.id === id));
  const choices = ({ theme, palettes, focus, widgetPercentages, widgetLists, displays }: BarSettingsStatus) => stable([
    theme, palettes, Object.entries(focus).map(([id, { overrides }]) => [id, overrides]).sort(), widgetPercentages,
    both.map((id) => displays.find((display) => display.id === id)).map((display) => display && [
      display.using, display.notch, widgetLists[display.id], display.whatShows.map(({ id, saved, onlyOn }) => [id, saved, onlyOn?.value]),
    ]),
  ]);
  return choices(before) !== choices(now);
}

export function useBarSettings(displays: string): BarSettings {
  const toast = useToast();
  const [status, setStatus] = useState<BarSettingsStatus | null>(null);
  const [pending, setPending] = useState(0);
  const [failed, setFailed] = useState(false);
  const [outsideChanges, setOutsideChanges] = useState(0);
  const settled = useRef<BarSettingsStatus | null>(null);
  const request = useRef(0);
  const waiting = useRef(0);
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  const load = useCallback(() => {
    if (waiting.current) return;
    const mine = ++request.current;
    barSettings().then((next) => {
      if (mine !== request.current) return;
      if (settled.current && changedOutside(settled.current, next)) setOutsideChanges((count) => count + 1);
      settled.current = next;
      setStatus(next);
    }).catch(() => {});
  }, []);

  useEffect(() => {
    load();
  }, [displays, load]);
  useConfigReload((change) => {
    if (!change?.file || change.file === "settings" || change.file === "presets") load();
  }, { focus: true });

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
      settled.current = next;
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

  return { status, busy: pending > 0, failed, outsideChanges, save };
}
