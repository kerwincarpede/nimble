export function keepUnchanged<T>(previous: T, next: T): T {
  if (Object.is(previous, next)) return previous;
  if (typeof previous !== "object" || typeof next !== "object" || previous === null || next === null) return next;
  if (Array.isArray(previous) !== Array.isArray(next)) return next;
  const before = previous as Record<string, unknown>;
  const after = next as Record<string, unknown>;
  const keys = Object.keys(after);
  const kept: Record<string, unknown> = Array.isArray(next) ? [] as unknown as Record<string, unknown> : {};
  let same = keys.length === Object.keys(before).length;
  let shares = false;
  for (const key of keys) {
    const shared = keepUnchanged(before[key], after[key]);
    if (shared !== before[key] || !(key in before)) same = false;
    if (shared !== after[key]) shares = true;
    kept[key] = shared;
  }
  if (same) return previous;
  return shares ? kept as T : next;
}
