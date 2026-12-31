import { memo, useEffect, useEffectEvent, useId, useLayoutEffect, useRef, useState, type CSSProperties, type PointerEvent, type ReactNode, type Ref } from "react";
import type { Platform } from "../runtime/types";
import { keyCap } from "./menuKeys";
import { appsLabel, excerpt, marksOf, preview, type SnippetChoice } from "./snippetFilter";
import { drawnRows, placesOf, roomFor, ROW, rowTop, scrollFor } from "./snippetRoom";
import type { SnippetsShown } from "./useSnippetSelector";
import "./snippetsPanel.css";

interface Props {
  panel: Ref<HTMLDivElement>;
  shown: SnippetsShown;
  captured: boolean;
  firing: string | null;
  skin: string;
  platform: Platform;
  onBack: () => void;
  onPaste: (name: string) => void;
}

const SHORTEST_THUMB = 0.1;
const REDRAW_EVERY = 2 * ROW;

const drawn = (path: string) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d={path} />
  </svg>
);
const FIND = drawn("M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 0 0 0-13M15.3 15.3L20 20");
const BACK = drawn("M9 4H22V20H9L2 12Z M12 9L18 15M18 9L12 15");
const WARN = drawn("M12 4L21.5 20H2.5Z M12 10.5V14.5M12 17.2V17.3");

function Name({ snippet, filter }: { snippet: SnippetChoice; filter: string }) {
  const { name } = snippet;
  const parts: ReactNode[] = [];
  let at = 0;
  for (const [from, to] of marksOf(snippet, filter)) {
    parts.push(name.slice(at, from), <mark key={from}>{name.slice(from, to)}</mark>);
    at = to;
  }
  return <b>{parts}{name.slice(at)}</b>;
}

interface RowProps {
  id: string;
  snippet: SnippetChoice;
  filter: string;
  place: number;
  count: number;
  top: number;
  end: string | undefined;
  on: boolean;
  pressed: boolean;
  elsewhere: boolean;
}

const rowOf = (target: EventTarget) => target instanceof Element ? target.closest<HTMLElement>(".ov-snippet") : null;

const Row = memo(function Row({ id, snippet, filter, place, count, top, end, on, pressed, elsewhere }: RowProps) {
  const { name, text, apps } = snippet;
  const line = preview(text);
  return (
    <button
      id={id}
      type="button"
      role="option"
      tabIndex={-1}
      aria-label={name}
      aria-description={elsewhere ? `${apps.join(", ")}: ${line}` : line}
      aria-selected={on}
      aria-posinset={place + 1}
      aria-setsize={count}
      data-place={place}
      data-end={end}
      className={`ov-snippet${on ? " on" : ""}${pressed ? " pressed" : ""}`}
      style={{ top }}
    >
      <Name snippet={snippet} filter={filter} />
      <small>{line}</small>
      {elsewhere && <em>{appsLabel(apps)}</em>}
    </button>
  );
});

function Message({ shown: { selector, error, filter } }: { shown: SnippetsShown }) {
  if (error) return <>{WARN}<b>{error}</b></>;
  if (!selector) return null;
  if (!selector.total) return <><b>No snippets yet.</b><span>Add one on the Snippets page in Nimble.</span></>;
  if (filter.trim()) return <b>No snippet matches.</b>;
  return <><b>No snippets for this app.</b><span>Type to search all your snippets.</span></>;
}

function Hint({ keys, children }: { keys: string; children: ReactNode }) {
  return <span><i className={/^\w/.test(keys) ? "word" : undefined}>{keys}</i>{children}</span>;
}

