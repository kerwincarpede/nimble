import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Icon, type IconName } from "../app/icons";
import { keyLabel } from "../app/keys";
import { useHost } from "../app/platform";
import type { ManagementStatus, NamedWorkspace } from "./api";
import { workspaceLabels } from "./labels";
import { plural, type Page, type SharedPage } from "./page";
import { displayState, plateStyle, reorderHint } from "./presentation";

export interface MenuEntry {
  page: SharedPage | "displays";
  icon: IconName;
  title: string;
  summary: string;
  problem?: boolean;
}

function workspaceSummary(row: NamedWorkspace, status: ManagementStatus): { text: string; focused: boolean; problem: boolean; hidden?: boolean } {
  const { state, hidden, label } = displayState(row, status);
  const results = status.actionResults?.[row.name];
  const failed = [...results?.enter ?? [], ...results?.leave ?? []].filter((result) => result && !result.ok).length;
  if (failed) return { text: `${hidden ? "Not connected · " : ""}${plural(failed, "action")} failed`, focused: false, problem: true, hidden };
  if (hidden) return { text: "Not connected", focused: false, problem: false, hidden };
  const parts = [
    state?.focused && "Focused",
    status.displays.length > 1 && label,
    state && (state.members ? plural(state.members, "window") : "No windows"),
  ].filter(Boolean);
  return { text: parts.join(" · ") || label, focused: !!state?.focused, problem: false };
}

export default function WorkspaceMenu({ page, rows, status, displays, entries, icons = false, fold, editable, onOpen, onCreate, onReorder }: {
  page: Page;
  rows: NamedWorkspace[];
  status: ManagementStatus;
  displays: MenuEntry;
  entries: MenuEntry[];
  icons?: boolean;
  fold?: ReactNode;
  editable: boolean;
  onOpen: (page: Page) => void;
  onCreate: () => void;
  onReorder: (name: string, position: number) => Promise<boolean>;
}) {
  const { platform } = useHost();
  const nav = useRef<HTMLElement>(null);
  const drag = useRef<string | null>(null);
  const moved = useRef<string | null>(null);
  const [over, setOver] = useState<string | null>(null);
  const plates = workspaceLabels(rows);
  const hint = rows.length > 1 ? reorderHint(platform) : undefined;

  useEffect(() => {
    if (!moved.current) return;
    const name = moved.current;
    moved.current = null;
    if (document.activeElement !== document.body && !nav.current?.contains(document.activeElement)) return;
    [...nav.current?.querySelectorAll<HTMLElement>("[data-workspace]") ?? []].find((button) => button.dataset.workspace === name)?.focus();
  }, [rows]);

  const reorder = (name: string, position: number, keepFocus = false) => {
    if (!editable || position < 0 || position >= rows.length || rows[position].name === name) return;
    if (keepFocus) moved.current = name;
    void onReorder(name, position).then((saved) => { if (!saved) moved.current = null; });
  };
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const step = event.key === "ArrowUp" ? -1 : event.key === "ArrowDown" ? 1 : 0;
    if (!step) return;
    const button = (event.target as Element).closest<HTMLElement>(".nv");
    if (!button) return;
    event.preventDefault();
    if (event.altKey) {
      const name = button.dataset.workspace;
      if (name === undefined) return;
      reorder(name, rows.findIndex((row) => row.name === name) + step, true);
      return;
    }
    const all = [...nav.current?.querySelectorAll<HTMLElement>(".nv:not(:disabled)") ?? []];
    all[all.indexOf(button) + step]?.focus();
  };

  const entry = ({ page: target, icon, title, summary, problem }: MenuEntry) => (
    <button key={target} type="button" className="nv" aria-current={page.kind === target ? "page" : undefined}
      aria-label={`${title}, ${summary}`} title={icons ? `${title} · ${summary}` : undefined}
      onClick={() => onOpen(target === "displays" ? { kind: "displays", display: null } : { kind: target })}>
      <span className="nv-icon"><Icon name={icon} />{problem && <i className="nv-dot" />}</span>
      <span className="nv-text"><strong>{title}</strong><small className={problem ? "ws-warn" : undefined}>{summary}</small></span>
    </button>
  );

  return (
    <nav ref={nav} className={`wp-nav${icons ? " icons" : ""}`} aria-label="Workspaces page" onKeyDown={onKeyDown}>
      {entry(displays)}
      <div className="nv-h">
        <span>Workspaces</span>
        <span className="nv-tools">
          {fold}
          {rows.length > 0 && <button type="button" className="icon-btn nv-new" aria-label="New Workspace" title="New Workspace" disabled={!editable} onClick={onCreate}><Icon name="plus" /></button>}
        </span>
      </div>
      {rows.length > 0 ? (
        <ul className="nv-list" aria-label="Workspaces">
          {rows.map((row, index) => {
            const { text, focused, problem, hidden } = workspaceSummary(row, status);
            const switchKey = row.keys.find((key) => key.scope === "direct" && /^(workspace|desk)-switch\s/.test(key.command));
            return (
              <li key={row.name}>
                <button type="button" className={`nv nv-ws${hidden ? " away" : ""}${over === row.name ? " drop" : ""}`} data-workspace={row.name}
                  aria-current={page.kind === "workspace" && page.workspace === row.name ? "page" : undefined}
                  aria-label={`${row.name}, Workspace ${index + 1} of ${rows.length}, ${row.label ? `label ${row.label}, ` : ""}${text.replace("↪ ", "")}`} aria-description={hint}
                  title={icons ? `${row.name} · ${text}` : undefined} draggable={editable}
                  onClick={() => onOpen({ kind: "workspace", workspace: row.name, index })}
                  onDragStart={(event) => {
                    drag.current = row.name;
                    event.dataTransfer.effectAllowed = "move";
                    event.dataTransfer.setData("text/plain", row.name);
                  }}
                  onDragOver={(event) => {
                    if (!drag.current) return;
                    event.preventDefault();
                    setOver(row.name);
                  }}
                  onDrop={(event) => {
                    event.preventDefault();
                    if (drag.current) reorder(drag.current, index);
                    drag.current = null;
                    setOver(null);
                  }}
                  onDragEnd={() => { drag.current = null; setOver(null); }}>
                  <span className="nv-icon bare"><span className="ws-plate nv-plate" style={plateStyle(row.color, index)}>{plates[index]}</span>{problem && <i className="nv-dot" />}</span>
                  <span className="nv-text"><strong>{row.name}</strong>
                    <small className={problem ? "ws-warn" : hidden ? "ws-away" : undefined}>{focused && <i className="nv-live" />}{text}</small></span>
                  {switchKey && <kbd className="kc xs nv-key">{keyLabel(switchKey.chord, platform)}</kbd>}
                </button>
              </li>
            );
          })}
        </ul>
      ) : (
        <button type="button" className="nv nv-add" aria-label="New Workspace" title={icons ? "New Workspace" : undefined} disabled={!editable} onClick={onCreate}>
          <span className="nv-icon"><Icon name="plus" /></span>
          <span className="nv-text"><strong>New Workspace</strong><small>Name, colour and display</small></span>
        </button>
      )}
      <div className="nv-h"><span>Everywhere</span></div>
      {entries.map(entry)}
    </nav>
  );
}
