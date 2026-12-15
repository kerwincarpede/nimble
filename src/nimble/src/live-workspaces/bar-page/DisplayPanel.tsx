import { useId, type ReactNode } from "react";
import { Switch } from "../../app/controls";
import { Icon } from "../../app/icons";
import type { BarDisplayStatus, BarPosition, PresetSummary } from "../../bar/api";
import PositionChoice from "./PositionChoice";
import { KIND, presetName, shownPosition, unplaceable } from "./words";

function Row({ title, hint, children }: { title: string; hint?: ReactNode; children: ReactNode }) {
  const id = useId();
  return (
    <div className="bp-row" role="group" aria-labelledby={id}>
      <b id={id}>{title}</b>
      <div className="bp-row-control">{children}</div>
      {hint && <p>{hint}</p>}
    </div>
  );
}

export default function DisplayPanel({ display, presets, many, announcement, undo, onDefault, onEveryDisplay, onPosition, onNotch }: {
  display: BarDisplayStatus;
  presets: PresetSummary[];
  many: boolean;
  announcement: string;
  undo?: { last: boolean; run: () => void };
  onDefault: () => void;
  onEveryDisplay: () => void;
  onPosition: (position: BarPosition) => void;
  onNotch: (drawn: boolean) => void;
}) {
  const { using, defaultChoice } = display;
  const kind = KIND[display.kind];
  const current = presets.find((preset) => preset.id === using.preset);
  const name = presetName(presets, using.preset);
  const defaultName = presetName(presets, defaultChoice.preset);
  const own = using.explicit && !(using.preset === defaultChoice.preset && using.position === defaultChoice.position);
  const position = shownPosition(display, many);
  const top = display.using.side === "top";
  return (
    <section id="ws-bar-placement" tabIndex={-1} className="bp-part bp-place" aria-label="Theme and place">
      <p className="visually-hidden" role="status">{announcement}</p>
      {display.fallback && <p className="notice warn" role="status"><Icon name="warn" /><span>{display.fallback}</span></p>}
      <div className="bp-source">
        <p><b>{name}</b> · {own ? "its own theme" : `the default for ${kind.many}`}{own && <small> Other {kind.many} use {defaultName}.</small>}</p>
        {(own || undo) && <span className="bp-source-acts">
          {own && <button type="button" className="link-btn" onClick={onDefault}>Use the default</button>}
          {own && !(current && unplaceable(current, many)) && <button type="button" className="link-btn" onClick={onEveryDisplay}>
            Make {name} the default
          </button>}
          {undo && <button type="button" className="btn sm ghost" onClick={(event) => {
            if (undo.last) event.currentTarget.closest("aside")?.focus();
            undo.run();
          }}><Icon name="undo" />Undo</button>}
        </span>}
      </div>
      <Row title="Position">
        <PositionChoice preset={current} value={position} many={many} onChange={onPosition} />
      </Row>
      {!display.notched && <Row title="Notch" hint={top
        ? "Draws a notch at the top and splits the Workspaces around it, as on a MacBook."
        : "Only for a bar at the top."}>
        <Switch label="Draw a notch" checked={display.drawnNotch && top} disabled={!top} onChange={onNotch} />
      </Row>}
    </section>
  );
}
