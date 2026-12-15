import { useCallback, useState } from "react";

export interface Saying {
  text: string;
  turn: number;
}

export function useSaid(): [Saying, (text: string) => void] {
  const [said, setSaid] = useState<Saying>({ text: "", turn: 0 });
  const say = useCallback((text: string) => setSaid(({ turn }) => ({ text, turn: turn + 1 })), []);
  return [said, say];
}
