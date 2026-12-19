import { useMemo, useState, type KeyboardEvent, type ReactNode } from "react";
import Dialog from "../app/Dialog";
import HyperMark from "../app/HyperMark";
import { Icon } from "../app/icons";
import { useHost } from "../app/platform";
import { appItem, opens } from "../onboarding/setup";
import type { Platform } from "../runtime/types";
import type { InstalledApp } from "../workspace/api";
import { initials, tileTone, useInstalledApps } from "../workspace/apps";
import { labelOf } from "./keymap";
import LeaderCaps from "./LeaderCaps";
import { isNamedKey, isReservedKey, keyCap, keySpoken, menuKeyOf } from "./menuKeys";
import { isModifierKey } from "./navigation";
import { HYPER_LEADER_NAME, leaderName, newLeader, type Leader, type MenuItem } from "./types";
import "../live-workspaces/keyStyles.css";

/** The column for the Hyper Key before its leader exists. */
const NEW_HYPER = "new-hyper";

interface Column {
  id: string;
  name: string;
  leader: Leader | null;
  hyper: boolean;
}

interface Cell {
  app: InstalledApp;
  column: string;
}

/** Every key path in a menu that opens the app, first-menu keys first. */
function pathsTo(items: MenuItem[], app: InstalledApp, above: string[] = []): string[][] {
  const here = items.filter((item) => opens(item, app)).map((item) => [...above, item.key]);
  const deeper = items.flatMap((item) => (item.type === "submenu" ? pathsTo(item.items, app, [...above, item.key]) : []));
  return [...here, ...deeper];
}

const HYPER_PUNCTUATION = new Set(";=,-./`[\\]'".split(""));

/** The key a Hyper shortcut is saved under, or null when Hyper cannot hold it. `k` and `K` are the same Hyper key. */
function hyperKey(key: string): string | null {
  if (isNamedKey(key)) return key;
  const lower = key.toLowerCase();
  return /^[a-z0-9]$/.test(lower) || HYPER_PUNCTUATION.has(key) ? lower : null;
}

/** The key an item is compared under in a column: Hyper keys by their saved form, leader keys exactly. */
function savedKey(column: Pick<Column, "hyper">, key: string): string {
  return column.hyper ? hyperKey(key) ?? key : key;
}

function Cap({ letter, platform }: { letter: string; platform: Platform }) {
  return <kbd className="kc xs">{keyCap(letter, platform)}</kbd>;
}

/**
 * Lists installed apps against the Hyper Key and every leader, so each app can get a key in any of them.
 * Keys go in each leader's first menu as the same open-or-hide app item Quick assign writes.
 */