export default function SnippetsPanel({ panel, shown, captured, firing, skin, platform, onBack, onPaste }: Props) {
  const ids = useId();
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const pointer = useRef<string | null>(null);
  const [scrolled, setScrolled] = useState(0);
  const { groups, at, chosen, filter, selector } = shown;
  const { places, count, height } = placesOf(groups);
  const rows = drawnRows(places, count, at, scrolled);
  const any = count > 0;
  const total = selector?.total ?? 0;
  const searching = any && filter.trim() !== "";
  const room = roomFor(selector?.groups ?? [], selector?.elsewhere.length ?? 0);

  useEffect(() => {
    if (!captured) input.current?.focus();
  }, [captured]);

  useLayoutEffect(() => {
    if (captured && input.current) input.current.scrollLeft = input.current.scrollWidth;
  }, [captured, filter]);

  const showEnds = () => {
    const element = list.current;
    const shelf = element?.parentElement;
    if (!element || !shelf) return;
    const { scrollTop, clientHeight, scrollHeight } = element;
    shelf.toggleAttribute("data-more-above", scrollTop > 1);
    shelf.toggleAttribute("data-more-below", scrollTop + clientHeight < scrollHeight - 1);
    const thumb = Math.max(SHORTEST_THUMB, clientHeight / Math.max(1, scrollHeight));
    shelf.style.setProperty("--thumb", String(thumb));
    shelf.style.setProperty("--scroll", String(((1 - thumb) * scrollTop) / Math.max(1, scrollHeight - clientHeight)));
  };

  const settle = useEffectEvent(() => {
    if (list.current) list.current.scrollTop = scrollFor(places, count, at, list.current.scrollTop, list.current.clientHeight);
    showEnds();
  });

  useLayoutEffect(() => settle(), [at, filter, groups]);

  useEffect(() => {
    if (!list.current || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => settle());
    observer.observe(list.current);
    return () => observer.disconnect();
  }, []);

  const point = (event: PointerEvent) => {
    const spot = `${event.clientX} ${event.clientY}`;
    const before = pointer.current;
    pointer.current = spot;
    if (firing !== null || before === null || before === spot) return;
    const place = rowOf(event.target)?.dataset.place;
    if (place !== undefined && Number(place) !== at) shown.choose(Number(place));
  };

  return (
    <div
      ref={panel}
      className="ov-panel ov-snippets"
      style={{ "--room": `${room}px` } as CSSProperties}
      onMouseDown={(event) => { if (event.target !== input.current) event.preventDefault(); }}
      onPointerMove={point}
    >
      {skin === "halo" && <div className="ov-rim" aria-hidden="true" />}
      <div className="ov-seek">
        {FIND}
        <div className="ov-entry">
          <input
            ref={input}
            className="ov-find"
            type="text"
            role="combobox"
            aria-label="Find a snippet"
            aria-expanded={any}
            aria-controls={`${ids}-list`}
            aria-activedescendant={any ? `${ids}-${at}` : undefined}
            aria-autocomplete="list"
            aria-describedby={selector?.problem ? `${ids}-problem` : undefined}
            autoComplete="off"
            spellCheck={false}
            placeholder="Find a snippet"
            readOnly={captured}
            value={filter}
            onChange={(event) => shown.setFilter(event.target.value)}
          />
          {captured && <span className="ov-typed" aria-hidden="true">{filter}</span>}
        </div>
        {searching && <span className="ov-count" aria-hidden="true">{count} of {total}</span>}
        <button type="button" tabIndex={-1} aria-label="Back" onClick={onBack}>{BACK}</button>
      </div>
      <div className="ov-body">
        {selector?.problem && <p id={`${ids}-problem`} className="ov-problem">{WARN}<span>{selector.problem}</span></p>}
        <div className="ov-shelf" hidden={!any}>
          <div
            ref={list}
            id={`${ids}-list`}
            className="ov-found"
            role="listbox"
            aria-label="Snippets"
            onClick={(event) => {
              const name = rowOf(event.target)?.getAttribute("aria-label");
              if (name) onPaste(name);
            }}
            onScroll={(event) => {
              showEnds();
              setScrolled(Math.floor(event.currentTarget.scrollTop / REDRAW_EVERY) * REDRAW_EVERY);
            }}
          >
            <div className="ov-rows" role="presentation" style={{ height }}>
              {places.map(({ title, first, top, height: tall }, group) => {
                const { snippets, elsewhere = false } = groups[group];
                return (
                  <div key={title} role="group" aria-label={title} className="ov-group" style={{ height: tall }}>
                    <div className="ov-title" aria-hidden="true">{title}</div>
                    {rows.filter((row) => row >= first && row < first + snippets.length).map((row) => {
                      const snippet = snippets[row - first];
                      return (
                        <Row
                          key={snippet.name}
                          id={`${ids}-${row}`}
                          snippet={snippet}
                          filter={filter}
                          place={row}
                          count={count}
                          top={rowTop(places, row) - top}
                          end={[row === first && "first", row === first + snippets.length - 1 && "last"].filter(Boolean).join(" ") || undefined}
                          on={row === at}
                          pressed={firing === snippet.name}
                          elsewhere={elsewhere}
                        />
                      );
                    })}
                  </div>
                );
              })}
            </div>
          </div>
        </div>
        <div role="status" className={any ? "ov-heard" : `ov-none${shown.error ? " bad" : ""}${total ? " roomy" : ""}`}>
          {any ? searching && `${count} of ${total} snippets` : <Message shown={shown} />}
        </div>
      </div>
      {(selector || shown.error) && (
        <div className="ov-foot">
          {any && <div className="ov-peek"><p>{chosen && excerpt(chosen.text)}</p></div>}
          <div className="ov-hints" aria-hidden="true">
            {any && <><Hint keys="↑↓">Choose</Hint><Hint keys={keyCap("Enter", platform)}>Paste</Hint></>}
            {filter ? <Hint keys={keyCap("Escape", platform)}>Close</Hint> : <Hint keys={keyCap("Backspace", platform)}>Back</Hint>}
          </div>
        </div>
      )}
    </div>
  );
}
