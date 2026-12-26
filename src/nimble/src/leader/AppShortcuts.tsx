import { Fragment, useEffect, useMemo, useState, type ReactNode } from "react";
import Dialog from "../app/Dialog";
import HyperMark from "../app/HyperMark";
import { Icon } from "../app/icons";
import { useHost } from "../app/platform";
import { appItem, opens } from "../onboarding/setup";
import { AppTile } from "../runtime/TargetFields";
import type { Platform } from "../runtime/types";
import type { InstalledApp } from "../workspace/api";
import { useInstalledApps } from "../workspace/apps";
import { hyperKey, pathsTo, placeItem, samePath, shortestFirst } from "./appPaths";
import { itemAt, labelOf, removeAt } from "./keymap";
import LeaderCaps from "./LeaderCaps";
import { isReservedKey, keyCap, keySpoken, menuKeyOf } from "./menuKeys";
import { isModifierKey, itemsAt } from "./navigation";
import { HYPER_LEADER_NAME, leaderName, newLeader, type Leader, type MenuItem } from "./types";
import { undoLeaders } from "./undo";
import { useHeldKeys } from "./useHeldKeys";
import "../live-workspaces/keyStyles.css";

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

type Listening = Cell & { path: string[] };

type Pending = Listening & { key: string };

function Cap({ letter, platform }: { letter: string; platform: Platform }) {
  return <kbd className="kc xs">{keyCap(letter, platform)}</kbd>;
}

function Sequence({ path, platform }: { path: string[]; platform: Platform }) {
  return path.map((step, index) => <Fragment key={`${step}-${index}`}>{index > 0 && " then "}<Cap letter={step} platform={platform} /></Fragment>);
}

function Caps({ path, platform, size = "sm" }: { path: string[]; platform: Platform; size?: "xs" | "sm" }) {
  return (
    <span className="as-path">
      {path.map((step, index) => (
        <Fragment key={`${step}-${index}`}>
          {index > 0 && <span className="as-then" aria-hidden="true">›</span>}
          <kbd className={`kc ${size} signal`}>{keyCap(step, platform)}</kbd>
        </Fragment>
      ))}
    </span>
  );
}

const spoken = (path: string[], platform: Platform) => path.map((step) => keySpoken(step, platform)).join(" then ");

const written = (path: string[], platform: Platform) => path.map((step) => keyCap(step, platform)).join(" then ");

