import type { BarDisplayStatus, CapsuleId, WhatShows } from "../../bar/api";
import { widgetsOf, type Widgets } from "../bar-page/arrangement";
import { zonesText } from "../bar-page/words";
import { UndoButton } from "../themes-page/SectionHead";
import type { Undo } from "../themes-page/useChanges";
import WidgetBoard, { type ShowOnChoice } from "./WidgetBoard";
import "./widgets-page.css";

export const PANEL_ID = "ws-widgets-display";

function guidance(display: BarDisplayStatus, themeName: string): string {
  if (display.zones?.length === 1) return `${themeName} keeps everything in one place. Drag a widget to change the order.`;
  return "Drag a widget to move it, or click its handle to choose where.";
}

/** One display's widget board, drawn on the Widgets page. */
export default function WidgetsPanel({ display, themeName, capsules, displays, undo, onArrange, onShowOn, onReset, onConfigure }: {
  display: BarDisplayStatus;
  themeName: string;
  capsules: CapsuleId[];
  displays?: ShowOnChoice[];
  undo?: Undo;
  onArrange: (widgets: Widgets) => void;
  onShowOn?: (capsule: CapsuleId, display: string | null) => void;
  onReset: () => void;
  onConfigure: (widget: CapsuleId) => void;
}) {
  const shown = display.whatShows.filter((row) => row.enabled && capsules.includes(row.id)).length;
  const arrange = (list: WhatShows[]) => onArrange(widgetsOf(list));
  return (
    <section id={PANEL_ID} tabIndex={-1} className="tp-section wg-panel" aria-labelledby={`${PANEL_ID}-title`}>
      <header className="tp-head">
        <h2 id={`${PANEL_ID}-title`}>Widgets on {display.name}</h2>
        {display.whatShowsDiffers && <span className="tp-tag" data-changed>Changed</span>}
        <span className="tp-scope">{shown} shown · {zonesText(display)}</span>
        <span className="tp-head-tools">
          {undo && <UndoButton undo={undo} />}
          {display.whatShowsDiffers && <button type="button" className="link-btn" onClick={(event) => {
            event.currentTarget.closest("section")?.focus({ preventScroll: true });
            onReset();
          }}>Use {themeName}’s widgets</button>}
        </span>
      </header>
      <p className="wd-scope">{guidance(display, themeName)}</p>
      {display.bars.length === 0 && <p className="wd-no-bar">The bar isn’t showing on {display.name} now.</p>}
      <WidgetBoard display={display} capsules={capsules} displays={displays} onShowOn={onShowOn}
        onArrange={arrange} onConfigure={onConfigure} />
    </section>
  );
}
