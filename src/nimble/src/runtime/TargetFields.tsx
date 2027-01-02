import { useEffect, useId, useRef, useState, type KeyboardEvent, type TextareaHTMLAttributes } from "react";
import Disclosure from "../app/Disclosure";
import { Icon } from "../app/icons";
import { fileManager, hereName, useHost } from "../app/platform";
import type { InstalledApp } from "../workspace/api";
import { APP_ID_HELP, alreadyAdded, appMatches, initials, manualAppId, onePerProgram, sameInstalledApp, targetFor, tileTone, useInstalledApps, type AppWithArgs } from "../workspace/apps";
import { appIdText } from "../workspace/profile";
import Dropdown from "../app/Dropdown";
import { useAppIcon } from "../workspace/appIcons";
import { runtime } from "./api";
import {
  APP_ID_KINDS,
  MAX_URLS,
  PLATFORM_NAMES,
  blankTarget,
  linksOf,
  linksTarget,
  targetProblem,
  unquoted,
  validUrl,
  type AppId,
  type CommandSpec,
  type Platform,
  type Target,
} from "./types";
import "./runtime.css";

export function AppTile({ name, app, size = 28 }: { name: string; app?: AppId; size?: number }) {
  const tile = useRef<HTMLSpanElement>(null);
  const icon = useAppIcon(app, tile);
  if (icon) return <img className="tile app-icon" src={icon} width={size} height={size} alt="" draggable={false} />;
  return (
    <span ref={tile} className={`tile t${tileTone(name)}`} style={{ width: size, height: size, fontSize: Math.round(size * 0.44) }} aria-hidden="true">
      {initials(name)}
    </span>
  );
}

const idText = ({ app, args = [] }: InstalledApp) => [appIdText(app), ...args].join(" ");

interface PickerProps {
  platform: Platform;
  title: string;
  taken?: AppWithArgs[];
  programs?: boolean;
  onPick: (name: string, app: AppId, args?: string[]) => void;
  onPickMany?: (apps: InstalledApp[]) => void;
  onClose: () => void;
  note?: (app: InstalledApp) => string | undefined;
  manualEntry?: boolean;
  bare?: boolean;
  searchLabel?: string;
}

