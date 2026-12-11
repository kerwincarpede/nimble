import { useEffect, useId, useState } from "react";
import { createPortal } from "react-dom";
import Dialog from "../app/Dialog";
import { Icon } from "../app/icons";
import { keyLabel } from "../app/keys";
import { useHost } from "../app/platform";
import { workspacePaths, suggestKey } from "../leader/triggers";
import { useLeaders } from "../leader/useLeaders";
import type { LeaderFocus } from "../leader/LeaderPage";
import { RESERVED_ITEM_KEYS } from "../leader/keymap";
import { keyText } from "../leader/menuKeys";
import { activityText, when } from "./activity";
import { workspace, type ActivityEntry, type Profile } from "./api";

export function Activity({ profileId, profileName, version, onClose }: { profileId: string; profileName: string; version: number; onClose: () => void }) {
  const [entries, setEntries] = useState<ActivityEntry[] | null>(null);
  useEffect(() => {
    let current = true;
    workspace({ kind: "activity", profileId })
      .then((next) => current && setEntries(next))
      .catch(() => current && setEntries([]));
    return () => {
      current = false;
    };
  }, [profileId, version]);
  return createPortal(
    <Dialog title="Recent runs" eyebrow={profileName} className="bench-history-dialog" onClose={onClose}>
      <div className="dlg-body" aria-live="polite">
        {entries?.length ? (
          <ol className="bench-acts">
            {entries.map((entry, index) => {
              const { text, tone } = activityText(entry);
              return (
                <li key={`${entry.at}-${index}`}>
                  <span className={`d ${tone}`} />
                  <b>{when(entry.at)}</b>
                  <span>{text}</span>
                </li>
              );
            })}
          </ol>
        ) : entries === null ? (
          <p className="bench-help">Loading recent runs…</p>
        ) : (
          <p className="bench-help">Not run yet. Launches, switches and rearranges show up here.</p>
        )}
      </div>
    </Dialog>, document.body,
  );
}

const MODE_TEXT = { activate: "launches it", switch: "switches to it", restore: "rearranges its windows" };

export function LeaderCutsSection({ profile, onShowLeader }: { profile: Profile; onShowLeader: (focus: LeaderFocus) => void }) {
  const { platform } = useHost();
  const { config, error, edit } = useLeaders();
  const problemId = useId();
  const leaders = config?.leaders ?? [];
  const paths = workspacePaths(leaders, profile.id);
  const addKey = () => {
    const leader = leaders[0];
    const key = leader && suggestKey(profile.name, [...leader.items.map((item) => item.key), ...RESERVED_ITEM_KEYS]);
    if (!leader || !key) return onShowLeader({ leaderId: leader?.id ?? null });
    const item = { type: "workspace" as const, key, autoLabel: true, label: `Launch ${profile.name}`, profileId: profile.id, mode: "activate" as const };
    edit({ leaders: leaders.map((other) => other.id === leader.id ? { ...other, items: [...other.items, item] } : other) });
    onShowLeader({ leaderId: leader.id, keys: [key] });
  };

  return (
    <section aria-label="Keys">
      <h3>Keys</h3>
      {paths.length > 0 ? <ul className="bench-keys">
        {paths.map((found) => (
          <li key={`${found.leader.id}-${found.keys.join(" ")}`}>
            <span className="bench-chord"><kbd className="kc sm">{keyLabel(found.leader.trigger.key, platform)}</kbd><span>then</span>
              {found.keys.map((key, index) => <kbd key={index} className="kc sm">{keyText(key, platform)}</kbd>)}</span>
            <span>{MODE_TEXT[found.mode]}</span>
          </li>
        ))}
      </ul> : <p className="bench-help">No key reaches this Bench yet.</p>}
      <div>{paths.length > 0
        ? <button type="button" className="btn sm" onClick={() => onShowLeader({ leaderId: paths[0].leader.id, keys: paths[0].keys })}>Show in Leader Cuts<Icon name="out" /></button>
        : <button type="button" className="btn sm" disabled={!config} aria-describedby={!config && error ? problemId : undefined} onClick={addKey}><Icon name="key" />Add a key in Leader Cuts</button>}</div>
      {!config && error && <p className="bench-help" id={problemId}>Leader Cuts couldn't load: {error}</p>}
    </section>
  );
}
