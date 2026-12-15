import type { ReactNode } from "react";

export function SidePart({ id, title, note, tools, children }: { id: string; title: string; note?: string; tools?: ReactNode; children?: ReactNode }) {
  return (
    <section id={id} tabIndex={-1} className="bp-part" aria-labelledby={`${id}-title`}>
      <header className="bp-part-h">
        <h3 id={`${id}-title`}>{title}</h3>
        {note && <span className="wp-card-note">{note}</span>}
        {tools}
      </header>
      {children}
    </section>
  );
}
