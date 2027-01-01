import { useCallback, useLayoutEffect, useRef } from "react";
import { isModifierKey } from "./navigation";

const SUPER = ["MetaLeft", "MetaRight"];
const PLACES: Record<string, string> = { OSLeft: "MetaLeft", OSRight: "MetaRight" };

const placeOf = (code: string) => PLACES[code] ?? code;

type Press = Pick<KeyboardEvent, "code" | "key" | "keyCode" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

export function useHyperHeld(hyperPlace: string | null) {
  const down = useRef(new Set<string>());
  useLayoutEffect(() => {
    const held = down.current;
    const press = ({ code }: KeyboardEvent) => held.add(placeOf(code));
    const release = ({ code }: KeyboardEvent) => held.delete(placeOf(code));
    const forget = () => held.clear();
    window.addEventListener("keydown", press, true);
    window.addEventListener("keyup", release, true);
    window.addEventListener("blur", forget);
    return () => {
      window.removeEventListener("keydown", press, true);
      window.removeEventListener("keyup", release, true);
      window.removeEventListener("blur", forget);
    };
  }, []);
  const isHyperKey = useCallback((event: Press) => placeOf(event.code) === hyperPlace, [hyperPlace]);
  const withHeld = useCallback((event: Press): Press => {
    if (isHyperKey(event) || isModifierKey(event.key)) return event;
    const { code, key, keyCode, ctrlKey, altKey, shiftKey, metaKey } = event;
    const hyper = !!hyperPlace && down.current.has(hyperPlace);
    const superHeld = ctrlKey && altKey && SUPER.some((each) => down.current.has(each));
    return {
      code, key, keyCode,
      ctrlKey: ctrlKey || hyper, altKey: altKey || hyper, shiftKey: shiftKey || hyper, metaKey: metaKey || superHeld || hyper,
    };
  }, [hyperPlace, isHyperKey]);
  return { isHyperKey, withHeld };
}
