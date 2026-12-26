const typesText = (target: EventTarget | null) =>
  (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) && !target.readOnly;

export function leaveComposingKeysToInputMethod(target: Window): () => void {
  const hold = (event: KeyboardEvent) => {
    const confirms = event.keyCode === 229 && (event.key === "Enter" || event.key === "Escape");
    if (typesText(event.target) && (event.isComposing || confirms)) event.stopImmediatePropagation();
  };
  target.addEventListener("keydown", hold, true);
  return () => target.removeEventListener("keydown", hold, true);
}
