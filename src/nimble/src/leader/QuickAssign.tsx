import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import Dialog from "../app/Dialog";
import { Icon } from "../app/icons";
import { useHost } from "../app/platform";
import { appItem, LETTERS } from "../onboarding/setup";
import { workspace, type InstalledApp } from "../workspace/api";
import { initials, tileTone, useInstalledApps } from "../workspace/apps";
import { labelOf } from "./keymap";
import { suggestKey, triggerPhrase } from "./triggers";
import type { Leader, MenuItem } from "./types";
import "../live-workspaces/keyStyles.css";

function opens(item: MenuItem, app: InstalledApp): boolean {
  return item.type === "action" && Object.values(item.action.targets)
    .some((target) => target.type === "app" && JSON.stringify(target.app) === JSON.stringify(app.app));
}

export default function QuickAssign({ leader, onItems, onClose }: { leader: Leader; onItems: (items: MenuItem[]) => void; onClose: () => void }) {
  const { platform } = useHost();
  const installed = useInstalledApps();
  const [running, setRunning] = useState<Set<string>>(new Set());
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);
  const [chosen, setChosen] = useState<InstalledApp | null>(null);
  const [pending, setPending] = useState<string | null>(null);
  const [said, setSaid] = useState<{ text: string; before: MenuItem[] | null } | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const { items } = leader;
  const phrase = triggerPhrase(leader.trigger, platform);
  const at = (letter: string) => items.find((item) => item.key.toLowerCase() === letter);
  const keyOf = (app: InstalledApp) => items.find((item) => opens(item, app))?.key ?? null;
  const free = LETTERS.filter((letter) => !at(letter));
  const spareFor = (name: string) => {
    const key = suggestKey(name, [...items.map((item) => item.key.toLowerCase()), ..."0123456789"]);
    return key && LETTERS.includes(key) ? key : null;
  };
  useEffect(() => {
    workspace({ kind: "openWindows" }).then(({ windows }) => setRunning(new Set(windows.map((window) => window.appName)))).catch(() => {});
  }, []);
  const wanted = query.trim().toLowerCase();
  const found = (installed ?? []).filter(({ name }) => name.toLowerCase().includes(wanted))
    .sort((a, b) => Number(running.has(b.name)) - Number(running.has(a.name)));
  const row = Math.min(cursor, Math.max(0, found.length - 1));
  useEffect(() => {
    document.getElementById(`quick-${row}`)?.scrollIntoView?.({ block: "nearest" });
  }, [row, chosen]);

  const search = () => {
    setChosen(null);
    setPending(null);
    input.current?.focus();
  };
  const choose = (app: InstalledApp | undefined) => {
    if (!app) return;
    setCursor(Math.max(0, found.indexOf(app)));
    setChosen(app);
    setPending(null);
    setSaid(null);
    input.current?.focus();
  };
  const commit = (next: MenuItem[], text: string) => {
    setSaid({ text, before: items });
    onItems(next);
    setQuery("");
    setCursor(0);
    search();
  };
  const replaceWith = (letter: string, app: InstalledApp, moved?: string) => {
    const other = at(letter);
    const old = items.find((item) => opens(item, app));
    const item = old ? { ...old, key: letter } : appItem(letter, app, platform);
    const rest = items.flatMap((each) => {
      if (each === old) return [];
      if (each !== other) return [each];
      return moved ? [{ ...each, key: moved }] : [];
    });
    const lost = other && other !== old ? ` ${labelOf(other)} ${moved ? `moved to ${moved.toUpperCase()}` : "no longer has a key"}.` : "";
    commit([...rest, item], `${phrase} then ${letter.toUpperCase()} opens ${app.name}.${lost}`);
  };
  const press = (letter: string) => {
    if (!chosen) return;
    const other = at(letter);
    if (other && !opens(other, chosen) && pending !== letter) return setPending(letter);
    replaceWith(letter, chosen);
  };
  const other = pending ? at(pending) : undefined;
  const spare = other && chosen ? (() => {
    const own = keyOf(chosen)?.toLowerCase();
    return own && LETTERS.includes(own) ? own : spareFor(labelOf(other));
  })() : null;
  const swap = () => {
    if (pending && chosen && spare) replaceWith(pending, chosen, spare);
  };
  const undo = () => {
    if (!said?.before) return;
    onItems(said.before);
    setSaid({ text: "Undone.", before: null });
    search();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    if (!chosen) {
      if (event.target !== input.current) return;
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        setCursor(Math.max(0, Math.min(found.length - 1, row + (event.key === "ArrowDown" ? 1 : -1))));
      } else if (event.key === "Enter") {
        event.preventDefault();
        choose(found[row]);
      }
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      if (pending) setPending(null);
      else search();
      return;
    }
    if ((event.target as HTMLElement).closest("button") && (event.key === "Enter" || event.key === " ")) return;
    const letter = event.key.toLowerCase();
    if (LETTERS.includes(letter)) {
      event.preventDefault();
      press(letter);
    } else if (event.key === " " && pending) {
      event.preventDefault();
      swap();
    } else if (event.key === "Enter") {
      event.preventDefault();
      const letter = pending ?? spareFor(chosen.name);
      if (letter) press(letter);
    }
  };
  const remove = (app: InstalledApp) => commit(items.filter((item) => !opens(item, app)), `${app.name} no longer has a key.`);

  let message: ReactNode = null;
  if (chosen && pending && other) message = (
    <div className="notice warn"><Icon name="warn" /><span>{pending.toUpperCase()} already opens {labelOf(other)}. Press {pending.toUpperCase()} again to replace it{spare ? `, or Space to move ${labelOf(other)} to ${spare.toUpperCase()}` : ""}.</span>
      <button type="button" className="btn sm" onClick={() => press(pending)}>Replace {labelOf(other)}</button>
      {spare && <button type="button" className="btn sm" onClick={swap}>Move {labelOf(other)} to {spare.toUpperCase()}</button>}</div>
  );
  else if (chosen) {
    const key = keyOf(chosen);
    message = <div className="quick-said"><span>Press a letter for <b>{chosen.name}</b>.{key && ` It’s on ${key.toUpperCase()} now.`}</span>
      {key ? <button type="button" className="btn sm" onClick={() => remove(chosen)}>Remove key</button> : <button type="button" className="btn sm ghost" onClick={search}>Cancel</button>}</div>;
  } else if (said) message = <div className="quick-said"><span>{said.text}</span>{said.before && <button type="button" className="btn sm" onClick={undo}>Undo</button>}</div>;
  else if (!free.length) message = <p className="notice warn"><Icon name="warn" /><span>Every letter is taken. Choose an app to replace one.</span></p>;

  return (
    <Dialog title="Quick assign" className="quick-assign" onClose={onClose} onKeyDown={onKeyDown}
      footer={<><small>{chosen ? `A–Z assigns${!keyOf(chosen) && spareFor(chosen.name) ? ` · Enter uses ${spareFor(chosen.name)?.toUpperCase()}` : ""} · Esc goes back to search` : "↑ ↓ select · Enter chooses the app · Esc closes"}</small>
        <button type="button" className="btn" onClick={onClose}>Done</button></>}>
      <div className="dlg-body">
        <div className="key-row"><kbd className="kc sm">{phrase}</kbd><small>{leader.name} · {free.length} letters free</small></div>
        <label className="search-field"><Icon name="search" />
          <input ref={input} type="search" role="combobox" data-autofocus aria-label="Search installed apps" placeholder="Search installed apps" aria-expanded="true" aria-controls="quick-apps"
            aria-activedescendant={found.length ? `quick-${row}` : undefined} readOnly={!!chosen} value={query} onClick={() => { if (chosen) search(); }} onChange={(event) => {
              setQuery(event.target.value);
              setCursor(0);
            }} />
        </label>
        <div role="status">{message}</div>
        <div id="quick-apps" role="listbox" aria-label="Installed apps" className="quick-apps">
          {found.map((app, index) => {
            const key = keyOf(app);
            return (
              <button key={JSON.stringify(app.app)} id={`quick-${index}`} type="button" role="option" tabIndex={-1} aria-selected={chosen ? app === chosen : index === row} onClick={() => choose(app)}>
                <span className={`tile t${tileTone(app.name)}`} aria-hidden="true">{initials(app.name)}</span>
                <span className="ob-app-name">{app.name}</span>
                {running.has(app.name) && <small>Running</small>}
                {key && <kbd className="kc xs">{key.toUpperCase()}</kbd>}
              </button>
            );
          })}
          {!found.length && <p>{installed === null ? "Finding your apps…" : "No apps found. Try a shorter name."}</p>}
        </div>
        <div className="quick-letters" role="group" aria-label="App letters">
          <small>{chosen ? "Choose a letter. Amber keys are taken." : "Already used"}</small>
          {LETTERS.filter((letter) => chosen || at(letter)).map((letter) => {
            const item = at(letter);
            return <button key={letter} type="button" className={`kc sm${item ? " taken" : ""}`} aria-label={`${letter.toUpperCase()}, ${item ? labelOf(item) : "free"}`} title={item ? labelOf(item) : "Free"}
              onClick={() => {
                if (chosen) return press(letter);
                const app = item && (installed ?? []).find((each) => opens(item, each));
                if (app) {
                  setQuery("");
                  choose(app);
                }
              }}>{letter.toUpperCase()}</button>;
          })}
          {!chosen && free.length === LETTERS.length && <small>None yet</small>}
        </div>
      </div>
    </Dialog>
  );
}
