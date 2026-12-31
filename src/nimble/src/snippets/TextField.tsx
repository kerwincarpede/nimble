import { useImperativeHandle, useLayoutEffect, useRef, type Ref } from "react";
import { Icon } from "../app/icons";
import Menu from "../app/Menu";
import { cursorTooFar, FURTHEST_CURSOR, markers, withMarker } from "./draft";
import { CLIPBOARD, MARKER, MOMENT_NAMES, momentOf, nearMiss, piecesOf, TIME, TODAY, TODAY_LONG, usedIn } from "./placeholders";
import { rewrite } from "./typing";

const MOMENT_LABELS: Record<string, string> = { [TODAY]: "Date", [TODAY_LONG]: "Long date", [TIME]: "Time" };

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
  const used = usedIn(text);
  const moments = MOMENT_NAMES.filter((name) => used.has(name)).map((name) => `${name} is ${momentOf(name)}`);
  return [
    used.has(MARKER) && `You carry on typing at ${MARKER}.`,
    used.has(CLIPBOARD) && `${CLIPBOARD} is what you copied last.`,
    moments.length > 0 && `${moments.join(", ")}.`,
  ].filter(Boolean).join(" ");
}

export function TextField({ ref, id, value, problem, onChange }: Props) {
  const field = useRef<HTMLTextAreaElement>(null);
  const marks = useRef<HTMLDivElement>(null);
  const visited = useRef(false);
  const tooMany = markers(value) > 1;
  const tooFar = cursorTooFar(value);
  const miss = nearMiss(value);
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
  const insertPlain = (words: string) => insert((text, start, end) => ({ text: text.slice(0, start) + words + text.slice(end), caret: start + words.length }));

  return (
    <div className="field snip-text">
      <label htmlFor={id}>Text</label>
      <div className="snip-sheet">
        <div className="snip-write">
          <div ref={marks} className="snip-marks" aria-hidden="true">
            {piecesOf(value).map(({ at, written, works }) => works ? <mark key={at} className={tooMany && written === MARKER ? "bad" : undefined}>{written}</mark> : written)}{"\n"}
          </div>
          <textarea ref={field} id={id} spellCheck={false} value={value} placeholder="What Nimble pastes, on as many lines as you like"
            aria-invalid={!!trouble} aria-describedby={`${id}-help ${id}-problem`}
            onScroll={follow} onFocus={() => { visited.current = true; }} onChange={(event) => onChange(event.target.value)} />
        </div>
        <div className="snip-tools">
          <span role="group" aria-label="Insert">
            <button type="button" className="btn sm ghost" title={`Insert ${MARKER}, where the cursor goes after pasting`} onClick={() => insert(withMarker)}><Icon name="caret" />Cursor</button>
            <button type="button" className="btn sm ghost" title={`Insert ${CLIPBOARD}, which becomes the text you copied last`} onClick={() => insertPlain(CLIPBOARD)}><Icon name="paste" />Clipboard</button>
            <Menu floating label="Date or time" className="btn sm ghost" items={MOMENT_NAMES.map((name) => ({ label: MOMENT_LABELS[name], detail: momentOf(name), onSelect: () => insertPlain(name) }))}>
              <Icon name="calendar" />Date or time<Icon name="down" />
            </Menu>
          </span>
          <small id={`${id}-help`}>{!tooMany && meaning(value)}</small>
        </div>
      </div>
      <div id={`${id}-problem`} aria-live="polite">
        {trouble ? <p className="msg bad"><Icon name="warn" />{trouble}</p>
          : tooFar ? <p className="msg warn"><Icon name="warn" />{MARKER} is more than {FURTHEST_CURSOR.toLocaleString("en-GB")} characters from the end, so the cursor stays at the end.</p>
            : miss && (
              <p className="msg snip-miss">
                <Icon name="info" />
                <span>{miss.written} pastes just as it is. Did you mean {miss.meant}?</span>
                <button type="button" className="link-btn" onClick={() => {
                  const area = field.current;
                  if (area) rewrite(area, value.slice(0, miss.at) + miss.meant + value.slice(miss.at + miss.written.length), miss.at + miss.meant.length);
                }}>Use {miss.meant}</button>
              </p>
            )}
      </div>
    </div>
  );
}
