import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { Grip, Icon, type IconName } from "../app/icons";
import Dropdown from "../app/Dropdown";
import Menu from "../app/Menu";
import { useHost } from "../app/platform";
import { COMMAND_EXAMPLE, shellName } from "./events";
import { AppPicker } from "../runtime/TargetFields";
import type { AppId } from "../runtime/types";
import { actionUrlProblem } from "./actionUrl";
import { reorderHint } from "./presentation";
import type {
  ActionResult,
  ActionTrigger,
  ManagementStatus,
  NamedWorkspace,
  WorkspaceAction,
  WorkspaceEdit,
} from "./api";

type ActionKind = "command" | "bench" | "app" | "url";

const MENU_ITEMS: { kind: ActionKind; label: string; icon: IconName }[] = [
  { kind: "command", label: "Run a command", icon: "cmd" },
  { kind: "bench", label: "Switch to a Bench", icon: "bench" },
  { kind: "app", label: "Open an app", icon: "app" },
  { kind: "url", label: "Open a URL", icon: "url" },
];

function actionIcon(action: WorkspaceAction): IconName {
  if ("command" in action) return "cmd";
  if ("bench" in action) return "bench";
  if ("app" in action) return "app";
  return "url";
}

function actionTitle(action: WorkspaceAction): string {
  if ("command" in action) return "Run a command";
  if ("bench" in action) return `Switch to Bench ${action.bench}`;
  if ("app" in action) return `Open ${action.label?.trim() || action.app}`;
  return "Open a URL";
}

function actionKey(action: WorkspaceAction, index: number): string {
  if ("command" in action) return `cmd-${index}-${action.command}`;
  if ("bench" in action) return `bench-${index}-${action.bench}`;
  if ("app" in action) return `app-${index}-${action.app}`;
  return `url-${index}-${action.url}`;
}

function appIdValue(app: AppId): string {
  return app.kind === "exe" ? app.path : app.id;
}

function ActionAdder({ kind, benches, disabled, onAdd, onClose }: {
  kind: ActionKind;
  benches: string[];
  disabled: boolean;
  onAdd: (action: WorkspaceAction) => void;
  onClose: () => void;
}) {
  const { platform } = useHost();
  const ids = useId();
  const [command, setCommand] = useState("");
  const [pickedBench, setBench] = useState("");
  const bench = benches.includes(pickedBench) ? pickedBench : benches[0] ?? "";
  const [url, setUrl] = useState("");
  const [problem, setProblem] = useState<string | null>(null);

  if (kind === "app") {
    return (
      <div className="ws-act-adder" data-unfinished>
        <AppPicker
          platform={platform}
          title="Open an app"
          programs
          onClose={onClose}
          onPick={(label, app) => {
            onAdd({ app: appIdValue(app), label });
          }}
        />
      </div>
    );
  }

  const submit = () => {
    if (disabled) return;
    if (kind === "command") {
      const value = command.trim();
      if (!value) {
        setProblem("Enter a command to run.");
        return;
      }
      onAdd({ command: value });
      return;
    }
    if (kind === "bench") {
      if (bench) onAdd({ bench });
      return;
    }
    const issue = actionUrlProblem(url);
    if (issue) {
      setProblem(issue);
      return;
    }
    onAdd({ url: url.trim() });
  };

  return (
    <form
      className="ws-act-adder"
      data-unfinished
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.stopPropagation();
          onClose();
        }
      }}
    >
      {kind === "command" && (
        <div className="ws-field">
          <label htmlFor={`${ids}-cmd`}>Command</label>
          <input
            id={`${ids}-cmd`}
            type="text"
            className="mono"
            value={command}
            placeholder={COMMAND_EXAMPLE[platform]}
            spellCheck={false}
            aria-describedby={`${ids}-cmd-help`}
            autoFocus
            disabled={disabled}
            onChange={(event) => {
              setCommand(event.currentTarget.value);
              setProblem(null);
            }}
          />
          <small id={`${ids}-cmd-help`} className="ws-muted">Runs with {shellName(platform)}, one at a time, with a 60-second limit.</small>
        </div>
      )}
      {kind === "bench" && (
        <div className="ws-field">
          <label htmlFor={`${ids}-bench`}>Bench</label>
          <Dropdown
            id={`${ids}-bench`}
            label="Bench"
            value={bench}
            describedBy={`${ids}-bench-help`}
            autoFocus
            disabled={disabled || !bench}
            onChange={setBench}
            placeholder="No Benches yet"
            options={benches.map((name) => ({ value: name, label: name }))}
          />
          <small id={`${ids}-bench-help`} className="ws-muted">
            {bench ? "Opens anything missing; leaves open windows where they are." : "Make a Bench first"}
          </small>
        </div>
      )}
      {kind === "url" && (
        <div className="ws-field">
          <label htmlFor={`${ids}-url`}>URL</label>
          <input
            id={`${ids}-url`}
            type="text"
            className="mono"
            value={url}
            placeholder="https://example.com"
            spellCheck={false}
            autoFocus
            disabled={disabled}
            onChange={(event) => {
              setUrl(event.currentTarget.value);
              setProblem(null);
            }}
          />
        </div>
      )}
      {problem && <p className="ws-act-error" role="alert">{problem}</p>}
      <div className="ws-actions">
        <button type="submit" className="btn ink sm" disabled={disabled || (kind === "bench" && !bench)}>Add</button>
        <button type="button" className="btn sm ghost" disabled={disabled} onClick={onClose}>Cancel</button>
      </div>
    </form>
  );
}

