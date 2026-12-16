import { createContext, useContext, useEffect, useState } from "react";
import { useBarReading } from "../useBarReading";
import { githubReading, githubReadingEvent, type GithubReading } from "./api";

export const GithubReadingContext = createContext<GithubReading | null>(null);

const SOURCE = { event: githubReadingEvent, read: githubReading };

export function useGithubSubscription(enabled: boolean) {
  return useBarReading(SOURCE, enabled);
}

export function useGithubReading() {
  return useContext(GithubReadingContext);
}

export function useNow(given?: number): number {
  const [now, setNow] = useState(() => given ?? Date.now() / 1000);
  useEffect(() => {
    if (given !== undefined) return;
    const timer = window.setInterval(() => setNow(Date.now() / 1000), 30_000);
    return () => window.clearInterval(timer);
  }, [given]);
  return given ?? now;
}
