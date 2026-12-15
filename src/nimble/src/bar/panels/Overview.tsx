import type { WorkspaceLayout } from "../../live-workspaces/api";
import { LAYOUT_ORDER } from "../../live-workspaces/scrolling";
import { layoutTitle } from "../../live-workspaces/zones/settings";
import { useId, useLayoutEffect, useRef, type CSSProperties, type KeyboardEvent } from "react";
import { keyLabel } from "../../app/keys";
import type { Platform } from "../../runtime/types";
import { initials, tileTone } from "../../workspace/apps";
import type { BarOverview, BarOverviewTile, BarOverviewWorkspace } from "../api";
import type { ThemeId } from "../themes/themes";
import { labelSpace } from "./overviewLabels";
import "./overview.css";

type Box = Pick<BarOverviewTile, "x" | "y" | "width" | "height">;

const percent = (part: number, whole: number) => `${+(part / whole * 100).toFixed(2)}%`;

function place(box: Box, within: Box): CSSProperties {
  return {
    left: percent(box.x - within.x, within.width),
    top: percent(box.y - within.y, within.height),
    width: percent(box.width, within.width),
    height: percent(box.height, within.height),
  };
}

function OverviewCard({ workspace, number, current, platform, onSwitch }: {
  workspace: BarOverviewWorkspace;
  /** The Workspace's place on its display; only themes show it. */
  number?: number;
  current: boolean;
  platform: Platform;
  onSwitch: (name: string) => void;
}) {
  const description = useId();
  const { name, tiles, showing, windows, chord } = workspace;
  const empty = windows === 0;
  const count = `${windows} ${windows === 1 ? "window" : "windows"}`;
  const position = current ? "Current" : showing ? "Showing" : null;
  const key = chord ? keyLabel(chord, platform) : null;

  return (
    <button
      className="bar-overview-card"
      type="button"
      aria-label={name}
      aria-describedby={description}
      aria-current={current || undefined}
      data-empty={empty || undefined}
      onClick={() => onSwitch(name)}
    >
      <span className="bar-overview-thumbnail" aria-hidden="true">
        {tiles.map((tile, index) => {
          const label = labelSpace(tiles, index);
          return (
            <span key={tile.id} className={`bar-overview-tile t${tileTone(tile.app)}`} title={tile.app}
              style={place(tile, { x: 0, y: 0, width: 1, height: 1 })}>
              <span style={place(label, tile)}>{initials(tile.app)}</span>
            </span>
          );
        })}
      </span>
      <span className="bar-overview-name" title={name}>{number !== undefined && !/^\d+$/.test(name) && <span className="bar-overview-number" aria-hidden="true">{number} </span>}{name}</span>
      <span id={description} hidden>{[count, position, key].filter(Boolean).join(", ")}</span>
      <span className="bar-overview-details" aria-hidden="true">
        <span>{empty ? "Empty" : count}</span>
        {position && <span className="bar-overview-badge">{position}</span>}
        {key && <kbd>{key}</kbd>}
      </span>
    </button>
  );
}

function reveal(card: HTMLButtonElement | null | undefined) {
  card?.focus({ preventScroll: true });
  card?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
}

function navigate(event: KeyboardEvent<HTMLDivElement>) {
  const card = event.target;
  if (!(card instanceof HTMLButtonElement)) return;
  const rows = Array.from(event.currentTarget.querySelectorAll(".bar-overview-layout-options, .bar-overview-row")).map(
    (row) => Array.from(row.querySelectorAll("button")),
  );
  const rowIndex = rows.findIndex((row) => row.includes(card));
  if (rowIndex < 0) return;
  const column = rows[rowIndex].indexOf(card);
  const rowStep = event.key === "ArrowUp" ? -1 : event.key === "ArrowDown" ? 1 : 0;
  const colStep = event.key === "ArrowLeft" ? -1 : event.key === "ArrowRight" ? 1 : 0;
  if (event.key === "Enter") {
    event.preventDefault();
    card.click();
  } else if (rowStep || colStep) {
    event.preventDefault();
    const row = rows[rowIndex + rowStep];
    const chosen = rowStep && row?.find((button) => button.matches("[aria-pressed='true'], [aria-current]"));
    const layouts = [card, row?.[0]].some((button) => button?.hasAttribute("aria-pressed"));
    if (row) reveal(layouts && chosen ? chosen : row[Math.min(column + colStep, row.length - 1)]);
  }
}

const LAYOUT_RECTS: Record<WorkspaceLayout, [number, number, number, number][]> = {
  tiles: [[0, 0, 11, 20], [13, 0, 11, 9], [13, 11, 11, 9]],
  accordion: [[0, 0, 15, 20], [17, 0, 3, 20], [21, 0, 3, 20]],
  scrolling: [[-4, 0, 10, 20], [8, 0, 10, 20], [20, 0, 10, 20]],
  zones: [[0, 0, 7, 20], [9, 0, 6, 20], [17, 0, 7, 20]],
};

