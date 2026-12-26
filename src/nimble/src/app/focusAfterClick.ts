import type { MouseEvent } from "react";

export function focusAfterClick({ currentTarget: button, detail }: MouseEvent<HTMLElement>): void {
  if (detail > 0) {
    button.dataset.clicked = "";
    const showRing = () => { delete button.dataset.clicked; };
    button.addEventListener("keydown", showRing, { once: true });
    button.addEventListener("blur", showRing, { once: true });
  }
  button.focus({ preventScroll: true });
}
