import type { Ref } from "react";
import { Icon } from "../app/icons";
import type { Platform } from "../runtime/types";
import { labelOf } from "./keymap";
import MenuPath from "./MenuPath";
import { legendOf, pairColumns, ROWS_SHOWN } from "./pairs";
import type { HelpMode, MenuItem } from "./types";
import { useSnippetNames } from "./useSnippetNames";
import "./pairsPanel.css";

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

const opens = (item: MenuItem) => item.type === "submenu" || item.type === "snippets";

function Cap({ name, platform }: { name: string; platform: Platform }) {
  const { text, className } = legendOf(name, platform);
  return <kbd className={className}>{text}</kbd>;
}

export default function Pairs({ panel, items, crumbs, feedback, waiting, helpMode, reporting, firing, skin, platform, press }: Props) {
  const names = useSnippetNames(!reporting && items.some(({ type }) => type === "snippet"));
  const rim = skin === "halo" && <div className="ov-rim" aria-hidden="true" />;
  if (reporting) {
    return (
      <div ref={panel} className="ov-panel ov-notice">
        {rim}
        <div className="ov-message">
          <b>{feedback?.startsWith("Copied.") ? "Snippet copied" : "That did not work"}</b>
          <span role="status">{feedback}</span>
          <button type="button" tabIndex={-1} onClick={() => press("Escape")}><Cap name="Escape" platform={platform} /> Close</button>
        </div>
      </div>
    );
  }
  const path = crumbs.length > 1 && <MenuPath crumbs={crumbs} onBack={() => press("Backspace")} />;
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
            {column.map((item, row) => {
              const pastes = item.type === "snippet";
              const missing = pastes && !!names && !names.has(item.snippet);
              return (
                <div key={`${item.key}-${row}`} role="listitem">
                  <button
                    type="button"
                    tabIndex={-1}
                    className={`ov-tile${firing === item.key ? " pressed" : ""}${missing ? " missing" : ""}`}
                    aria-description={missing ? "Its snippet is missing" : pastes ? "Pastes text" : undefined}
                    aria-haspopup={opens(item) || undefined}
                    onClick={() => press(item.key)}
                  >
                    <Cap name={item.key} platform={platform} />
                    <span>{labelOf(item)}</span>
                    {opens(item) && <i aria-hidden="true">›</i>}
                    {pastes && <span className="ov-pastes"><Icon name="paste" /></span>}
                  </button>
                </div>
              );
            })}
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
