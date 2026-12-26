export const ENGLISH_DATES = "en-GB";

export interface Region {
  twelveHour: boolean;
  decimal: string;
  group: string;
}

declare global {
  interface Window {
    /** The Mac's own time and number style, set before the page loads. WebKit follows only its language. */
    nimbleRegion?: Region;
  }
}

export function time(date: Date, hour: "numeric" | "2-digit" = "numeric"): string {
  const region = window.nimbleRegion;
  return date.toLocaleTimeString(undefined, {
    hour, minute: "2-digit", ...region && { hourCycle: region.twelveHour ? "h12" : "h23" },
  });
}

export function number(value: number, options?: Intl.NumberFormatOptions): string {
  const region = window.nimbleRegion;
  if (!region) return value.toLocaleString(undefined, options);
  return new Intl.NumberFormat(undefined, options).formatToParts(value)
    .map(({ type, value: text }) => type === "decimal" || type === "group" ? region[type] : text).join("");
}

export function decimal(value: number, digits: number): string {
  return number(value, { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

export function seconds(ms: number): string {
  return `${decimal(ms / 1000, ms % 100 ? 2 : 1)} s`;
}
