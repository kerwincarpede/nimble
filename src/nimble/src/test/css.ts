import { readFileSync } from "node:fs";

export function readCss(file: string): string {
  const checkedOut = readFileSync(file, "utf8");
  return checkedOut.replace(/\r\n/g, "\n");
}

export function applyCss(...files: string[]): () => void {
  const style = document.createElement("style");
  style.textContent = files.map(readCss).join("\n");
  document.head.append(style);
  return () => style.remove();
}