function ActionRow({ action, index, total, result, disabled, dropping, hint, onDragStart, onDragOver, onDrop, onDragEnd, onMove, onRemove }: {
  action: WorkspaceAction;
  index: number;
  total: number;
  result: ActionResult | null;
  disabled: boolean;
  dropping: boolean;
  hint?: string;
  onDragStart: () => void;
  onDragOver: () => void;
  onDrop: () => void;
  onDragEnd: () => void;
  onMove: (to: number) => void;
  onRemove: () => void;
}) {
  const title = actionTitle(action);
  const onKeyDown = (event: KeyboardEvent<HTMLLIElement>) => {
    if (!event.altKey || disabled) return;
    if (event.key === "ArrowUp" && index > 0) {
      event.preventDefault();
      onMove(index - 1);
    } else if (event.key === "ArrowDown" && index < total - 1) {
      event.preventDefault();
      onMove(index + 1);
    }
  };

  const detail = () => {
    if ("bench" in action) return <small>Opens anything missing; leaves open windows where they are</small>;
    if ("command" in action) return <small><code>{action.command}</code></small>;
    if ("url" in action) return <small><code>{action.url}</code></small>;
    if (action.label && action.label !== action.app) return <small><code>{action.app}</code></small>;
    return null;
  };

  return (
    <li
      className={`ws-act${result && !result.ok ? " bad" : ""}${dropping ? " drop" : ""}`}
      tabIndex={0}
      aria-label={`${title}, action ${index + 1} of ${total}`}
      draggable={!disabled}
      onKeyDown={onKeyDown}
      onDragStart={(event) => {
        onDragStart();
        event.dataTransfer.effectAllowed = "move";
        event.dataTransfer.setData("text/plain", String(index));
      }}
      onDragOver={(event) => {
        event.preventDefault();
        onDragOver();
      }}
      onDrop={(event) => {
        event.preventDefault();
        onDrop();
      }}
      onDragEnd={onDragEnd}
    >
      <span className="ws-act-grip" title={hint} aria-hidden="true"><Grip /></span>
      <span className="ws-act-icon" aria-hidden="true"><Icon name={actionIcon(action)} /></span>
      <span className="ws-act-body">
        <strong>{title}</strong>
        {result && !result.ok ? (
          <>
            {("command" in action || "url" in action) && detail()}
            <small className="ws-act-result bad" role="status">
              <Icon name="warn" /> Failed · {result.message}
            </small>
          </>
        ) : (
          <>
            {detail()}
            {result?.ok && (
              <small className="ws-act-result ok" role="status">
                <Icon name="check" /> {result.message}
              </small>
            )}
          </>
        )}
      </span>
      <button
        type="button"
        className="icon-btn"
        aria-label={`Remove ${title}`}
        disabled={disabled}
        onClick={onRemove}
      >
        <Icon name="x" />
      </button>
    </li>
  );
}

export type SaveEdit = (edit: WorkspaceEdit) => Promise<boolean> | undefined;
type RemoveAction = (edit: Extract<WorkspaceEdit, { kind: "removeAction" }>) => void;

