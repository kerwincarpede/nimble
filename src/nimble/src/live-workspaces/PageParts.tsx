import type { CSSProperties, ReactNode } from "react";
import { Icon } from "../app/icons";
import { TITLE_ID } from "./page";

export type SaveState = "saved" | "saving" | "failed" | "blocked";

export function SaveStatus({ state }: { state: SaveState }) {
  if (state === "saving") return <span className="wp-saved" role="status"><span className="spin" aria-hidden="true" />Saving…</span>;
  if (state === "saved") return <span className="wp-saved" role="status"><Icon name="check" />Saved</span>;
  return <span className="wp-saved ws-warn" role="status"><Icon name="warn" />{state === "failed" ? "Changes not saved." : "Saving unavailable."}</span>;
}

export function ScopeTag({ children, display = false, plate }: { children: ReactNode; display?: boolean; plate?: CSSProperties }) {
  return (
    <span className="wp-scope">
      {plate ? <i style={plate} /> : <Icon name={display ? "display" : "url"} />}{children}
    </span>
  );
}

export function DisplayHead({ id, name, size, tags }: { id: string; name: string; size?: string; tags: { label: string; warn?: boolean }[] }) {
  return (
    <header className="wp-sel-h">
      <h2 id={id}>{name}</h2>
      {size && <small className="ws-muted">{size}</small>}
      {tags.length > 0 && <span className="wp-tags">{tags.map(({ label, warn }) => <span key={label} className={`map-tag${warn ? " warn" : ""}`}>{label}</span>)}</span>}
      <ScopeTag display>Only this display</ScopeTag>
    </header>
  );
}

export function PageHead({ title, scope, sub, tools, saveStatus }: {
  title: string;
  scope?: string;
  sub?: ReactNode;
  tools?: ReactNode;
  saveStatus: ReactNode;
}) {
  return (
    <header className="wp-head">
      <div className="wp-title">
        <h1 id={TITLE_ID} tabIndex={-1}>{title}</h1>
        {scope && <ScopeTag>{scope}</ScopeTag>}
        {sub && <p className="wp-sub">{sub}</p>}
      </div>
      <div className="wp-head-tools">{tools}{saveStatus}</div>
    </header>
  );
}

export function Card({ id, title, level = 2, tools, note, className = "", children }: {
  id: string;
  title: string;
  level?: 2 | 3;
  tools?: ReactNode;
  note?: string;
  className?: string;
  children?: ReactNode;
}) {
  const Heading = level === 2 ? "h2" : "h3";
  return (
    <section id={id} tabIndex={-1} className={`ws-card wp-card ${className}`.trim()} aria-labelledby={`${id}-title`}>
      <header className="wp-card-h">
        <Heading id={`${id}-title`}>{title}</Heading>
        {note && <span className="wp-card-note">{note}</span>}
        {tools}
      </header>
      {children}
    </section>
  );
}

export function RowSplit({ title, hint, children, as: Tag = "div" }: { title: ReactNode; hint?: ReactNode; children?: ReactNode; as?: "div" | "li" }) {
  return (
    <Tag className="wp-row-split">
      <span><strong>{title}</strong>{hint && <small className="ws-muted">{hint}</small>}</span>
      {children}
    </Tag>
  );
}

export function Pointer({ lead, name, detail, onOpen }: { lead: ReactNode; name: string; detail: string; onOpen: () => void }) {
  return (
    <li>
      <button type="button" className="wp-ptr" onClick={onOpen}>
        {lead}<span><strong>{name}</strong>{" "}<small>{detail}</small></span><Icon name="chev" />
      </button>
    </li>
  );
}

export function SettingRows({ label, children }: { label?: string; children: ReactNode }) {
  return label ? <ul className="wp-rows" aria-label={label}>{children}</ul> : <div className="wp-rows">{children}</div>;
}

export function SettingRow({ title, hint, children, as: Tag = "div" }: { title: ReactNode; hint?: ReactNode; children?: ReactNode; as?: "div" | "li" }) {
  return (
    <Tag className="wp-rows-row">
      <span className="wp-rows-label"><span className="wp-rows-title">{title}</span>{hint && <small className="ws-muted">{hint}</small>}</span>
      {children}
    </Tag>
  );
}
