import { memo, useEffect, useEffectEvent, useId, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type PointerEvent, type ReactNode, type Ref } from "react";
import type { Platform } from "../runtime/types";
import { inPlainWords } from "../snippets/placeholders";
import Marked from "./Marked";
import { keyCap } from "./menuKeys";
import { appsLabel, excerpt, matchOf, preview, type SnippetChoice } from "./snippetFilter";
import { brokenFile } from "./snippetError";
import { drawnRows, heading, ONE_ROW, placesOf, roomFor, ROW, rowInView, rowTop, scrollFor } from "./snippetRoom";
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
  onNew: (name: string) => void;
}

const SHORTEST_THUMB = 0.1;
const REDRAW_EVERY = 2 * ROW;
const LINE = 18;
const PEEK_LINES = 4;
const SLOW_MS = 200;
const ABOUT_LINE = 26;
const ABOUT_LINES = 44;

const drawn = (path: string) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d={path} />
  </svg>
);
const FIND = drawn("M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 0 0 0-13M15.3 15.3L20 20");
const BACK = drawn("M20 12H4.5M11 5L4 12L11 19");
const CLEAR = drawn("M6.5 6.5L17.5 17.5M17.5 6.5L6.5 17.5");
const PLUS = drawn("M12 5V19M5 12H19");
const WARN = drawn("M12 4L21.5 20H2.5Z M12 10.5V14.5M12 17.2V17.3");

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
  const { name: marks, app, line, marks: lineMarks } = matchOf(snippet, filter);
  const shown = line ?? preview(text);
  const said = inPlainWords(shown);
  const tag = app ?? (elsewhere ? appsLabel(apps) : "");
  return (
    <button
      id={id}
      type="button"
      role="option"
      tabIndex={-1}
      aria-label={name}
      aria-description={app || elsewhere ? `${apps.join(", ")}: ${said}` : said}
      aria-selected={on}
      aria-posinset={place + 1}
      aria-setsize={count}
      data-place={place}
      data-end={end}
      className={`ov-snippet${on ? " on" : ""}${pressed ? " pressed" : ""}`}
      style={{ top }}
    >
      <b><Marked text={name} marks={marks} /></b>
      <small><Marked text={shown} marks={lineMarks} tags /></small>
      {tag && <em>{app ? <mark>{app}</mark> : tag}</em>}
    </button>
  );
});

function NewRow({ id, name, about }: { id: string; name: string; about: string }) {
  return (
    <button id={id} type="button" role="option" tabIndex={-1} aria-label={name ? `New snippet "${name}"` : "New snippet"} aria-description={about} aria-selected="true" data-new data-end="first last" className="ov-snippet on">
      {PLUS}<b>New snippet</b>{name && <small>"{name}"</small>}
    </button>
  );
}

function Broken({ error }: { error: string }) {
  const { place, reason } = brokenFile(error);
  return <>{WARN}<div><b>Nimble can't read your snippets.</b>{place && <code>{place}</code>}<p>{reason}</p></div></>;
}

function Slow() {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setSlow(true), SLOW_MS);
    return () => clearTimeout(timer);
  }, []);
  return slow && <span role="status" className="ov-count">Loading…</span>;
}

function Hint({ keys, children }: { keys: string; children: ReactNode }) {
  return <span><i className={/^\w/.test(keys) ? "word" : undefined}>{keys}</i>{children}</span>;
}

