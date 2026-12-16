import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";

interface Source<T> {
  event: (label: string) => string;
  read: () => Promise<T>;
}

export function useBarReading<T extends { revision: number }>(source: Source<T>, enabled: boolean): T | null {
  const [reading, setReading] = useState<T | null>(null);
  useEffect(() => {
    if (!enabled) return;
    let disposed = false;
    const update = (sample: T) => {
      if (!disposed) setReading((current) => !current || sample.revision > current.revision ? sample : current);
    };
    const window = getCurrentWindow();
    const subscription = window.listen<T>(source.event(window.label), ({ payload }) => update(payload));
    void subscription.then(() => disposed ? undefined : source.read().then(update)).catch(() => {});
    return () => {
      disposed = true;
      void subscription.then((unlisten) => unlisten()).catch(() => {});
    };
  }, [source, enabled]);
  return reading;
}
