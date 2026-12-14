import type { BarDisplay, BarState } from "./api";

const NAMES = ["Code", "Web", "Chat", "Notes"];

export function sampleBarState(display: BarDisplay): BarState {
  return {
    revision: 1,
    platform: "macos",
    frontApp: { pid: 1, name: "Ghostty", bundleId: null, icon: null },
    panel: null,
    display,
    workspaces: {
      managing: true,
      rows: NAMES.map((name, index) => ({
        name, displayId: display.id, focused: index === 0, showing: index === 0, windows: index < 3 ? 2 : 0,
      })),
    },
  };
}
