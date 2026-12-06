import { Fragment, useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { Icon } from "../app/icons";
import { FoldControl } from "./foldControl";
import { doublePress } from "./doublePress";
import { forget, remember, remembered } from "./storage";

const RESIZER_WIDTH = 9;
const LEGACY_INSPECTOR_DEFAULT = 460;
const LEGACY_INSPECTOR_MAX = 800;

const panels = {
  workspaces: { initial: 300, min: 240, max: 560, direction: 1, row: "ws-panel-row", fold: "Workspaces" },
  leaders: { initial: 300 as number | null, min: 190, max: 560 as number | null, direction: 1, row: "lc-top", fold: null },
  inspector: { initial: null as number | null, min: 280, max: null as number | null, direction: -1, row: "lc-bottom", fold: "Details" },
  "benches-library": { initial: 248, min: 212, max: 400, direction: 1, row: "bench-library-row", fold: "Library" },
  "benches-details": { initial: 352, min: 300, max: 560, direction: -1, row: "bench-details-row", fold: "Details" },
  pane: { initial: 420 as number | null, min: 380, max: 560 as number | null, direction: -1, row: "ws-pane-row", fold: null },
};

type PanelName = keyof typeof panels;

function panelKeys(panel: PanelName) {
  if (panel === "benches-library" || panel === "benches-details") {
    const prefix = panel === "benches-library" ? "nimble.benches.library" : "nimble.benches.details";
    return { storageKey: `${prefix}Width`, customKey: `${prefix}WidthCustom`, foldKey: `${prefix}Folded` };
  }
  const prefix = panel === "workspaces" ? "nimble.workspaces.list" : panel === "pane" ? "nimble.workspaces.pane" : `nimble.leaderCuts.${panel}`;
  return { storageKey: `${prefix}Width`, customKey: `${prefix}WidthCustom`, foldKey: `${prefix}Folded` };
}

function adoptLegacyKeys(panel: PanelName) {
  if (panel !== "workspaces") return;
  const { storageKey, foldKey } = panelKeys(panel);
  for (const [legacy, key] of [["nimble.leaderCuts.workspacesWidth", storageKey], ["nimble.leaderCuts.workspacesFolded", foldKey]]) {
    const value = remembered(legacy);
    if (value === null) continue;
    if (remembered(key) === null) remember(key, value);
    forget(legacy);
  }
}

function readStoredWidth(panel: PanelName, storageKey: string, customKey: string): number | null {
  const { initial, min, max } = panels[panel];
  const raw = remembered(storageKey);
  const stored = raw === null ? NaN : Number(raw);
  if (initial !== null && max !== null) {
    return Number.isFinite(stored) && stored >= min && stored <= max ? stored : initial;
  }
  if (!Number.isFinite(stored) || stored < min) return null;
  if (remembered(customKey) === "true") return stored;
  if (stored === LEGACY_INSPECTOR_DEFAULT || stored > LEGACY_INSPECTOR_MAX) return null;
  return stored;
}

export default function PanelRow({ panel, first, second, compact = false, folded: railContent, minRemaining, foldedState, foldedBadge }: {
  panel: PanelName;
  first: ReactNode | ((fold: ReactNode) => ReactNode);
  second: ReactNode;
  compact?: boolean;
  folded?: ReactNode;
  minRemaining?: number;
  foldedState?: readonly [boolean, (folded: boolean) => void];
  foldedBadge?: string | null;
}) {
  const { initial, min, max, direction, row, fold } = panels[panel];
  const { storageKey, customKey, foldKey } = panelKeys(panel);
  const [preferred, setPreferred] = useState<number | null>(() => {
    adoptLegacyKeys(panel);
    return readStoredWidth(panel, storageKey, customKey);
  });
  const localFolded = useState(() => !!fold && remembered(foldKey) === "true");
  const [folded, setFolded] = foldedState ?? localFolded;
  const toggled = useRef(false);
  const foldButton = useRef<HTMLButtonElement>(null);
  const rail = useRef<HTMLButtonElement>(null);
  const railBox = useRef<HTMLDivElement>(null);
  const toggle = (next: boolean) => {
    toggled.current = true;
    setFolded(next);
    if (fold) remember(foldKey, String(next));
  };
  useEffect(() => {
    if (!toggled.current) return;
    if (folded && railBox.current) railBox.current.querySelector<HTMLElement>("button")?.focus();
    else (folded ? rail : foldButton).current?.focus();
  }, [folded]);
  const container = useRef<HTMLDivElement>(null);
  const drag = useRef<{ x: number; width: number; id: number } | null>(null);
  const [pressedTwice] = useState(doublePress);
  const [room, setRoom] = useState(window.innerWidth);
  useEffect(() => {
    const element = container.current;
    if (!element || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(([entry]) => setRoom(entry.contentRect.width));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const limit = max !== null
    ? Math.max(min, Math.min(max, minRemaining === undefined ? Math.floor(room / 2) : Math.floor(room - minRemaining - RESIZER_WIDTH)))
    : Math.max(min, room - min - RESIZER_WIDTH);
  const centered = Math.max(min, Math.min(limit, Math.floor((room - RESIZER_WIDTH) / 2)));
  const width = preferred === null
    ? centered
    : Math.max(min, Math.min(limit, preferred));

  const resize = (value: number) => {
    const clamped = Math.round(Math.max(min, Math.min(limit, value)));
    setPreferred(clamped);
    remember(storageKey, String(clamped));
    if (initial === null) remember(customKey, "true");
  };

  const reset = () => {
    setPreferred(initial);
    if (initial === null) {
      forget(storageKey);
      forget(customKey);
    } else {
      remember(storageKey, String(initial));
    }
  };

  const firstFolds = panel === "workspaces" || panel === "benches-library";
  const foldLabel = panel === "workspaces" ? fold : fold?.toLowerCase();
  const foldControl = fold && !compact && (
    <button ref={foldButton} type="button" className="icon-btn lc-fold" aria-expanded={true} aria-label={`Hide ${foldLabel}`} title={`Hide ${foldLabel}`} onClick={() => toggle(true)}>
      <Icon name={firstFolds ? "back" : "chev"} />
    </button>
  );
  const firstPanel = <Fragment key="first">{typeof first === "function" ? first(foldControl) : first}</Fragment>;
  const secondPanel = <FoldControl key="second" value={foldControl}>{second}</FoldControl>;
  if (fold && folded && !compact) {
    const foldedRail = railContent ? <div ref={railBox} className="lc-rail-box">
      <button type="button" className="icon-btn lc-rail-expand" aria-expanded={false} aria-label={`Show ${foldLabel}`} title={`Show ${foldLabel}`} onClick={() => toggle(false)}>
        <Icon name={firstFolds ? "chev" : "back"} />
      </button>
      {railContent}
    </div> : (
      <button ref={rail} type="button" className="lc-rail" aria-expanded={false} aria-description={foldedBadge ? `Run progress ${foldedBadge}` : undefined} aria-label={`Show ${foldLabel}`} title={`Show ${foldLabel}`} onClick={() => toggle(false)}>
        <Icon name={firstFolds ? "chev" : "back"} />
        <span>{fold}</span>
        {foldedBadge && <small className="lc-rail-badge">{foldedBadge}</small>}
      </button>
    );
    return (
      <div className={`${row} folded`} ref={container}>
        {firstFolds ? foldedRail : firstPanel}
        {firstFolds ? secondPanel : foldedRail}
      </div>
    );
  }

  const resizeLabel = panel === "benches-details" ? "details" : firstFolds ? foldLabel : panel;
  const halves = preferred === null && Math.floor((room - RESIZER_WIDTH) / 2) > min;
  const panelWidth = halves ? "minmax(0, 1fr)" : `${width}px`;

  return (
    <div className={row} ref={container} style={{ "--panel-width": panelWidth } as CSSProperties}>
      {firstPanel}
      {!compact && <div role="separator" aria-label={`Resize ${resizeLabel}`} aria-orientation="vertical"
        aria-valuemin={min} aria-valuemax={limit} aria-valuenow={width} aria-valuetext={`${width} pixels`}
        tabIndex={0} className="lc-resizer" title="Drag to resize · double-click to reset"
        onPointerDown={(event) => {
          if (!event.isPrimary || event.button !== 0) return;
          if (pressedTwice(event.timeStamp, event.clientX, event.clientY)) {
            drag.current = null;
            reset();
            return;
          }
          event.currentTarget.setPointerCapture?.(event.pointerId);
          drag.current = { x: event.clientX, width, id: event.pointerId };
        }}
        onPointerMove={(event) => {
          const start = drag.current;
          if (start && start.id === event.pointerId) resize(start.width + direction * (event.clientX - start.x));
        }}
        onLostPointerCapture={() => { drag.current = null; }}
        onDoubleClick={reset}
        onKeyDown={(event) => {
          const step = (event.shiftKey ? minRemaining === undefined ? 64 : 48 : 16) * direction;
          switch (event.key) {
            case "ArrowLeft": resize(width - step); break;
            case "ArrowRight": resize(width + step); break;
            case "Home": resize(min); break;
            case "End": resize(limit); break;
            default: return;
          }
          event.preventDefault();
          event.stopPropagation();
        }}
      />}
      {fold && !firstFolds && panel !== "benches-details" ? (
        <div className="lc-col">
          <div className="lc-col-head">
            <span>{fold}</span>
            {foldControl}
          </div>
          {secondPanel}
        </div>
      ) : secondPanel}
    </div>
  );
}
