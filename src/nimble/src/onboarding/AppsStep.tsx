import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { Icon } from "../app/icons";
import { moveRadio } from "../app/radioGroup";
import { useHost, waylandKeys } from "../app/platform";
import { leader as request } from "../leader/api";
import { recordedKey, triggerPhrase, triggerProblem } from "../leader/triggers";
import { DEFAULT_HOLD_MS, type LeaderStatus, type Trigger } from "../leader/types";
import type { InstalledApp } from "../workspace/api";
import { initials, tileTone } from "../workspace/apps";
import { letterFor, sameApp, suggestLetters } from "./setup";

const SHOWN = 8;
const FOUND = 24;

function sameTrigger(a: Trigger | null, b: Trigger): boolean {
  return !!a && a.key === b.key && a.mode === b.mode;
}

export default function AppsStep({ trigger, apps, installed, running, choices, status, onTrigger, onApps }: {
  trigger: Trigger | null;
  apps: Record<string, InstalledApp>;
  installed: InstalledApp[] | null;
  running: InstalledApp[];
  choices: Trigger[];
  status: LeaderStatus | null;
  onTrigger: (trigger: Trigger) => void;
  onApps: (apps: Record<string, InstalledApp>) => void;
}) {
  const host = useHost();
  const { platform } = host;
  const [listening, setListening] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const record = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!listening) return;
    return () => void request({ kind: "recordTrigger", enabled: false }).catch(() => {});
  }, [listening]);
  const listen = () => {
    setProblem(null);
    record.current?.focus();
    request({ kind: "recordTrigger", enabled: true }).then(() => setListening(true)).catch((error: unknown) => setProblem(String(error)));
  };
  const onRecord = (event: KeyboardEvent) => {
    if (!listening || event.repeat) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.code === "Escape") return setListening(false);
    if (/^(Shift|Control|Alt|Meta)/.test(event.code)) return;
    const key = recordedKey(event, "shortcut");
    const held = event.ctrlKey || event.altKey || event.metaKey;
    const next: Trigger = { key: key ?? "", mode: "shortcut", holdMs: DEFAULT_HOLD_MS };
    const wrong = !key || !held ? "Hold Ctrl, Alt or another modifier, then press a key." : triggerProblem(next, platform, waylandKeys(host), status?.hyper);
    if (wrong) return setProblem(wrong);
    setListening(false);
    setProblem(null);
    onTrigger(next);
  };
  const options = trigger && !choices.some((choice) => sameTrigger(trigger, choice)) ? [...choices, trigger] : choices;
  const wanted = query.trim().toLowerCase();
  const chosen = Object.values(apps);
  const first = [...running, ...(installed ?? []).filter((app) => !running.some((other) => sameApp(app, other)))].slice(0, SHOWN);
  const listed = wanted ? (installed ?? []).filter(({ name }) => name.toLowerCase().includes(wanted)).slice(0, FOUND)
    : [...first, ...chosen.filter((app) => !first.some((other) => sameApp(app, other)))];
  const letters = suggestLetters(apps, listed);
  const count = chosen.length;
  const last = Object.keys(apps)[count - 1];
  const toggle = (app: InstalledApp, letter: string | null) => {
    const own = letterFor(apps, app);
    if (own) onApps(Object.fromEntries(Object.entries(apps).filter(([key]) => key !== own)));
    else if (letter) onApps({ ...apps, [letter]: app });
  };
  return (
    <>
      <div className="ob-leaders">
        <div role="radiogroup" aria-label="Main leader" onKeyDown={moveRadio}>
          {options.map((choice) => {
            const on = sameTrigger(trigger, choice);
            return <button key={`${choice.mode} ${choice.key}`} type="button" role="radio" aria-checked={on} tabIndex={on ? 0 : -1} className="kc" onClick={() => onTrigger(choice)}>{triggerPhrase(choice, platform)}</button>;
          })}
        </div>
        <button ref={record} type="button" className={`btn ghost${listening ? " listening" : ""}`} onClick={() => (listening ? setListening(false) : listen())} onKeyDown={onRecord} onBlur={() => setListening(false)}>
          {listening ? "Press keys… Esc stops" : "Shortcut…"}
        </button>
      </div>
      {problem && <p className="msg bad" role="alert">{problem}</p>}
      <div className="ob-pair"><b>Add app keys</b><small role="status">{count} selected · {26 - count} letters free</small></div>
      <label className="search-field"><Icon name="search" />
        <input type="search" aria-label="Search installed apps" placeholder="Search installed apps" value={query} onChange={(event) => setQuery(event.target.value)} />
      </label>
      <ul className="ob-apps" aria-label="Apps">
        {listed.map((app) => {
          const own = letterFor(apps, app);
          const letter = own ?? letterFor(letters, app);
          return (
            <li key={JSON.stringify(app.app)}><label>
              <input type="checkbox" checked={!!own} disabled={!letter} onChange={() => toggle(app, letter)} />
              <span className={`tile t${tileTone(app.name)}`} aria-hidden="true">{initials(app.name)}</span>
              <span className="ob-app-name">{app.name}</span>
              {letter ? <kbd className="kc xs">{letter.toUpperCase()}</kbd> : <span className="pill">Full</span>}
            </label></li>
          );
        })}
      </ul>
      {!listed.length && <p role="status">{installed === null ? "Finding your apps…" : "No installed apps match. Try another name."}</p>}
      <div className="ob-pair">
        <small>{running.length ? "We selected running apps for you." : "No apps are running. Here are some installed apps."}</small>
        <small role="status">{count >= 26 ? "Untick an app to free a letter." : last && trigger ? `${triggerPhrase(trigger, platform)} then ${last.toUpperCase()} opens ${apps[last].name}` : "You can add apps later in Leader Cuts."}</small>
      </div>
    </>
  );
}