export default function SnippetsPanel({ panel, shown, captured, firing, skin, platform, onBack, onPaste, onNew }: Props) {
  const ids = useId();
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const peek = useRef<HTMLDivElement>(null);
  const pointer = useRef<string | null>(null);
  const [scrolled, setScrolled] = useState(0);
  const { groups, at, chosen, making, filter, selector, error } = shown;
  const { places, count, height } = placesOf(groups);
  const rows = drawnRows(places, count, at, scrolled);
  const any = count > 0;
  const offered = any || making !== null;
  const nothing = selector?.total ? "No snippet matches" : "No snippets yet";
  const total = selector?.total ?? 0;
  const searching = any && filter.trim() !== "";
  const far = useMemo(() => new Set(selector?.elsewhere), [selector]);
  const about = total ? "Opens Nimble so you can write it." : "A snippet is text you paste from here, like an address or a reply.";
  const listed = any ? height : ONE_ROW + (total ? ABOUT_LINE : ABOUT_LINES);
  const resting = roomFor(selector?.groups ?? [], selector?.elsewhere.length ?? 0);
  const room = any ? Math.max(listed, resting) : resting;
  const short = making !== null && total > 0;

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
    const { title, held, fade } = heading(places, scrollTop);
    shelf.dataset.title = title;
    shelf.style.setProperty("--held", `${held}px`);
    shelf.style.setProperty("--fade", String(fade));
    shelf.style.setProperty("--thumb", String(thumb));
    shelf.style.setProperty("--scroll", String(((1 - thumb) * scrollTop) / Math.max(1, scrollHeight - clientHeight)));
  };

  const settle = useEffectEvent(() => {
    if (list.current) list.current.scrollTop = scrollFor(places, count, at, list.current.scrollTop, list.current.clientHeight);
    if (peek.current) peek.current.style.setProperty("--lines", String(Math.max(PEEK_LINES, Math.floor((peek.current.clientHeight - LINE / 2) / LINE))));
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
      className={`ov-panel ov-snippets${short ? " making" : ""}`}
      data-short={short || undefined}
      style={{ "--room": `${room}px`, "--listed": `${listed}px` } as CSSProperties}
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
            aria-expanded={offered}
            aria-controls={`${ids}-list`}
            aria-activedescendant={any ? `${ids}-${at}` : offered ? `${ids}-new` : undefined}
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
        {!selector && !error && <Slow />}
        {any && <span className="ov-count" aria-hidden="true">{searching ? `${count} of ${total}` : total === 1 ? "1 snippet" : `${total} snippets`}</span>}
        {filter
          ? <button type="button" tabIndex={-1} aria-label="Clear" onClick={() => shown.setFilter("")}>{CLEAR}</button>
          : <button type="button" tabIndex={-1} aria-label="Back" onClick={onBack}>{BACK}</button>}
      </div>
      <div className="ov-body">
        {selector?.problem && <p id={`${ids}-problem`} className="ov-problem">{WARN}<span>Showing your last good snippets.</span></p>}
        <div className="ov-shelf" hidden={!offered}>
          <div
            ref={list}
            id={`${ids}-list`}
            className="ov-found"
            role="listbox"
            aria-label="Snippets"
            onClick={(event) => {
              const row = rowOf(event.target);
              if (row?.dataset.new !== undefined) onNew(making ?? "");
              else if (row) onPaste(row.getAttribute("aria-label") ?? "");
            }}
            onScroll={(event) => {
              showEnds();
              const { scrollTop, clientHeight } = event.currentTarget;
              setScrolled(Math.floor(scrollTop / REDRAW_EVERY) * REDRAW_EVERY);
              const seen = any && firing === null ? rowInView(places, count, at, scrollTop, clientHeight) : at;
              if (seen !== at) shown.choose(seen);
            }}
          >
            <div className="ov-rows" role="presentation" style={{ height: listed }}>
              {making !== null && (
                <div role="group" aria-label={nothing} className="ov-group">
                  <div className="ov-title" aria-hidden="true">{nothing}</div>
                  <NewRow id={`${ids}-new`} name={making} about={about} />
                  <p className="ov-about" aria-hidden="true">{about}</p>
                </div>
              )}
              {places.map(({ title, first, top, height: tall }, group) => {
                const { snippets } = groups[group];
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
                          elsewhere={far.has(snippet)}
                        />
                      );
                    })}
                  </div>
                );
              })}
            </div>
          </div>
        </div>
        <div role="status" className={offered ? "ov-heard" : `ov-none${error ? " bad" : ""}${total ? " roomy" : ""}`}>
          {any && searching && `${count} of ${total} snippets`}
          {making !== null && `${nothing}.`}
          {error && <Broken error={error} />}
          {selector && !offered && <><b>No snippets for this app.</b><span>Type to search all your snippets.</span></>}
        </div>
      </div>
      {(selector || error) && (
        <div className="ov-foot">
          {any && <div ref={peek} className="ov-peek"><p>{chosen && <Marked text={excerpt(chosen.text)} tags />}</p></div>}
          {short && <div className="ov-peek" />}
          <div className="ov-hints" aria-hidden="true">
            {count > 1 && <Hint keys="↑↓">Choose</Hint>}
            {any && <Hint keys={keyCap("Enter", platform)}>Paste</Hint>}
            {making !== null && <Hint keys={keyCap("Enter", platform)}>Create</Hint>}
            {filter ? <Hint keys={keyCap("Escape", platform)}>Close</Hint> : <Hint keys={keyCap("Backspace", platform)}>Back</Hint>}
          </div>
        </div>
      )}
    </div>
  );
}