/** A small picture of a layout, drawn beside its name. */
function LayoutGlyph({ layout }: { layout: WorkspaceLayout }) {
  return (
    <svg className="bar-overview-layout-glyph" viewBox="-1 -1 26 22" aria-hidden="true">
      {LAYOUT_RECTS[layout].map(([x, y, width, height]) => <rect key={`${x},${y}`} x={x} y={y} width={width} height={height} rx={2} />)}
    </svg>
  );
}

function CurrentLayout({ workspace, onLayout, theme }: {
  workspace: BarOverviewWorkspace;
  onLayout: (name: string, layout: WorkspaceLayout | null) => void;
  theme?: ThemeId | null;
}) {
  const options = useRef<HTMLDivElement>(null);
  const returning = useRef(false);
  useLayoutEffect(() => {
    if (workspace.layoutOverride || !returning.current) return;
    returning.current = false;
    options.current?.querySelector<HTMLButtonElement>("[aria-pressed='true']")?.focus({ preventScroll: true });
  }, [workspace.layoutOverride]);
  const restoreDefault = () => {
    returning.current = true;
    onLayout(workspace.name, null);
  };
  const ember = theme === "ember";
  const now = workspace.layout === "zones" ? workspace.zoneLayoutName ?? "Zones" : layoutTitle(workspace.layout ?? "tiles");
  return (
    <div className="bar-overview-layout">
      {ember && <span className="bar-overview-layout-label" aria-hidden="true">Layout for {workspace.name}</span>}
      <div ref={options} role="group" aria-label={`Layout for ${workspace.name}`} className="bar-overview-layout-options">
        {LAYOUT_ORDER.map((layout) => (
          <button key={layout} type="button" aria-pressed={workspace.layout === layout}
            onClick={() => onLayout(workspace.name, layout)}>{theme && <LayoutGlyph layout={layout} />}{layoutTitle(layout)}</button>
        ))}
      </div>
      <div className="bar-overview-layout-detail">
        {ember
          ? <span role="status">Now: <b>{now}</b>{workspace.layoutOverride ? "" : " (default)"}</span>
          : <span role="status" hidden={Boolean(theme && !workspace.zoneLayoutName)}>{now}</span>}
        {workspace.layoutOverride && <button type="button" onClick={restoreDefault}>Use default layout</button>}
      </div>
    </div>
  );
}

/** The Choose Workspace layout key, as themes show it in the header; nothing when no key is bound. */
export function LayoutKey({ chord, platform }: { chord: string | null; platform: Platform }) {
  if (!chord) return null;
  const key = keyLabel(chord, platform);
  return <span className="bar-overview-layout-key" title="Choose Workspace layout">Layout <kbd>{key}</kbd></span>;
}

export function Overview({ data, displayId, platform = "macos", onSwitch, onLayout, focusLayout, theme }: {
  data: BarOverview | null;
  /** The display's theme; Ember labels and pictures the layout picker. */
  theme?: ThemeId | null;
  displayId: string;
  platform?: Platform;
  onSwitch: (name: string) => void;
  focusLayout?: boolean;
  onLayout?: (name: string, layout: WorkspaceLayout | null) => void;
}) {
  const root = useRef<HTMLDivElement>(null);
  const ready = Boolean(data);
  useLayoutEffect(() => {
    if (!ready) return;
    const layout = focusLayout ? root.current?.querySelector<HTMLButtonElement>(".bar-overview-layout-options [aria-pressed='true']") : null;
    reveal(layout ?? root.current?.querySelector<HTMLButtonElement>("button[aria-current]")
      ?? root.current?.querySelector<HTMLButtonElement>("button"));
  }, [ready, focusLayout]);

  if (!data) return <p role="status" className="bar-overview-status">Loading Workspaces…</p>;
  const displays = [
    ...data.displays.filter((display) => display.id === displayId),
    ...data.displays.filter((display) => display.id !== displayId),
  ];
  const current = displays.find((display) => display.id === displayId)?.workspaces.find((workspace) => workspace.showing);
  if (displays.length === 0) return <p className="bar-overview-status">No Workspaces</p>;

  return (
    <div ref={root} className="bar-overview" onKeyDown={navigate}>
      {current?.layout && onLayout && <CurrentLayout workspace={current} onLayout={onLayout} theme={theme} />}
      {displays.map((display) => (
        <section key={display.id} aria-label={display.name}>
          <h3>{display.name}</h3>
          <div className="bar-overview-row">
            {display.workspaces.map((workspace, at) => <OverviewCard
              key={workspace.name}
              number={at + 1}
              workspace={workspace}
              current={display.id === displayId && workspace.showing}
              platform={platform}
              onSwitch={onSwitch}
            />)}
          </div>
        </section>
      ))}
    </div>
  );
}
