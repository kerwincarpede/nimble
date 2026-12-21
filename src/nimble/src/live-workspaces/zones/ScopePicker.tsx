import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Icon } from "../../app/icons";
import { workspaceLabels } from "../labels";
import type { NamedWorkspace } from "../api";
import { plateStyle } from "../presentation";
import type { DisplayInfo } from "../tiling";
import type { ZoneLayout } from "./presets";
import ZoneThumbnail from "./ZoneThumbnail";
import type { ZoneLevel } from "./settings";

interface Item {
  id: string | null;
  label: string;
  illustration: ReactNode;
  own?: boolean;
  away?: boolean;
}

interface Group {
  label?: string;
  items: Item[];
}

function Picker({ label, value, current, groups, cards, onSelect }: {
  label: string;
  value: string | null;
  current: Item;
  groups: Group[];
  cards?: boolean;
  onSelect: (id: string | null) => void;
}) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLSpanElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLSpanElement>(null);
  const dismiss = () => {
    setOpen(false);
    button.current?.focus();
  };
  useEffect(() => {
    if (!open) return;
    const element = list.current;
    (element?.querySelector<HTMLElement>('[aria-selected="true"]')
      ?? element?.querySelector<HTMLElement>('[role="option"]'))?.focus();
    const outside = (event: PointerEvent) => {
      if (event.target instanceof Node && !root.current?.contains(event.target)) setOpen(false);
    };
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, [open]);

  const move = (event: KeyboardEvent, direction: number) => {
    const options = Array.from(list.current?.querySelectorAll<HTMLElement>('[role="option"]') ?? []);
    const selected = options.findIndex((option) => option === document.activeElement);
    const index = event.key === "Home" ? 0 : event.key === "End" ? options.length - 1 : (selected + direction + options.length) % options.length;
    options[index]?.focus();
  };
  return <span className="zone-picker" ref={root}>
    <button ref={button} type="button" className="zone-picker-trigger" aria-label={`${label}, ${current.label}`}
      aria-expanded={open} aria-haspopup="listbox" aria-controls={open ? id : undefined}
      onClick={() => setOpen(!open)} onKeyDown={(event) => {
        if (event.key === "ArrowDown" || event.key === "ArrowUp") {
          event.preventDefault();
          setOpen(true);
        }
      }}>
      {current.illustration}{current.label}<Icon name="chev" />
    </button>
    {open && <span id={id} className={`zone-picker-menu${cards ? " cards" : ""}`} role="listbox" aria-label={label} ref={list}
      onBlur={(event) => {
        if (!root.current?.contains(event.relatedTarget)) setOpen(false);
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          dismiss();
        }
        const direction = ["ArrowUp", "ArrowLeft"].includes(event.key) ? -1
          : ["ArrowDown", "ArrowRight", "Home", "End"].includes(event.key) ? 1 : 0;
        if (direction) {
          event.preventDefault();
          move(event, direction);
        }
      }}>
      {groups.filter(({ items }) => items.length > 0).map(({ label: group, items }) => <span key={group ?? "all"}
        role="group" aria-label={group} className="zone-picker-group">
        {group && <span className="zone-picker-caption">{group}</span>}
        <span className="zone-picker-options">
          {items.map((item) => <button key={item.id ?? ""} type="button" role="option" aria-selected={item.id === value}
            className={item.away ? "away" : undefined} tabIndex={-1} onClick={() => {
              onSelect(item.id);
              dismiss();
            }}>
            {item.illustration}
            <span>{item.label}{item.away && <small>Not connected</small>}</span>
            {item.own && <span className="zone-own-dot" aria-label="Own zones" />}
          </button>)}
        </span>
      </span>)}
    </span>}
  </span>;
}

export function ScopeTitle({ level, shown, rows, displays, connectedIds, onDisplay, onWorkspace, preview, displayFor, hasOwnZones }: {
  level: ZoneLevel;
  shown: string | null;
  rows: NamedWorkspace[];
  displays: DisplayInfo[];
  connectedIds: Set<string>;
  onDisplay: (display: string | null) => void;
  onWorkspace: (workspace: string | null) => void;
  preview: (display: string) => ZoneLayout;
  displayFor: (row: NamedWorkspace) => string | undefined;
  hasOwnZones: (row: NamedWorkspace) => boolean;
}) {
  const everyWorkspace = (label: string): Item => ({
    id: null, label,
    illustration: <span className="zone-plate-stack" aria-hidden="true"><i /><i /><i /></span>,
  });
  const plates = workspaceLabels(rows);
  const at = rows.map((row, index) => ({
    id: row.name, label: row.name, own: hasOwnZones(row),
    illustration: <span className="ws-plate" aria-hidden="true" style={plateStyle(row.color, index)}>{plates[index]}</span>,
    here: displayFor(row) === shown,
  }));
  const everyDisplay = (label: string): Item => ({
    id: null, label,
    illustration: <span className="zone-display-stack" aria-hidden="true"><Icon name="display" /></span>,
  });
  const screens = displays.map((display) => ({
    id: display.id, label: display.name, away: !connectedIds.has(display.id),
    illustration: <ZoneThumbnail zones={preview(display.id).zones}
      portrait={!!display.workArea && display.workArea.height > display.workArea.width} away={!connectedIds.has(display.id)} />,
  }));
  return <span className="zone-title">
    Zones for <Picker label="Workspace" value={level.workspace}
      current={at.find(({ id }) => id === level.workspace) ?? everyWorkspace("every Workspace")}
      groups={[
        { items: [everyWorkspace("Every Workspace")] },
        { label: "On this display", items: at.filter(({ here }) => here) },
        { label: "Other Workspaces", items: at.filter(({ here }) => !here) },
      ]} onSelect={onWorkspace} />
    on <Picker label="Display" value={level.display}
      current={screens.find(({ id }) => id === level.display) ?? everyDisplay("every display")}
      groups={[
        { label: "Connected", items: screens.filter(({ away }) => !away) },
        { label: "Remembered", items: screens.filter(({ away }) => away) },
        { items: [everyDisplay("Every display")] },
      ]} onSelect={onDisplay} cards />
  </span>;
}
