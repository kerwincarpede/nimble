import type { ReactNode } from "react";
import { Icon } from "../../app/icons";
import type { Undo } from "./useChanges";

export function SectionHead({ id, title, scope, undo, children }: { id: string; title: string; scope?: string; undo?: Undo; children?: ReactNode }) {
  return (
    <header className="tp-head">
      <h2 id={`${id}-title`}>{title}</h2>
      {scope && <span className="tp-scope">{scope}</span>}
      <span className="tp-head-tools">
        {undo && <UndoButton undo={undo} />}
        {children}
      </span>
    </header>
  );
}

export function UndoButton({ undo }: { undo: Undo }) {
  return <button type="button" className="btn sm ghost" aria-label={`Undo ${undo.what}`} onClick={(event) => {
    if (undo.last) event.currentTarget.closest("section")?.focus({ preventScroll: true });
    undo.run();
  }}><Icon name="undo" />Undo</button>;
}
