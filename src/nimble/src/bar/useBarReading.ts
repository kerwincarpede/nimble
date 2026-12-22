import { getCurrentWindow } from "@tauri-apps/api/window";
import { createContext, createElement, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { keepUnchanged } from "../app/keepUnchanged";

export interface ReadingSource<T extends { revision: number }> {
  event: (label: string) => string;
  read: () => Promise<T>;
  again?: boolean;
  acceptEqual?: boolean;
  merge?: (current: T, next: T) => T;
}

export function settleReading<T extends { revision: number }>(
  current: T | null,
  sample: T,
  merge?: (current: T, next: T) => T,
): T {
  if (!current) return sample;
  const merged = merge ? merge(current, sample) : sample;
  const kept = keepUnchanged(current, { ...merged, revision: current.revision });
  return kept === current ? current : { ...kept, revision: merged.revision };
}

export function useReadingSubscription<T extends { revision: number }>(
  source: Pick<ReadingSource<T>, "event" | "read" | "again">,
  enabled: boolean,
  onSample: (sample: T) => void,
) {
  const receive = useRef(onSample);
  useEffect(() => {
    receive.current = onSample;
  });
  useEffect(() => {
    if (!enabled) return;
    let disposed = false;
    const update = (sample: T) => {
      if (!disposed) receive.current(sample);
    };
    const window = getCurrentWindow();
    const event = source.event(window.label);
    const read = () => void source.read().then(update).catch(() => {});
    const listeners = [window.listen<T>(event, ({ payload }) => update(payload))];
    if (source.again !== false) listeners.push(window.listen(`${event}/again`, read));
    void listeners[0].then(() => {
      if (!disposed) read();
    }).catch(() => {});
    return () => {
      disposed = true;
      for (const listener of listeners) void listener.then((unlisten) => unlisten()).catch(() => {});
    };
  }, [source, enabled]);
}

export function useBarReading<T extends { revision: number }>(source: ReadingSource<T>, enabled = true): T | null {
  const [reading, setReading] = useState<T | null>(null);
  const latest = useRef<number | null>(null);
  useReadingSubscription(source, enabled, (sample) => {
    const previous = latest.current;
    if (previous !== null && (source.acceptEqual ? sample.revision < previous : sample.revision <= previous)) {
      return;
    }
    latest.current = sample.revision;
    setReading((current) => settleReading(current, sample, source.merge));
  });
  return reading;
}

export function barReadings<T extends { revision: number }>(source: ReadingSource<T>) {
  const Context = createContext<T | null>(null);
  function Live({ enabled, children }: { enabled: boolean; children: ReactNode }) {
    return createElement(Context, { value: useBarReading(source, enabled) }, children);
  }
  function Readings({ enabled = true, value, children }: { enabled?: boolean; value?: T; children: ReactNode }) {
    if (value !== undefined) return createElement(Context, { value }, children);
    return createElement(Live, { enabled, children });
  }
  return { Context, Readings, useReading: () => useContext(Context) };
}
