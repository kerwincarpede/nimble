import type { KeyboardEvent } from "react";

export function advances(event: KeyboardEvent): boolean {
  if (event.key !== "Enter" || event.defaultPrevented || event.repeat || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return false;
  const target = event.target as HTMLElement;
  return !target.closest("summary, a, select, pre, .try-keys") && !target.closest('button:not([role="radio"])');
}
