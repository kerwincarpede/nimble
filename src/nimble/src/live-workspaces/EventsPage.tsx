import { useEffect, useId, useRef, useState } from "react";
import { Icon } from "../app/icons";
import { useHost } from "../app/platform";
import { liveWorkspaces, type HookName, type HookResult } from "./api";
import { workspaceLabels } from "./labels";
import { plural, type Page } from "./page";
import { Card, PageHead } from "./PageParts";
import { plateStyle } from "./presentation";
import type { SetupProps } from "./SetupControls";
import { ago, appIdMeaning, EVENT_EXAMPLE, HOOK_VARIABLES, shellName, variableText } from "./events";
import type { TilingSettings } from "./tiling";

const EVENTS = [
  { hook: "workspaceChanged", field: "deskChanged", title: "When the focused Workspace changes", example: "workspace" },
  { hook: "focusChanged", field: "focusChanged", title: "When another window takes focus", example: "focus" },
] as const satisfies { hook: HookName; field: keyof NonNullable<TilingSettings["hooks"]>; title: string; example: "workspace" | "focus" }[];

const JUST_SAVED_MS = 10_000;

function LastResult({ result }: { result: HookResult | undefined }) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 5000);
    return () => window.clearInterval(timer);
  }, []);
  if (!result) return <span className="ws-muted">Not run yet</span>;
  const code = result.code === null ? "" : ` · exit ${result.code}`;
  if (result.ok) return <span className="ws-ok"><Icon name="check" /> Ran {ago(result.at, Math.max(now, result.at))}{code}</span>;
  return <span className="ws-warn"><Icon name="warn" /> Failed{code}</span>;
}

function HookCard({ hook, field, title, placeholder, tiling, disabled, save, result, canRun }: {
  hook: HookName;
  field: "deskChanged" | "focusChanged";
  title: string;
  placeholder: string;
  tiling: TilingSettings;
  disabled: boolean;
  save: SetupProps["save"];
  result: HookResult | undefined;
  canRun: boolean;
}) {
  const { platform } = useHost();
  const chip = (variable: string) => (platform === "windows" ? `%${variable}%` : `$${variable}`);
  const saved = tiling.hooks?.[field] ?? "";
  const [draft, setDraft] = useState(saved);
  const [base, setBase] = useState(saved);
  if (base !== saved) {
    setBase(saved);
    setDraft(saved);
  }
  const [ran, setRan] = useState<HookResult | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [running, setRunning] = useState(false);
  const input = useRef<HTMLTextAreaElement>(null);
  const committed = useRef<{ text: string; done: Promise<boolean>; at: number }>({ text: saved.trim(), done: Promise.resolve(true), at: 0 });
  const id = useId();
  useEffect(() => {
    const text = saved.trim();
    committed.current = { text, done: Promise.resolve(true), at: committed.current.text === text ? committed.current.at : 0 };
  }, [saved]);
  const last = [result, ran].filter((item): item is HookResult => !!item).sort((a, b) => b.at - a.at)[0];

  const commit = (value = draft): Promise<boolean> => {
    const text = value.trim();
    if (text === committed.current.text) return committed.current.done;
    const done = save((current) => {
      const hooks = { ...current.hooks };
      if (text) hooks[field] = text;
      else delete hooks[field];
      return { ...current, hooks };
    });
    committed.current = { text, done, at: Date.now() };
    void done.then((ok) => {
      if (!ok && committed.current.done === done) committed.current = { text: saved.trim(), done: Promise.resolve(true), at: 0 };
    });
    return done;
  };
  const insert = (variable: string) => {
    const box = input.current;
    const at = box?.selectionStart ?? draft.length;
    const end = box?.selectionEnd ?? at;
    const text = variableText(variable, platform);
    setDraft(draft.slice(0, at) + text + draft.slice(end));
    requestAnimationFrame(() => {
      box?.focus();
      box?.setSelectionRange(at + text.length, at + text.length);
    });
  };
  const runNow = async () => {
    setError(null);
    const fresh = draft.trim() !== committed.current.text || Date.now() - committed.current.at < JUST_SAVED_MS;
    if (!(await commit())) return;
    setRunning(true);
    try {
      setRan(await liveWorkspaces({ kind: "runHook", hook, saved: fresh }));
    } catch (failure) {
      setError(String(failure));
    } finally {
      setRunning(false);
    }
  };

  return (
    <section className={`ws-card wp-card ws-hook${last && !last.ok ? " bad" : ""}`} aria-labelledby={`${id}-title`}>
      <header className="ws-hook-head">
        <h2 id={`${id}-title`}>{title}</h2>
        <LastResult result={last} />
        <span className="visually-hidden" role="status">{last ? `${last.ok ? "Ran" : "Failed"}${last.code === null ? "" : ` · exit ${last.code}`}` : ""}</span>
      </header>
      <label className="ws-field" htmlFor={`${id}-command`}><span>Command</span></label>
      <textarea id={`${id}-command`} ref={input} className="ws-command" rows={2} spellCheck={false} value={draft} disabled={disabled}
        placeholder={placeholder}
        onChange={(event) => setDraft(event.currentTarget.value)}
        onBlur={() => void commit()}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.shiftKey) {
            event.preventDefault();
            void commit();
          }
          if (event.key === "Escape") setDraft(saved);
        }} />
      <div className="ws-chips" role="group" aria-label="Insert a variable">
        {HOOK_VARIABLES.map((variable) => (
          <button key={variable} type="button" className="ws-chip" disabled={disabled} onMouseDown={(event) => event.preventDefault()}
            onClick={() => insert(variable)} aria-label={`Insert ${chip(variable)}`}>{chip(variable)}</button>
        ))}
      </div>
      {last && !last.ok && <div className="notice bad">
        <Icon name="warn" /><div>{last.message && <pre className="ws-hook-error">{last.message}</pre>}<p>Check the command runs in {platform === "windows" ? "Command Prompt" : "a terminal"}, then run it again.</p></div>
      </div>}
      {error && <p className="notice bad" role="alert"><Icon name="warn" /><span>{error}</span></p>}
      <div className="ws-actions">
        <button type="button" className="btn ghost" disabled={disabled || (!draft && !saved)} onMouseDown={(event) => event.preventDefault()} onClick={() => { setDraft(""); void commit(""); }}>Clear</button>
        <button type="button" className="btn" disabled={disabled || running || !draft.trim() || !canRun} onClick={() => void runNow()}
          title={canRun ? undefined : "Events run while Nimble manages windows"} aria-describedby={canRun ? undefined : `${id}-why`}>{running ? "Running…" : "Run now"}</button>
        {!canRun && <span id={`${id}-why`} className="visually-hidden">Events run while Nimble manages windows</span>}
      </div>
    </section>
  );
}