export function AppPicker({ platform, title, taken = [], programs = false, onPick, onPickMany, onClose, note, manualEntry = true, bare = false, searchLabel = "Search apps" }: PickerProps) {
  const apps = useInstalledApps();
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(-1);
  const [manual, setManual] = useState(false);
  const [picked, setPicked] = useState<InstalledApp[]>([]);
  const [id, setId] = useState("");
  const [name, setName] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const ids = useId();
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    root.current?.scrollIntoView?.({ block: "nearest" });
  }, [apps]);
  const shown = (programs ? onePerProgram(apps ?? []) : apps ?? []).filter((app) => appMatches(app, query));
  const isTaken = (app: InstalledApp) => alreadyAdded(app, taken, apps ?? []);
  const highlighted = cursor >= 0 && cursor < shown.length ? cursor : -1;
  const isPicked = (app: InstalledApp) => picked.some((other) => sameInstalledApp(other, app));
  const choose = (app: InstalledApp) => {
    if (!onPickMany) {
      onPick(app.name, app.app, ...(app.args ? [app.args] : []));
      return;
    }
    if (isTaken(app)) return;
    setPicked((before) => before.some((other) => sameInstalledApp(other, app))
      ? before.filter((other) => !sameInstalledApp(other, app)) : [...before, app]);
  };
  const onSearchKey = (event: KeyboardEvent<HTMLInputElement>) => {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (step && shown.length) {
      event.preventDefault();
      const next = highlighted < 0 ? (step > 0 ? 0 : shown.length - 1) : Math.max(0, Math.min(shown.length - 1, highlighted + step));
      setCursor(next);
      document.getElementById(`${ids}-app-${next}`)?.scrollIntoView?.({ block: "nearest" });
    } else if (event.key === "Enter" && highlighted >= 0) {
      event.preventDefault();
      const app = shown[highlighted];
      if (!isTaken(app)) choose(app);
    }
  };
  const addManual = () => {
    const app = manualAppId(id, platform);
    const issue = targetProblem({ type: "app", app }, platform);
    if (issue || !name.trim()) {
      setProblem(issue ?? "Give the app a name.");
      return;
    }
    if (onPickMany && isTaken({ name, app })) {
      setProblem("This app is already in the Bench.");
      return;
    }
    choose({ name: name.trim(), app });
    if (onPickMany) {
      setProblem(null);
      setId("");
      setName("");
    }
  };
  const onManualKey = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key !== "Enter") return;
    event.preventDefault();
    addManual();
  };
  return (
    <div className={`adder${bare ? " bare" : ""}`} ref={root} onKeyDown={bare ? undefined : (event) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    }}>
      {!bare && <div className="adder-head">
        <b>{title}</b>
        <button type="button" className="icon-btn" aria-label="Close" onClick={onClose}><Icon name="x" /></button>
      </div>}
      <div className="search">
        <Icon name="search" />
        <input type="search" role="combobox" aria-expanded="true" aria-autocomplete="list" aria-label={searchLabel} placeholder={`Search apps on ${hereName(platform)}`} value={query} autoFocus data-autofocus
          aria-controls={`${ids}-apps`} aria-activedescendant={highlighted >= 0 ? `${ids}-app-${highlighted}` : undefined}
          onKeyDown={onSearchKey} onChange={(e) => {
            setQuery(e.target.value);
            setCursor(-1);
          }} />
      </div>
      <ul className="app-grid" id={`${ids}-apps`} role="listbox" aria-label="Installed apps" aria-multiselectable={onPickMany ? true : undefined}>
        {apps === null && <li role="presentation" className="faint">Looking for apps…</li>}
        {apps !== null && !shown.length && (
          <li role="presentation" className="faint">{apps.length ? `No installed app matches “${query}”. Check the spelling, or enter its ID by hand.` : "Nimble couldn't list the apps here. Enter an app ID by hand."}</li>
        )}
        {shown.map((app, index) => {
          const added = isTaken(app);
          const word = added ? "Added" : note?.(app);
          return (
            <li key={`${app.name}-${idText(app)}`} role="presentation">
              <button type="button" role="option" id={`${ids}-app-${index}`} className={`app-pick${index === highlighted ? " hl" : ""}`} disabled={added} title={`${app.name} · ${idText(app)}`}
                aria-selected={onPickMany ? isPicked(app) : index === highlighted} onClick={() => choose(app)}>
                <AppTile name={app.name} app={app.app} size={24} />
                <span>{app.name}</span>
                {word && <small>{word}</small>}
              </button>
            </li>
          );
        })}
      </ul>
      {manualEntry && <div>
        <button type="button" className="link-btn" aria-expanded={manual} onClick={() => setManual(!manual)}>Enter an app ID by hand</button>
      </div>}
      {manualEntry && manual && (
        <div className="adder-grid">
          <div className="field">
            <label htmlFor={`${ids}-id`}>{APP_ID_HELP[platform]}</label>
            <input id={`${ids}-id`} type="text" className="mono" value={id} autoComplete="off" spellCheck={false} onKeyDown={onManualKey} onChange={(e) => {
              setId(e.target.value);
              setProblem(null);
            }} />
          </div>
          <div className="field">
            <label htmlFor={`${ids}-name`}>Name</label>
            <input id={`${ids}-name`} type="text" value={name} autoComplete="off" onKeyDown={onManualKey} onChange={(e) => {
              setName(e.target.value);
              setProblem(null);
            }} />
          </div>
          <div className="row">
            <button type="button" className="btn ink" onClick={addManual}>{onPickMany ? "Select app" : "Add app"}</button>
            {problem && <p className="msg bad" role="alert">{problem}</p>}
          </div>
        </div>
      )}
      {onPickMany && (
        <div className="app-picker-batch">
          {picked.length > 0 && <ul aria-label="Selected apps" className="row">
            {picked.map((app) => <li key={idText(app)}>
              <button type="button" className="btn sm ghost" aria-label={`Remove ${app.name} from selection`} onClick={() => choose(app)}>{app.name}<Icon name="x" /></button>
            </li>)}
          </ul>}
          <div><button type="button" className="btn ink" disabled={!picked.length} onClick={() => onPickMany(picked)}>
            {picked.length ? `Add ${picked.length} ${picked.length === 1 ? "app" : "apps"}` : "Add selected apps"}
          </button></div>
        </div>
      )}
    </div>
  );
}

