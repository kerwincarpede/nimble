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
    const event = source.event(window.label);
    const read = () => void source.read().then(update).catch(() => {});
    const subscription = window.listen<T>(event, ({ payload }) => update(payload));
    const returned = window.listen(`${event}/again`, read);
    void subscription.then(() => {
      if (!disposed) read();
    }).catch(() => {});
    return () => {
      disposed = true;
      for (const listener of [subscription, returned]) void listener.then((unlisten) => unlisten()).catch(() => {});
    };
  }, [source, enabled]);
  return reading;
}
