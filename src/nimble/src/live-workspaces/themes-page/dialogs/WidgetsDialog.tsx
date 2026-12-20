import { useMemo, useRef, useState } from "react";
import Dialog from "../../../app/Dialog";
import { AiUsageChoices } from "../../../bar/AiUsageAccounts";
import { GithubChoices } from "../../../bar/GithubChoices";
import { Octicon } from "../../../bar/github/Octicon";
import type { BarDisplayStatus, CapsuleId, WhatShows } from "../../../bar/api";
import { BarMiniature } from "../../bar-page/BarMiniature";
import { widgetsOf, type Widgets } from "../../bar-page/arrangement";
import { fitCanvas, type Size } from "../../bar-page/miniature";
import BarStrip from "../BarStrip";
import WidgetBoard, { type ShowOnChoice } from "./WidgetBoard";
import "./widgets-dialog.css";

const RAIL: Size = [88, 610];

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

export type ConfigureId = "ai" | "github";

export default function WidgetsDialog({ display, themeName, capsules, displays, configure, onArrange, onShowOn, onReset, onClose }: {
  display: BarDisplayStatus;
  themeName: string;
  capsules: CapsuleId[];
  displays?: ShowOnChoice[];
  configure?: ConfigureId;
  onArrange: (widgets: Widgets) => void;
  onShowOn?: (capsule: CapsuleId, display: string | null) => void;
  onReset: () => void;
  onClose: () => void;
}) {
  const [configuring, setConfiguring] = useState<ConfigureId | null>(configure ?? null);
  const done = useRef<HTMLButtonElement>(null);
  const [beforeReset, setBeforeReset] = useState<WhatShows[] | null>(null);
  const showing = display.bars.length > 0;
  const side = sideways(display);
  const undoable = display.whatShowsDiffers ? null : beforeReset;
  const arrange = (list: WhatShows[]) => {
    setBeforeReset(null);
    onArrange(widgetsOf(list));
  };
  const reset = () => {
    setBeforeReset(display.whatShows);
    onReset();
  };
  return (
    <>
      <Dialog title={`Widgets on ${display.name}`} className="widgets-dialog" onClose={onClose}
        below={<p className="wd-scope">{guidance(display, themeName)}</p>}
        footer={<>
          {(display.whatShowsDiffers || undoable) && <button type="button" className="link-btn" aria-label={undoable ? `Undo using ${themeName}’s widgets` : undefined} onClick={undoable ? () => {
            done.current?.focus();
            arrange(undoable);
          } : reset}>
            {undoable ? "Undo" : `Use ${themeName}’s widgets`}
          </button>}
          <button ref={done} type="button" className="btn ink" onClick={onClose}>Done</button>
        </>}>
        <div className="dlg-body">
          {!showing && <p className="wd-no-bar">The bar isn’t showing on {display.name} now.</p>}
          {showing && !side && <BarStrip size={display.size} bars={display.bars} />}
          <WidgetBoard display={display} capsules={capsules} displays={displays} onShowOn={onShowOn} preview={showing && side ? <Rail display={display} /> : undefined} onArrange={arrange} onConfigure={setConfiguring} />
          <p className="visually-hidden" role="status">{undoable ? `${display.name} shows ${themeName}’s widgets again.` : ""}</p>
        </div>
      </Dialog>
      {configuring && <Dialog title={configuring === "ai" ? "AI usage" : <span className="github-title"><Octicon name="mark-github" size={19} /> GitHub</span>} className="ws-dialogue wd-ai-dialog" onClose={() => setConfiguring(null)}
        footer={<button type="button" className="btn ink" onClick={() => setConfiguring(null)}>Done</button>}>
        <div className="dlg-body">{configuring === "ai" ? <AiUsageChoices /> : <GithubChoices />}</div>
      </Dialog>}
    </>
  );
}
