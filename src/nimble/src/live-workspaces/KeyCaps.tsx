import type { KeyLayout, Platform } from "../runtime/types";
import { chordCaps, HYPER, keyCapText, modifierCaps } from "./keyStyles";

export function Caps({ caps, size = "sm", label }: { caps: string[]; size?: "xs" | "sm"; label?: string }) {
  return (
    <span className="key-set" role={label ? "img" : undefined} aria-label={label}>
      {caps.map((cap, index) => <kbd key={`${cap}-${index}`} className={`kc ${size}`}>{cap}</kbd>)}
    </span>
  );
}

export function Chord({ chord, platform, layout, modifier, size = "xs" }: {
  chord: string;
  platform: Platform;
  layout: KeyLayout;
  modifier?: string;
  size?: "xs" | "sm";
}) {
  return <Caps caps={chordCaps(chord, platform, layout, modifier === HYPER)} size={size} />;
}

export function KeyRange({ modifiers, keys, platform, modifier }: { modifiers: string; keys: string[]; platform: Platform; modifier?: string }) {
  return <Caps caps={[...modifierCaps(modifiers, platform, modifier === HYPER), ...keys.map((key) => keyCapText(key, platform))]} size="xs" />;
}