export default function AppShortcuts({ leaders, hyper, onLeaders, onClose }: {
  leaders: Leader[];
  hyper: boolean;
  onLeaders: (leaders: Leader[]) => void;
  onClose: () => void;
}) {
  const { platform } = useHost();
  const stillHeld = useHeldKeys(platform);
  const installed = useInstalledApps();
  const [opened] = useState(leaders);
  const [query, setQuery] = useState("");
  const [recording, setRecording] = useState<Listening | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [said, setSaid] = useState<{ text: ReactNode; made: { before: Leader[]; after: Leader[] } | null } | null>(null);

  const hyperLeader = leaders.find(({ trigger }) => trigger.mode === "hyper") ?? null;
  const columns: Column[] = [
    ...(hyper ? [{ id: hyperLeader?.id ?? NEW_HYPER, name: HYPER_LEADER_NAME, leader: hyperLeader, hyper: true }] : []),
    ...leaders.filter(({ trigger }) => trigger.mode !== "hyper").map((leader) => ({ id: leader.id, name: leaderName(leader), leader, hyper: false })),
  ];
  const columnOf = (id: string) => columns.find((column) => column.id === id) ?? null;

  const shown = useMemo(() => new Set(opened.filter(({ trigger }) => hyper || trigger.mode !== "hyper")), [opened, hyper]);
  const order = useMemo(() => {
    const held = (app: InstalledApp) => [...shown].some((leader) => pathsTo(leader.items, app).length > 0);
    return [...(installed ?? [])].sort((a, b) => Number(held(b)) - Number(held(a)) || a.name.localeCompare(b.name));
  }, [installed, shown]);
  const wanted = query.trim().toLowerCase();
  const found = order.filter(({ name }) => name.toLowerCase().includes(wanted));

  const same = (a: Cell | null, b: Cell) => !!a && a.column === b.column && JSON.stringify(a.app.app) === JSON.stringify(b.app.app);
  const pathsOf = (column: Column, app: InstalledApp) => shortestFirst(column.leader ? pathsTo(column.leader.items, app) : []);
  const stop = () => {
    setRecording(null);
    setPending(null);
    setProblem(null);
  };
  const listen = (cell: Cell, path: string[] = []) => {
    setPending(null);
    setProblem(null);
    setRecording({ ...cell, path });
  };
  const commit = (next: Leader[], text: ReactNode) => {
    setSaid({ text, made: { before: leaders, after: next } });
    onLeaders(next);
    stop();
  };
  const withItems = (column: Column, items: MenuItem[]): Leader[] => {
    if (column.leader) return leaders.map((leader) => (leader.id === column.leader!.id ? { ...leader, items } : leader));
    return [...leaders, { ...newLeader(HYPER_LEADER_NAME, { key: "Hyper", mode: "hyper" }), items }];
  };
  const trigger = (column: Column) => <LeaderCaps trigger={column.leader?.trigger ?? { key: "Hyper", mode: "hyper", holdMs: 0 }} platform={platform} />;

  const assign = (cell: Listening, pressed: string) => {
    const column = columnOf(cell.column);
    if (!column) return stop();
    const atRoot = !cell.path.length;
    const chord = column.hyper && atRoot;
    const key = chord ? hyperKey(pressed) : pressed;
    if (!key) {
      setProblem("Hyper keys are letters, numbers, punctuation you type without Shift, or named keys such as F5.");
      return;
    }
    const items = column.leader?.items ?? [];
    const menu = itemsAt(items, cell.path) ?? [];
    const there = menu.find((item) => (chord ? hyperKey(item.key) ?? item.key : item.key) === key);
    if (there?.type === "submenu") return listen(cell, [...cell.path, there.key]);
    const from = pathsOf(column, cell.app)[0] ?? null;
    const own = from ? itemAt(items, from) ?? null : null;
    if (there && opens(there, cell.app)) return stop();
    const other = there ?? null;
    if (other && (!pending || !same(pending, cell) || pending.key !== key || !samePath(pending.path, cell.path))) {
      setProblem(null);
      setPending({ ...cell, key });
      return;
    }
    const item = own ? { ...own, key } : appItem(key, cell.app, platform);
    const next = placeItem(items, from, cell.path, item, other?.key ?? null);
    const lost = other ? ` ${labelOf(other)} no longer has a key there.` : "";
    commit(withItems(column, next), <>{trigger(column)} then <Sequence path={[...cell.path, key]} platform={platform} /> opens {cell.app.name}.{lost}</>);
  };
  const clear = (cell: Cell) => {
    const column = columnOf(cell.column);
    const [from, ...others] = column ? pathsOf(column, cell.app) : [];
    if (!column?.leader || !from) return stop();
    const [items] = removeAt(column.leader.items, from);
    const text = others.length ? `${written(from, platform)} no longer opens ${cell.app.name} in ${column.name}.` : `${cell.app.name} no longer has a ${column.name} key.`;
    commit(withItems(column, items), text);
  };
  const undone = said?.made ? undoLeaders(leaders, said.made.before, said.made.after) : null;
  const undo = () => {
    if (!undone) return;
    onLeaders(undone);
    setSaid({ text: "Undone.", made: null });
    stop();
  };

  const record = (event: KeyboardEvent) => {
    if (!recording || isModifierKey(event.key)) return;
    if (event.ctrlKey || event.metaKey) {
      setPending(null);
      setProblem("Press the keys that come after the leader, one at a time, without holding a modifier.");
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    if (stillHeld(event)) return;
    if (event.key === "Escape") return stop();
    const key = menuKeyOf(event, platform);
    if (key === "Backspace") return recording.path.length ? listen(recording, recording.path.slice(0, -1)) : clear(recording);
    if (!key || isReservedKey(key)) {
      setProblem("Use a letter, number, symbol, F key, arrow or numpad key. Esc, ⌫ and ? are kept for every menu.");
      return;
    }
    assign(recording, key);
  };

  useEffect(() => {
    if (!recording) return;
    const leave = (event: MouseEvent) => {
      if (!(event.target instanceof Element && event.target.closest(".as-key"))) stop();
    };
    window.addEventListener("keydown", record, true);
    window.addEventListener("mousedown", leave, true);
    return () => {
      window.removeEventListener("keydown", record, true);
      window.removeEventListener("mousedown", leave, true);
    };
  });

  const pendingColumn = pending ? columnOf(pending.column) : null;
  const pendingMenu = pending && pendingColumn?.leader ? itemsAt(pendingColumn.leader.items, pending.path) ?? [] : [];
  const pendingChord = !!pendingColumn?.hyper && !pending?.path.length;
  const holder = pending ? pendingMenu.find((item) => (pendingChord ? hyperKey(item.key) ?? item.key : item.key) === pending.key) : undefined;
  const recordingColumn = recording ? columnOf(recording.column) : null;
  const menuName = (column: Column | null, path: string[]) => {
    const menu = column?.leader && path.length ? itemAt(column.leader.items, path) : undefined;
    return menu?.type === "submenu" ? menu.label : null;
  };

  let tone = "";
  let message: ReactNode;
  if (problem) {
    tone = "warn";
    message = <span>{problem}</span>;
  } else if (pending && pendingColumn && holder) {
    tone = "warn";
    const target = [...pending.path, pending.key];
    message = <span><Sequence path={target} platform={platform} /> already opens {labelOf(holder)} in {pendingColumn.name}. Press <Cap letter={pending.key} platform={platform} /> again to replace it.</span>;
  } else if (recording && recording.path.length) {
    tone = "listening";
    const inside = menuName(recordingColumn, recording.path);
    message = <span><b>{recording.app.name}</b> in {recordingColumn?.name}: <Sequence path={recording.path} platform={platform} />{inside ? ` opens ${inside}.` : ""} Now press its key. <Cap letter="Backspace" platform={platform} /> goes back, <kbd className="kc xs">Esc</kbd> cancels.</span>;
  } else if (recording) {
    tone = "listening";
    message = <span>Press a key for <b>{recording.app.name}</b> in {recordingColumn?.name}. Press a menu’s key to go into it. <kbd className="kc xs">Esc</kbd> cancels, <Cap letter="Backspace" platform={platform} /> clears.</span>;
  } else if (said) {
    message = <><span>{said.text}</span>{undone && <button type="button" className="btn sm" onClick={undo}>Undo</button>}</>;
  } else {
    message = <span>Click a cell, then press the keys that follow the leader. For a key in a menu, press the menu’s key first, such as <Cap letter="a" platform={platform} /> then <Cap letter="g" platform={platform} />.</span>;
  }

  const cellFor = (app: InstalledApp, column: Column) => {
    const cell = { app, column: column.id };
    const [path, ...extra] = pathsOf(column, app);
    const listening = recording && same(recording, cell) ? recording : null;
    const warned = pending && same(pending, cell) ? holder : null;
    const where = `${app.name}, ${column.name}`;
    let face: ReactNode;
    if (warned && pending) face = <><Caps path={[...pending.path, pending.key]} platform={platform} size="xs" /><small>{labelOf(warned)}</small></>;
    else if (listening?.path.length) face = <><Caps path={listening.path} platform={platform} size="xs" /><small>then…</small></>;
    else if (listening) face = <small>Press a key…</small>;
    else if (path) face = <Caps path={path} platform={platform} />;
    else face = <span className="as-empty" aria-hidden="true">—</span>;
    return (
      <td key={column.id} className={listening ? "listening" : undefined}>
        <span className="as-cell">
          <button type="button" className={`as-key${path ? " set" : ""}${warned ? " warn" : ""}`}
            aria-label={listening ? `${where}. Listening${listening.path.length ? ` after ${spoken(listening.path, platform)}` : ""}. Press a key, Esc to stop, Backspace to ${listening.path.length ? "go back" : "clear"}.` : `${where}: ${path ? spoken(path, platform) : "no key"}. Click, then press a key.`}
            onMouseDown={(event) => {
              if (event.button !== 0) return;
              event.preventDefault();
              event.currentTarget.focus();
              listen(cell);
            }} onClick={() => {
              if (!listening) listen(cell);
            }}>
            {face}
          </button>
          {path && !listening && <button type="button" className="icon-btn as-clear" aria-label={`Clear ${column.name} key for ${app.name}`} title="Clear key" onClick={() => clear(cell)}><Icon name="x" /></button>}
        </span>
        {extra.map((other) => (
          <small key={other.join(" ")} className="as-nested" title={`Also opens ${app.name}. Change it on Leader Cuts.`}>{written(other, platform)}</small>
        ))}
      </td>
    );
  };

  return (
    <Dialog title="App shortcuts" className="quick-assign app-shortcuts" onClose={onClose}
      footer={<><small className="key-hints">
        <span><Cap letter="Backspace" platform={platform} /> Clear</span>
        <span><kbd className="kc xs">Esc</kbd> {recording ? "Stop" : "Close"}</span>
      </small>
        <button type="button" className="btn" onClick={onClose}>Done</button></>}>
      <div className="dlg-body">
        <label className="search-field"><Icon name="search" />
          <input type="search" data-autofocus aria-label="Search installed apps" placeholder="Search installed apps" value={query} onChange={(event) => setQuery(event.target.value)} />
        </label>
        <div role="status" className={`as-status${tone ? ` ${tone}` : ""}`}>{message}</div>
        <div className="as-grid">
          <table aria-label="App shortcuts" style={{ minWidth: 220 + columns.length * 180 }}>
            <thead>
              <tr>
                <th scope="col"><span className="as-head">App</span></th>
                {columns.map((column) => (
                  <th key={column.id} scope="col" className="as-col">
                    <span className="as-head">{column.hyper && <HyperMark size={14} />}{column.name}</span>
                    {!column.hyper && column.leader && <LeaderCaps trigger={column.leader.trigger} platform={platform} />}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {found.map((app) => (
                <tr key={JSON.stringify(app.app)}>
                  <th scope="row"><span className="as-app"><AppTile name={app.name} app={app.app} size={26} />{app.name}</span></th>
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
