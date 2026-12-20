import type { WorkspaceLayout } from "../../live-workspaces/api";
import { LAYOUT_ORDER, LAYOUTS_PER_ROW } from "../../live-workspaces/scrolling";
import { layoutTitle } from "../../live-workspaces/zones/settings";
import { useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import { keyLabel } from "../../app/keys";
import type { Platform } from "../../runtime/types";
import type { BarOverview, BarOverviewWorkspace, HistoryWay } from "../api";
import { silhouette } from "./silhouette";
import "./overview.css";

const SCREEN = { width: 160, height: 100 };
const MOST_ACROSS = 4;

function columns(count: number) {
  return count <= MOST_ACROSS ? Math.max(count, 2) : Math.min(MOST_ACROSS, Math.ceil(count / 2));
}

function Silhouette({ layout, windows }: { layout: WorkspaceLayout; windows: number }) {
  return (
    <svg className="bar-overview-silhouette" viewBox={`0 0 ${SCREEN.width} ${SCREEN.height}`} preserveAspectRatio="none">
      {silhouette(layout, windows).map((shape, index) => (
        <rect key={index} data-main={index === 0 || undefined} x={shape.x * SCREEN.width} y={shape.y * SCREEN.height}
          width={shape.width * SCREEN.width} height={shape.height * SCREEN.height} rx={5} vectorEffect="non-scaling-stroke" />
      ))}
    </svg>
  );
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
  const { name, showing, windows, chord } = workspace;
  const layout = workspace.layout ?? "tiles";
  const empty = windows === 0;
  const count = `${windows} ${windows === 1 ? "window" : "windows"}`;
  const position = current ? "Current" : showing ? "Showing" : null;
  const key = chord ? keyLabel(chord, platform) : null;
  const arrangement = layout === "zones" && workspace.zoneLayoutName ? workspace.zoneLayoutName : layoutTitle(layout);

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
        <Silhouette layout={layout} windows={windows} />
        {position && <span className="bar-overview-badge">{position}</span>}
      </span>
      <span className="bar-overview-name" title={name}>{number !== undefined && !/^\d+$/.test(name) && <span className="bar-overview-number" aria-hidden="true">{number} </span>}{name}</span>
      <span id={description} hidden>{[count, position, key].filter(Boolean).join(", ")}</span>
      <span className="bar-overview-details" aria-hidden="true">
        <span><span className="bar-overview-arrangement">{arrangement} · </span>{empty ? "Empty" : count}</span>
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
  const rows = Array.from(event.currentTarget.querySelectorAll(".bar-overview-layout-options, .bar-overview-row")).flatMap((group) => {
    const buttons = Array.from(group.querySelectorAll("button"));
    if (!group.matches(".bar-overview-layout-options")) return [buttons];
    return Array.from({ length: Math.ceil(buttons.length / LAYOUTS_PER_ROW) }, (_, row) => buttons.slice(row * LAYOUTS_PER_ROW, (row + 1) * LAYOUTS_PER_ROW));
  });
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
    const isLayout = (button: HTMLButtonElement | undefined) => Boolean(button?.hasAttribute("aria-pressed"));
    const wraps = colStep !== 0 && isLayout(card) && (column + colStep < 0 || column + colStep >= rows[rowIndex].length)
      && isLayout(rows[rowIndex + colStep]?.[0]);
    if (wraps) {
      const next = rows[rowIndex + colStep];
      reveal(colStep > 0 ? next[0] : next[next.length - 1]);
      return;
    }
    const row = rows[rowIndex + rowStep];
    // Entering or leaving the layout rows lands on the chosen layout or the current Workspace.
    const crossing = rowStep !== 0 && isLayout(card) !== isLayout(row?.[0]);
    const targets = isLayout(row?.[0]) ? rows.filter((each) => isLayout(each[0])).flat() : row;
    const chosen = crossing && targets?.find((button) => button.matches("[aria-pressed='true'], [aria-current]"));
    if (row) reveal(chosen || row[Math.min(column + colStep, row.length - 1)]);
  }
}

const LAYOUT_RECTS: Record<WorkspaceLayout, [number, number, number, number][]> = {
  tiles: [[0, 0, 11, 20], [13, 0, 11, 9], [13, 11, 11, 9]],
  split: [[0, 0, 11, 20], [13, 0, 11, 9], [13, 11, 4.5, 9], [19.5, 11, 4.5, 9]],
  "main-and-stack": [[0, 0, 14, 20], [16, 0, 8, 6], [16, 7, 8, 6], [16, 14, 8, 6]],
  accordion: [[0, 0, 15, 20], [17, 0, 3, 20], [21, 0, 3, 20]],
  scrolling: [[-4, 0, 10, 20], [8, 0, 10, 20], [20, 0, 10, 20]],
  zones: [[0, 0, 7, 20], [9, 0, 6, 20], [17, 0, 7, 20]],
  float: [[0, 2, 11, 9], [7, 10, 11, 9], [14, 0, 10, 8]],
};

/** A small picture of a layout, drawn beside its name. */
function LayoutGlyph({ layout }: { layout: WorkspaceLayout }) {
  return (
    <svg className="bar-overview-layout-glyph" viewBox="-1 -1 26 22" aria-hidden="true">
      {LAYOUT_RECTS[layout].map(([x, y, width, height]) => <rect key={`${x},${y}`} x={x} y={y} width={width} height={height} rx={2} />)}
    </svg>
  );
}

const WAYS: Record<HistoryWay, string> = { undo: "Undo", redo: "Redo" };

