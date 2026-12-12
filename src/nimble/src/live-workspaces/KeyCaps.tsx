import { Fragment } from "react";
import type { KeyLayout, Platform } from "../runtime/types";
import { chordCaps, HYPER, type KeyRow, type NotePart } from "./keyStyles";

export function Caps({ caps, size = "sm", label }: { caps: string[]; size?: "xs" | "sm"; label?: string }) {
  return (
    <span className="key-set" role={label ? "img" : undefined} aria-label={label}>
      {caps.map((cap, index) => <kbd key={`${cap}-${index}`} className={`kc ${size}`}>{cap}</kbd>)}
    </span>
  );
}

export function Chord({ chord, command, platform, layout, modifier, size = "xs" }: {
  chord: string;
  command?: string;
  platform: Platform;
  layout: KeyLayout;
  modifier?: string;
  size?: "xs" | "sm";
}) {
  return <Caps caps={chordCaps(chord, platform, layout, modifier === HYPER, command)} size={size} />;
}

export function NoteText({ parts }: { parts: NotePart[] }) {
  return parts.map((part, index) => <Fragment key={index}>{typeof part === "string" ? part : <Caps caps={part} size="xs" />}</Fragment>);
}

export function SummaryRows({ rows }: { rows: KeyRow[] }) {
  return rows.map(({ name, caps }) => <div key={name} className="key-row"><span>{name}</span><Caps caps={caps} /></div>);
}