const TYPE_NAMES: Record<Target["type"], string> = {
  unavailable: "Not set up",
  app: "App",
  folder: "Folder",
  url: "Website",
  urls: "Websites",
  command: "Command",
};

const TYPE_CHOICES = (Object.keys(TYPE_NAMES) as Target["type"][]).filter((type) => type !== "urls");

const APP_KIND_NAMES: Record<AppId["kind"], string> = {
  bundleId: "Bundle ID",
  exe: "Path to the .exe",
  aumid: "App ID",
  desktopId: "Desktop entry ID",
};

interface FieldsProps {
  target: Target;
  platform: Platform;
  onChange: (target: Target, pickedName?: string) => void;
  typeChoice?: boolean;
  platformLabel?: string;
  browseHere?: boolean;
  chooseFolder?: boolean;
  typeLabel?: boolean;
}

function useFolderPick(onPick: (path: string) => void) {
  const latest = useRef<typeof onPick | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  useEffect(() => {
    latest.current = onPick;
    return () => {
      latest.current = null;
    };
  });
  const forget = () => setProblem(null);
  const pick = () => {
    runtime({ kind: "pickFolder" }).then((path) => {
      forget();
      if (path) latest.current?.(path);
    }).catch((reason: unknown) => setProblem(String(reason)));
  };
  return { pick, problem, forget };
}

