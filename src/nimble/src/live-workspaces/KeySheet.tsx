import { useState } from "react";
import Dialog from "../app/Dialog";
import { Icon } from "../app/icons";
import type { KeyLayout, Platform } from "../runtime/types";
import { labelOf } from "../leader/keymap";
import { keyCap } from "../leader/menuKeys";
import { triggerPhrase } from "../leader/triggers";
import type { Leader } from "../leader/types";
import { Caps } from "./KeyCaps";
import { chordCaps, GROUPS, HYPER, type BoundKey } from "./keyStyles";
import "./keyStyles.css";

const SPOKEN: Record<string, string> = { "⌥": "Option", "⌃": "Control", "⌘": "Command", "⇧": "Shift", "⌫": "Backspace", "↩": "Enter" };

export default function KeySheet({ bound, leaders, platform, layout, modifier, note, onClose }: {
  bound: BoundKey[];
  leaders: Leader[];
  platform: Platform;
  layout: KeyLayout;
  modifier?: string;
  note?: string;
  onClose: () => void;
}) {
  const [query, setQuery] = useState("");
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const matches = (...texts: string[]) => {
    const text = texts.join(" ").toLowerCase();
    return words.every((word) => text.includes(word));
  };
  const hyper = modifier === HYPER;
  const spoken = (caps: string[]) => [caps.join(" "), caps.join("+"), caps.join(""), ...caps.map((cap) => SPOKEN[cap] ?? "")].join(" ");
  const entry = bound.find((key) => key.command === "service");
  const groups = GROUPS.map((group) => ({
    group,
    rows: bound.filter((key) => key.group === group).map((key) => ({ key, caps: chordCaps(key.chord, platform, layout, hyper) }))
      .filter(({ key, caps }) => matches(group, key.label, spoken(caps), key.own ? "yours" : "")),
  })).filter(({ rows }) => rows.length);
  const menus = leaders.filter(({ trigger }) => trigger.key || trigger.mode === "hyper").map((leader) => {
    const phrase = triggerPhrase(leader.trigger, platform);
    const open = { name: `Open the ${leader.name} menu`, keys: phrase };
    const items = leader.items.map((item) => ({ name: labelOf(item), keys: `${phrase} then ${keyCap(item.key, platform)}` }));
    return { leader, rows: [open, ...items].filter(({ name, keys }) => matches(leader.name, "leader", name, keys)) };
  }).filter(({ rows }) => rows.length);
  const empty = !groups.length && !menus.length;
  return (
    <Dialog title="Your keys" className="key-sheet" onClose={onClose} footer={<small>{note ?? "Every key Nimble uses. Change them in Workspaces → Keys and Leader Cuts."}</small>}>
      <div className="key-search"><label className="search-field">
        <Icon name="search" />
        <input type="search" data-autofocus aria-label="Find a key or action" placeholder="Find a key or action" value={query} onChange={(event) => setQuery(event.target.value)} />
      </label></div>
      <div className="dlg-body">
        {empty ? <p role="status">{words.length ? "No keys match. Try a different action or key." : "You haven’t set any keys yet."}</p> : (
          <div className="key-columns">
            {groups.map(({ group, rows }) => (
              <section key={group} aria-label={group}>
                <h3>{group}</h3>
                {group === "Service mode" && entry && <p><Caps size="xs" caps={chordCaps(entry.chord, platform, layout, hyper)} /> <small>first. Only the resize keys stay in this mode.</small></p>}
                <ul>{rows.map(({ key, caps }) => (
                  <li key={`${key.chord} ${key.command}`}><span>{key.label}{key.own && <span className="pill">Yours</span>}</span><Caps size="xs" caps={caps} /></li>
                ))}</ul>
              </section>
            ))}
            {menus.map(({ leader, rows }) => (
              <section key={leader.id} aria-label={leader.name}>
                <h3>{leader.name}</h3>
                <ul>{rows.map(({ name, keys }) => <li key={name + keys}><span>{name}</span><kbd className="kc xs">{keys}</kbd></li>)}</ul>
              </section>
            ))}
          </div>
        )}
      </div>
    </Dialog>
  );
}