function ActionSection({ heading, workspace, trigger, actions, results, benches, disabled, edit, removeAction }: {
  heading: string;
  workspace: string;
  trigger: ActionTrigger;
  actions: WorkspaceAction[];
  results: (ActionResult | null)[];
  benches: string[];
  disabled: boolean;
  edit: SaveEdit;
  removeAction: RemoveAction;
}) {
  const [adding, setAdding] = useState<ActionKind | null>(null);
  const [dropIndex, setDropIndex] = useState<number | null>(null);
  const dragFrom = useRef<number | null>(null);
  const section = useRef<HTMLElement>(null);
  const returnFocus = useRef(false);
  const removedAt = useRef<number | null>(null);
  const movedTo = useRef<number | null>(null);
  const { platform } = useHost();
  const hint = actions.length > 1 ? reorderHint(platform) : undefined;
  useEffect(() => {
    if (adding || disabled) return;
    const addButton = section.current?.querySelector<HTMLButtonElement>(".wp-card-h button");
    if (movedTo.current !== null) {
      const row = section.current?.querySelectorAll<HTMLElement>(".ws-act-list > li")[movedTo.current];
      movedTo.current = null;
      returnFocus.current = false;
      if (document.activeElement === document.body) row?.focus();
      return;
    }
    if (removedAt.current !== null) {
      const rows = section.current?.querySelectorAll<HTMLElement>(".ws-act-list > li") ?? [];
      const next = rows[Math.min(removedAt.current, rows.length - 1)];
      removedAt.current = null;
      returnFocus.current = false;
      (next ?? addButton)?.focus();
      return;
    }
    if (!returnFocus.current) return;
    returnFocus.current = false;
    addButton?.focus();
  }, [adding, disabled, actions]);
  const closeAdder = () => {
    returnFocus.current = true;
    setAdding(null);
  };

  const reorder = (from: number, to: number) => {
    if (!disabled && from !== to && from >= 0 && to >= 0 && from < actions.length && to < actions.length) {
      void edit({ kind: "reorderAction", name: workspace, trigger, from, to });
    }
  };

  return (
    <section ref={section} className="ws-card wp-card ws-act-sec" aria-label={heading}>
      <header className="wp-card-h">
        <h2>{heading}</h2>
        {!adding && (
          <Menu label="Add action" className="btn sm" align="end" disabled={disabled} items={MENU_ITEMS.map(({ kind, label, icon }) => {
            const needsBench = kind === "bench" && benches.length === 0;
            return {
              label: needsBench ? `${label} · Make a Bench first` : label,
              icon,
              disabled: needsBench,
              onSelect: () => setAdding(kind),
            };
          })}>
            <Icon name="plus" /> Add action
          </Menu>
        )}
      </header>
      {actions.length > 0 && (
        <ol className="ws-act-list" aria-description={hint}>
          {actions.map((action, index) => (
            <ActionRow
              key={actionKey(action, index)}
              action={action}
              index={index}
              total={actions.length}
              result={results[index] ?? null}
              disabled={disabled}
              dropping={dropIndex === index}
              hint={hint}
              onDragStart={() => { dragFrom.current = index; }}
              onDragOver={() => { if (dragFrom.current !== null) setDropIndex(index); }}
              onDrop={() => {
                if (dragFrom.current !== null) reorder(dragFrom.current, index);
                dragFrom.current = null;
                setDropIndex(null);
              }}
              onDragEnd={() => {
                dragFrom.current = null;
                setDropIndex(null);
              }}
              onMove={(to) => {
                movedTo.current = to;
                reorder(index, to);
              }}
              onRemove={() => {
                removedAt.current = index;
                removeAction({ kind: "removeAction", name: workspace, trigger, index });
              }}
            />
          ))}
        </ol>
      )}
      {!actions.length && !adding && <p className="ws-muted">Nothing runs yet.</p>}
      {adding && (
        <ActionAdder
          kind={adding}
          benches={benches}
          disabled={disabled}
          onClose={closeAdder}
          onAdd={(action) => {
            void edit({ kind: "addAction", name: workspace, trigger, action })?.then((saved) => {
              if (!saved) return;
              returnFocus.current = document.activeElement === document.body || !!document.activeElement?.closest(".ws-act-adder");
              setAdding(null);
            });
          }}
        />
      )}
    </section>
  );
}

export default function WorkspaceActions({ row, status, benches, disabled, edit, removeAction }: {
  row: NamedWorkspace;
  status: ManagementStatus;
  benches: string[];
  disabled: boolean;
  edit: SaveEdit;
  removeAction: RemoveAction;
}) {
  const results = status.actionResults?.[row.name];
  const shared = { workspace: row.name, benches, disabled, edit, removeAction };
  return (
    <>
      <ActionSection {...shared} heading={`When you switch to ${row.name}`} trigger="enter" actions={row.enter} results={results?.enter ?? []} />
      <ActionSection {...shared} heading={`When you leave ${row.name}`} trigger="leave" actions={row.leave} results={results?.leave ?? []} />
    </>
  );
}
