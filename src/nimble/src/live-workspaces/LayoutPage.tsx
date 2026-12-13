import { useState } from "react";
import { Icon } from "../app/icons";
import { keyLabel } from "../app/keys";
import { useHost } from "../app/platform";
import EditScrolling from "./EditScrolling";
import AccordionDialog from "./AccordionDialog";
import TilesDialog from "./TilesDialog";
import { chordsFor, DEFAULT_CYCLE_LAYOUT, defaultCycleActive } from "./keyBindings";
import type { NotConnected } from "./map/remembered";
import type { Page } from "./page";
import { Card, PageHead, Pointer } from "./PageParts";
import { plateStyle } from "./presentation";
import LayoutPicker from "./LayoutPicker";
import { layoutsInCycle, ownPeek, scrollingFor, setInCycle } from "./scrolling";
import type { SetupProps } from "./SetupControls";
import SpacingCard from "./SpacingCard";
import { allDisplays, hasOwnGaps, LAYOUT_CHOICES, ruleFor, type TilingSettings } from "./tiling";
import { isPortrait } from "./zones/geometry";
import { layoutTitle } from "./zones/settings";

function CycleChoices({ tiling, disabled, save }: { tiling: TilingSettings; disabled: boolean; save: SetupProps["save"] }) {
  const { platform } = useHost();
  const included = layoutsInCycle(tiling);
  const chord = chordsFor(tiling, { kind: "window", command: "cycle-layout" }, platform)[0] ?? (defaultCycleActive(tiling, platform) ? DEFAULT_CYCLE_LAYOUT : undefined);
  return (
    <fieldset className="wp-cycle" disabled={disabled} aria-describedby={included.length === 1 ? "ws-cycle-last" : undefined}>
      <legend>Include when you cycle layouts{chord && <> <kbd className="kc xs">{keyLabel(chord, platform)}</kbd></>}</legend>
      {LAYOUT_CHOICES.map(({ value, title }) => {
        const on = included.includes(value);
        const last = on && included.length === 1;
        return <label key={value} className="wp-check">
          <input type="checkbox" checked={on} disabled={last} aria-describedby={last ? "ws-cycle-last" : undefined}
            onChange={(event) => {
              const include = event.currentTarget.checked;
              void save((current) => setInCycle(current, value, include));
            }} />{title}
        </label>;
      })}
      {included.length === 1 && <small id="ws-cycle-last" className="ws-muted">One layout always stays in.</small>}
    </fieldset>
  );
}

export default function LayoutPage({ snapshot, disabled, save, saveStatus, away, onOpen, openZones }: SetupProps & {
  away: NotConnected[];
  onOpen: (page: Page) => void;
  openZones: () => void;
}) {
  const { platform } = useHost();
  const [configuring, setConfiguring] = useState<"tiles" | "accordion" | "scrolling" | null>(null);
  const { status, workspaces } = snapshot;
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
  const rules = tiling.displays ?? [];
  const nameOf = (id: string) => displays.find((display) => display.id === id)?.name ?? id;
  const differing = [
    ...status.displays.flatMap((display) => {
      const rule = rules[ruleFor(rules, display, displays)];
      const own = [rule?.layout && layoutTitle(rule.layout), rule?.zoneLayout && "own zones", hasOwnGaps(tiling, display, displays) && "own gaps", ownAmounts.some(({ id }) => id === display.id) && "own side windows"].filter(Boolean).join(" · ");
      return own ? [<Pointer key={display.id} lead={<span className="nv-icon"><Icon name="display" /></span>} name={display.name} detail={own}
        onOpen={() => onOpen({ kind: "displays", display: display.id })} />] : [];
    }),
    ...away.filter((display) => display.layout || display.gaps || display.zones || display.scrolling).map((display) => (
      <Pointer key={display.id} lead={<span className="nv-icon"><Icon name="display" /></span>} name={display.name}
        detail={["Not connected", display.layout && "own layout", display.zones && "own zones", display.gaps && "own gaps", display.scrolling && "own side windows"].filter(Boolean).join(" · ")}
        onOpen={() => onOpen({ kind: "displays", display: display.id })} />
    )),
    ...workspaces.flatMap((row, index) => {
      const own = [
        row.layout && layoutTitle(row.layout),
        row.zoneLayout && "own zones",
        ...Object.entries(row.displayLayouts ?? {}).map(([id, settings]) => `${settings.layout ? layoutTitle(settings.layout) : "own zones"} on ${nameOf(id)}`),
      ].filter(Boolean).join(" · ");
      return own ? [<Pointer key={`workspace ${row.name}`} lead={<span className="ws-plate nv-plate" style={plateStyle(row.color, index)} aria-hidden="true">{index + 1}</span>}
        name={row.name} detail={own} onOpen={() => onOpen({ kind: "workspace", workspace: row.name, index })} />] : [];
    }),
  ];
  return (
    <div className="wp-page">
      <PageHead title="Layout and spacing" scope="Default for everything" saveStatus={saveStatus} sub="Used by every display and Workspace that doesn’t set its own." />
      <div className="wp-columns">
        <div className="wp-col">
          <Card id="ws-default-layout" title="Default layout">
            <LayoutPicker label="Default layout" value={layout} disabled={disabled} onZones={openZones}
              configure={{
                ...(animates ? { tiles: () => setConfiguring("tiles") } : {}),
                accordion: () => setConfiguring("accordion"),
                ...(mainDisplay ? { scrolling: () => setConfiguring("scrolling") } : {}),
                zones: openZones,
              }}
              onChange={(next) => void save((current) => ({ ...current, layout: next }))} />
            <CycleChoices tiling={tiling} disabled={disabled} save={save} />
          </Card>
          <Card id="ws-differing" title="Displays and Workspaces with their own">
            {differing.length ? <ul className="wp-ptrs">{differing}</ul> : <p className="ws-muted">Every display and Workspace uses these defaults.</p>}
          </Card>
        </div>
        <div className="wp-col">
          <SpacingCard snapshot={snapshot} disabled={disabled} save={save} />
          {!animates && !drags && <Card id="ws-drag-animation" title="Dragging and animation">
            <p className="ws-muted">Dragging tiled windows, dropping into zones and animation don’t work on this desktop. Layout settings are kept for computers where they do.</p>
          </Card>}
        </div>
      </div>
      {configuring === "tiles" && <TilesDialog snapshot={snapshot} disabled={disabled} save={save} onClose={() => setConfiguring(null)} />}
      {configuring === "accordion" && <AccordionDialog snapshot={snapshot} disabled={disabled} save={save} animates={animates} onClose={() => setConfiguring(null)} />}
      {configuring === "scrolling" && mainDisplay && <EditScrolling tiling={tiling} displays={status.displays} known={displays} own={ownAmounts}
        animated={animates} disabled={disabled} save={save} onClose={() => setConfiguring(null)}
        onOpenDisplay={(display) => { setConfiguring(null); onOpen({ kind: "displays", display }); }} />}
    </div>
  );
}