export default function AppShortcuts({ leaders, hyper, onLeaders, onClose }: {
  leaders: Leader[];
  /** Whether to show the Hyper Key column: this computer supports Hyper and it is set up. */
  hyper: boolean;
  onLeaders: (leaders: Leader[]) => void;
  onClose: () => void;
}) {
  const { platform } = useHost();
  const installed = useInstalledApps();
  const [opened] = useState(leaders);
  const [query, setQuery] = useState("");
  const [recording, setRecording] = useState<Cell | null>(null);
  const [pending, setPending] = useState<(Cell & { key: string }) | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [said, setSaid] = useState<{ text: ReactNode; before: Leader[] | null } | null>(null);

  const hyperLeader = leaders.find(({ trigger }) => trigger.mode === "hyper") ?? null;
  const columns: Column[] = [
    ...(hyper ? [{ id: hyperLeader?.id ?? NEW_HYPER, name: HYPER_LEADER_NAME, leader: hyperLeader, hyper: true }] : []),
    ...leaders.filter(({ trigger }) => trigger.mode !== "hyper").map((leader) => ({ id: leader.id, name: leaderName(leader), leader, hyper: false })),
  ];
  const columnOf = (id: string) => columns.find((column) => column.id === id) ?? null;

  // Order rows once, from the shortcuts held when the dialog opened, so a row does not jump while you edit it.
  const shown = useMemo(() => new Set(opened.filter(({ trigger }) => hyper || trigger.mode !== "hyper")), [opened, hyper]);
  const order = useMemo(() => {
    const held = (app: InstalledApp) => [...shown].some((leader) => pathsTo(leader.items, app).length > 0);
    return [...(installed ?? [])].sort((a, b) => Number(held(b)) - Number(held(a)) || a.name.localeCompare(b.name));
  }, [installed, shown]);
  const wanted = query.trim().toLowerCase();
  const found = order.filter(({ name }) => name.toLowerCase().includes(wanted));

  const same = (a: Cell | null, b: Cell) => !!a && a.column === b.column && JSON.stringify(a.app.app) === JSON.stringify(b.app.app);
  const stop = () => {
    setRecording(null);
    setPending(null);
    setProblem(null);
  };
  const listen = (cell: Cell) => {
    setPending(null);
    setProblem(null);
    setRecording(cell);
  };
  const commit = (next: Leader[], text: ReactNode) => {
    setSaid({ text, before: leaders });
    onLeaders(next);
    stop();
  };
  const withItems = (column: Column, items: MenuItem[]): Leader[] => {
    if (column.leader) return leaders.map((leader) => (leader.id === column.leader!.id ? { ...leader, items } : leader));
    return [...leaders, { ...newLeader(HYPER_LEADER_NAME, { key: "Hyper", mode: "hyper" }), items }];
  };
  const trigger = (column: Column) => <LeaderCaps trigger={column.leader?.trigger ?? { key: "Hyper", mode: "hyper", holdMs: 0 }} platform={platform} />;

  const assign = (cell: Cell, pressed: string) => {
    const column = columnOf(cell.column);
    if (!column) return stop();
    const key = column.hyper ? hyperKey(pressed) : pressed;
    if (!key) {
      setProblem("Hyper keys are letters, numbers, punctuation you type without Shift, or named keys such as F5.");
      return;
    }
    const sameKey = (item: MenuItem) => savedKey(column, item.key) === key;
    const items = column.leader?.items ?? [];
    const own = items.find((item) => opens(item, cell.app));
    if (own && sameKey(own)) return stop();
    const other = items.find((item) => item !== own && sameKey(item));
    if (other?.type === "submenu") {
      setProblem(`${keyCap(key, platform)} opens the ${other.label} menu in ${column.name}. Choose another key.`);
      return;
    }
    if (other && (!pending || !same(pending, cell) || pending.key !== key)) {
      setProblem(null);
      setPending({ ...cell, key });
      return;
    }
    const item = own ? { ...own, key } : appItem(key, cell.app, platform);
    const rest = items.filter((each) => each !== own && each !== other);
    const lost = other ? ` ${labelOf(other)} no longer has a key there.` : "";
    commit(withItems(column, [...rest, item]), <>{trigger(column)} then <Cap letter={key} platform={platform} /> opens {cell.app.name}.{lost}</>);
  };
  const clear = (cell: Cell) => {
    const column = columnOf(cell.column);
    if (!column?.leader) return stop();
    const items = column.leader.items.filter((item) => !opens(item, cell.app));
    if (items.length === column.leader.items.length) return stop();
    commit(withItems(column, items), `${cell.app.name} no longer has a ${column.name} key.`);
  };
  const undo = () => {
    if (!said?.before) return;
    onLeaders(said.before);
    setSaid({ text: "Undone.", before: null });
    stop();
  };

  const record = (cell: Cell) => (event: KeyboardEvent) => {
    if (!same(recording, cell) || isModifierKey(event.key) || event.ctrlKey || event.metaKey) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") return stop();
    const key = menuKeyOf(event, platform);
    if (key === "Backspace") return clear(cell);
    if (!key || isReservedKey(key)) {
      setProblem("Use a letter, number, symbol, F key, arrow or numpad key. Esc, ⌫ and ? are kept for every menu.");
      return;
    }
    assign(cell, key);
  };

  const pendingColumn = pending ? columnOf(pending.column) : null;
  const holder = pending && pendingColumn?.leader?.items.find((item) => savedKey(pendingColumn, item.key) === pending.key);
  let message: ReactNode = null;
  if (problem) message = <p className="notice warn"><span>{problem}</span></p>;
  else if (pending && pendingColumn && holder) message = (
    <p className="notice warn"><span><Cap letter={pending.key} platform={platform} /> already opens {labelOf(holder)} in {pendingColumn.name}. Press <Cap letter={pending.key} platform={platform} /> again to replace it.</span></p>
  );
  else if (recording) {
    const column = columnOf(recording.column);
    message = <div className="quick-said"><span>Press a key for <b>{recording.app.name}</b> in {column?.name}. <kbd className="kc xs">Esc</kbd> cancels, <kbd className="kc xs">⌫</kbd> clears.</span></div>;
  } else if (said) message = <div className="quick-said"><span>{said.text}</span>{said.before && <button type="button" className="btn sm" onClick={undo}>Undo</button>}</div>;

  const cellFor = (app: InstalledApp, column: Column) => {
    const cell = { app, column: column.id };
    const paths = column.leader ? pathsTo(column.leader.items, app) : [];
    const key = paths.find((path) => path.length === 1)?.[0] ?? null;
    const nested = paths.filter((path) => path.length > 1);
    const listening = same(recording, cell);
    const warned = pending && same(pending, cell) ? holder : null;
    const where = `${app.name}, ${column.name}`;
    return (
      <td key={column.id} className={listening ? "listening" : undefined}>
        <span className="as-cell">
          <button type="button" className={`as-key${key ? " set" : ""}${warned ? " warn" : ""}`}
            aria-label={listening ? `${where}. Listening. Press a key, Esc to stop, Backspace to clear.` : `${where}: ${key ? keySpoken(key, platform) : "no key"}. Click, then press a key.`}
            onMouseDown={(event) => {
              // Listen from the press, not the release: leaving the previous cell clears its warning,
              // which can move this cell before the button comes up, so the click never lands.
              if (event.button !== 0) return;
              event.currentTarget.focus();
              listen(cell);
            }} onClick={() => listen(cell)} onKeyDown={record(cell)} onBlur={() => {
              if (same(recording, cell)) stop();
            }}>
            {warned && pending ? <><kbd className="kc xs signal">{keyCap(pending.key, platform)}</kbd><small>{labelOf(warned)}</small></>
              : listening ? <small>Press a key…</small>
                : key ? <kbd className="kc sm signal">{keyCap(key, platform)}</kbd> : <span className="as-empty" aria-hidden="true">—</span>}
          </button>
          {key && !listening && <button type="button" className="icon-btn as-clear" aria-label={`Clear ${column.name} key for ${app.name}`} title="Clear key" onClick={() => clear(cell)}><Icon name="x" /></button>}
        </span>
        {nested.map((path) => (
          <small key={path.join(" ")} className="as-nested" title="Set in a menu. Change it on Leader Cuts.">{path.map((step) => keyCap(step, platform)).join(" then ")}</small>
        ))}
      </td>
    );
  };

  return (
    <Dialog title="App shortcuts" className="quick-assign app-shortcuts" onClose={onClose}
      footer={<><small className="key-hints">
        <span>Click a cell, then press a key</span>
        <span><kbd className="kc xs">⌫</kbd> Clear</span>
        <span><kbd className="kc xs">Esc</kbd> {recording ? "Stop" : "Close"}</span>
      </small>
        <button type="button" className="btn" onClick={onClose}>Done</button></>}>
      <div className="dlg-body">
        <label className="search-field"><Icon name="search" />
          <input type="search" data-autofocus aria-label="Search installed apps" placeholder="Search installed apps" value={query} onChange={(event) => setQuery(event.target.value)} />
        </label>
        <div role="status">{message}</div>
        <div className="as-grid">
          <table aria-label="App shortcuts">
            <thead>
              <tr>
                <th scope="col"><span className="as-head">App</span></th>
                {columns.map((column) => (
                  <th key={column.id} scope="col">
                    <span className="as-head">{column.hyper && <HyperMark size={14} />}{column.name}</span>
                    {!column.hyper && column.leader && <LeaderCaps trigger={column.leader.trigger} platform={platform} />}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {found.map((app) => (
                <tr key={JSON.stringify(app.app)}>
                  <th scope="row"><span className="as-app"><span className={`tile t${tileTone(app.name)}`} aria-hidden="true">{initials(app.name)}</span>{app.name}</span></th>
                  {columns.map((column) => cellFor(app, column))}
                </tr>
              ))}
            </tbody>
          </table>
          {!found.length && <p>{installed === null ? "Finding your apps…" : "No apps found. Try a shorter name."}</p>}
        </div>
      </div>
    </Dialog>
  );
}
