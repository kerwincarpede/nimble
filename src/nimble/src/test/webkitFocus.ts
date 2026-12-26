export function leaveClickedButtonsUnfocused(): () => void {
  const focusInstead = (event: MouseEvent) => {
    const button = event.target instanceof Element ? event.target.closest("button") : null;
    if (!button || event.defaultPrevented) return;
    event.preventDefault();
    Object.defineProperty(event, "defaultPrevented", { value: false });
    const around = button.parentElement?.closest<HTMLElement>("[tabindex]");
    if (around) around.focus();
    else if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  };
  window.addEventListener("mousedown", focusInstead);
  return () => window.removeEventListener("mousedown", focusInstead);
}
