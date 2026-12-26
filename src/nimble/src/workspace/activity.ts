import type { ActivityEntry } from "./api";

export function when(at: number, now = Date.now()): string {
  const date = new Date(at);
  const time = date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(new Date(now)) - day(date)) / 86_400_000);
  if (days === 0) return `Today, ${time}`;
  if (days === 1) return `Yesterday, ${time}`;
  return `${date.toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" })}, ${time}`;
}

export function activityText(entry: ActivityEntry): { text: string; tone: "" | "warn" | "info" } {
  if (entry.state === "cancelled") return { text: [`Cancelled · ${entry.done} of ${entry.total} done`, entry.note].filter(Boolean).join(" · "), tone: "warn" };
  if (entry.mode === "restore") {
    if (entry.note) return { text: entry.note, tone: "warn" };
    return entry.displayFallback ? { text: entry.displayFallback, tone: "info" } : { text: "Windows rearranged", tone: "" };
  }
  const base = entry.mode === "switch" ? `Switched · ${entry.done} of ${entry.total} ready` : `Launched · ${entry.done} of ${entry.total} ready`;
  const details = [entry.note, entry.displayFallback].filter(Boolean);
  if (!details.length) return { text: base, tone: "" };
  return { text: [base, ...details].join(" · "), tone: entry.done < entry.total ? "warn" : "info" };
}

