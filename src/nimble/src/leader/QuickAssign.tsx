import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import Dialog from "../app/Dialog";
import { Icon } from "../app/icons";
import { useHost } from "../app/platform";
import { appItem, LETTERS, opens } from "../onboarding/setup";
import { AppTile } from "../runtime/TargetFields";
import { workspace, type InstalledApp, type OpenWindow } from "../workspace/api";
import { appMatches, hasOpenWindow, useInstalledApps } from "../workspace/apps";
import { plural } from "../workspace/profile";
import { labelOf } from "./keymap";
import { keyCap, latinKeyOf, letterPlace } from "./menuKeys";
import LeaderCaps from "./LeaderCaps";
import { suggestKey } from "./triggers";
import type { Leader, MenuItem } from "./types";
import { useHeldKeys } from "./useHeldKeys";
import { undoItems } from "./undo";
import "../live-workspaces/keyStyles.css";

function Key({ letter }: { letter: string }) {
  return <kbd className="kc xs">{letter.toUpperCase()}</kbd>;
}

export default function QuickAssign({ leader, onItems, onClose }: { leader: Leader; onItems: (items: MenuItem[]) => void; onClose: () => void }) {
  const { platform } = useHost();
  const installed = useInstalledApps();
  const [windows, setWindows] = useState<OpenWindow[]>([]);
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);
  const [chosen, setChosen] = useState<InstalledApp | null>(null);
  const [pending, setPending] = useState<string | null>(null);
  const [said, setSaid] = useState<{ text: ReactNode; made: { before: MenuItem[]; after: MenuItem[] } | null } | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const stillHeld = useHeldKeys(platform);
  const spent = useRef(true);
  const { items } = leader;
  const at = (letter: string) => items.find((item) => item.key === letter) ?? items.find((item) => item.key.toLowerCase() === letter);
  const keyOf = (app: InstalledApp) => items.find((item) => opens(item, app))?.key ?? null;
  const free = LETTERS.filter((letter) => !at(letter));
  const spareFor = (name: string) => {
    const key = suggestKey(name, [...items.map((item) => item.key.toLowerCase()), ..."0123456789"]);
    return key && LETTERS.includes(key) ? key : null;
  };
  useEffect(() => {
    workspace({ kind: "openWindows" }).then(({ windows }) => setWindows(windows)).catch(() => {});
  }, []);
  const found = (installed ?? []).filter((app) => appMatches(app, query))
    .sort((a, b) => Number(hasOpenWindow(b, windows)) - Number(hasOpenWindow(a, windows)));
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
  const commit = (next: MenuItem[], text: ReactNode) => {
    setSaid({ text, made: { before: items, after: next } });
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
    commit([...rest, item], <><LeaderCaps trigger={leader.trigger} platform={platform} /> then <Key letter={letter} /> opens {app.name}.{lost}</>);
  };
  const press = (letter: string) => {
    if (!chosen) return;
    const other = at(letter);
    if (other && !opens(other, chosen) && pending !== letter) return setPending(letter);
    replaceWith(letter, chosen);
  };
  const other = pending ? at(pending) : undefined;
  const spare = other && chosen ? (() => {
    const own = keyOf(chosen);
    return own && LETTERS.includes(own) ? own : spareFor(labelOf(other));
  })() : null;
  const swap = () => {
    if (pending && chosen && spare) replaceWith(pending, chosen, spare);
  };
  const undone = said?.made ? undoItems(items, said.made.before, said.made.after) : null;
  const undo = () => {
    if (!undone) return;
    onItems(undone);
    setSaid({ text: "Undone.", made: null });
    search();
  };
  const use = chosen ? pending ?? spareFor(chosen.name) : null;
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    if (!stillHeld(event)) spent.current = !!chosen || event.key === "Enter";
    else if (spent.current) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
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
    const letter = (latinKeyOf(event.key, letterPlace(event.code)) ?? event.key).toLowerCase();
    if (LETTERS.includes(letter)) {
      event.preventDefault();
      press(letter);
    } else if (event.key === " " && pending) {
      event.preventDefault();
      swap();
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (use) press(use);
    }
  };
  const remove = (app: InstalledApp) => commit(items.filter((item) => !opens(item, app)), `${app.name} no longer has a key.`);

  let message: ReactNode = null;
  if (chosen && pending && other) message = (
    <div className="notice warn"><span><Key letter={pending} /> already opens {labelOf(other)}. Press <Key letter={pending} /> again to replace it{spare ? <>, or <button type="button" className="btn sm" onClick={swap}>
      <kbd className="kc xs">Space</kbd> to move {labelOf(other)} to <Key letter={spare} /></button></> : ""}.</span></div>
  );
  else if (chosen) {
    const key = keyOf(chosen);
    message = <div className="quick-said"><span>Press a letter for <b>{chosen.name}</b>.{key && <> Now <kbd className="kc xs">{keyCap(key, platform)}</kbd>.</>}</span>
      {key ? <button type="button" className="btn sm" onClick={() => remove(chosen)}>Remove key</button> : <button type="button" className="btn sm ghost" onClick={search}>Cancel</button>}</div>;
  } else if (said) message = <div className="quick-said"><span>{said.text}</span>{undone && <button type="button" className="btn sm" onClick={undo}>Undo</button>}</div>;
  else if (!free.length) message = <p className="notice warn"><span>Every letter is taken. Select an app to replace an assignment.</span></p>;

  return (
    <Dialog title="Quick assign" className="quick-assign" onClose={onClose} onKeyDown={onKeyDown}
      footer={<><small className="key-hints">{chosen ? <>
        <span><kbd className="kc xs">A–Z</kbd> Assign</span>
        {use && <span><kbd className="kc xs">Enter</kbd> Use {use.toUpperCase()}</span>}
        <span><kbd className="kc xs">Esc</kbd> Back to search</span>
      </> : <>
        <span><kbd className="kc xs">↑</kbd> <kbd className="kc xs">↓</kbd> Select</span>
        <span><kbd className="kc xs">Enter</kbd> Choose app</span>
        <span><kbd className="kc xs">Esc</kbd> Close</span>
      </>}</small>
        <button type="button" className="btn" onClick={onClose}>Done</button></>}>
      <div className="dlg-body">
        <div className="key-row"><LeaderCaps trigger={leader.trigger} platform={platform} size="sm" /><small>{leader.name} · {plural(free.length, "letter")} free</small></div>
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
                <AppTile name={app.name} app={app.app} size={28} />
                <span className="ob-app-name">{app.name}</span>
                {hasOpenWindow(app, windows) && <small><i className="run-dot" aria-hidden="true" /> Running</small>}
                {key && <kbd className="kc sm signal">{keyCap(key, platform)}</kbd>}
              </button>
            );
          })}
          {!found.length && <p>{installed === null ? "Finding your apps…" : "No apps found. Try a shorter name."}</p>}
        </div>
        <div className="quick-letters" role="group" aria-label="App letters">
          <small>{chosen ? "Choose a letter · Amber keys are taken" : "Already used"}</small>
          {LETTERS.filter((letter) => chosen || at(letter)).map((letter) => {
            const item = at(letter);
            return <button key={letter} type="button" className={`kc sm${item ? " signal" : ""}`} aria-label={`${letter.toUpperCase()}, ${item ? labelOf(item) : "free"}`} title={item ? labelOf(item) : "Free"}
              onClick={() => {
                if (chosen) return press(letter);
                const app = item && (installed ?? []).find((each) => opens(item, each));
                if (app) {
                  setQuery("");
                  choose(app);
                }
              }}>{letter.toUpperCase()}</button>;
          })}
          {!chosen && free.length === LETTERS.length && <small>None</small>}
        </div>
      </div>
    </Dialog>
  );
}
