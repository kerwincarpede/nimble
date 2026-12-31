import type { ReactNode } from "react";
import { CLIPBOARD, piecesOf } from "../snippets/placeholders";
import type { Mark } from "./snippetFilter";

export default function Marked({ text, marks = [], tags = false }: { text: string; marks?: Mark[]; tags?: boolean }) {
  const parts: ReactNode[] = [];
  const plain = (from: number, to: number) => {
    let at = from;
    for (const [start, end] of marks) {
      const [first, last] = [Math.max(start, at), Math.min(end, to)];
      if (first >= last) continue;
      parts.push(text.slice(at, first), <mark key={first}>{text.slice(first, last)}</mark>);
      at = last;
    }
    parts.push(text.slice(at, to));
  };
  for (const { at, written, works, plain: words } of tags ? piecesOf(text) : []) {
    const end = at + written.length;
    if (works && written === CLIPBOARD) parts.push(<span key={at} className="snippet-tag">Clipboard</span>);
    else if (words !== written) {
      plain(at, at + 1);
      plain(at + 2, end);
    } else plain(at, end);
  }
  if (!tags) plain(0, text.length);
  return <>{parts}</>;
}
