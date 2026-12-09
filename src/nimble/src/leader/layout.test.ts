import { describe, expect, it } from "vitest";
import { PLATFORMS } from "../runtime/types";
import { KEYBOARDS, LAYOUT_SIZE, defaultKeyboard, keyboardBoard, keyboardFor, keyboardLayout, triggerCode } from "./layout";
import { menuKeyProblem } from "./menuKeys";

describe("keyboardLayout", () => {
  it.each(PLATFORMS)("places every key once, inside the board and apart from the others on %s", (platform) => {
    const slots = keyboardLayout(platform);
    expect(new Set(slots.map((slot) => slot.code)).size).toBe(slots.length);
    const keys = slots.flatMap((slot) => (slot.key ? [slot.key] : []));
    expect(new Set(keys).size).toBe(keys.length);
    for (const key of keys) expect(menuKeyProblem(key)).toBeNull();
    for (const slot of slots) {
      expect(slot.x + slot.w).toBeLessThanOrEqual(LAYOUT_SIZE.width);
      expect(slot.y + slot.h).toBeLessThanOrEqual(LAYOUT_SIZE.height);
    }
    for (const [i, a] of slots.entries()) {
      for (const b of slots.slice(i + 1)) {
        const overlap = a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
        expect(overlap, `${a.code} and ${b.code}`).toBe(false);
      }
    }
  });

  it("keeps Escape and Backspace and leaves modifiers out of menus", () => {
    const slots = keyboardLayout("linux");
    const find = (code: string) => slots.find((slot) => slot.code === code);
    expect(find("Escape")).toMatchObject({ key: null, reserved: "Close", zone: "function" });
    expect(find("Backspace")).toMatchObject({ key: null, reserved: "Back" });
    expect(find("CapsLock")?.key).toBeNull();
    expect(find("MetaLeft")).toMatchObject({ key: null, cap: "Super" });
    expect(find("Numpad5")).toMatchObject({ key: "Numpad5", cap: "5", zone: "numpad" });
    expect(find("Digit5")).toMatchObject({ key: "5", zone: "typing" });
    expect(find("Slash")?.key).toBe("/");
    expect(find("NumpadAdd")).toMatchObject({ x: 21.5, y: 2.5, h: 2 });
    expect(find("NumpadEqual")).toBeUndefined();
    expect(find("F16")).toBeUndefined();
  });

  it("follows the Mac's bottom row and extra keys", () => {
    const slots = keyboardLayout("macos");
    const find = (code: string) => slots.find((slot) => slot.code === code);
    expect(find("AltLeft")!.x).toBeLessThan(find("MetaLeft")!.x);
    expect(find("F13")?.key).toBe("F13");
    expect(find("Insert")).toBeUndefined();
    expect(find("NumLock")?.cap).toBe("clear");
    const at = (code: string) => [find(code)?.x, find(code)?.y, find(code)?.h];
    expect(at("NumpadEqual")).toEqual([19.5, 1.5, 1]);
    expect(at("NumpadDivide")).toEqual([20.5, 1.5, 1]);
    expect(at("NumpadMultiply")).toEqual([21.5, 1.5, 1]);
    expect(at("NumpadSubtract")).toEqual([21.5, 2.5, 1]);
    expect(at("NumpadAdd")).toEqual([21.5, 3.5, 1]);
    expect(at("NumpadEnter")).toEqual([21.5, 4.5, 2]);
    expect(find("NumpadEqual")?.key).toBe("NumpadEqual");
    expect([16, 17, 18, 19].map((n) => at(`F${n}`))).toEqual([[18.5, 0, 1], [19.5, 0, 1], [20.5, 0, 1], [21.5, 0, 1]]);
    expect(find("F16")?.key).toBe("F16");
    expect(find("Delete")?.cap).toBe("⌦");
  });
});

