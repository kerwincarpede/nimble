const takesText = (target: EventTarget | null) =>
  (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) && !target.readOnly && !target.disabled;

export function ignoreStrayDrops(target: Window): () => void {
  const ignore = (event: DragEvent) => {
    if (event.defaultPrevented) return;
    const files = event.dataTransfer?.types.includes("Files");
    if (!files && takesText(event.target)) return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = "none";
  };
  target.addEventListener("dragover", ignore);
  target.addEventListener("drop", ignore);
  return () => {
    target.removeEventListener("dragover", ignore);
    target.removeEventListener("drop", ignore);
  };
}
