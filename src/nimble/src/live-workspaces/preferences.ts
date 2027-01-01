import { displayPreference, MAIN_DISPLAY, matchDisplay, type Displays } from "./presentation";

export function preferring(preferred: string[], target: Displays[number], displays: Displays): string[] {
  const isTarget = (wanted: string) => wanted !== MAIN_DISPLAY && matchDisplay(wanted, displays)?.id === target.id;
  const isHere = (wanted: string) => !!matchDisplay(wanted, displays);
  const saved = preferred.findIndex(isTarget);
  const entry = preferred[saved] ?? displayPreference(target, displays);
  if (target.builtIn) {
    const at = saved < 0 ? preferred.length : saved;
    const ahead = preferred.slice(0, at);
    return [
      ...ahead.filter((wanted) => !isHere(wanted)), entry, ...ahead.filter(isHere),
      ...preferred.slice(at).filter((wanted) => !isTarget(wanted)),
    ];
  }
  const others = preferred.filter((wanted) => !isTarget(wanted));
  const firstHere = others.findIndex(isHere);
  others.splice(firstHere < 0 ? others.length : firstHere, 0, entry);
  return others;
}

export function added(preferred: string[], display: string): string[] {
  const main = preferred.includes(MAIN_DISPLAY) ? preferred.indexOf(MAIN_DISPLAY) : preferred.length;
  return [...preferred.slice(0, main), display, ...preferred.slice(main)];
}

export function swapped(preferred: string[], from: number, to: number): string[] {
  const next = [...preferred];
  [next[from], next[to]] = [next[to], next[from]];
  return next;
}

export function undoPreferences(now: string[], before: string[], after: string[]): string[] {
  if (now.join("\n") === after.join("\n")) return before;
  const kept = now.filter((wanted) => before.includes(wanted) || !after.includes(wanted));
  for (const [index, wanted] of before.entries()) if (!after.includes(wanted) && !kept.includes(wanted)) kept.splice(index, 0, wanted);
  return kept;
}