describe("keyboardBoard", () => {
  const boards = PLATFORMS.flatMap((platform) => KEYBOARDS[platform].map(({ id }) => [platform, id] as const));

  it.each(boards)("places every key once, inside the board and apart from the others on %s %s", (platform, keyboard) => {
    const { slots, width, height } = keyboardBoard(platform, keyboard);
    expect(new Set(slots.map((slot) => slot.code)).size).toBe(slots.length);
    const keys = slots.flatMap((slot) => (slot.key ? [slot.key] : []));
    expect(new Set(keys).size).toBe(keys.length);
    for (const key of keys) expect(menuKeyProblem(key)).toBeNull();
    for (const slot of slots) {
      expect(slot.x + slot.w).toBeLessThanOrEqual(width);
      expect(slot.y + slot.h).toBeLessThanOrEqual(height);
    }
    expect(Math.max(...slots.map((slot) => slot.x + slot.w))).toBe(width);
    for (const [i, a] of slots.entries()) {
      for (const b of slots.slice(i + 1)) {
        const overlap = a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
        expect(overlap, `${a.code} and ${b.code}`).toBe(false);
      }
    }
    expect(slots.find((slot) => slot.code === "Escape")).toMatchObject({ key: null, reserved: "Close" });
    expect(slots.find((slot) => slot.code === "Backspace")).toMatchObject({ key: null, reserved: "Back" });
  });

  it("offers Apple and generic keyboards on macOS and generic sizes everywhere, full size by default", () => {
    const generic = ["60%", "65%", "75%", "Tenkeyless (80%)", "96%", "Full size (100%)"];
    expect(KEYBOARDS.macos.map(({ name }) => name)).toEqual(["MacBook keyboard", "Magic Keyboard", "Magic Keyboard with Numeric Keypad", ...generic]);
    expect(KEYBOARDS.macos.map(({ group }) => group)).toEqual(["Apple", "Apple", "Apple", ...generic.map(() => "Generic")]);
    expect(KEYBOARDS.windows.map(({ name }) => name)).toEqual(["Laptop", ...generic]);
    expect(KEYBOARDS.linux.map(({ id }) => id)).toEqual(["laptop", "sixty", "sixty-five", "seventy-five", "tenkeyless", "ninety-six", "full"]);
    expect(KEYBOARDS.windows.every(({ group }) => group === undefined)).toBe(true);
    expect(KEYBOARDS.macos.slice(0, 3).map(({ short }) => short)).toEqual([undefined, undefined, "Magic Keyboard + Keypad"]);
    expect(keyboardFor("macos", "tenkeyless")).toBe("tenkeyless");
    expect(defaultKeyboard("macos")).toBe("magic-numpad");
    expect(defaultKeyboard("linux")).toBe("full");
    expect(keyboardFor("macos", "magic")).toBe("magic");
    expect(keyboardFor("macos", "laptop")).toBe("magic-numpad");
    expect(keyboardFor("windows", null)).toBe("full");
    expect(keyboardFor("windows", "nonsense")).toBe("full");
    for (const platform of PLATFORMS) expect(keyboardBoard(platform, defaultKeyboard(platform))).toEqual({ slots: keyboardLayout(platform), ...LAYOUT_SIZE });
  });

  it("lays out a MacBook with Touch ID, a short function row and half-height arrows", () => {
    const { slots, width } = keyboardBoard("macos", "macbook");
    const find = (code: string) => slots.find((slot) => slot.code === code);
    expect(width).toBe(15);
    expect(find("TouchID")).toMatchObject({ key: null, cap: "Touch ID", x: 13.5 });
    expect(find("F1")?.h).toBeLessThan(1);
    expect(find("Fn")).toMatchObject({ x: 0, cap: "fn" });
    expect(find("ArrowUp")?.h).toBe(0.5);
    expect(find("ArrowDown")?.x).toBe(find("ArrowUp")?.x);
    for (const code of ["Home", "Delete", "ControlRight", "NumpadEnter", "F13"]) expect(find(code), code).toBeUndefined();
  });

  it("drops the numpad from a Magic Keyboard and a tenkeyless one", () => {
    const magic = keyboardBoard("macos", "magic");
    expect(magic.width).toBe(18.25);
    expect(magic.slots.some((slot) => slot.zone === "numpad")).toBe(false);
    expect(magic.slots.find((slot) => slot.code === "F13")?.key).toBe("F13");
    const tenkeyless = keyboardBoard("windows", "tenkeyless");
    expect(tenkeyless.slots.some((slot) => slot.zone === "numpad")).toBe(false);
    expect(tenkeyless.slots.find((slot) => slot.code === "Insert")?.key).toBe("Insert");
  });

  it.each(["sixty", "sixty-five"] as const)("puts a reserved Esc where ` sits on a %s board", (keyboard) => {
    for (const platform of PLATFORMS) {
      const { slots, height } = keyboardBoard(platform, keyboard);
      expect(height).toBe(5);
      expect(slots.find((slot) => slot.code === "Escape")).toMatchObject({ x: 0, y: 0, key: null, reserved: "Close" });
      expect(slots.find((slot) => slot.code === "Backquote")).toBeUndefined();
      expect(slots.some((slot) => slot.zone === "function" || slot.zone === "numpad")).toBe(false);
    }
    expect(keyboardBoard("linux", "sixty").slots.some((slot) => slot.code.startsWith("Arrow"))).toBe(false);
    expect(keyboardBoard("linux", "sixty-five").slots.find((slot) => slot.code === "ArrowUp")).toMatchObject({ x: 14, y: 3 });
  });

  it("uses this platform's modifier caps on generic boards", () => {
    const mac = keyboardBoard("macos", "tenkeyless").slots;
    expect(mac.find((slot) => slot.code === "MetaLeft")?.cap).toBe("⌘");
    expect(mac.find((slot) => slot.code === "Insert")?.key).toBe("Insert");
    expect(mac.find((slot) => slot.code === "F13")).toBeUndefined();
    expect(keyboardBoard("windows", "sixty").slots.find((slot) => slot.code === "MetaLeft")?.cap).toBe("Win");
    expect(keyboardBoard("macos", "full").slots.find((slot) => slot.code === "NumLock")?.cap).toBe("Num");
    expect(keyboardBoard("linux", "ninety-six").slots.filter((slot) => slot.zone === "numpad")).toHaveLength(17);
  });

  it("puts Insert and Delete at the end of a PC laptop's function row", () => {
    const { slots } = keyboardBoard("windows", "laptop");
    const find = (code: string) => slots.find((slot) => slot.code === code);
    expect(find("Insert")).toMatchObject({ key: "Insert", y: 0, x: 13 });
    expect(find("Delete")).toMatchObject({ key: "Delete", y: 0, x: 14 });
    expect(find("MetaLeft")?.cap).toBe("Win");
    expect(find("Home")).toBeUndefined();
    expect(find("TouchID")).toBeUndefined();
  });
});

describe("triggerCode", () => {
  it("finds the physical key a trigger ends on", () => {
    expect(triggerCode("Tab")).toBe("Tab");
    expect(triggerCode("MetaRight")).toBe("MetaRight");
    expect(triggerCode("Control+Alt+Space")).toBe("Space");
    expect(triggerCode("Ctrl+Option+k")).toBe("KeyK");
    expect(triggerCode("Super+1")).toBe("Digit1");
    expect(triggerCode("")).toBe("");
  });
});
