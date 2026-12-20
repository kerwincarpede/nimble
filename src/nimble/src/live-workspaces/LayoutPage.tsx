import { useState } from "react";
import { Switch } from "../app/controls";
import { keyLabel } from "../app/keys";
import { useHost } from "../app/platform";
import EditScrolling from "./EditScrolling";
import AccordionDialog from "./AccordionDialog";
import MainAndStackDialog from "./MainAndStackDialog";
import TilesDialog from "./TilesDialog";
import { chordsFor, DEFAULT_CYCLE_LAYOUT, defaultCycleActive } from "./keyBindings";
import type { NotConnected } from "./map/remembered";
import type { Page } from "./page";
import { Card, PageHead } from "./PageParts";
import LayoutPicker from "./LayoutPicker";
import { layoutsInCycle, ownPeek, scrollingFor, setInCycle } from "./scrolling";
import type { SetupProps } from "./SetupControls";
import SpacingCard from "./SpacingCard";
import { allDisplays, LAYOUT_CHOICES, type TilingSettings } from "./tiling";
import { isPortrait } from "./zones/geometry";

function CycleCard({ tiling, disabled, save }: { tiling: TilingSettings; disabled: boolean; save: SetupProps["save"] }) {
  const { platform } = useHost();
  const included = layoutsInCycle(tiling);
  const chord = chordsFor(tiling, { kind: "window", command: "cycle-layout" }, platform)[0] ?? (defaultCycleActive(tiling, platform) ? DEFAULT_CYCLE_LAYOUT : undefined);
  return (
    <Card id="ws-cycle" title="Cycle layouts" className="wp-cycle-card"
      tools={chord && <kbd className="kc xs">{keyLabel(chord, platform)}</kbd>}>
      <p className="ws-muted">Turn a layout off to skip it. You can still choose it anywhere else.</p>
      <fieldset className="wp-cycle" disabled={disabled} aria-labelledby="ws-cycle-title" aria-describedby={included.length === 1 ? "ws-cycle-last" : undefined}>
        {LAYOUT_CHOICES.map(({ value, title }) => {
          const on = included.includes(value);
          const last = on && included.length === 1;
          return <label key={value} className="ws-toggle wp-cycle-item">
            <Switch label={title} checked={on} disabled={disabled || last} describedBy={last ? "ws-cycle-last" : undefined}
              onChange={(include) => void save((current) => setInCycle(current, value, include))} />
            <span aria-hidden="true">{title}</span>
          </label>;
        })}
        {included.length === 1 && <small id="ws-cycle-last" className="ws-muted">One layout always stays in.</small>}
      </fieldset>
    </Card>
  );
}

export default function LayoutPage({ snapshot, disabled, save, saveStatus, away, onOpen, openZones }: SetupProps & {
  away: NotConnected[];
  onOpen: (page: Page) => void;
  openZones: () => void;
}) {
  const { platform } = useHost();
  const [configuring, setConfiguring] = useState<"tiles" | "main-and-stack" | "accordion" | "scrolling" | null>(null);
  const { status } = snapshot;
  if (status.ownership === "unsupported") return (
    <div className="wp-page">
      <PageHead title="Layout and spacing" scope="Default for everything" saveStatus={saveStatus} />
      <Card id="ws-layout-unavailable" title="Window management isn’t available here">
        <p className="ws-muted">Layout, spacing, dragging and animation work only where Nimble manages windows. Layout settings are kept for computers where it does.</p>
      </Card>
    </div>
  );
  const macos = platform === "macos";
  const drags = macos || !!status.capabilities?.drag;
  const animates = macos || !!status.capabilities?.animation;
  const tiling = snapshot.tiling ?? {};
  const layout = tiling.layout ?? "tiles";
  const displays = allDisplays(status.displays, status.knownDisplays);
  const mainDisplay = status.displays.find((display) => display.primary) ?? status.displays[0];
  const ownAmounts = [...status.displays, ...away.filter((display) => display.scrolling)].flatMap((display) => {
    const known = displays.some(({ id }) => id === display.id) ? displays : [...displays, display];
    return ownPeek(tiling, display, known)
      ? [{ id: display.id, name: display.name, portrait: isPortrait(display), peek: scrollingFor(tiling, display, known).peek }] : [];
  });
  return (
    <div className="wp-page">
      <PageHead title="Layout and spacing" scope="Default for everything" saveStatus={saveStatus} sub="Used by every display and Workspace that doesn’t set its own." />
      <div className="wp-columns">
        <div className="wp-col">
          <Card id="ws-default-layout" title="Default layout">
            <LayoutPicker label="Default layout" value={layout} disabled={disabled} onZones={openZones}
              configure={{
                ...(animates ? { tiles: () => setConfiguring("tiles") } : {}),
                "main-and-stack": () => setConfiguring("main-and-stack"),
                accordion: () => setConfiguring("accordion"),
                ...(mainDisplay ? { scrolling: () => setConfiguring("scrolling") } : {}),
                zones: openZones,
              }}
              onChange={(next) => void save((current) => ({ ...current, layout: next }))} />
          </Card>
        </div>
        <div className="wp-col">
          <SpacingCard snapshot={snapshot} disabled={disabled} save={save} />
          <CycleCard tiling={tiling} disabled={disabled} save={save} />
          {!animates && !drags && <Card id="ws-drag-animation" title="Dragging and animation">
            <p className="ws-muted">Dragging tiled windows, dropping into zones and animation don’t work on this desktop. Layout settings are kept for computers where they do.</p>
          </Card>}
        </div>
      </div>
      {configuring === "tiles" && <TilesDialog snapshot={snapshot} disabled={disabled} save={save} onClose={() => setConfiguring(null)} />}
      {configuring === "main-and-stack" && <MainAndStackDialog snapshot={snapshot} disabled={disabled} save={save} onClose={() => setConfiguring(null)} />}
      {configuring === "accordion" && <AccordionDialog snapshot={snapshot} disabled={disabled} save={save} animates={animates} onClose={() => setConfiguring(null)} />}
      {configuring === "scrolling" && mainDisplay && <EditScrolling tiling={tiling} displays={status.displays} known={displays} own={ownAmounts}
        animated={animates} disabled={disabled} save={save} onClose={() => setConfiguring(null)}
        onOpenDisplay={(display) => { setConfiguring(null); onOpen({ kind: "displays", display }); }} />}
    </div>
  );
}
