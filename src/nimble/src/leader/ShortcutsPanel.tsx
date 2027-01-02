import { Fragment, useEffect, useMemo, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type MouseEvent as ReactMouseEvent, type ReactNode } from "react";
import Dialog from "../app/Dialog";
import { Icon } from "../app/icons";
import Menu from "../app/Menu";
import { useHost } from "../app/platform";
import { usePageEvent } from "../runtime/usePageEvent";
import { workspace, type OpenWindow, type Profile } from "../workspace/api";
import { useInstalledApps } from "../workspace/apps";
import { plural } from "../workspace/profile";
import { CAPS_LOCK_EVENT } from "./api";
import { labelOf } from "./keymap";
import { isReservedKey, keyCap, latinKeyOf, letterPlace, menuKeyOf } from "./menuKeys";
import { isModifierKey, openMenu } from "./navigation";
import ShortcutRecorder, { Caps, ItemIcon, type Recording } from "./ShortcutRecorder";
import { assignKey, GROUPINGS, hyperPressed, idOf, itemOn, laneAt, lanesOf, leadCap, listThings, menuKey, newClash, openOn, rememberedGrouping, rememberGrouping, removeCut, sameCut, searchThings, sectionsOf, spareFor, spokenCut, suggestFor, takenKeys, typedThing, withTyped, writtenCut, type Cut, type Grouping, type Lane, type Thing } from "./shortcutList";
import { pressesTrigger } from "./triggers";
import type { Leader } from "./types";
import { undoLeaders } from "./undo";
import { useHeldKeys } from "./useHeldKeys";
import { useHyperHeld } from "./useHyperHeld";
import { usePausedKeys } from "./usePausedKeys";
import { useWindowLeft } from "./useWindowLeft";
import "../live-workspaces/keyStyles.css";
import "./shortcutsPanel.css";

const SHOWN = 4;

const rowId = (index: number) => `shortcut-row-${index}`;

