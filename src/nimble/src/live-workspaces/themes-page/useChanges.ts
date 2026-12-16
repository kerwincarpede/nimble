import { useCallback, useState } from "react";
import type { BarSettingsRequest } from "../../bar/api";
import type { BarSettings } from "../useBarSettings";
import { useSaid } from "./useSaid";

let visits = 0;

export function newVisit(): number {
  visits += 1;
  return visits;
}

interface Change {
  part: string;
  undo: BarSettingsRequest;
  visit?: number;
}

export interface MadeChange extends Change {
  request: BarSettingsRequest;
  text: string;
}

export interface Undo {
  what: string;
  last: boolean;
  run: () => void;
}

export function useChanges(save: BarSettings["save"]) {
  const [history, setHistory] = useState<Change[]>([]);
  const [said, say] = useSaid();

  const make = useCallback(async ({ request, text, ...change }: MadeChange) => {
    setHistory((entries) => {
      const last = entries.filter((entry) => entry.part === change.part).pop();
      return change.visit !== undefined && last?.visit === change.visit ? entries : [...entries, change];
    });
    if (await save(request)) say(text);
    else setHistory((entries) => entries.filter((entry) => entry !== change));
  }, [save, say]);
  const undoOf = (part: string, what: string): Undo | undefined => {
    const changes = history.filter((entry) => entry.part === part);
    const latest = changes.pop();
    if (!latest) return undefined;
    return {
      what,
      last: !changes.length,
      run: () => {
        setHistory((entries) => entries.filter((entry) => entry !== latest));
        void save(latest.undo).then((saved) => {
          if (saved) say("Change undone.");
          else setHistory((entries) => [...entries, latest]);
        });
      },
    };
  };
  return { make, undoOf, said };
}