export function TargetFields({ target, platform, onChange, typeChoice = true, platformLabel = `${PLATFORM_NAMES[platform]} (this computer)`, browseHere = true, chooseFolder = false, typeLabel = true }: FieldsProps) {
  const ids = useId();
  const [picking, setPicking] = useState(false);
  const chooser = useRef<HTMLButtonElement>(null);
  const picked = useRef(false);
  useEffect(() => {
    if (!picking && picked.current) chooser.current?.focus();
    picked.current = picking;
  }, [picking]);
  const { pick, problem: pickProblem, forget: forgetPickProblem } = useFolderPick((path) => onChange({ type: "folder", path }));
  const problem = targetProblem(target, platform);
  const problemId = problem ? `${ids}-problem` : undefined;
  const label = platformLabel;
  const suffix = typeChoice || !typeLabel ? "" : ` on ${label}`;
  const setAppKind = (value: string) => {
    if (target.type !== "app") return;
    const kind = value as AppId["kind"];
    const text = appIdText(target.app);
    onChange({ type: "app", app: kind === "exe" ? { kind, path: text } : { kind, id: text } as AppId });
  };
  return (
    <div className="target-fields">
      {typeChoice && (
        <div className="field">
          <label htmlFor={`${ids}-type`}>{label}</label>
          <Dropdown id={`${ids}-type`} value={target.type === "urls" ? "url" : target.type} options={TYPE_CHOICES.map((type) => ({ value: type, label: TYPE_NAMES[type] }))}
            onChange={(type) => onChange(blankTarget(type as Target["type"], platform))} />
        </div>
      )}
      {target.type === "app" && (
        <>
          {APP_ID_KINDS[platform].length > 1 && (
            <div className="field">
              <label htmlFor={`${ids}-kind`}>Identify by</label>
              <Dropdown id={`${ids}-kind`} value={target.app.kind} options={APP_ID_KINDS[platform].map((kind) => ({ value: kind, label: APP_KIND_NAMES[kind] }))} onChange={setAppKind} />
            </div>
          )}
          <div className="field">
            <label htmlFor={`${ids}-app`}>{APP_KIND_NAMES[target.app.kind]}{suffix}</label>
            <input
              id={`${ids}-app`}
              type="text"
              className="mono"
              value={appIdText(target.app)}
              placeholder={APP_ID_HELP[platform]}
              aria-invalid={!!problem}
              aria-describedby={problemId}
              autoComplete="off"
              spellCheck={false}
              onChange={(e) => onChange({ type: "app", app: target.app.kind === "exe" ? { kind: "exe", path: unquoted(e.target.value, platform) } : { ...target.app, id: e.target.value } as AppId })}
            />
          </div>
          {browseHere && !picking && <div><button ref={chooser} type="button" className="btn sm" onClick={() => setPicking(true)}><Icon name="app" />Choose from your apps…</button></div>}
          {browseHere && picking && (
            <div className="wide">
              <AppPicker platform={platform} title="Choose an app" onClose={() => setPicking(false)} onPick={(name, app, args) => {
                onChange(targetFor({ app, args }), name);
                setPicking(false);
              }} />
            </div>
          )}
        </>
      )}
      {target.type === "folder" && (
        <div className="field">
          <label htmlFor={`${ids}-folder`}>Folder{suffix}</label>
          <div className="row nowrap">
            <input id={`${ids}-folder`} type="text" className="mono" value={target.path} aria-invalid={!!problem} aria-describedby={[problemId, pickProblem && `${ids}-pick-problem`].filter(Boolean).join(" ") || undefined} placeholder={platform === "windows" ? "C:\\Users\\you\\Projects" : "~/Projects"} autoComplete="off" spellCheck={false} onChange={(e) => {
              forgetPickProblem();
              onChange({ type: "folder", path: unquoted(e.target.value, platform) });
            }} />
            {browseHere && <button type="button" className="btn sm" onClick={pick}>
              Choose folder…
            </button>}
          </div>
        </div>
      )}
      {(target.type === "url" || target.type === "urls") && (
        <LinksField links={linksOf(target)} invalid={!!problem} describedBy={problemId} suffix={suffix} onChange={(urls) => onChange(linksTarget(urls))} />
      )}
      {target.type === "command" && <CommandFields command={target.command} chooseFolder={chooseFolder} onChange={(command) => onChange({ type: "command", command })} />}
      {problem && <p className="msg bad wide" id={problemId}>{problem}</p>}
      {target.type === "folder" && pickProblem && <p className="msg bad wide" role="alert" id={`${ids}-pick-problem`}>{pickProblem}</p>}
      {target.type === "folder" && <p className="faint small wide">It opens in {fileManager(platform)}.</p>}
      {target.type === "urls" && <p className="faint small wide">They open one after another, in this order, as tabs in your browser.</p>}
    </div>
  );
}

