import { useState } from "react";
import { Icon } from "../app/icons";
import { chordId } from "./keyBindings";
import DemoDesktop from "./DemoDesktop";
import KeyboardView from "./KeyboardView";
import { Caps, Chord } from "./KeyCaps";
import {
  directionKeys, HYPER, joinChord, keyCapText, modifierCaps, previewRows, shownDirections,
  type BoundKey, type StyleChoice, type StyleContext, type StylePlan,
} from "./keyStyles";
import { useDemo } from "./useDemo";

const ARROWS = { left: "←", down: "↓", up: "↑", right: "→" } as const;

export function DirectionKeys({ choice, plan, context, pressed, onPress, large = false, plus = large, move = false }: {
  choice: StyleChoice;
  plan: StylePlan;
  context: StyleContext;
  pressed: string | null;
  onPress: (key: BoundKey) => void;
  large?: boolean;
  plus?: boolean;
  move?: boolean;
}) {
  const { platform } = context;
  const keys = directionKeys(choice.style, context);
  const snap = choice.style === "snap";
  const verb = snap ? "Snap" : move ? "Move" : "Focus";
  const found = shownDirections(choice.style).map((direction) => {
    const command = snap ? { left: "snap left", down: "snap bottom", up: "snap top", right: "snap right" }[direction] : `${move ? "move" : "focus"} ${direction}`;
    return { direction, cap: keyCapText(keys[direction], platform), key: plan.bound.find((key) => !key.own && key.command === command) };
  });
  const first = found.find(({ key }) => key)?.key?.chord ?? joinChord(choice.modifier, "X");
  const held = modifierCaps(first.split("+").slice(0, -1).join("+"), platform, choice.modifier === HYPER);
  return (
    <div className={`direction-keys${large ? " large" : ""}`}>
      <Caps caps={held} />
      {plus && <span aria-hidden="true">+</span>}
      {found.map(({ direction, cap, key }) => {
        if (!key) return <kbd key={direction} className="kc sm lost" title="Skipped">{cap}</kbd>;
        return (
          <button key={direction} type="button" className={`kc${large ? "" : " sm"}${pressed && chordId(pressed) === chordId(key.chord) ? " press" : ""}`} aria-label={`${verb} ${direction} with ${held.join(" ")} ${cap}`} onClick={() => onPress(key)}>
            {cap}{large && /^[A-Z]$/.test(cap) && <small aria-hidden="true">{ARROWS[direction]}</small>}
          </button>
        );
      })}
    </div>
  );
}

export function KeyRows({ choice, plan, context }: { choice: StyleChoice; plan: StylePlan; context: StyleContext }) {
  return previewRows(choice, plan.bound, context).map(({ name, caps }) => (
    <div key={name} className="key-row">
      <span>{name}</span>
      {caps ? <Caps caps={caps} size="xs" /> : <span className="pill warn">Skipped</span>}
    </div>
  ));
}

export default function StylePreview({ choice, plan, context, live = true, onAllKeys }: {
  choice: StyleChoice;
  plan: StylePlan;
  context: StyleContext;
  live?: boolean;
  onAllKeys?: () => void;
}) {
  const [keyboard, setKeyboard] = useState(false);
  const { state, press } = useDemo(choice.style, plan.bound, context.workspaces, live && !keyboard);
  return (
    <div className="style-preview">
      {keyboard ? <KeyboardView plan={plan} modifier={choice.modifier} platform={context.platform} layout={context.layout} /> : (
        <div className="style-demo">
          <DemoDesktop {...state} workspaces={choice.style === "snap" ? [] : context.workspaces} labels={context.labels} />
          <div className="style-keys">
            <div className="key-row">
              <span>{choice.style === "snap" ? "Snap to a half" : choice.style === "scrolling" ? "Focus a column" : "Focus a window"}</span>
              <DirectionKeys plus choice={choice} plan={plan} context={context} pressed={state.pressed} onPress={press} />
            </div>
            <KeyRows choice={choice} plan={plan} context={context} />
            <small role="status">{state.said || "Click a direction key, or press the shortcut."}</small>
          </div>
        </div>
      )}
      <div className="style-actions">
        <SkippedKeys plan={plan} context={context} modifier={choice.modifier} />
        <button type="button" className="btn ghost sm" onClick={() => setKeyboard(!keyboard)}>
          <Icon name={keyboard ? "tiles" : "key"} />{keyboard ? "Show on a desktop" : "Show on a keyboard"}
        </button>
        {onAllKeys && <button type="button" className="btn ghost sm" onClick={onAllKeys}>See all keys</button>}
      </div>
    </div>
  );
}

export function SkippedKeys({ plan, context, modifier }: { plan: StylePlan; context: StyleContext; modifier: string }) {
  const skipped = plan.skipped.filter((key) => key.group !== "Service mode");
  if (!skipped.length) return <span />;
  return (
    <details className="skipped-keys">
      <summary>{skipped.length === 1 ? "1 key skipped" : `${skipped.length} keys skipped`}</summary>
      <ul>{skipped.map((key) => (
        <li key={key.chord + key.command}>
          <span>{key.label}<small>{key.reason}</small></span>
          <Chord chord={key.chord} command={key.command} platform={context.platform} layout={context.layout} modifier={modifier} />
        </li>
      ))}</ul>
    </details>
  );
}