export default function ShortcutsPanel({ leaders, hyper, hyperPlace = null, start, profiles, workspaces, onLeaders, onClose }: {
  leaders: Leader[];
  hyper: boolean;
  hyperPlace?: string | null;
  start: string | null;
  profiles: Profile[];
  workspaces?: { id?: string; name: string }[];
  onLeaders: (leaders: Leader[]) => void;
  onClose: () => void;
}) {
  const { platform } = useHost();
  const installed = useInstalledApps();
  const [windows, setWindows] = useState<OpenWindow[]>([]);
  const [query, setQuery] = useState("");
  const [chosen, setChosen] = useState<string | null>(null);
  const [laneId, setLaneId] = useState(start);
  const [rec, setRec] = useState<Recording | null>(null);
  const [batch, setBatch] = useState<Record<string, string> | null>(null);
  const [grouping, setGrouping] = useState(rememberedGrouping);
  const [said, setSaid] = useState<{ text: ReactNode; made: { before: Leader[]; after: Leader[] } | null } | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const spent = useRef(false);
  const stillHeld = useHeldKeys(platform);
  const linuxHyper = platform === "linux" ? hyperPlace : null;
  const { isHyperKey, withHeld } = useHyperHeld(linuxHyper);
  usePausedKeys(!!rec, platform);

  useEffect(() => {
    workspace({ kind: "openWindows" }).then((open) => setWindows(open.windows)).catch(() => {});
  }, []);

  const lanes = useMemo(() => lanesOf(leaders, hyper), [leaders, hyper]);
  const lane = laneAt(lanes, laneId);
  const things = useMemo(() => listThings(lanes, installed ?? [], windows, profiles, platform), [lanes, installed, windows, profiles, platform]);
  const without = things.filter((thing) => thing.open && !thing.cuts.length);
  const typed = typedThing(query, platform);
  const searching = !!query.trim();
  const found = searchThings(things, query, lane);
  const sections = searching
    ? [{ title: "", things: typed ? withTyped(found, things.find(({ id }) => id === typed.id) ?? typed) : found }]
    : batch ? [{ title: "Open now", things: without.filter(({ id }) => batch[id]) }] : sectionsOf(things, grouping);
  const rows = sections.flatMap((section) => section.things);
  const at = Math.max(0, rows.findIndex(({ id }) => id === (rec?.thing.id ?? chosen)));
  const current = rows[at] as Thing | undefined;
  const listening = rec && (things.find(({ id }) => id === rec.thing.id) ?? { ...rec.thing, cuts: [] });
  const live = rec && listening && {
    ...rec, thing: listening, path: openMenu(lane?.leader?.items ?? [], rec.path),
    from: listening.cuts.find((cut) => sameCut(cut, rec.from)) ?? null,
  };

  useEffect(() => {
    document.getElementById(rowId(at))?.scrollIntoView?.({ block: "nearest" });
  }, [at, rec, query, grouping]);

  const refocus = (select = false) => {
    input.current?.focus();
    if (select) input.current?.select();
  };
  const group = (next: Grouping) => {
    setGrouping(next);
    rememberGrouping(next);
    refocus();
  };
  const suggestion = (thing: Thing, path: string[] = []) => (lane ? suggestFor(thing.name, takenKeys(lane, path)) : null);
  const listen = (thing: Thing, from: Cut | null = null) => {
    if (!lane) return;
    if (from) setLaneId(from.leaderId);
    setBatch(null);
    setChosen(thing.id);
    setRec({ thing, from, path: [], clash: null, note: null });
    refocus();
  };
  const stop = () => {
    setRec(null);
    refocus();
  };
  const change = (next: Leader[], text: ReactNode): boolean => {
    if (newClash(leaders, next)) return false;
    setSaid({ text, made: { before: leaders, after: next } });
    onLeaders(next);
    return true;
  };
  const opens = (thing: Thing, on: Lane, path: string[], also: boolean) => <><Caps lane={on} path={path} platform={platform} /> {also ? "also opens" : "opens"} {thing.name}.</>;

  const settle = (recording: Recording, on: Lane, key: string, spare: string | null = null) => {
    const { thing, from, path } = recording;
    const other = itemOn(on, path, key);
    const own = things.find(({ id }) => id === thing.id);
    const next = assignKey(leaders, on, path, key, own?.sample ?? thing.sample, { from, spare });
    const lost = other ? ` ${labelOf(other)} ${spare ? `moved to ${keyCap(spare, platform)}` : "lost that shortcut"}.` : "";
    if (!change(next, <>{opens(thing, on, [...path, key], !from && !!own?.cuts.length)}{lost}</>)) {
      return setRec({ ...recording, clash: null, note: `${writtenCut(on, [...path, key], platform)} already opens another leader. Press another key.` });
    }
    setChosen(thing.id);
    setRec(null);
    refocus(true);
  };
  const press = (pressed: string, on = lane, path = live?.path ?? []) => {
    if (!live || !on) return;
    const next = { ...live, path, clash: null, note: null };
    const key = menuKey(on, path, pressed);
    if (!key || isReservedKey(key)) {
      return setRec({ ...next, note: key ? "Esc, Backspace and ? belong to every menu. Press another key." : "Hyper takes a letter, number, F key or a symbol you type without Shift." });
    }
    const there = itemOn(on, path, key);
    if (!there) return settle(next, on, key);
    if (there.type === "submenu") return setRec({ ...next, path: [...path, there.key] });
    if (idOf(there, platform) === live.thing.id) {
      return setRec({ ...next, note: `${writtenCut(on, [...path, key], platform)} already opens ${live.thing.name}. Press another key.` });
    }
    if (live.clash === key) return settle(next, on, key, spareFor(on, path, key, live.from));
    setRec({ ...next, clash: key });
  };
  const choose = (id: string) => {
    setLaneId(id);
    if (live) setRec({ ...live, path: [], clash: null, note: null });
  };
  const remove = (thing: Thing, cut: Cut) => {
    const on = laneAt(lanes, cut.leaderId);
    if (!on || !change(removeCut(leaders, cut), <><Caps lane={on} path={cut.path} platform={platform} /> no longer opens {thing.name}.</>)) return;
    if (live && thing.cuts.length > 1) setRec({ ...live, from: sameCut(live.from, cut) ? null : live.from, clash: null, note: null });
    else setRec(null);
    refocus();
  };
  const best = live && lane ? suggestion(live.thing, live.path) : null;
  const spare = live?.clash && lane ? spareFor(lane, live.path, live.clash, live.from) : null;
  const back = () => {
    if (!live) return;
    if (live.clash) setRec({ ...live, clash: null });
    else if (live.path.length) setRec({ ...live, path: live.path.slice(0, -1), note: null });
    else if (live.from) remove(live.thing, live.from);
    else stop();
  };
  const takeSuggestion = (thing: Thing) => {
    const key = suggestion(thing);
    if (!lane || !key) return;
    settle({ thing, from: null, path: [], clash: null, note: null }, lane, key);
  };

  const record = (event: KeyboardEvent) => {
    if (!live) return;
    const take = () => {
      event.preventDefault();
      event.stopPropagation();
    };
    if (stillHeld(event)) return take();
    spent.current = true;
    if ((event.key === "Enter" || event.key === " ") && document.activeElement?.closest("button")) return;
    const held = platform === "linux" ? withHeld(event) : event;
    const pressed = lanes.find((each) => pressesTrigger(held, each.trigger, platform));
    if (pressed) {
      take();
      return choose(pressed.id);
    }
    if (isHyperKey(event)) return take();
    if (event.key === "Tab" || isModifierKey(event.key)) return;
    take();
    const hyperLane = lanes.find((each) => each.hyper);
    if (hyperLane && held.ctrlKey && held.altKey && held.metaKey) {
      const key = hyperPressed(event, platform);
      choose(hyperLane.id);
      if (key) press(key, hyperLane, []);
      return;
    }
    if (held.ctrlKey || held.metaKey) {
      return setRec({ ...live, note: `Start with ${lanes.map((each) => leadCap(each, platform)).join(", ").replace(/, ([^,]*)$/, " or $1")}. Other combinations stay with your apps.` });
    }
    if (event.key === "Escape") return live.clash ? setRec({ ...live, clash: null }) : stop();
    if (event.key === "Backspace") return back();
    if (event.key === "Enter") {
      if (live.clash) press(live.clash);
      else if (best) press(best);
      return;
    }
    const key = latinKeyOf(event.key, letterPlace(event.code)) ?? menuKeyOf(event, platform);
    if (!key) return setRec({ ...live, note: "Use a letter, number, symbol, F key, arrow or numpad key." });
    press(key);
  };
  useEffect(() => {
    if (!rec) return;
    window.addEventListener("keydown", record, true);
    return () => window.removeEventListener("keydown", record, true);
  });
  useWindowLeft(!!rec, !!linuxHyper, () => setRec(null));
  usePageEvent(CAPS_LOCK_EVENT, () => {
    const caps = lanes.find(({ trigger }) => trigger.key === "CapsLock") ?? lanes.find((each) => each.hyper);
    if (caps) choose(caps.id);
  }, !!rec);

  const suggestAll = () => {
    if (!lane) return;
    const taken = takenKeys(lane, []);
    const keys: Record<string, string> = {};
    for (const { id, name } of without) {
      const key = suggestFor(name, taken);
      if (!key) continue;
      taken.push(key);
      keys[id] = key;
    }
    if (Object.keys(keys).length) setBatch(keys);
    else setSaid({ text: `${leadCap(lane, platform)} has no free keys to suggest.`, made: null });
    refocus();
  };
  const skip = (id: string) => {
    const { [id]: _skipped, ...rest } = batch ?? {};
    void _skipped;
    setBatch(Object.keys(rest).length ? rest : null);
    refocus();
  };
  const keepAll = () => {
    if (!batch || !lane) return;
    let next = leaders;
    let count = 0;
    for (const thing of things.filter(({ id }) => batch[id])) {
      const made = assignKey(next, laneAt(lanesOf(next, hyper), lane.id)!, [], batch[thing.id], thing.sample);
      if (newClash(next, made)) continue;
      next = made;
      count += 1;
    }
    if (count) change(next, `Added ${plural(count, "shortcut")}.`);
    setBatch(null);
    refocus();
  };

  const undone = said?.made ? undoLeaders(leaders, said.made.before, said.made.after) : null;
  const undo = () => {
    if (!undone) return;
    onLeaders(undone);
    setSaid({ text: "Undone.", made: null });
    refocus();
  };

  const onKeyDown = (event: ReactKeyboardEvent) => {
    if (event.defaultPrevented) return;
    const take = () => {
      event.preventDefault();
      event.stopPropagation();
    };
    if (!stillHeld(event)) spent.current = false;
    else if (spent.current) return take();
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    if (event.key === "Escape") {
      if (!batch && !query) return;
      take();
      setBatch(null);
      if (!batch) setQuery("");
      return refocus();
    }
    if (event.target !== input.current) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      take();
      const next = rows[Math.max(0, Math.min(rows.length - 1, at + (event.key === "ArrowDown" ? 1 : -1)))];
      if (next) setChosen(next.id);
    } else if (event.key === "Enter") {
      take();
      spent.current = true;
      if (batch) keepAll();
      else if (current) listen(current);
    } else if (event.key === "Tab" && !event.shiftKey && searching && !batch && current && !current.cuts.length && suggestion(current)) {
      take();
      spent.current = true;
      takeSuggestion(current);
    }
  };

  const chip = (thing: Thing, cut: Cut, recording: Recording | null) => {
    const on = laneAt(lanes, cut.leaderId)!;
    const spoken = spokenCut(on, cut.path, platform);
    const changing = !!recording && sameCut(recording.from, cut);
    return (
      <span className={`sc-cut${recording ? " open" : ""}${changing ? " on" : ""}`}>
        <button type="button" className="sc-chip" tabIndex={thing === current ? 0 : -1} title="Change this shortcut" aria-pressed={recording ? changing : undefined}
          aria-label={`Change ${spoken} for ${thing.name}`} onClick={() => listen(thing, changing ? null : cut)}><Caps lane={on} path={cut.path} platform={platform} lost={changing} /></button>
        {recording && <button type="button" className="icon-btn" aria-label={`Remove ${spoken} from ${thing.name}`} title="Remove this shortcut" onClick={() => remove(thing, cut)}><Icon name="x" /></button>}
      </span>
    );
  };
  const actions = (thing: Thing) => {
    const on = thing.sample.type === "action" ? thing.sample.opensOn : undefined;
    const places = thing.kind === "app" && thing.cuts.length && workspaces?.some(({ id }) => id)
      ? [{ name: "the focused Workspace", id: undefined }, ...workspaces.filter(({ id }) => id)] : [];
    return [
      { label: thing.cuts.length ? "Add another shortcut" : "Add a shortcut", onSelect: () => listen(thing) },
      ...thing.cuts.map((cut) => ({ label: `Change ${writtenCut(laneAt(lanes, cut.leaderId)!, cut.path, platform)}`, onSelect: () => listen(thing, cut) })),
      ...places.map(({ id, name }, index) => ({
        label: `Open on ${name}`, detail: on === id ? "✓" : undefined, separatorBefore: !index,
        onSelect: () => {
          change(openOn(leaders, thing.cuts, id), `${thing.name} opens on ${name}.`);
          refocus();
        },
      })),
      ...thing.cuts.map((cut, index) => ({ label: `Remove ${writtenCut(laneAt(lanes, cut.leaderId)!, cut.path, platform)}`, danger: true, separatorBefore: !index, onSelect: () => remove(thing, cut) })),
    ];
  };
  const row = (thing: Thing, index: number) => {
    const recording = live?.thing.id === thing.id ? live : null;
    const picked = batch?.[thing.id];
    const offer = index === at && !live && !batch && !thing.cuts.length ? suggestion(thing) : null;
    const tab = thing === current ? 0 : -1;
    const waiting = recording && lane && <span className="sc-waiting"><Caps lane={lane} path={recording.path} platform={platform}>
      <kbd className={`kc sm ${recording.clash ? "empty" : "listening"}`} aria-hidden={!recording.clash || undefined}>{recording.clash ? keyCap(recording.clash, platform) : "…"}</kbd>
    </Caps></span>;
    const shown = recording ? thing.cuts : thing.cuts.slice(0, SHOWN);
    return (
      <div key={thing.id} id={rowId(index)} role="row" aria-selected={index === at} className={`sc-row${recording ? " recording" : ""}`}
        onClick={() => {
          if (batch) return;
          if (recording) stop();
          else listen(thing);
        }}>
        <span role="gridcell" className="sc-name">
          <ItemIcon item={thing.sample} name={thing.name} platform={platform} size={28} />
          <span><b>{thing.name}</b>{thing.detail && <small>{thing.detail}</small>}</span>
          {thing.open && !batch && (searching || grouping !== "open") && <i className="run-dot" role="img" aria-label="Open now" title="Open now" />}
        </span>
        <span role="gridcell" className="sc-cuts" onClick={(event) => { if ((event.target as Element).closest("button")) event.stopPropagation(); }}>
          {shown.map((cut) => <Fragment key={`${cut.leaderId} ${cut.path.join(" ")}`}>{chip(thing, cut, recording)}{sameCut(cut, recording?.from ?? null) && waiting}</Fragment>)}
          {thing.cuts.length > shown.length && <button type="button" className="sc-more" tabIndex={tab} aria-label={`Show all ${thing.cuts.length} shortcuts for ${thing.name}`} onClick={() => listen(thing)}>+{thing.cuts.length - shown.length}</button>}
          {!recording?.from && waiting}
          {picked && lane && <span className="sc-picked"><Caps lane={lane} path={[]} platform={platform}><kbd className="kc sm empty">{keyCap(picked, platform)}</kbd></Caps>
            <button type="button" className="icon-btn" aria-label={`Skip ${thing.name}`} title="Skip" onClick={() => skip(thing.id)}><Icon name="x" /></button></span>}
          {offer && <button type="button" tabIndex={0} className="sc-offer" onClick={() => takeSuggestion(thing)}>Use <Caps lane={lane!} path={[]} platform={platform}><kbd className="kc sm empty">{keyCap(offer, platform)}</kbd></Caps>{searching && <kbd className="kc xs">Tab</kbd>}</button>}
        </span>
        <span role="gridcell" className="sc-tools" onClick={(event) => event.stopPropagation()}>
          {!live && !batch && <>
            <button type="button" className="icon-btn" tabIndex={tab} aria-label={`Add a shortcut for ${thing.name}`} title="Add a shortcut" onClick={() => listen(thing)}><Icon name="plus" /></button>
            {thing.cuts.length > 0 && <Menu label={`Actions for ${thing.name}`} className="icon-btn" align="end" floating tabIndex={tab} items={actions(thing)}><Icon name="more" /></Menu>}
          </>}
        </span>
      </div>
    );
  };

  const keepFocus = (event: ReactMouseEvent) => {
    if (event.target !== input.current) event.preventDefault();
  };
  const grouped = GROUPINGS.find(({ id }) => id === grouping)!.name;
  const count = batch ? Object.keys(batch).length : 0;
  let index = 0;

  let foot: ReactNode;
  if (live) foot = <>
    {(live.path.length > 0 || live.from) && <button type="button" tabIndex={0} className="btn ghost sm" onClick={back}>{live.path.length ? "Back" : "Remove"} <kbd className="kc xs">⌫</kbd></button>}
    <button type="button" tabIndex={0} className="btn ghost sm" onClick={stop}>Cancel <kbd className="kc xs">Esc</kbd></button>
    {best && !live.clash && <button type="button" tabIndex={0} className="btn sm" onClick={() => press(best)}>Use {keyCap(best, platform)} <kbd className="kc xs">↵</kbd></button>}
  </>;
  else if (batch) foot = <>
    <button type="button" tabIndex={0} className="btn ghost sm" onClick={() => { setBatch(null); refocus(); }}>Cancel <kbd className="kc xs">Esc</kbd></button>
    <button type="button" tabIndex={0} className="btn ink sm" onClick={keepAll}>Keep {plural(count, "key")} <kbd className="kc xs">↵</kbd></button>
  </>;
  else foot = <>
    {current && <button type="button" tabIndex={0} className="btn ghost sm" onClick={() => listen(current)}>{current.cuts.length ? "Add another shortcut" : "Add a shortcut"} <kbd className="kc xs">↵</kbd></button>}
    <button type="button" tabIndex={0} className="btn sm" onClick={onClose}>Done</button>
  </>;

  return (
    <Dialog title="Shortcuts" className="shortcuts" scrimCloses={!live && !batch} onClose={onClose} onKeyDown={onKeyDown}
      footer={<div className="sc-foot" onMouseDown={keepFocus}>
        <div role="status" className="sc-said">{!live && (batch ? "Skip any key you don't want." : said && <><span>{said.text}</span>{undone && <button type="button" tabIndex={0} className="btn sm" onClick={undo}>Undo</button>}</>)}</div>
        {foot}
      </div>}>
      <div className="sc-body" onMouseDown={keepFocus}>
        <div className="sc-top">
          <label className="search-field sc-search"><Icon name="search" />
            <input ref={input} type="search" role="combobox" data-autofocus aria-label="Search apps, or type a link or folder" placeholder="Search or type a link" autoComplete="off" spellCheck={false}
              aria-expanded="true" aria-haspopup="grid" aria-controls="shortcut-rows" aria-activedescendant={rows.length ? rowId(at) : undefined} readOnly={!!live} value={query}
              onClick={() => { if (live) stop(); }} onChange={(event) => {
                setQuery(event.target.value);
                setChosen(null);
                setBatch(null);
              }} />
          </label>
          {without.length > 1 && lane && <button type="button" tabIndex={0} className="btn ghost sm" disabled={!!live || !!batch || searching} onClick={suggestAll}>Suggest {plural(without.length, "key")}</button>}
          <Menu label={`Group by: ${grouped}`} className="btn ghost sm" align="end" floating tabIndex={0} disabled={!!live || !!batch || searching}
            items={GROUPINGS.map(({ id, name }) => ({ label: name, detail: id === grouping ? "✓" : undefined, onSelect: () => group(id) }))}>
            <span>Group<span className="sc-by"> by: {grouped}</span></span><Icon name="down" /></Menu>
        </div>
        <div id="shortcut-rows" role="grid" aria-label="Apps and shortcuts" className="sc-list">
          {sections.map((section) => (
            <div key={section.title} role="rowgroup" aria-label={section.title || (searching ? "Results" : "All apps")}>
              {section.title && <div className="sc-title">{section.title}</div>}
              {section.things.map((thing) => row(thing, index++))}
            </div>
          ))}
          {!rows.length && <p>{installed === null ? "Finding your apps…" : <>Nothing matches “{query.trim()}”. You can also type a link such as <code>github.com</code>, a folder such as <code>{platform === "windows" ? "C:\\Projects" : "~/Projects"}</code>, or <code>&gt;</code> and a command.</>}</p>}
        </div>
        {live && lane && <ShortcutRecorder rec={live} lane={lane} lanes={lanes} spare={spare} platform={platform} onLane={choose}
          onReplace={() => live.clash && settle({ ...live, clash: null }, lane, live.clash)} onMove={() => live.clash && press(live.clash)} />}
      </div>
    </Dialog>
  );
}
