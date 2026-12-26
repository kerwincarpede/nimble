let pressed: HTMLElement | null = null;
let withPointer = false;

window.addEventListener("pointerdown", (event) => {
  pressed = event.target instanceof Element ? event.target.closest<HTMLElement>("button, a, summary, input, select, textarea") : null;
  withPointer = true;
}, true);
window.addEventListener("keydown", () => { withPointer = false; }, true);

export function controlInUse(): HTMLElement | null {
  const active = document.activeElement as HTMLElement | null;
  if (pressed && active?.contains(pressed)) return pressed;
  return active === document.body ? null : active;
}

export function focusQuietly(element: HTMLElement | null | undefined) {
  const typed = element?.matches("input, select, textarea");
  element?.focus(withPointer && !typed ? { preventScroll: true, focusVisible: false } as FocusOptions : { preventScroll: true });
}
