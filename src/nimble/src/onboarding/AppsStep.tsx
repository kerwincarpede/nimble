import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { Icon } from "../app/icons";
import { readyToRecord } from "../app/keyLayout";
import { moveRadio } from "../app/radioGroup";
import { useHost, waylandKeys } from "../app/platform";
import { leader as request } from "../leader/api";
import { keyLabel } from "../app/keys";
import LeaderCaps from "../leader/LeaderCaps";
import { keyCap } from "../leader/menuKeys";
import { useHeldKeys } from "../leader/useHeldKeys";
import { holdsCommandModifier, recordedKey, triggerPhrase, triggerProblem, unusableKey } from "../leader/triggers";
import { DEFAULT_HOLD_MS, type LeaderStatus, type MenuItem, type Trigger } from "../leader/types";
import { chordId, reservedBy } from "../live-workspaces/keyBindings";
import type { BoundKey } from "../live-workspaces/keyStyles";
import { plural } from "../workspace/profile";
import { AppTile } from "../runtime/TargetFields";
import type { Platform } from "../runtime/types";
import type { InstalledApp } from "../workspace/api";
import { appMatches } from "../workspace/apps";
import { letterFor, LETTERS, opens, sameApp, suggestLetters } from "./setup";

const SHOWN = 8;
const FOUND = 24;

function sameTrigger(a: Trigger | null, b: Trigger): boolean {
  return !!a && a.key === b.key && a.mode === b.mode;
}

function shortcutProblem(key: string | null, held: boolean, platform: Platform, bound: BoundKey[]): string | null {
  if (!key || !held) return "Hold Ctrl, Alt or another modifier, then press a key.";
  const reserved = reservedBy(key, platform);
  if (reserved) return reserved;
  if (platform === "macos" && /^(shift\+)?super\+[a-z]$/.test(chordId(key))) return `Apps use ${keyLabel(key, platform)}. Add another modifier.`;
  const used = bound.find((each) => each.group !== "Service mode" && chordId(each.chord) === chordId(key));
  return used ? `${keyLabel(key, platform)} is already a key for ${used.label}. Pick another.` : null;
}

