import { memo, useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import { Icon } from "../app/icons";
import type { Snippet } from "../snippets/api";
import { dated } from "../snippets/placeholders";
import Marked from "./Marked";
import { matching, matchOf, preview } from "./snippetFilter";

const LIST_EDGE = 4;
const ROW = 32;
const AROUND = 8;
const DRAWN = 24;

function showMore(list: HTMLElement | null) {
  if (!list) return;
  list.toggleAttribute("data-more-above", list.scrollTop > 1);
  list.toggleAttribute("data-more-below", list.scrollHeight - list.clientHeight - list.scrollTop > 1);
}

export default function SnippetChooser({ saved, value, autoFocus, onLeave, onReturn, onCancel, onChoose }: {
  saved: Snippet[];
  value: string;
  autoFocus: boolean;
  onLeave: () => void;
  onReturn: () => void;
  onCancel: () => void;
  onChoose: (name: string) => void;
}) {
  const ids = useId();
  const [search, setSearch] = useState("");
  const [active, setActive] = useState(() => Math.max(0, saved.findIndex(({ name }) => name === value)));
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const found = matching(saved, search);
  const at = Math.min(active, found.length - 1);
  const [first, setFirst] = useState(0);
  const from = Math.max(0, Math.min(first, found.length - DRAWN));
  const scrolled = (list: HTMLElement | null) => {
    if (!list) return;
    showMore(list);
    setFirst(Math.max(0, Math.floor((list.scrollTop / ROW - 1) / AROUND) * AROUND));
  };
  const choose = useRef(onChoose);

  useEffect(() => {
    choose.current = onChoose;
  });
  useEffect(() => {
    if (autoFocus) input.current?.focus({ preventScroll: true });
  }, [autoFocus]);
  useLayoutEffect(() => {
    if (list.current) {
      const top = (at - 1) * ROW;
      const bottom = (at + 2) * ROW + 2 * LIST_EDGE;
      if (top < list.current.scrollTop) list.current.scrollTop = top;
      else if (bottom > list.current.scrollTop + list.current.clientHeight) list.current.scrollTop = bottom - list.current.clientHeight;
    }
    scrolled(list.current);
  }, [at, found.length, search]);
  useEffect(() => {
    const resized = () => showMore(list.current);
    window.addEventListener("resize", resized);
    return () => window.removeEventListener("resize", resized);
  }, []);

  const [pick] = useState(() => (name: string) => choose.current(name));
  const [point] = useState(() => (index: number) => setActive(index));

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Escape") {
      if (search) {
        setSearch("");
        setActive(0);
      } else onCancel();
      event.stopPropagation();
    } else if (event.key === "ArrowDown") setActive(Math.min(at + 1, found.length - 1));
    else if (event.key === "ArrowUp") setActive(Math.max(at - 1, 0));
    else if (event.key === "Enter") {
      if (found[at]) pick(found[at].name);
    } else return;
    event.preventDefault();
  };

  return (
    <div className="cut-snippet-choose" onFocus={onReturn} onBlur={(event) => { if (document.activeElement !== event.target) onLeave(); }}>
      <label className="cut-snippet-find">
        <Icon name="search" />
        <input ref={input} type="text" role="combobox" aria-label="Find a snippet" placeholder="Find a snippet" autoComplete="off" spellCheck={false}
          aria-expanded={found.length > 0} aria-controls={`${ids}-list`} aria-autocomplete="list" aria-activedescendant={found[at] ? `${ids}-${at}` : undefined}
          value={search} onChange={(event) => {
            setSearch(event.target.value);
            setActive(0);
          }} onKeyDown={onKeyDown} />
      </label>
      <div ref={list} id={`${ids}-list`} className="cut-snippet-found" role="listbox" aria-label="Saved snippets" tabIndex={-1}
        onScroll={(event) => scrolled(event.currentTarget)} onMouseDown={(event) => event.preventDefault()}>
        {found.length > 0 && (
          <div role="presentation" style={{ height: found.length * ROW, paddingTop: from * ROW }}>
            {found.slice(from, from + DRAWN).map((snippet, drawn) => (
              <ChoiceRow key={snippet.name} id={`${ids}-${from + drawn}`} index={from + drawn} count={found.length} snippet={snippet} search={search} active={from + drawn === at} onPoint={point} onPick={pick} />
            ))}
          </div>
        )}
      </div>
      {!found.length && <p className="cut-snippet-nothing" role="status">No snippet matches.</p>}
    </div>
  );
}

const ChoiceRow = memo(function ChoiceRow({ id, index, count, snippet, search, active, onPoint, onPick }: {
  id: string;
  index: number;
  count: number;
  snippet: Snippet;
  search: string;
  active: boolean;
  onPoint: (index: number) => void;
  onPick: (name: string) => void;
}) {
  const { name, app, line, marks } = matchOf(snippet, search);
  return (
    <div id={id} role="option" aria-selected={active} aria-posinset={index + 1} aria-setsize={count} aria-label={snippet.name} onMouseMove={() => { if (!active) onPoint(index); }} onClick={() => onPick(snippet.name)}>
      <b><Marked text={snippet.name} marks={name} /></b>
      <span>
        {app && <>Works in <mark>{app}</mark>{line && " · "}</>}
        {(line || !app) && <Marked text={line ?? preview(dated(snippet.text))} marks={marks} tags />}
      </span>
    </div>
  );
});
