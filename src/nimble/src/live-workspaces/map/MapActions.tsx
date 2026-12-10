import { useId, useState } from "react";
import { Icon, type IconName } from "../../app/icons";
import { forget, remember, remembered } from "../../leader/storage";
import type { Selection } from "../selection";

const COLLAPSED_KEY = "nimble.workspaces.actionsCollapsed";

interface Card {
  icon: IconName;
  title: string;
  hint: string;
  run: () => void;
}

interface Props {
  selection: Selection;
  display?: { name: string; id: string };
  /** This system shows the Workspace bar, so bar and number actions apply. */
  macos: boolean;
  barOn: boolean;
  onSelect: (value: Selection) => void;
  onCreate?: (prefill: { display?: string }) => void;
}

export default function MapActions({ selection, display, macos, barOn, onSelect, onCreate }: Props) {
  const id = useId();
  const [collapsed, setCollapsed] = useState(() => remembered(COLLAPSED_KEY) === "true");
  const toggle = () => {
    const next = !collapsed;
    setCollapsed(next);
    if (next) remember(COLLAPSED_KEY, "true");
    else forget(COLLAPSED_KEY);
  };
  const scope = display?.id ?? null;
  const setup = (page: "layout" | "keys" | "rules" | "events") => () => onSelect({ kind: "setup", page });
  const cards: Record<string, Card> = {
    create: { icon: "plus", title: "New Workspace", hint: display ? `Group windows on ${display.name}.` : "Give a group of windows its own space.", run: () => onCreate?.(display ? { display: display.id } : {}) },
    bar: { icon: "menu", title: barOn ? "Workspace bar" : "Workspace bar · Off", hint: display ? `Choose what shows on ${display.name}.` : "Choose what shows above your windows.", run: () => onSelect({ kind: "bar", display: scope }) },
    numbers: { icon: "bench", title: "Workspace numbers", hint: "Choose how the current Workspace stands out.", run: () => onSelect({ kind: "barPart", part: "numbers", display: scope }) },
    focus: { icon: "capture", title: "Focus highlight", hint: "Mark the window you’re typing in.", run: () => onSelect({ kind: "focus" }) },
    layout: { icon: "tiles", title: "Layout and spacing", hint: display ? `Arrange windows on ${display.name}.` : "Set how windows share the screen.", run: display ? () => onSelect({ kind: "layout", display: display.id }) : setup("layout") },
    keys: { icon: "key", title: "Keys", hint: "Switch Workspaces or send a window with a shortcut.", run: setup("keys") },
    rules: { icon: "exclude", title: "App rules", hint: "Keep an app floating or out of tiling.", run: setup("rules") },
    events: { icon: "play", title: "Events", hint: "Run a command when focus or Workspace changes.", run: setup("events") },
  };
  const choices = {
    desktop: ["create", "focus", "bar", "layout", "keys", "rules", "events"],
    guide: ["create", "keys", "focus"],
    disconnected: ["create", "keys", "layout"],
    workspace: ["keys", "focus", "rules", "events"],
    display: ["layout", "create", "bar", "focus"],
    layout: ["focus", "rules", "create"],
    focus: ["layout", "bar", "rules"],
    bar: ["numbers", "focus", "keys"],
    barPart: ["bar", "focus", "keys"],
    setup: ["create", "focus", "layout", "keys"],
  }[selection.kind === "display" && !display ? "disconnected" : selection.kind].filter((key) => (key !== "create" || onCreate) && (key !== "bar" && key !== "numbers" || macos)
    && !(selection.kind === "setup" && selection.page === key));
  return <>
    <nav className="map-actions" aria-label="Next actions">
      <h3>
        <button type="button" className="map-actions-toggle" aria-expanded={!collapsed} aria-controls={id} onClick={toggle}>
          <Icon name="chev" />Next actions
        </button>
        {selection.kind === "workspace" ? <small>{selection.workspace}</small> : display && <small>{display.name}</small>}
      </h3>
      {!collapsed && <div className="map-action-cards" id={id}>{choices.map((key) => {
        const { icon, title, hint, run } = cards[key];
        return <button key={key} type="button" aria-label={title} aria-describedby={`${id}-${key}`} onClick={run}>
          <span className="map-action-title"><Icon name={icon} /><strong>{title}</strong></span><small id={`${id}-${key}`}>{hint}</small>
        </button>;
      })}</div>}
    </nav>
  </>;
}
