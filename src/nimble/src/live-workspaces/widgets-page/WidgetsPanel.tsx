import { useMemo } from "react";
import type { BarDisplayStatus, CapsuleId, WhatShows } from "../../bar/api";
import { BarMiniature } from "../bar-page/BarMiniature";
import { widgetsOf, type Widgets } from "../bar-page/arrangement";
import { fitCanvas, type Size } from "../bar-page/miniature";
import { zonesText } from "../bar-page/words";
import BarStrip from "../themes-page/BarStrip";
import { UndoButton } from "../themes-page/SectionHead";
import type { Undo } from "../themes-page/useChanges";
import WidgetBoard, { type ShowOnChoice } from "./WidgetBoard";
import type { WidgetSetup } from "../page";
import "./widgets-page.css";

const RAIL: Size = [88, 610];
export const PANEL_ID = "ws-widgets-display";

function sideways(display: BarDisplayStatus): boolean {
  return display.using.side === "left" || display.using.side === "right";
}

function guidance(display: BarDisplayStatus, themeName: string): string {
  if (display.zones?.length === 1) return `${themeName} keeps everything in one place. Drag a widget to change the order.`;
  return "Drag a widget to move it, or click its handle to choose where.";
}

function Rail({ display }: { display: BarDisplayStatus }) {
  const canvas = useMemo(() => {
    const fitted = fitCanvas(display.size, display.bars, RAIL);
    return { ...fitted, bars: fitted.bars.map((bar) => ({ ...bar, display: { ...bar.display, narrow: true } })) };
  }, [display.size, display.bars]);
  return <div className="wd-rail" data-side={display.using.side}><BarMiniature size={canvas.size} bars={canvas.bars} /></div>;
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
  onConfigure: (widget: WidgetSetup) => void;
}) {
  const showing = display.bars.length > 0;
  const side = sideways(display);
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
      {!showing && <p className="wd-no-bar">The bar isn’t showing on {display.name} now.</p>}
      {showing && !side && <BarStrip size={display.size} bars={display.bars} />}
      <WidgetBoard display={display} capsules={capsules} displays={displays} onShowOn={onShowOn} preview={showing && side ? <Rail display={display} /> : undefined}
        onArrange={arrange} onConfigure={(capsule) => onConfigure(capsule === "ai" ? "aiUsage" : "github")} />
    </section>
  );
}
