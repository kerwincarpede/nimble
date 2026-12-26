export function focusClickedButtons(target: Window): () => void {
  let press: MouseEvent | null = null;
  const pressed = (event: MouseEvent) => { press = event.button === 0 ? event : null; };
  const released = () => {
    const button = press && !press.defaultPrevented && press.target instanceof Element ? press.target.closest("button") : null;
    press = null;
    if (button && document.activeElement !== button) button.focus({ preventScroll: true });
  };
  const cancelled = () => { press = null; };
  target.addEventListener("mousedown", pressed, true);
  target.addEventListener("pointerup", released, true);
  target.addEventListener("pointercancel", cancelled, true);
  return () => {
    target.removeEventListener("mousedown", pressed, true);
    target.removeEventListener("pointerup", released, true);
    target.removeEventListener("pointercancel", cancelled, true);
  };
}
