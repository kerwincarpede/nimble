import type { Ref } from "react";
import type { Platform } from "../runtime/types";
import { labelOf } from "./keymap";
import { legendOf, pairColumns, ROWS_SHOWN } from "./pairs";
import type { HelpMode, MenuItem } from "./types";

interface Props {
  panel: Ref<HTMLDivElement>;
  items: MenuItem[];
  crumbs: string[];
  feedback: string | null;
  waiting: boolean;
  helpMode: HelpMode;
  reporting: boolean;
  firing: string | null;
  skin: string;
  platform: Platform;
  press: (key: string) => void;
}

function Cap({ name, platform }: { name: string; platform: Platform }) {
  const { text, className } = legendOf(name, platform);
  return <kbd className={className}>{text}</kbd>;
}

export default function Pairs({ panel, items, crumbs, feedback, waiting, helpMode, reporting, firing, skin, platform, press }: Props) {
  const rim = skin === "halo" && <div className="ov-rim" aria-hidden="true" />;
  if (reporting) {
    return (
      <div ref={panel} className="ov-panel ov-notice">
        {rim}
        <div className="ov-message">
          <b>That did not work</b>
          <span role="status">{feedback}</span>
          <button type="button" tabIndex={-1} onClick={() => press("Escape")}><Cap name="Escape" platform={platform} /> Close</button>
        </div>
      </div>
    );
  }
  const path = crumbs.length > 1 && (
    <div className="ov-path">
      <nav aria-label="Menu path" className="ov-crumbs">
        {crumbs.flatMap((crumb, at) => [at > 0 && <i key={`${at}-then`}>›</i>, <b key={at}>{crumb}</b>])}
      </nav>
      <button type="button" tabIndex={-1} aria-label="Back" onClick={() => press("Backspace")}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M9 4H22V20H9L2 12Z M12 9L18 15M18 9L12 15" />
        </svg>
      </button>
    </div>
  );
  const notice = <div role="status" className="ov-feedback">{feedback}</div>;
  if (!items.length) {
    return (
      <div ref={panel} className="ov-panel ov-notice">
        {rim}
        {path}
        <div className="ov-message">Nothing in this menu yet.</div>
        {notice}
      </div>
    );
  }
  const columns = pairColumns(items);
  const long = columns[0].length > ROWS_SHOWN;
  return (
    <div ref={panel} className={`ov-panel ${columns.length > 1 ? "paired" : "single"}${waiting ? " waiting" : ""}${long ? " long" : ""}`}>
      {rim}
      {long && (skin === "orchid" || skin === "capsule") && <div className="ov-wells" aria-hidden="true">{columns.map((_, at) => <i key={at} />)}</div>}
      {path}
      <div className="ov-keys" role="list" aria-label="Options" inert={waiting || undefined} aria-hidden={waiting || undefined}>
        {columns.map((column, side) => (
          <div key={side} className="ov-column" role="presentation">
            {column.map((item, row) => (
              <div key={`${item.key}-${row}`} role="listitem">
                <button
                  type="button"
                  tabIndex={-1}
                  className={firing === item.key ? "ov-tile pressed" : "ov-tile"}
                  aria-haspopup={item.type === "submenu" || undefined}
                  onClick={() => press(item.key)}
                >
                  <Cap name={item.key} platform={platform} />
                  <span>{labelOf(item)}</span>
                  {item.type === "submenu" && <i aria-hidden="true">›</i>}
                </button>
              </div>
            ))}
          </div>
        ))}
      </div>
      {waiting && (helpMode === "never"
        ? <span className="ov-prompt">Press a key.</span>
        : <button type="button" tabIndex={-1} className="ov-prompt" onClick={() => press("?")}>Press a key, or <kbd>?</kbd> for options.</button>)}
      {notice}
    </div>
  );
}
