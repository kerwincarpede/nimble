import { memo, useCallback, useImperativeHandle, useLayoutEffect, useRef, useState, type KeyboardEvent, type Ref } from "react";
import Marked from "../leader/Marked";
import { matchOf, preview } from "../leader/snippetFilter";
import type { Snippet } from "./api";
import { inPlainWords } from "./placeholders";

const ROW = 54;
const INSET = 2;
const SPARE = 6;
const STEP = 4;
const FADE = 28;
const FIRST_ROOM = 800;
const READ_AHEAD = 600;

interface RowProps {
  snippet: Snippet;
  filter: string;
  place: number;
  count: number;
  current: boolean;
  stop: boolean;
  onOpen: (name: string) => void;
}

const Row = memo(function Row({ snippet, filter, place, count, current, stop, onOpen }: RowProps) {
  const { name, text, apps } = snippet;
  const { name: marks, app, line, marks: lineMarks } = matchOf(snippet, filter);
  const first = app ?? apps[0];
  const everywhere = apps.join(", ") || "Everywhere";
  return (
    <li aria-setsize={count} aria-posinset={place + 1} style={{ top: INSET + place * ROW, height: ROW }}>
      <button type="button" className={`wsr snip-row${current ? " sel" : ""}`} data-snippet={name} tabIndex={stop ? 0 : -1}
        aria-current={current} aria-label={name} aria-description={line ? `${everywhere}. ${inPlainWords(line)}` : everywhere} onClick={() => onOpen(name)}>
        <b><Marked text={name} marks={marks} /></b>
        {first && <span className="snip-app" title={everywhere}><span>{app ? <mark>{app}</mark> : first}</span>{apps.length > 1 && <span>+{apps.length - 1}</span>}</span>}
        <small><Marked text={line ?? preview(text.slice(0, READ_AHEAD))} marks={lineMarks} tags /></small>
      </button>
    </li>
  );
});

export interface SnippetListHandle {
  focus: (name: string) => boolean;
}

interface Props {
  ref: Ref<SnippetListHandle>;
  snippets: Snippet[];
  filter: string;
  current: string | null;
  onOpen: (name: string) => void;
  onLeaveUp: () => void;
}

export const SnippetList = memo(function SnippetList({ ref, snippets, filter, current, onOpen, onLeaveUp }: Props) {
  const scroller = useRef<HTMLDivElement>(null);
  const wanted = useRef<string | null>(null);
  const [visited, setVisited] = useState<string | null>(null);
  const [filtered, setFiltered] = useState(filter);
  const [scrolled, setScrolled] = useState(0);
  const [room, setRoom] = useState(FIRST_ROOM);
  const [edges, setEdges] = useState("");
  if (filtered !== filter) {
    setFiltered(filter);
    setScrolled(0);
  }

  const count = snippets.length;
  const placeOf = useCallback((name: string | null) => name === null ? -1 : snippets.findIndex((snippet) => snippet.name === name), [snippets]);
  const open = placeOf(current);
  const stop = Math.max(0, [placeOf(visited), open].find((place) => place >= 0) ?? 0);
  const shown = Math.ceil(room / ROW) + 1;
  const from = Math.max(0, Math.min(scrolled, count - shown) - SPARE);
  const drawn = [...snippets.keys()].slice(from, from + shown + STEP + 2 * SPARE);
  if (count && stop < drawn[0]) drawn.unshift(stop);
  else if (count && !drawn.includes(stop)) drawn.push(stop);

  const measure = useCallback(() => {
    const list = scroller.current;
    if (!list) return;
    setScrolled(Math.floor(list.scrollTop / ROW / STEP) * STEP);
    setEdges([list.scrollTop > INSET && "above", list.scrollTop + list.clientHeight < list.scrollHeight - INSET && "below"].filter(Boolean).join(" "));
    if (list.clientHeight) setRoom(list.clientHeight);
  }, []);
  useLayoutEffect(() => {
    const list = scroller.current;
    if (!list || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(list);
    if (list.firstElementChild) observer.observe(list.firstElementChild);
    return () => observer.disconnect();
  }, [measure]);

  const reveal = useCallback((place: number) => {
    const list = scroller.current;
    if (!list || place < 0) return;
    const highest = Math.max(0, place * ROW - FADE);
    const lowest = (place + 1) * ROW + 2 * INSET + FADE - list.clientHeight;
    if (list.scrollTop > highest) list.scrollTop = highest;
    else if (list.scrollTop < lowest) list.scrollTop = lowest;
  }, []);
  const lastFilter = useRef(filter);
  useLayoutEffect(() => {
    const searching = filter.trim() !== "" && filter !== lastFilter.current;
    if (filter !== lastFilter.current && scroller.current) scroller.current.scrollTop = 0;
    lastFilter.current = filter;
    if (!searching) reveal(open);
  }, [filter, open, reveal]);

  const rowOf = (name: string) => scroller.current?.querySelector<HTMLButtonElement>(`[data-snippet="${CSS.escape(name)}"]`);
  const focus = (name: string) => {
    const place = placeOf(name);
    if (place < 0) return false;
    reveal(place);
    const row = rowOf(name);
    if (row) row.focus({ preventScroll: true });
    else {
      wanted.current = name;
      setVisited(name);
    }
    return true;
  };
  useLayoutEffect(() => {
    const name = wanted.current;
    const row = name !== null && rowOf(name);
    if (!row) return;
    wanted.current = null;
    row.focus({ preventScroll: true });
  });
  useImperativeHandle(ref, () => ({ focus }));

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const at = placeOf((event.target as HTMLElement).dataset.snippet ?? null);
    const next = { ArrowDown: Math.min(at + 1, count - 1), ArrowUp: at - 1, Home: 0, End: count - 1 }[event.key];
    if (next === undefined || at < 0) return;
    event.preventDefault();
    if (next < 0) onLeaveUp();
    else focus(snippets[next].name);
  };

  return (
    <div ref={scroller} className="snip-rows" hidden={!count} data-more={edges || undefined} onScroll={measure}>
      <ul className="wsl" aria-label="Snippet list" style={{ height: count * ROW + 2 * INSET }} onKeyDown={onKeyDown}
        onFocus={({ target }) => setVisited((target as HTMLElement).dataset.snippet ?? null)}
        onBlur={({ currentTarget, relatedTarget }) => { if (!currentTarget.contains(relatedTarget)) setVisited(null); }}>
        {drawn.map((place) => (
          <Row key={snippets[place].name} snippet={snippets[place]} filter={filter} place={place} count={count} current={place === open} stop={place === stop} onOpen={onOpen} />
        ))}
      </ul>
    </div>
  );
});