function actionCounts(enter: number, leave: number): string {
  return [
    enter > 0 && `${plural(enter, "action")} when you switch to it`,
    leave > 0 && `${plural(leave, "action")} when you leave`,
  ].filter(Boolean).join(" · ");
}

export default function EventsPage({ snapshot, disabled, save, saveStatus, onOpen }: SetupProps & { onOpen: (page: Page) => void }) {
  const { platform } = useHost();
  const tiling = snapshot.tiling ?? {};
  const runs = platform === "macos" || !!snapshot.status.capabilities?.automation;
  const plates = workspaceLabels(snapshot.workspaces);
  const acting = snapshot.workspaces.map((row, index) => ({ row, index })).filter(({ row }) => row.enter.length || row.leave.length);
  return (
    <div className="wp-page">
      <PageHead title="Events" scope="Everywhere" saveStatus={saveStatus} sub={runs
        ? `Run your own command when something changes, for example to ${EVENT_EXAMPLE[platform].use}. They run while Nimble manages windows, paused or not.`
        : "Events run where Nimble manages windows. Commands saved here are kept for the computers that do."} />
      <div className="wp-columns">
        {EVENTS.map((event) => (
          <HookCard key={event.hook} hook={event.hook} field={event.field} title={event.title} placeholder={EVENT_EXAMPLE[platform][event.example]} tiling={tiling} disabled={disabled} save={save}
            result={snapshot.status.hooks?.[event.hook]} canRun={runs} />
        ))}
      </div>
      <Card id="ws-actions" title="Workspace actions" note="Set on each Workspace">
        {acting.length > 0 ? <ul className="wp-ev-list">
          {acting.map(({ row, index }) => (
            <li key={row.name}>
              <button type="button" className="nv-mini" aria-label={row.name} onClick={() => onOpen({ kind: "workspace", workspace: row.name, index })}>
                <span className="ws-plate small" style={plateStyle(row.color, index)}>{plates[index]}</span><strong>{row.name}</strong>
              </button>
              <span className="ws-muted">{actionCounts(row.enter.length, row.leave.length)}</span>
            </li>
          ))}
        </ul> : <p className="ws-muted">No Workspace runs actions yet. Add them on a Workspace, under <strong>When you switch to</strong> and <strong>When you leave</strong>.</p>}
      </Card>
      <p className="ws-muted wp-foot"><code>NIMBLE_FOCUSED_BUNDLE_ID</code> holds {appIdMeaning(platform)} of the focused app. Commands run with <code>{shellName(platform)}</code>, one at a time, and stop after 60 seconds. Saving a command runs it once while Nimble manages windows. Nimble makes no network request for them; only your command can.</p>
    </div>
  );
}
