import { Chord } from "./KeyCaps";
import type { BoundKey, StyleChanges, StyleContext } from "./keyStyles";

export default function KeyChanges({ changes, context, before, after }: { changes: StyleChanges; context: StyleContext; before?: string; after: string }) {
  const chord = (key: BoundKey, modifier?: string) =>
    <Chord chord={key.chord} command={key.command} platform={context.platform} layout={context.layout} modifier={modifier} />;
  const group = (title: string, keys: (BoundKey & { was?: BoundKey })[]) => keys.length > 0 && (
    <details key={title}>
      <summary>{keys.length} {title}</summary>
      <ul>{keys.map((key) => (
        <li key={`${key.group} ${key.chord}`}>
          <span>{key.label}{key.own && <span className="pill">Yours</span>}{key.was && key.was.label !== key.label && <small>Was {key.was.label}</small>}</span>
          <span>{key.was && key.was.chord !== key.chord && <>{chord(key.was, before)} → </>}{chord(key, after)}</span>
        </li>
      ))}</ul>
    </details>
  );
  return <div className="change-groups">{group("added", changes.added)}{group("replaced", changes.replaced)}{group("kept", changes.kept)}{group("removed", changes.removed)}</div>;
}
