import { useEffect, useRef, useState } from "react";
import Dialog from "../app/Dialog";
import type { NamedWorkspace } from "./api";
import { workspaceLabels } from "./labels";
import { ownMainAndStack, ownMainAndStackText } from "./mainAndStack";
import { displayLayout } from "./map/layout";
import type { NotConnected } from "./map/remembered";
import { Card, RowSplit } from "./PageParts";
import { plateStyle } from "./presentation";
import { scrollingFor } from "./scrolling";
import { peekText } from "./scrollingText";
import { effectiveGaps, gapsText, type DisplayInfo, type TilingSettings } from "./tiling";
import { joinNames, layoutTitle, resolveZones } from "./zones/settings";

function keptParts(display: NotConnected): string[] {
  return [
    display.layout && "its own layout",
    display.gaps && "its own gaps",
    display.scrolling && "its own side windows",
    display.mainAndStack && "its own main area",
    display.zones && "its zones and Workspace display overrides",
    display.bar && "its bar layout and readings",
  ].filter((part): part is string => !!part);
}

export type KeptPart = "layout" | "gaps" | "side windows" | "main area";

export function ForgetDialog({ display, onForget, onClose }: { display: NotConnected; onForget: () => void; onClose: () => void }) {
  const parts = keptParts(display);
  const moves = display.workspaces.length ? ` ${joinNames(display.workspaces)} no longer ${display.workspaces.length === 1 ? "prefers" : "prefer"} it.` : "";
  return (
    <Dialog title={`Forget ${display.name}?`} className="ws-dialogue" onClose={onClose} footer={<>
      <button type="button" className="btn ghost" onClick={onClose}>Cancel</button>
      <button type="button" className="btn danger" onClick={() => { onClose(); onForget(); }}>Forget</button>
    </>}>
      <div className="dlg-body">
        <p>{parts.length ? `Nimble forgets ${joinNames(parts)}.` : "Nimble forgets this display."}{moves}</p>
      </div>
    </Dialog>
  );
}

export default function AwayDisplay({ display, info, known, rows, tiling, placeOf, editable, editZones, onStopPreferring, onRemove, onForget }: {
  display: NotConnected;
  info: DisplayInfo;
  known: DisplayInfo[];
  rows: NamedWorkspace[];
  tiling: TilingSettings | null;
  placeOf: (row: NamedWorkspace) => string;
  editable: boolean;
  editZones?: () => void;
  onStopPreferring: (workspace: string) => void;
  onRemove: (part: KeptPart) => void;
  onForget: () => void;
}) {
  const plates = workspaceLabels(rows);
  const [asking, setAsking] = useState(false);
  const forget = useRef<HTMLButtonElement>(null);
  const refocus = useRef(false);
  useEffect(() => {
    if (!refocus.current || !editable) return;
    refocus.current = false;
    forget.current?.focus();
  }, [display, editable]);
  const settle = (change: () => void) => {
    refocus.current = true;
    change();
  };
  const zones = resolveZones({ workspace: null, display: display.id }, tiling, rows, known);
  const remove = (part: KeptPart) => <button type="button" className="btn sm ghost" disabled={!editable}
    aria-label={`Remove the ${part} for ${display.name}`} onClick={() => settle(() => onRemove(part))}>Remove</button>;
  const nothing = !display.layout && !display.gaps && !display.zones && !display.scrolling && !display.mainAndStack && !display.bar;
  return (
    <div className="wp-deck two">
      {display.workspaces.length > 0 && <Card id="ws-away-waiting" title="Workspaces that prefer it" level={3}>
        <ul className="wp-kept">
          {rows.map((row, index) => display.workspaces.includes(row.name) && (
            <RowSplit key={row.name} as="li" hint={placeOf(row)}
              title={<><span className="ws-plate small" style={plateStyle(row.color, index)} aria-hidden="true">{plates[index]}</span> {row.name}</>}>
              <button type="button" className="btn sm ghost" disabled={!editable} aria-label={`Remove ${display.name} from ${row.name}’s preferred displays`} onClick={() => settle(() => onStopPreferring(row.name))}>Remove</button>
            </RowSplit>
          ))}
        </ul>
      </Card>}
      <Card id="ws-away-kept" title="Kept until you plug it in" level={3}
        tools={<button ref={forget} type="button" className="btn sm" disabled={!editable} onClick={() => setAsking(true)}>Forget {display.name}…</button>}>
        <ul className="wp-kept">
          {display.layout && <RowSplit as="li" title="Layout" hint={layoutTitle(displayLayout(tiling, info, known).layout)}>{remove("layout")}</RowSplit>}
          {display.gaps && <RowSplit as="li" title="Gaps" hint={gapsText(effectiveGaps(tiling ?? {}, info, known))}>{remove("gaps")}</RowSplit>}
          {display.scrolling && <RowSplit as="li" title="Side windows" hint={`In Scrolling, ${peekText(scrollingFor(tiling, info, known).peek)}`}>{remove("side windows")}</RowSplit>}
          {display.mainAndStack && <RowSplit as="li" title="Main area" hint={ownMainAndStackText(ownMainAndStack(tiling, info, known))}>{remove("main area")}</RowSplit>}
          {display.zones && <RowSplit as="li" title="Zones" hint={`${zones.zones.name}, and any Workspace zones set for this display`}>
            {editZones && <button type="button" className="btn sm ghost" disabled={!editable} onClick={editZones}>Edit zones…</button>}
          </RowSplit>}
          {display.bar && <RowSplit as="li" title="Workspace bar" hint="Its bar layout and readings" />}
          {nothing && <li className="ws-muted">Only the Workspaces that prefer it.</li>}
        </ul>
      </Card>
      {asking && <ForgetDialog display={display} onForget={onForget} onClose={() => setAsking(false)} />}
    </div>
  );
}
