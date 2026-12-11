const PAGE_CLASSES: Record<string, string> = {
  bar: "workspace-bar-window",
  dropzone: "dropzone-window",
  highlight: "highlight-window",
  "zone-overlay": "zone-overlay-window",
};

const DARK_PAGES = new Set(["bar", "zone-overlay"]);

export function clearPage(which: string | null, root: HTMLElement = document.documentElement) {
  const name = which && PAGE_CLASSES[which];
  if (!name) return;
  root.classList.add(name);
  if (DARK_PAGES.has(which)) root.dataset.theme = "dark";
}
