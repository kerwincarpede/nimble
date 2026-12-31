import { useImperativeHandle, useLayoutEffect, useRef, type Ref } from "react";
import { Icon } from "../app/icons";
import { cursorTooFar, FURTHEST_CURSOR, MARKER, markers, TODAY, today, withMarker } from "./draft";
import { rewrite } from "./typing";

const TOKENS = /(\{cursor\}|\{today\})/;

export interface TextFieldHandle {
  focus: () => void;
  selectAll: () => void;
}

interface Props {
  ref: Ref<TextFieldHandle>;
  id: string;
  value: string;
  problem: string | null;
  onChange: (text: string) => void;
}

function meaning(text: string): string {
  const parts = [
    text.includes(MARKER) && `You carry on typing at ${MARKER}.`,
    text.includes(TODAY) && `${TODAY} pastes as ${today()}.`,
  ].filter(Boolean);
  return parts.join(" ");
}

export function TextField({ ref, id, value, problem, onChange }: Props) {
  const field = useRef<HTMLTextAreaElement>(null);
  const marks = useRef<HTMLDivElement>(null);
  const visited = useRef(false);
  const tooMany = markers(value) > 1;
  const tooFar = cursorTooFar(value);
  const trouble = tooMany ? `Keep only one ${MARKER}. The cursor can't be in two places.` : problem;

  useImperativeHandle(ref, () => ({
    focus: () => field.current?.focus(),
    selectAll: () => {
      field.current?.focus();
      field.current?.select();
    },
  }), []);

  const follow = () => {
    if (marks.current && field.current) marks.current.scrollTop = field.current.scrollTop;
  };
  useLayoutEffect(follow, [value]);

  const insert = (place: (text: string, start: number, end: number) => { text: string; caret: number }) => {
    const area = field.current;
    if (!area) return;
    const end = area.value.length;
    const placed = visited.current ? place(area.value, area.selectionStart, area.selectionEnd) : place(area.value, end, end);
    rewrite(area, placed.text, placed.caret);
  };

  return (
    <div className="field snip-text">
      <label htmlFor={id}>Text</label>
      <div className="snip-sheet">
        <div className="snip-write">
          <div ref={marks} className="snip-marks" aria-hidden="true">
            {value.split(TOKENS).map((part, index) => index % 2 ? <mark key={index} className={tooMany && part === MARKER ? "bad" : undefined}>{part}</mark> : part)}{"\n"}
          </div>
          <textarea ref={field} id={id} spellCheck={false} value={value} placeholder="What Nimble pastes, on as many lines as you like"
            aria-invalid={!!trouble} aria-describedby={`${id}-help ${id}-problem`}
            onScroll={follow} onFocus={() => { visited.current = true; }} onChange={(event) => onChange(event.target.value)} />
        </div>
        <div className="snip-tools">
          <span role="group" aria-label="Insert">
            <button type="button" className="btn sm ghost" title={`Insert ${MARKER}, where the cursor goes after pasting`} onClick={() => insert(withMarker)}><Icon name="caret" />Cursor</button>
            <button type="button" className="btn sm ghost" title={`Insert ${TODAY}, which becomes the date you paste on`} onClick={() => insert((text, start, end) => ({ text: text.slice(0, start) + TODAY + text.slice(end), caret: start + TODAY.length }))}><Icon name="calendar" />Today's date</button>
          </span>
          <small id={`${id}-help`}>{!tooMany && meaning(value)}</small>
        </div>
      </div>
      <div id={`${id}-problem`} aria-live="polite">
        {trouble ? <p className="msg bad"><Icon name="warn" />{trouble}</p>
          : tooFar && <p className="msg warn"><Icon name="warn" />{MARKER} is more than {FURTHEST_CURSOR.toLocaleString("en-GB")} characters from the end, so the cursor stays at the end.</p>}
      </div>
    </div>
  );
}
