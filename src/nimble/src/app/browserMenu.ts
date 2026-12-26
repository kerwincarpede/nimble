const NOT_TEXT = new Set(["button", "checkbox", "color", "file", "image", "radio", "range", "reset", "submit"]);

const takesText = (target: EventTarget | null) =>
  target instanceof HTMLTextAreaElement || (target instanceof HTMLInputElement && !NOT_TEXT.has(target.type));

function onSelectedText({ clientX, clientY }: MouseEvent): boolean {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed) return false;
  return [...selection.getRangeAt(0).getClientRects()]
    .some(({ left, right, top, bottom }) => clientX >= left && clientX <= right && clientY >= top && clientY <= bottom);
}

export function hideBrowserMenu(target: Window): () => void {
  const hide = (event: MouseEvent) => {
    if (!takesText(event.target) && !onSelectedText(event)) event.preventDefault();
  };
  target.addEventListener("contextmenu", hide);
  return () => target.removeEventListener("contextmenu", hide);
}
