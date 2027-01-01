import { useEffect, useId, useRef, useState, type FormEvent } from "react";
import { Icon } from "../app/icons";
import { fileManager, useHost } from "../app/platform";
import { targetFor, type AppWithArgs } from "./apps";
import { newAddDraft, type AddDraft } from "./addDraft";
import { addKinds, type AddKind } from "./profile";
import { runtime } from "../runtime/api";
import { AppPicker, FolderInput } from "../runtime/TargetFields";
import { addressProblem, newShellCommand, unavailableTargets, unquoted, type Action, type Platform, type Target } from "../runtime/types";

function addChoices(platform: Platform) {
  const manager = fileManager(platform);
  const text: Record<AddKind, string> = {
    app: "Opens it, then puts its window in place.",
    folder: `Opens it in ${manager} or the app you choose for folders.`,
    url: "Opens an address in your browser, or the app that owns it.",
    command: platform === "windows" ? "Runs it with Command Prompt." : "Runs it with sh.",
  };
  return addKinds(manager).map(({ kind, label, icon }) => ({ kind, icon, label: `${kind === "app" ? "An" : "A"} ${label.toLowerCase()}`, text: text[kind] }));
}

export function AddMenu({ onChoose, label = "Add" }: { onChoose: (kind: AddKind) => void; label?: string }) {
  const { platform } = useHost();
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    popup.current?.querySelector<HTMLButtonElement>('[role="menuitem"]')?.focus({ preventScroll: true });
    const close = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, [open]);
  return (
    <div className="add-menu" ref={root} onKeyDown={(event) => {
      if (!open) return;
      if (event.key === "Escape" || event.key === "Tab") {
        if (event.key === "Escape") event.stopPropagation();
        trigger.current?.focus();
        setOpen(false);
        return;
      }
      const choices = [...(popup.current?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? [])];
      const index = choices.indexOf(document.activeElement as HTMLButtonElement);
      const next = { ArrowDown: (index + 1) % choices.length, ArrowUp: index <= 0 ? choices.length - 1 : index - 1, Home: 0, End: choices.length - 1 }[event.key];
      if (next === undefined) return;
      event.preventDefault();
      choices[next]?.focus();
    }}>
      <button ref={trigger} type="button" className="btn sm" aria-haspopup="menu" aria-expanded={open} onClick={() => {
        trigger.current?.focus();
        setOpen(!open);
      }}>
        <Icon name="plus" />
        {label}
        <Icon name="down" />
      </button>
      {open && (
        <div ref={popup} className="pop right add-kinds" role="menu">
          {addChoices(platform).map(({ kind, label: name, text, icon }) => (
            <button key={kind} type="button" role="menuitem" tabIndex={-1} onClick={() => {
              trigger.current?.focus();
              setOpen(false);
              onChoose(kind);
            }}>
              <Icon name={icon} />
              <span><b>{name}</b><small>{text}</small></span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

interface AdderProps {
  kind: AddKind;
  draft?: AddDraft;
  onDraft?: (update: (draft: AddDraft) => AddDraft) => void;
  taken: AppWithArgs[];
  onAdd: (action: Action) => void;
  onAddMany?: (actions: Action[]) => void;
  onClose: () => void;
  bare?: boolean;
}

export function Adder({ kind, draft, onDraft, taken, onAdd, onAddMany, onClose, bare = false }: AdderProps) {
  const { platform } = useHost();
  const ids = useId();
  const [ownDraft, setOwnDraft] = useState(newAddDraft);
  const { path, url, name, command } = draft ?? ownDraft;
  const change = (next: Partial<AddDraft>) => (onDraft ?? setOwnDraft)((current) => ({ ...current, ...next }));
  const [problem, setProblem] = useState<string | null>(null);
  const toAction = (label: string, target: Target): Action => ({ id: crypto.randomUUID(), label, targets: { ...unavailableTargets(), [platform]: target } });
  const add = (label: string, target: Target) => onAdd(toAction(label, target));
  const className = `adder${bare ? " bare" : ""}`;
  const head = (title: string) => !bare && (
    <div className="adder-head">
      <b>{title}</b>
      <button type="button" className="icon-btn" aria-label="Close" onClick={onClose}><Icon name="x" /></button>
    </div>
  );

  if (kind === "app") {
    return <AppPicker bare={bare} platform={platform} title={onAddMany ? "Choose apps" : "Choose an app"} taken={taken} onClose={onClose}
      onPick={(label, app, args) => add(label, targetFor({ app, args }))}
      onPickMany={onAddMany ? (apps) => onAddMany(apps.map((app) => toAction(app.name, targetFor(app)))) : undefined} />;
  }
  if (kind === "folder") {
    const submit = (event: FormEvent) => {
      event.preventDefault();
      if (!path.trim()) return setProblem("Choose a folder.");
      add(name.trim() || path.trim().split(/[\\/]/).filter(Boolean).pop() || path.trim(), { type: "folder", path: path.trim() });
    };
    return (
      <form className={className} onSubmit={submit}>
        {head("Add a folder")}
        <div className="row">
          <button type="button" className="btn" autoFocus data-autofocus onClick={() => runtime({ kind: "pickFolder" }).then((picked) => {
            if (!picked) return;
            change({ path: picked });
            setProblem(null);
          }).catch((e: unknown) => setProblem(String(e)))}>
            <Icon name="folder" />
            Choose folder…
          </button>
          <span className="faint">It opens in {fileManager(platform)}.</span>
        </div>
        <div className="adder-grid">
          <div className="field">
            <label htmlFor={`${ids}-path`}>Folder</label>
            <input id={`${ids}-path`} type="text" className="mono" value={path} aria-invalid={!!problem} aria-describedby={problem ? `${ids}-problem` : undefined} placeholder={platform === "windows" ? "C:\\Users\\you\\Projects" : "~/Projects"} autoComplete="off" spellCheck={false} onChange={(e) => {
              change({ path: unquoted(e.target.value, platform) });
              setProblem(null);
            }} />
          </div>
          <div className="field">
            <label htmlFor={`${ids}-name`}>Name</label>
            <input id={`${ids}-name`} type="text" value={name} placeholder="Projects" autoComplete="off" onChange={(e) => change({ name: e.target.value })} />
          </div>
        </div>
        <div className="row">
          <button type="submit" className="btn ink">Add folder</button>
          {problem && <p className="msg bad" role="alert" id={`${ids}-problem`}>{problem}</p>}
        </div>
      </form>
    );
  }
  if (kind === "url") {
    const issue = url ? addressProblem(url) : null;
    const submit = (event: FormEvent) => {
      event.preventDefault();
      const bad = addressProblem(url);
      if (bad) return setProblem(bad);
      let fallback = url.trim();
      try {
        fallback = new URL(url.trim()).hostname || fallback;
      } catch {}
      add(name.trim() || fallback, { type: "url", url: url.trim() });
    };
    return (
      <form className={className} onSubmit={submit}>
        {head("Add a website")}
        <div className="adder-grid">
          <div className="field">
            <label htmlFor={`${ids}-url`}>Address</label>
            <input id={`${ids}-url`} type="url" className="mono" value={url} aria-invalid={!!(issue ?? problem)} aria-describedby={issue ?? problem ? `${ids}-problem` : undefined} placeholder="https://linear.app/acme" autoComplete="off" spellCheck={false} autoFocus data-autofocus onChange={(e) => {
              change({ url: e.target.value });
              setProblem(null);
            }} />
          </div>
          <div className="field">
            <label htmlFor={`${ids}-name`}>Name</label>
            <input id={`${ids}-name`} type="text" value={name} placeholder="Linear" autoComplete="off" onChange={(e) => change({ name: e.target.value })} />
          </div>
        </div>
        {(issue ?? problem) && <p className="msg bad" role="alert" id={`${ids}-problem`}>{issue ?? problem}</p>}
        <p className="faint small">Nimble hands the address to your browser, or to the app that owns it, such as raycast:// links.</p>
        <div className="row">
          <button type="submit" className="btn ink">Add website</button>
        </div>
      </form>
    );
  }
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!command.mode || (command.mode === "shell" && !command.script.trim())) return setProblem("Enter a command to run.");
    add(name.trim() || (command.mode === "shell" ? command.script.trim().split("\n")[0].slice(0, 40) : command.program), { type: "command", command });
  };
  return (
    <form className={className} onSubmit={submit}>
      {head("Add a command")}
      <div className="field">
        <label htmlFor={`${ids}-cmd`}>Command</label>
        <textarea id={`${ids}-cmd`} value={command.mode === "shell" ? command.script : ""} aria-invalid={!!problem} aria-describedby={problem ? `${ids}-problem` : undefined} placeholder="docker compose up" spellCheck={false} autoFocus data-autofocus onChange={(e) => {
          change({ command: { ...newShellCommand(e.target.value), cwd: command.cwd } });
          setProblem(null);
        }} />
      </div>
      <div className="adder-grid">
        <div className="field">
          <label htmlFor={`${ids}-cwd`}>Run in folder (optional)</label>
          <FolderInput id={`${ids}-cwd`} label="the folder to run in" value={command.cwd ?? ""} placeholder="~/Projects/app" onChange={(cwd) => change({ command: { ...command, cwd: cwd || null } })} />
        </div>
        <div className="field">
          <label htmlFor={`${ids}-name`}>Name</label>
          <input id={`${ids}-name`} type="text" value={name} placeholder="Start services" autoComplete="off" onChange={(e) => change({ name: e.target.value })} />
        </div>
      </div>
      <div className="row">
        <button type="submit" className="btn ink">Add command</button>
        {problem && <p className="msg bad" role="alert" id={`${ids}-problem`}>{problem}</p>}
      </div>
    </form>
  );
}
