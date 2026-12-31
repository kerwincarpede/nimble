import { memo, useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { Icon } from "../app/icons";
import FileText from "../app/FileText";
import type { Snippet } from "../snippets/api";
import { unmarked } from "../snippets/draft";
import { useOpenSnippets } from "./openSnippets";
import { matching, preview } from "./snippetFilter";
import { useSavedSnippets } from "./useSavedSnippets";

const LIST_EDGE = 4;

export default function SnippetField({ value, autoFocus, onChange }: { value: string; autoFocus?: boolean; onChange: (name: string) => void }) {
  const { saved, error } = useSavedSnippets();
  const openSnippets = useOpenSnippets();
  const [changing, setChanging] = useState(false);
  const settled = useRef(false);
  const field = useRef<HTMLDivElement>(null);
  const change = useRef<HTMLButtonElement>(null);
  const chosen = saved?.find(({ name }) => name === value);
  const removed = !!value && !!saved && !chosen;
  const choosing = !value || removed || changing;

  useEffect(() => {
    if (choosing || !settled.current) return;
    settled.current = false;
    change.current?.focus({ preventScroll: true });
  }, [choosing]);

  const arriving = (autoFocus || changing) && choosing && !!saved;
  useEffect(() => {
    if (arriving) field.current?.scrollIntoView?.({ block: "start" });
  }, [arriving]);

  const settle = () => {
    settled.current = true;
    setChanging(false);
  };

  return (
    <div ref={field} className="field cut-snippet-field">
      <span className="label">Snippet</span>
      {removed && <div className="chip-note warn" role="status"><Icon name="warn" /><span>“{value}” was removed, so this key pastes nothing. {saved.length ? "Choose another snippet." : "Save one on the Snippets page, then choose it here."}</span></div>}
      {value && !choosing && (
        <div className="cut-snippet">
          <b>{value}</b>
          <button ref={change} type="button" className="btn sm" aria-label="Change snippet" onClick={() => setChanging(true)}>Change</button>
          {chosen && <p>{unmarked(chosen.text).trim()}</p>}
        </div>
      )}
      {error && <p className="msg bad" role="alert"><Icon name="warn" /><span><FileText text={error} /></span></p>}
      {choosing && saved && (saved.length ? (
        <SnippetChooser saved={saved} value={chosen?.name ?? ""} autoFocus={autoFocus || changing} onCancel={changing && chosen ? settle : undefined} onChoose={(name) => {
          if (name !== value) onChange(name);
          settle();
        }} />
      ) : (
        <div className="cut-snippet-none">
          <b>No snippets yet</b>
          {!removed && <span>Save text on the Snippets page, then choose it here.</span>}
          {openSnippets && <button type="button" className="btn sm" onClick={openSnippets}>Open Snippets</button>}
        </div>
      ))}
      {!choosing && <small>Pastes this text into the app in front.</small>}
    </div>
  );
}

function SnippetChooser({ saved, value, autoFocus, onCancel, onChoose }: {
  saved: Snippet[];
  value: string;
  autoFocus?: boolean;
  onCancel?: () => void;
  onChoose: (name: string) => void;
}) {
  const ids = useId();
  const [search, setSearch] = useState("");
  const [active, setActive] = useState(() => Math.max(0, saved.findIndex(({ name }) => name === value)));
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const found = matching(saved, search);
  const at = Math.min(active, found.length - 1);
  const choose = useRef(onChoose);

  useEffect(() => {
    choose.current = onChoose;
  });
  useEffect(() => {
    if (autoFocus) input.current?.focus({ preventScroll: true });
  }, [autoFocus]);
  useEffect(() => {
    const row = document.getElementById(`${ids}-${at}`);
    if (!list.current || !row) return;
    const top = row.offsetTop - LIST_EDGE;
    const bottom = row.offsetTop + row.offsetHeight + LIST_EDGE;
    if (top < list.current.scrollTop) list.current.scrollTop = top;
    else if (bottom > list.current.scrollTop + list.current.clientHeight) list.current.scrollTop = bottom - list.current.clientHeight;
  }, [at, ids, search]);

  const [pick] = useState(() => (name: string) => choose.current(name));

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Escape") {
      if (search) {
        setSearch("");
        setActive(0);
      } else if (onCancel) onCancel();
      else return;
      event.stopPropagation();
    } else if (event.key === "ArrowDown") setActive(Math.min(at + 1, found.length - 1));
    else if (event.key === "ArrowUp") setActive(Math.max(at - 1, 0));
    else if (event.key === "Enter") {
      if (found[at]) pick(found[at].name);
    } else return;
    event.preventDefault();
  };

  return (
    <div className="cut-snippet-choose">
      <label className="cut-snippet-find">
        <Icon name="search" />
        <input ref={input} type="text" role="combobox" aria-label="Find a snippet" placeholder="Find a snippet" autoComplete="off" spellCheck={false}
          aria-expanded={found.length > 0} aria-controls={`${ids}-list`} aria-autocomplete="list" aria-activedescendant={found[at] ? `${ids}-${at}` : undefined}
          value={search} onChange={(event) => {
            setSearch(event.target.value);
            setActive(0);
          }} onKeyDown={onKeyDown} />
      </label>
      <div ref={list} id={`${ids}-list`} className="cut-snippet-found" role="listbox" aria-label="Saved snippets" tabIndex={-1} onMouseDown={(event) => event.preventDefault()}>
        {found.map((snippet, index) => (
          <ChoiceRow key={snippet.name} id={`${ids}-${index}`} index={index} snippet={snippet} active={index === at} onPoint={setActive} onPick={pick} />
        ))}
      </div>
      {!found.length && <p className="cut-snippet-nothing" role="status">No snippet matches.</p>}
    </div>
  );
}

const ChoiceRow = memo(function ChoiceRow({ id, index, snippet, active, onPoint, onPick }: {
  id: string;
  index: number;
  snippet: Snippet;
  active: boolean;
  onPoint: (index: number) => void;
  onPick: (name: string) => void;
}) {
  return (
    <div id={id} role="option" aria-selected={active} aria-label={snippet.name} onMouseMove={() => { if (!active) onPoint(index); }} onClick={() => onPick(snippet.name)}>
      <b>{snippet.name}</b><span>{preview(unmarked(snippet.text))}</span>
    </div>
  );
});
