export const ENGLISH_DATES = "en-GB";

export function decimal(value: number, digits: number): string {
  return value.toLocaleString(undefined, { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

export function seconds(ms: number): string {
  return `${decimal(ms / 1000, ms % 100 ? 2 : 1)} s`;
}
