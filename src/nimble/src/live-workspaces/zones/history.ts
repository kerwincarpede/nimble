import { useState } from "react";
import type { KeyboardEvent } from "react";
import { shortcutKey } from "../../leader/menuKeys";

interface History<T> {
  previous: T[];
  value: T;
  next: T[];
}

export function useHistory<T>(initial: T, earlier: T[] = []) {
  const [history, setHistory] = useState<History<T>>(() => ({ previous: earlier, value: initial, next: [] }));
  const change = (update: (value: T) => T) => setHistory((current) => {
    const value = update(current.value);
    return value === current.value ? current : { previous: [...current.previous.slice(-79), current.value], value, next: [] };
  });
  const undo = () => setHistory((current) => {
    const value = current.previous[current.previous.length - 1];
    return value === undefined ? current : { previous: current.previous.slice(0, -1), value, next: [current.value, ...current.next] };
  });
  const redo = () => setHistory((current) => {
    const [value, ...next] = current.next;
    return value === undefined ? current : { previous: [...current.previous, current.value], value, next };
  });
  const restart = (value: T) => setHistory({ previous: [], value, next: [] });
  const onKeyDown = (event: KeyboardEvent) => {
    if ((!event.metaKey && !event.ctrlKey) || event.altKey || shortcutKey(event) !== "z") return;
    if (event.target instanceof HTMLInputElement && ["number", "search", "text"].includes(event.target.type)) return;
    event.preventDefault();
    if (event.shiftKey) redo();
    else undo();
  };
  return { value: history.value, canUndo: history.previous.length > 0, canRedo: history.next.length > 0, change, undo, redo, restart, onKeyDown };
}