export default function AppsStep({ trigger, apps, menu, bound, installed, running: open, picked, choices, status, onTrigger, onApps }: {
  trigger: Trigger | null;
  menu: MenuItem[];
  bound: BoundKey[];
  apps: Record<string, InstalledApp>;
  installed: InstalledApp[] | null;
  running: InstalledApp[] | null;
  picked: InstalledApp[];
  choices: Trigger[];
  status: LeaderStatus | null;
  onTrigger: (trigger: Trigger) => void;
  onApps: (apps: Record<string, InstalledApp>) => void;
}) {
  const host = useHost();
  const { platform } = host;
  const running = open ?? [];
  const [listening, setListening] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const record = useRef<HTMLButtonElement>(null);
  const stillHeld = useHeldKeys(platform);
  useEffect(() => {
    if (!listening) return;
    return () => void request({ kind: "recordTrigger", enabled: false }).catch(() => {});
  }, [listening]);
  const listen = () => {
    setProblem(null);
    record.current?.focus();
    Promise.all([request({ kind: "recordTrigger", enabled: true }), readyToRecord(platform)]).then(() => setListening(true)).catch((error: unknown) => setProblem(String(error)));
  };
  const onRecord = (event: KeyboardEvent) => {
    if (!listening || stillHeld(event)) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.code === "Escape") {
      setProblem(null);
      return setListening(false);
    }
    if (/^(Shift|Control|Alt|Meta)/.test(event.code)) return;
    const key = recordedKey(event, "shortcut", platform);
    const held = !!key && holdsCommandModifier(key);
    const next: Trigger = { key: key ?? "", mode: "shortcut", holdMs: DEFAULT_HOLD_MS };
    const wrong = unusableKey(event, platform) ?? shortcutProblem(key, held, platform, bound) ?? triggerProblem(next, platform, waylandKeys(host), status?.hyper);
    if (wrong) return setProblem(wrong);
    setListening(false);
    setProblem(null);
    onTrigger(next);
  };
  const options = trigger && !choices.some((choice) => sameTrigger(trigger, choice)) ? [...choices, trigger] : choices;
  const wanted = query.trim().toLowerCase();
  const chosen = Object.values(apps);
  const first = [...running, ...(installed ?? []).filter((app) => !running.some((other) => sameApp(app, other)))].slice(0, SHOWN);
  const listed = wanted ? (installed ?? []).filter((app) => appMatches(app, query)).slice(0, FOUND)
    : [...first, ...chosen.filter((app) => !first.some((other) => sameApp(app, other)))];
  const letters = suggestLetters(apps, listed, menu);
  const count = chosen.length;
  const free = LETTERS.filter((letter) => !apps[letter] && !menu.some((item) => item.key.toLowerCase() === letter)).length;
  const last = Object.keys(apps)[count - 1];
  const toggle = (app: InstalledApp, letter: string | null) => {
    const own = letterFor(apps, app);
    if (own) onApps(Object.fromEntries(Object.entries(apps).filter(([key]) => key !== own)));
    else if (letter) onApps({ ...apps, [letter]: app });
  };
  const addMatch = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || !query.trim()) return;
    event.preventDefault();
    if (event.nativeEvent.isComposing) return;
    const [match] = listed;
    if (match && !letterFor(apps, match) && !menu.some((item) => opens(item, match))) toggle(match, letterFor(letters, match));
  };
  const triggerListed = options.some((choice) => sameTrigger(trigger, choice));
  return (
    <>
      <div className="ob-leaders">
        <div role="radiogroup" aria-label="Main leader" onKeyDown={moveRadio}>
        {options.map((choice, index) => {
          const on = sameTrigger(trigger, choice);
          return (
            <button key={`${choice.mode} ${choice.key}`} type="button" role="radio" aria-checked={on} aria-label={triggerPhrase(choice, platform)} tabIndex={on || (!triggerListed && !index) ? 0 : -1} className="btn" onClick={() => {
              setProblem(null);
              onTrigger(choice);
            }}>
              <LeaderCaps trigger={choice} platform={platform} />
            </button>
          );
        })}
        </div>
        <button ref={record} type="button" className={`btn ghost${listening ? " listening" : ""}`} onClick={() => (listening ? setListening(false) : listen())} onKeyDown={onRecord} onBlur={() => setListening(false)}>
          {listening ? "Press keys… Esc stops" : "Shortcut…"}
        </button>
      </div>
      {problem && <p className="msg bad" role="alert">{problem}</p>}
      <div className="ob-pair"><b>Add app keys</b><small role="status">{count} selected · {plural(free, "letter")} free</small></div>
      <label className="search-field"><Icon name="search" />
        <input type="search" aria-label="Search installed apps" placeholder="Search installed apps" value={query} onChange={(event) => setQuery(event.target.value)} onKeyDown={addMatch} />
      </label>
      <ul className="ob-apps" aria-label="Apps">
        {listed.map((app) => {
          const own = letterFor(apps, app);
          const saved = menu.find((item) => opens(item, app));
          const letter = own ?? letterFor(letters, app);
          const key = saved ? keyCap(saved.key, platform) : letter?.toUpperCase();
          return (
            <li key={JSON.stringify([app.app, app.args])}><label title={saved ? "Already in your menu" : undefined}>
              <input type="checkbox" checked={!!own || !!saved} disabled={!!saved || !letter} onChange={() => toggle(app, letter)} />
              <AppTile name={app.name} app={app.app} />
              <span className="ob-app-name">{app.name}</span>
              {running.some((other) => sameApp(app, other)) && <i className="run-dot" role="img" aria-label="Running" />}
              {key ? <kbd className="kc xs">{key}</kbd> : <span className="pill">Full</span>}
            </label></li>
          );
        })}
      </ul>
      {!listed.length && <p role="status">{installed === null ? "Finding your apps…" : "No installed apps match. Try another name."}</p>}
      <div className="ob-pair">
        <small>{running.length ? <><i className="run-dot" aria-hidden="true" /> {picked.some((app) => letterFor(apps, app)) ? "We selected running apps for you." : "Running now"}</>
          : open ? "No apps are running. Here are some installed apps." : "Here are some installed apps."}</small>
        <small role="status">{free <= 0 ? "Untick an app to free a letter." : last && trigger
          ? <><LeaderCaps trigger={trigger} platform={platform} /> then <kbd className="kc xs">{last.toUpperCase()}</kbd> opens {apps[last].name}</> : "You can add apps later in Leader Cuts."}</small>
      </div>
    </>
  );
}
