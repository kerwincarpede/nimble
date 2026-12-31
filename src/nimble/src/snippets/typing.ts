function type(field: HTMLTextAreaElement, start: number, end: number, text: string) {
  field.focus();
  field.setSelectionRange(start, end);
  if (document.execCommand?.(text ? "insertText" : "delete", false, text)) return;
  field.setRangeText(text, start, end, "end");
  field.dispatchEvent(new Event("input", { bubbles: true }));
}

export function rewrite(field: HTMLTextAreaElement, next: string, caret: number) {
  const now = field.value;
  if (now !== next) {
    const shorter = Math.min(now.length, next.length);
    let start = 0;
    while (start < shorter && now[start] === next[start]) start += 1;
    let kept = 0;
    while (kept < shorter - start && now[now.length - 1 - kept] === next[next.length - 1 - kept]) kept += 1;
    type(field, start, now.length - kept, next.slice(start, next.length - kept));
  }
  field.focus();
  field.setSelectionRange(caret, caret);
}
