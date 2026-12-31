import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { Icon } from "../app/icons";
import { AppTile } from "../runtime/TargetFields";
import type { InstalledApp } from "../workspace/api";
import { appMatches, installedApps } from "../workspace/apps";
import { withApps } from "./draft";

const MOST_SUGGESTED = 6;

interface Props {
  id: string;
  apps: string[];
  typing: string;
  onChange: (change: { apps: string[]; typing: string }) => void;
}

const startsWith = (name: string, typed: string) => name.toLowerCase().startsWith(typed.toLowerCase());

export function AppsField({ id, apps, typing, onChange }: Props) {
  const field = useRef<HTMLInputElement>(null);
  const [installed, setInstalled] = useState<InstalledApp[]>([]);
  const [open, setOpen] = useState(false);
  const [cursor, setCursor] = useState<number | null>(null);

  const typed = typing.trim();
  const names = [...new Map(installed.map((app) => [app.name.toLowerCase(), app])).values()];
  const suggested = typed
    ? names
      .filter((app) => appMatches(app, typed) && withApps(apps, [app.name]) !== apps)
      .sort((one, other) => Number(startsWith(other.name, typed)) - Number(startsWith(one.name, typed)))
      .slice(0, MOST_SUGGESTED)
    : [];
  const exact = suggested.some(({ name }) => name.toLowerCase() === typed.toLowerCase());
  const options = suggested.length ? [...suggested.map(({ name }) => name), ...(exact ? [] : [typed])] : [];
  const shown = open && options.length > 0;
  const guess = suggested[0] && startsWith(suggested[0].name, typed) ? 0 : options.length - 1;
  const chosen = shown ? Math.min(cursor ?? guess, options.length - 1) : -1;

  useEffect(() => {
    if (chosen >= 0) document.getElementById(`${id}-${chosen}`)?.scrollIntoView?.({ block: "nearest" });
  }, [chosen, id]);

  const properName = (name: string) => names.find((app) => app.name.toLowerCase() === name.trim().toLowerCase())?.name ?? name;
  const add = (added: string[], rest = "") => {
    setCursor(null);
    onChange({ apps: withApps(apps, added.map(properName)), typing: rest });
  };
  const remove = (index: number) => {
    onChange({ apps: apps.filter((_, other) => other !== index), typing });
    field.current?.focus();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Enter" && typed && !event.metaKey && !event.ctrlKey) {
      event.preventDefault();
      add([shown ? options[chosen] : typed]);
    } else if (event.key === "Backspace" && !typing && apps.length) {
      event.preventDefault();
      remove(apps.length - 1);
    } else if (event.key === "Escape" && shown) {
      event.preventDefault();
      event.stopPropagation();
      setOpen(false);
    } else if (shown && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
      event.preventDefault();
      setCursor((chosen + (event.key === "ArrowDown" ? 1 : options.length - 1)) % options.length);
    }
  };

  return (
    <div className="field snip-apps">
      <div className="snip-apps-head">
        <label className="label" htmlFor={id}>Works in</label>
        <small id={`${id}-help`}>{apps.length || typed ? "Remove every app to use it everywhere" : "Name an app to use it only there"}</small>
      </div>
      <div className="snip-chips" onMouseDown={(event) => {
        if (event.target !== event.currentTarget) return;
        event.preventDefault();
        field.current?.focus();
      }}>
        {apps.map((app, index) => (
          <span key={app} className="snip-chip">
            <span>{app}</span>
            <button type="button" aria-label={`Remove ${app}`} title={`Remove ${app}`} onClick={() => remove(index)}><Icon name="x" /></button>
          </span>
        ))}
        <input ref={field} id={id} type="text" role="combobox" autoComplete="off" spellCheck={false} placeholder={apps.length ? "Add an app" : "Everywhere"} value={typing}
          aria-describedby={`${id}-help`} aria-expanded={shown} aria-autocomplete="list" aria-controls={`${id}-list`} aria-activedescendant={shown ? `${id}-${chosen}` : undefined}
          onKeyDown={onKeyDown}
          onFocus={() => void installedApps().then(setInstalled)}
          onBlur={() => {
            setOpen(false);
            if (typed) add([typed]);
          }}
          onChange={({ target: { value } }) => {
            setOpen(true);
            setCursor(null);
            const parts = value.split(",");
            const rest = parts.pop() ?? "";
            if (parts.length) add(parts, rest.trimStart());
            else onChange({ apps, typing: value });
          }} />
      </div>
      <div id={`${id}-list`} role="listbox" aria-label="Apps" className="snip-suggest" hidden={!shown} onMouseDown={(event) => event.preventDefault()}>
        {shown && options.map((name, index) => {
          const app = suggested[index];
          return (
            <div key={app ? `app-${name}` : "typed"} id={`${id}-${index}`} role="option" aria-selected={index === chosen} onClick={() => add([name])}>
              {app ? <AppTile name={name} app={app.app} size={18} /> : <Icon name="plus" />}
              <span>{app ? name : `Use “${typed}”`}</span>
            </div>
          );
        })}
      </div>
    </div>
  );
}
