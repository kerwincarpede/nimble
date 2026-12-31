import { memo, useEffect, useRef, useState, type KeyboardEvent, type Ref } from "react";
import { preview } from "../leader/snippetFilter";
import type { Snippet } from "./api";
import { pasted } from "./draft";
import { rowOf } from "./rowOf";

const READ_AHEAD = 400;

interface RowProps {
  snippet: Snippet;
  current: boolean;
  stop: boolean;
  onOpen: (snippet: Snippet) => void;
}

const Row = memo(function Row({ snippet, current, stop, onOpen }: RowProps) {
  const { name, text, apps } = snippet;
  const [first, ...others] = apps;
  return (
    <li>
      <button type="button" className={`wsr snip-row${current ? " sel" : ""}`} data-snippet={name} tabIndex={stop ? 0 : -1}
        aria-current={current} aria-label={name} aria-description={apps.join(", ") || "Everywhere"} onClick={() => onOpen(snippet)}>
        <b>{name}</b>
        {first && <span className="snip-app" title={apps.join(", ")}><span>{first}</span>{others.length > 0 && <span>+{others.length}</span>}</span>}
        <small>{preview(pasted(text.slice(0, READ_AHEAD)))}</small>
      </button>
    </li>
  );
});

interface Props {
  ref: Ref<HTMLUListElement>;
  snippets: Snippet[];
  current: string | null;
  onOpen: (snippet: Snippet) => void;
  onLeaveUp: () => void;
}

export const SnippetList = memo(function SnippetList({ ref, snippets, current, onOpen, onLeaveUp }: Props) {
  const own = useRef<HTMLUListElement | null>(null);
  const [visited, setVisited] = useState<string | null>(null);
  const has = (name: string | null) => name !== null && snippets.some((snippet) => snippet.name === name);
  const stop = has(visited) ? visited : has(current) ? current : snippets[0]?.name;
  const place = current === null ? -1 : snippets.findIndex(({ name }) => name === current);

  useEffect(() => {
    if (current !== null && place >= 0) rowOf(own.current, current)?.scrollIntoView?.({ block: "nearest" });
  }, [current, place]);

  const onKeyDown = (event: KeyboardEvent<HTMLUListElement>) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const rows = [...event.currentTarget.querySelectorAll<HTMLButtonElement>("[data-snippet]")];
    const at = rows.findIndex((row) => row === document.activeElement);
    const next = { ArrowDown: Math.min(at + 1, rows.length - 1), ArrowUp: at - 1, Home: 0, End: rows.length - 1 }[event.key];
    if (next === undefined || at < 0) return;
    event.preventDefault();
    if (next < 0) onLeaveUp();
    else rows[next].focus();
  };

  return (
    <ul className="wsl" aria-label="Snippet list" onKeyDown={onKeyDown}
      onFocus={({ target }) => setVisited((target as HTMLElement).dataset.snippet ?? null)}
      onBlur={({ currentTarget, relatedTarget }) => { if (!currentTarget.contains(relatedTarget)) setVisited(null); }}
      ref={(node) => {
        own.current = node;
        if (typeof ref === "function") ref(node);
        else if (ref) ref.current = node;
      }}>
      {snippets.map((snippet) => (
        <Row key={snippet.name} snippet={snippet} current={snippet.name === current} stop={snippet.name === stop} onOpen={onOpen} />
      ))}
    </ul>
  );
});