/** Undo or Redo with its next step's name, and a list of every step to jump straight to one. */
function StepButton({ workspace, way, steps, onStep }: {
  workspace: string;
  way: HistoryWay;
  steps: string[];
  onStep: (name: string, way: HistoryWay, count: number) => void;
}) {
  const [open, setOpen] = useState(false);
  const list = useId();
  const root = useRef<HTMLDivElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const verb = WAYS[way];
  const next = steps[0];
  const shut = steps.length < 2;
  const shown = open && !shut;
  useEffect(() => {
    if (shown) root.current?.querySelector<HTMLButtonElement>("[role='menuitem']")?.focus({ preventScroll: true });
  }, [shown]);
  const take = (count: number) => {
    setOpen(false);
    onStep(workspace, way, count);
  };
  const close = () => {
    setOpen(false);
    toggle.current?.focus({ preventScroll: true });
  };
  const keys = (event: KeyboardEvent<HTMLDivElement>) => {
    const items = Array.from(event.currentTarget.querySelectorAll<HTMLButtonElement>("[role='menuitem']"));
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    const move = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      close();
    } else if (move && items.length) {
      event.preventDefault();
      event.stopPropagation();
      items[(at + move + items.length) % items.length].focus({ preventScroll: true });
    } else if (event.key === "Home" || event.key === "End") {
      event.preventDefault();
      items[event.key === "Home" ? 0 : items.length - 1]?.focus({ preventScroll: true });
    }
  };
  return (
    <div ref={root} className="bar-overview-step" data-way={way}>
      <button type="button" className="bar-overview-step-take" disabled={!next} onClick={() => take(1)}>
        {next ? `${verb} ${next}` : verb}
      </button>
      <button ref={toggle} type="button" className="bar-overview-step-more" aria-label={`${verb} steps`} aria-haspopup="menu"
        aria-expanded={shown} aria-controls={shown ? list : undefined} disabled={shut} onClick={() => setOpen(!shown)}>
        <svg viewBox="0 0 10 6" aria-hidden="true"><path d="M1 1l4 4 4-4" /></svg>
      </button>
      {shown && (
        <div id={list} role="menu" aria-label={`${verb} steps`} className="bar-overview-step-list" onKeyDown={keys}>
          {steps.map((step, index) => (
            <button key={`${index}-${step}`} type="button" role="menuitem" tabIndex={-1} onClick={() => take(index + 1)}>
              {step}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

function StepButtons({ workspace, onStep }: {
  workspace: BarOverviewWorkspace;
  onStep: (name: string, way: HistoryWay, count: number) => void;
}) {
  return (
    <div role="group" aria-label={`Undo and redo for ${workspace.name}`} className="bar-overview-steps">
      <StepButton workspace={workspace.name} way="undo" steps={workspace.undoSteps ?? []} onStep={onStep} />
      <StepButton workspace={workspace.name} way="redo" steps={workspace.redoSteps ?? []} onStep={onStep} />
    </div>
  );
}

function CurrentLayout({ workspace, onLayout, onStep }: {
  workspace: BarOverviewWorkspace;
  onLayout: (name: string, layout: WorkspaceLayout | null) => void;
  onStep?: (name: string, way: HistoryWay, count: number) => void;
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
  const zoneName = workspace.layout === "zones" ? workspace.zoneLayoutName : null;
  return (
    <div className="bar-overview-layout">
      <span className="bar-overview-layout-label" aria-hidden="true">Layout for {workspace.name}</span>
      <div ref={options} role="group" aria-label={`Layout for ${workspace.name}`} className="bar-overview-layout-options">
        {LAYOUT_ORDER.map((layout) => (
          <button key={layout} type="button" value={layout} aria-pressed={workspace.layout === layout}
            onClick={() => onLayout(workspace.name, layout)}><LayoutGlyph layout={layout} />{layoutTitle(layout)}</button>
        ))}
      </div>
      <div className="bar-overview-layout-detail">
        <span role="status">{[zoneName, workspace.layoutOverride ? null : "Default layout"].filter(Boolean).join(" · ")}</span>
        {workspace.layoutOverride && <button type="button" onClick={restoreDefault}>Use default layout</button>}
      </div>
      {onStep && <StepButtons workspace={workspace} onStep={onStep} />}
    </div>
  );
}

/** The Choose Workspace layout key, as themes show it in the header; nothing when no key is bound. */
export function LayoutKey({ chord, platform }: { chord: string | null; platform: Platform }) {
  if (!chord) return null;
  const key = keyLabel(chord, platform);
  return <span className="bar-overview-layout-key" title="Choose Workspace layout">Layout <kbd>{key}</kbd></span>;
}

export function Overview({ data, displayId, platform = "macos", onSwitch, onLayout, onStep, focusLayout }: {
  data: BarOverview | null;
  displayId: string;
  platform?: Platform;
  onSwitch: (name: string) => void;
  focusLayout?: boolean;
  onLayout?: (name: string, layout: WorkspaceLayout | null) => void;
  /** Undoes or redoes this many steps on the Workspace. */
  onStep?: (name: string, way: HistoryWay, count: number) => void;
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
      {current?.layout && onLayout && <CurrentLayout workspace={current} onLayout={onLayout} onStep={onStep} />}
      {displays.map((display) => (
        <section key={display.id} aria-label={display.name}>
          <h3>{display.name}</h3>
          <div className="bar-overview-row" style={{ "--cards": columns(display.workspaces.length) } as CSSProperties}>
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
