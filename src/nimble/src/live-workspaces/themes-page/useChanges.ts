import { useCallback, useState } from "react";
import type { BarSettingsRequest } from "../../bar/api";
import { SWITCH_KEYS, type HighlightSwitches } from "../../focus/highlight";
import type { BarSettings } from "../useBarSettings";
import { stable } from "../../leader/useLeaders";
import { useSaid } from "./useSaid";

let visits = 0;

export function newVisit(): number {
  visits += 1;
  return visits;
}

interface Change {
  part: string;
  undo?: BarSettingsRequest;
  switches?: Partial<HighlightSwitches>;
  switchedTo?: HighlightSwitches;
  visit?: number;
}

export interface MadeChange extends Change {
  undo: BarSettingsRequest;
  request: BarSettingsRequest;
  text: string;
}

export function switchesBefore(before: HighlightSwitches, next: HighlightSwitches): Partial<HighlightSwitches> | null {
  const changed = SWITCH_KEYS.filter((key) => before[key] !== next[key]);
  return changed.length ? Object.fromEntries(changed.map((key) => [key, before[key]])) : null;
}

export interface Undo {
  what: string;
  last: boolean;
  run: () => void;
}

interface Switches {
  now: HighlightSwitches;
  save: (switches: Partial<HighlightSwitches>) => Promise<boolean>;
}

function switchesKept({ switches, switchedTo }: Change, now: HighlightSwitches | undefined): boolean {
  return !switches || !switchedTo || !now || SWITCH_KEYS.every((key) => switches[key] === undefined || stable(now[key]) === stable(switchedTo[key]));
}

export function useChanges({ save, outsideChanges }: Pick<BarSettings, "save" | "outsideChanges">, highlight?: Switches) {
  const [history, setHistory] = useState<Change[]>([]);
  const [seen, setSeen] = useState(outsideChanges);
  if (seen !== outsideChanges) {
    setSeen(outsideChanges);
    setHistory([]);
  }
  const [said, say] = useSaid();

  const keep = useCallback(async (change: Change, saving: Promise<unknown>, text: string) => {
    setHistory((entries) => {
      const last = entries.filter((entry) => entry.part === change.part).pop();
      if (!last || change.visit === undefined || last.visit !== change.visit) return [...entries, change];
      const joined = { ...last, undo: last.undo ?? change.undo, switches: { ...change.switches, ...last.switches }, switchedTo: change.switchedTo ?? last.switchedTo };
      return entries.map((entry) => entry === last ? joined : entry);
    });
    const saved = Boolean(await saving);
    if (saved) say(text);
    else setHistory((entries) => entries.filter((entry) => entry !== change));
    return saved;
  }, [say]);
  const make = useCallback(({ request, text, ...change }: MadeChange) => keep(change, save(request), text), [keep, save]);
  const undoOf = (part: string, what: string): Undo | undefined => {
    const changes = history.filter((entry) => entry.part === part);
    const latest = changes.pop();
    if (!latest || !switchesKept(latest, highlight?.now)) return undefined;
    return {
      what,
      last: !changes.length,
      run: () => {
        setHistory((entries) => entries.filter((entry) => entry !== latest));
        void Promise.all([
          latest.undo ? save(latest.undo) : true,
          latest.switches && highlight ? highlight.save(latest.switches) : true,
        ]).then((saved) => {
          if (saved.every(Boolean)) say("Change undone.");
          else setHistory((entries) => [...entries, latest]);
        });
      },
    };
  };
  return { make, keep, undoOf, said };
}
