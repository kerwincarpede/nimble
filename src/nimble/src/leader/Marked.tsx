import type { ReactNode } from "react";
import type { Mark } from "./snippetFilter";

const CLIPBOARD = /\{clipboard\}/g;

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
  let at = 0;
  for (const { 0: tag, index } of tags ? text.matchAll(CLIPBOARD) : []) {
    plain(at, index);
    parts.push(<span key={index} className="snippet-tag">Clipboard</span>);
    at = index + tag.length;
  }
  plain(at, text.length);
  return <>{parts}</>;
}
