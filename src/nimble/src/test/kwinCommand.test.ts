import { describe, expect, it } from "vitest";
import command from "../../src-tauri/src/wayland/kwin/command.js?raw";
import shared from "../../src-tauri/src/wayland/kwin/shared.js?raw";

type Step = { id: number; minimised?: boolean };

const window = (id: number, transientFor: object | null = null) => ({
  internalId: `{${id.toString(16).padStart(8, "0")}}`,
  managed: true,
  minimized: false,
  modal: Boolean(transientFor),
  transientFor,
  frameGeometry: { x: 0, y: 0, width: 400, height: 300 },
  desktops: [],
  activities: [],
});

const run = (windows: object[], steps: Step[]) => {
  const workspace = { windowList: () => windows, activeWindow: null, cursorPos: { x: 0, y: 0 }, screens: [], screenOrder: [] };
  const nimble = { name: "", path: "", interface: "", token: "", pid: 1 };
  new Function("workspace", "nimble", "steps", "callDBus", `${shared}\n${command}`)(workspace, nimble, steps, () => {});
};

describe("the KWin script", () => {
  it("minimises and shows a modal dialog with the window it belongs to", () => {
    const editor = window(1);
    const saveAs = window(2, editor);
    const question = window(3, saveAs);
    const other = window(4);
    const otherDialog = window(5, other);
    const windows = [editor, saveAs, question, other, otherDialog];
    const minimised = () => windows.map((own) => own.minimized);

    run(windows, [{ id: 1, minimised: true }]);
    expect(minimised()).toEqual([true, true, true, false, false]);
    run(windows, [{ id: 1, minimised: false }]);
    expect(minimised()).toEqual([false, false, false, false, false]);
  });
});