function LinksField({ links, invalid, describedBy, suffix, onChange }: { links: string[]; invalid: boolean; describedBy?: string; suffix: string; onChange: (links: string[]) => void }) {
  const ids = useId();
  const many = links.length > 1;
  const root = useRef<HTMLDivElement>(null);
  const added = useRef(false);
  useEffect(() => {
    if (!added.current) return;
    added.current = false;
    const inputs = root.current?.querySelectorAll<HTMLInputElement>("input");
    inputs?.[inputs.length - 1]?.focus();
  }, [links.length]);
  const set = (index: number, value: string) => onChange(links.map((link, i) => (i === index ? value : link)));
  const focusRow = (row: number, ...choices: string[]) => requestAnimationFrame(() => {
    const rows = root.current?.querySelectorAll(".links > li") ?? [];
    const target = rows.length > 1 ? choices.map((name) => rows[row]?.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]:not(:disabled)`)).find(Boolean)
      : rows[0]?.querySelector("input");
    target?.focus({ preventScroll: true });
  });
  const move = (index: number, by: number) => {
    const next = [...links];
    [next[index], next[index + by]] = [next[index + by], next[index]];
    onChange(next);
    const row = index + by;
    const [same, other] = by < 0 ? ["up", "down"] : ["down", "up"];
    focusRow(row, `Move address ${row + 1} ${same}`, `Move address ${row + 1} ${other}`);
  };
  const remove = (index: number) => {
    onChange(links.filter((_, i) => i !== index));
    const row = Math.min(index, links.length - 2);
    focusRow(row, `Remove address ${row + 1}`);
  };
  return (
    <div className="field wide links-field" ref={root}>
      <label id={`${ids}-label`} htmlFor={`${ids}-0`}>{many ? "Addresses, opened in this order" : "Address"}{suffix}</label>
      <ol className="links">
        {links.map((link, index) => (
          <li key={index} className="row nowrap">
            {many && <span className="links-n mono" aria-hidden="true">{index + 1}</span>}
            <input
              id={`${ids}-${index}`}
              type="url"
              className="mono"
              value={link}
              aria-label={many ? `Address ${index + 1}` : undefined}
              aria-invalid={invalid && !validUrl(link)}
              aria-describedby={invalid && !validUrl(link) ? describedBy : undefined}
              placeholder="https://example.com or raycast://…"
              autoComplete="off"
              spellCheck={false}
              onChange={(e) => set(index, e.target.value)}
              onPaste={(e) => {
                const lines = e.clipboardData.getData("text").split(/\r?\n/).map((line) => line.trim()).filter(Boolean);
                if (lines.length < 2) return;
                e.preventDefault();
                onChange([...links.slice(0, index), ...lines, ...links.slice(index + 1)].filter(Boolean).slice(0, MAX_URLS));
              }}
            />
            {many && (
              <>
                <button type="button" className="icon-btn" aria-label={`Move address ${index + 1} up`} title="Move up" disabled={index === 0} onClick={() => move(index, -1)}><Icon name="chev" className="up" /></button>
                <button type="button" className="icon-btn" aria-label={`Move address ${index + 1} down`} title="Move down" disabled={index === links.length - 1} onClick={() => move(index, 1)}><Icon name="chev" className="down" /></button>
                <button type="button" className="icon-btn" aria-label={`Remove address ${index + 1}`} title="Remove" onClick={() => remove(index)}><Icon name="x" /></button>
              </>
            )}
          </li>
        ))}
      </ol>
      <div>
        <button type="button" className="link-btn" disabled={links.length >= MAX_URLS} onClick={() => {
          added.current = true;
          onChange([...links, ""]);
        }}><Icon name="plus" />Add another website</button>
      </div>
    </div>
  );
}

export function FolderInput({ id, value, placeholder, label, onChange, onClear }: {
  id: string;
  value: string;
  placeholder?: string;
  label: string;
  onChange: (path: string) => void;
  onClear?: () => void;
}) {
  const { platform } = useHost();
  const { pick, problem, forget } = useFolderPick(onChange);
  return (
    <>
      <div className="row nowrap folder-input">
        <input id={id} type="text" className="mono" value={value} placeholder={placeholder} autoComplete="off" spellCheck={false}
          aria-describedby={problem ? `${id}-pick-problem` : undefined} onChange={(event) => {
          forget();
          onChange(unquoted(event.target.value, platform));
        }} />
        {onClear && value && <button type="button" className="icon-btn" aria-label={`Clear ${label}`} onClick={onClear}><Icon name="x" /></button>}
        <button type="button" className="btn sm" aria-label={`Choose ${label}`} onClick={pick}>Choose…</button>
      </div>
      {problem && <p className="msg bad" role="alert" id={`${id}-pick-problem`}>{problem}</p>}
    </>
  );
}

interface NumberInputProps {
  id: string;
  min: number;
  max: number;
  value: number;
  disabled?: boolean;
  onChange: (value: number) => void;
}

function NumberInput({ value, onChange, ...input }: NumberInputProps & { step?: "any" }) {
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <input {...input} type="number" value={draft ?? value} onBlur={() => setDraft(null)} onChange={(event) => {
      const text = event.target.value;
      setDraft(text);
      const number = Number(text);
      if (text.trim() && Number.isFinite(number)) onChange(number);
    }} />
  );
}

export function WholeNumberInput({ onChange, ...input }: NumberInputProps) {
  return <NumberInput {...input} onChange={(number) => onChange(Math.max(input.min, Math.round(number)))} />;
}

function toThousandths(value: number): number {
  return Math.round(value * 1000) / 1000;
}

function argumentsOf(text: string): string[] {
  const lines = text.split("\n");
  while (lines.length && !lines[lines.length - 1].trim()) lines.pop();
  return lines;
}

export function ArgumentsInput({ value, onChange, ...input }: Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, "value" | "onChange"> & { value: string[]; onChange: (args: string[]) => void }) {
  const saved = value.join("\n");
  const [draft, setDraft] = useState(saved);
  const shown = JSON.stringify(argumentsOf(draft)) === JSON.stringify(value) ? draft : saved;
  return <textarea spellCheck={false} {...input} value={shown} onChange={(event) => {
    setDraft(event.target.value);
    onChange(argumentsOf(event.target.value));
  }} />;
}

function envOf(text: string): CommandSpec["env"] {
  return text.split("\n").filter(Boolean).map((line) => {
    const at = line.indexOf("=");
    return at < 0 ? { name: line, value: "" } : { name: line.slice(0, at), value: line.slice(at + 1) };
  });
}

export function CommandFields({ command, onChange, chooseFolder = false }: { command: CommandSpec; onChange: (command: CommandSpec) => void; chooseFolder?: boolean }) {
  const ids = useId();
  const envText = command.env.map((v) => `${v.name}=${v.value}`).join("\n");
  const [envDraft, setEnvDraft] = useState(envText);
  const envShown = JSON.stringify(envOf(envDraft)) === JSON.stringify(command.env) ? envDraft : envText;
  return (
    <>
      {command.mode === "shell" ? (
        <div className="field wide">
          <label htmlFor={`${ids}-script`}>Command</label>
          <textarea id={`${ids}-script`} value={command.script} placeholder="docker compose up" spellCheck={false} onChange={(e) => onChange({ ...command, script: e.target.value })} />
        </div>
      ) : (
        <>
          <div className="field">
            <label htmlFor={`${ids}-program`}>Program</label>
            <input id={`${ids}-program`} type="text" className="mono" value={command.program} autoComplete="off" spellCheck={false} onChange={(e) => onChange({ ...command, program: e.target.value })} />
          </div>
          <div className="field">
            <label htmlFor={`${ids}-args`}>Arguments, one per line</label>
            <ArgumentsInput id={`${ids}-args`} value={command.args} onChange={(args) => onChange({ ...command, args })} />
          </div>
        </>
      )}
      <div className="field">
        <label htmlFor={`${ids}-cwd`}>Run in folder (optional)</label>
        {chooseFolder ? <FolderInput id={`${ids}-cwd`} label="the folder to run in" value={command.cwd ?? ""} onChange={(cwd) => onChange({ ...command, cwd: cwd || null })} />
        : <input id={`${ids}-cwd`} type="text" className="mono" value={command.cwd ?? ""} autoComplete="off" spellCheck={false} onChange={(e) => onChange({ ...command, cwd: e.target.value || null })} />}
      </div>
      <Disclosure className="wide advanced" title="Advanced">
        <div className="adder-grid">
          <div className="field">
            <label htmlFor={`${ids}-timeout`}>Stop it after (seconds)</label>
            <NumberInput id={`${ids}-timeout`} min={0.001} max={3600} step="any" value={toThousandths(command.timeoutMs / 1000)} onChange={(seconds) => onChange({ ...command, timeoutMs: seconds > 0 ? Math.max(1, Math.round(seconds * 1000)) : 1000 })} />
          </div>
          <div className="field">
            <label htmlFor={`${ids}-output`}>Output kept (KB)</label>
            <NumberInput id={`${ids}-output`} min={0} max={1024} step="any" value={toThousandths(command.maxOutputBytes / 1024)} onChange={(kilobytes) => onChange({ ...command, maxOutputBytes: Math.max(0, Math.round(kilobytes * 1024)) })} />
          </div>
          <div className="field wide">
            <label htmlFor={`${ids}-env`}>Environment, one NAME=value per line</label>
            <textarea id={`${ids}-env`} value={envShown} spellCheck={false} onChange={(e) => {
              setEnvDraft(e.target.value);
              onChange({ ...command, env: envOf(e.target.value) });
            }} />
          </div>
          {command.mode === "argv" && <p className="faint small wide">This command runs a program with its arguments, without a shell.</p>}
        </div>
      </Disclosure>
    </>
  );
}

