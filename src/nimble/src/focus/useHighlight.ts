import { useCallback, useSyncExternalStore } from "react";
import { useToast } from "../app/toast";
import { saveSetting, setting, subscribeSettings } from "../runtime/settingStore";
import { normalise, withUnlistedPresets, type HighlightSettings } from "./highlight";

let lastRaw: unknown = Symbol("unread");
let lastValue: HighlightSettings = normalise(undefined);

function stored(): HighlightSettings {
  const raw = setting("highlight");
  if (raw !== lastRaw) {
    lastRaw = raw;
    lastValue = normalise(raw);
  }
  return lastValue;
}

export function useHighlight(): [HighlightSettings, (next: HighlightSettings) => Promise<boolean>] {
  const toast = useToast();
  const settings = useSyncExternalStore(subscribeSettings, stored);
  const save = useCallback((next: HighlightSettings) => saveSetting("highlight", withUnlistedPresets(next, setting("highlight"))).then(() => true, (error: unknown) => {
    toast(`Couldn’t save: ${error instanceof Error ? error.message : String(error)}`, "warn");
    return false;
  }), [toast]);
  return [settings, save];
}
