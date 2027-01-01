import { emit } from "@tauri-apps/api/event";
import userEvent from "@testing-library/user-event";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { useLayoutEffect } from "react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { unavailableTargets, type Platform } from "../runtime/types";
import { rememberCharacters } from "../app/keys";
import { applyCss } from "../test/css";
import { mockCommands, type CommandHandlers } from "../test/mockCommands";
import { ACTIVATE_EVENT, ERROR_EVENT } from "./api";
import { DEFAULT_MENU_SETTINGS, type MenuLook, type MenuSettings } from "./menuSettings";
import Overlay from "./Overlay";
import type { HelpMode, Leader, MenuItem } from "./types";

const slack: MenuItem = {
  type: "action",
  key: "s",
  action: { id: "slack", label: "Slack", targets: { ...unavailableTargets(), macos: { type: "app", app: { kind: "bundleId", id: "com.tinyspeck.slackmacgap" } } } },
};
const tools: MenuItem = {
  type: "submenu",
  key: "m",
  label: "Tools",
  items: [{ type: "workspace", key: "t", label: "Desk", profileId: "desk", mode: "activate" }],
};

function leaderWith(helpMode: HelpMode, changes: Partial<Leader> = {}): Leader {
  return {
    id: "main",
    name: "Main",
    trigger: { key: "MetaRight", mode: "tap", holdMs: 300 },
    helpMode,
    helpDelayMs: 2000,
    items: [slack, tools],
    ...changes,
  };
}

function open(leader: Leader, props: { revision?: string; initialPath?: string[]; platform?: Platform; settings?: MenuSettings; look?: MenuLook } = {}, handlers: CommandHandlers = {}) {
  const calls = mockCommands({ leader_request: () => null, ...handlers });
  const { unmount } = render(<Overlay leader={leader} platform={props.platform ?? "macos"} revision={props.revision} initialPath={props.initialPath} settings={props.settings} look={props.look} />);
  const menu = screen.getByRole("dialog", { name: `${leader.name} leader menu` });
  const press = (key: string) => fireEvent.keyDown(menu, { key });
  const allRequests = () => calls.filter(({ cmd }) => cmd === "leader_request").map(({ payload }) => (payload as { request: unknown }).request);
  const isReveal = (request: unknown) => (request as { kind?: string }).kind === "reveal";
  const isHandOff = (request: unknown) => (request as { kind?: string }).kind === "handOff";
  const requests = () => allRequests().filter((request) => !isReveal(request) && !isHandOff(request));
  const handOffs = () => allRequests().filter(isHandOff);
  const reveals = () => allRequests().filter(isReveal).length;
  return { menu, press, requests, handOffs, reveals, unmount };
}

const settle = () => act(async () => {});
const after = (ms: number) => act(async () => vi.advanceTimersByTime(ms));
const pathShown = () => screen.queryByRole("navigation", { name: "Menu path" });

describe("Overlay", () => {
  beforeEach(() => vi.useFakeTimers({ shouldAdvanceTime: true }));
  afterEach(() => {
    rememberCharacters();
    vi.useRealTimers();
  });

  it("names its leader, takes focus, and keeps paths and descriptions out of its first level", () => {
    const { menu } = open(leaderWith("delayed", { description: "Daily apps and windows" }));
    expect(menu).toHaveFocus();
    expect(pathShown()).not.toBeInTheDocument();
    expect(screen.getByText(/Press a key, or/)).toBeInTheDocument();
    expect(screen.queryByText("Daily apps and windows")).not.toBeInTheDocument();
  });

  it("closes on an Escape pressed as soon as the menu is on the page", async () => {
    const calls = mockCommands({ leader_request: () => null });
    function PressedAtOnce() {
      useLayoutEffect(() => {
        fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
      }, []);
      return <Overlay leader={leaderWith("always")} platform="macos" />;
    }
    render(<PressedAtOnce />);
    await after(130);
    expect(calls).toContainEqual({ cmd: "leader_request", payload: { request: { kind: "dismiss", leaveMs: 122 } } });
  });

  it("shows hints after the leader's delay, restarted by each key", () => {
    const { press } = open(leaderWith("delayed"));
    expect(screen.queryByRole("list", { name: "Options" })).not.toBeInTheDocument();
    act(() => vi.advanceTimersByTime(1500));
    press("m");
    act(() => vi.advanceTimersByTime(1500));
    expect(screen.queryByRole("list", { name: "Options" })).not.toBeInTheDocument();
    act(() => vi.advanceTimersByTime(500));
    expect(screen.getByRole("list", { name: "Options" })).toHaveTextContent("Desk");
  });

  it("comes into view only once its hints are due, or a key needs an answer", async () => {
    const { press, reveals } = open(leaderWith("delayed"));
    await settle();
    expect(reveals()).toBe(0);
    act(() => vi.advanceTimersByTime(1500));
    press("m");
    act(() => vi.advanceTimersByTime(1500));
    expect(reveals()).toBe(0);
    act(() => vi.advanceTimersByTime(500));
    expect(reveals()).toBe(1);

    const never = open(leaderWith("never", { name: "Quiet" }));
    act(() => vi.advanceTimersByTime(5000));
    expect(never.reveals()).toBe(0);
    never.press("x");
    expect(never.reveals()).toBe(1);
  });

  it("is in view at once when its hints always show", () => {
    const { reveals } = open(leaderWith("always"));
    expect(reveals()).toBe(1);
  });

  it("comes into view again for each menu and each error report", async () => {
    const { reveals } = open(leaderWith("always"));
    await settle();
    await act(() => emit(ERROR_EVENT, "Slack could not open."));
    expect(reveals()).toBe(2);
    await act(() => emit(ACTIVATE_EVENT, null));
    expect(reveals()).toBe(3);
  });

  it("shows hints at once with ? when delayed", () => {
    const { press } = open(leaderWith("delayed"));
    press("?");
    expect(screen.getByRole("list", { name: "Options" })).toHaveTextContent("Slack");
  });

  it("always shows hints when set to always", () => {
    open(leaderWith("always"));
    const options = screen.getByRole("list", { name: "Options" });
    expect(within(options).getByRole("button", { name: /Slack/ })).toBeInTheDocument();
    expect(within(options).getByRole("button", { name: /Tools/ })).toHaveTextContent("›");
  });

  it("never shows hints when set to never, even for ?", () => {
    const { press } = open(leaderWith("never"));
    press("?");
    act(() => vi.advanceTimersByTime(5000));
    expect(screen.queryByRole("list", { name: "Options" })).not.toBeInTheDocument();
    expect(screen.getByText("Press a key.")).toBeInTheDocument();
  });

  it("says when a menu is empty", () => {
    open(leaderWith("always", { items: [] }));
    expect(screen.getByText("Nothing in this menu yet.")).toBeInTheDocument();
  });

  it("enters a menu and goes back up", () => {
    const { press } = open(leaderWith("always"));
    press("m");
    expect(pathShown()).toHaveTextContent("Main›Tools");
    expect(screen.getByRole("list", { name: "Options" })).toHaveTextContent("Desk");
    press("Backspace");
    expect(pathShown()).not.toBeInTheDocument();
    press("m");
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(pathShown()).not.toBeInTheDocument();
  });

  it("opens on the path it was given", () => {
    open(leaderWith("always"), { initialPath: ["m"] });
    expect(screen.getByRole("navigation", { name: "Menu path" })).toHaveTextContent("Main›Tools");
  });

  it("takes a held key once, so it doesn't also choose from the menu it opened", () => {
    const { menu, press } = open(leaderWith("always"));
    press("m");
    fireEvent.keyDown(menu, { key: "m", repeat: true });
    expect(screen.getByRole("navigation", { name: "Menu path" })).toHaveTextContent("Main›Tools");
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
  });

  it("takes a fresh press on Linux that WebKit marks as a repeat", () => {
    const { menu } = open(leaderWith("always"), { platform: "linux" });
    fireEvent.keyDown(menu, { key: "m", code: "KeyM", repeat: true });
    expect(screen.getByRole("navigation", { name: "Menu path" })).toHaveTextContent("Main›Tools");
  });

  it("takes a key held on Linux once, until it is let go", () => {
    const { menu } = open(leaderWith("always"), { platform: "linux" });
    fireEvent.keyDown(menu, { key: "m", code: "KeyM" });
    fireEvent.keyDown(menu, { key: "m", code: "KeyM" });
    expect(screen.getByRole("navigation", { name: "Menu path" })).toHaveTextContent("Main›Tools");
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
    fireEvent.keyUp(menu, { key: "m", code: "KeyM" });
    fireEvent.keyDown(menu, { key: "m", code: "KeyM" });
    expect(screen.getByRole("status")).toHaveTextContent("No key for M");
  });

  it("forgets the keys held on Linux when the menu loses the keyboard", () => {
    const { menu } = open(leaderWith("always"), { platform: "linux" });
    fireEvent.keyDown(menu, { key: "m", code: "KeyM" });
    fireEvent.blur(window);
    fireEvent.keyDown(menu, { key: "m", code: "KeyM", repeat: true });
    expect(screen.getByRole("status")).toHaveTextContent("No key for M");
  });

  it("says when nothing is on a key, and keeps its place", () => {
    const { press } = open(leaderWith("always"), { initialPath: ["m"] });
    press("x");
    expect(screen.getByRole("status")).toHaveTextContent("No key for X");
    expect(screen.getByRole("navigation", { name: "Menu path" })).toHaveTextContent("Tools");
    act(() => vi.advanceTimersByTime(1600));
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
    press("x");
    press("Backspace");
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
  });

  it.each([["Russian", "ы", "э"], ["Greek", "σ", "ψ"], ["Hebrew", "ד", "ב"]])("runs a cut on S with a %s keyboard layout, unless a cut has the typed letter", async (_layout, typed, other) => {
    const { menu, requests } = open(leaderWith("always", { items: [{ ...slack, key: "s" }] }));
    fireEvent.keyDown(menu, { key: other, code: "KeyC" });
    expect(screen.getByRole("status")).toHaveTextContent(`No key for ${other.toUpperCase()}`);
    fireEvent.keyDown(menu, { key: typed, code: "KeyS" });
    await settle();
    expect(requests()).toEqual([expect.objectContaining({ kind: "run", keys: ["s"] })]);
    cleanup();

    const own = open(leaderWith("always", { items: [{ ...slack, key: "s" }, { ...slack, key: typed }] }));
    fireEvent.keyDown(own.menu, { key: typed, code: "KeyS" });
    await settle();
    expect(own.requests()).toEqual([expect.objectContaining({ kind: "run", keys: [typed] })]);
  });

  it("stays centred when its window changes size while the next level opens", () => {
    const wide = 600;
    const narrow = 200;
    let resizing = false;
    const size = (name: "clientWidth" | "offsetWidth", value: (element: HTMLElement) => number) =>
      vi.spyOn(HTMLElement.prototype, name, "get").mockImplementation(function (this: HTMLElement) { return value(this); });
    const canvas = size("clientWidth", () => 1000);
    const panel = size("offsetWidth", () => resizing || !pathShown() ? wide : narrow);
    const animate = vi.fn((frames: Keyframe[]) => {
      const changesSize = "width" in frames[0];
      if (changesSize) resizing = true;
      const move = { playState: "running", cancel: () => { move.playState = "idle"; if (changesSize) resizing = false; } };
      return move;
    });
    Object.defineProperty(HTMLElement.prototype, "animate", { value: animate, configurable: true, writable: true });
    try {
      const { press } = open(leaderWith("always"));
      const surface = document.querySelector<HTMLElement>(".ov-panel")!;
      expect(surface.style.left).toBe(`${(1000 - wide) / 2}px`);
      press("m");
      expect(resizing).toBe(true);
      fireEvent(window, new Event("resize"));
      expect(surface.style.left).toBe(`${(1000 - narrow) / 2}px`);
    } finally {
      canvas.mockRestore();
      panel.mockRestore();
      Reflect.deleteProperty(HTMLElement.prototype, "animate");
    }
  });

  it("shakes on an unknown key where it can animate", () => {
    const animate = vi.fn();
    Object.defineProperty(HTMLElement.prototype, "animate", { value: animate, configurable: true, writable: true });
    try {
      const { press } = open(leaderWith("delayed"));
      animate.mockClear();
      press("x");
      expect(animate).toHaveBeenCalledOnce();
    } finally {
      Reflect.deleteProperty(HTMLElement.prototype, "animate");
    }
  });

  it("ignores a modifier on its own", () => {
    const { press } = open(leaderWith("delayed"));
    press("Shift");
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
  });

  it.each([
    ["linux", "S", false, "s"],
    ["linux", "s", true, "S"],
    ["windows", "S", false, "s"],
    ["windows", "s", true, "S"],
  ] as const)("runs the %s overlay item for %s with Shift %s and Caps Lock on", (platform, key, shiftKey, expected) => {
    const { menu, requests } = open(leaderWith("always", { items: [slack, { ...slack, key: "S" }] }), { platform });
    fireEvent.keyDown(menu, { key, code: "KeyS", shiftKey, modifierCapsLock: true });
    expect(requests()).toEqual([{ kind: "run", leaderId: "main", keys: [expected], leaveMs: 180 }]);
  });

  it("runs a cut while the Option key of its leader is still down on macOS", async () => {
    rememberCharacters({ S: ["s", "S"], E: ["e", "E"], L: ["l", "L"], X: ["x", "X"], Slash: ["/", "?"] });
    const on = (key: string): MenuItem => ({ ...slack, key } as MenuItem);
    const leader = leaderWith("always", { items: [on("s"), on("e"), on("l"), on("@")] });
    const pressed = (key: string, code: string, platform: Platform = "macos") => {
      const { menu, requests, unmount } = open(leader, { platform });
      fireEvent.keyDown(menu, { key, code, altKey: true });
      const said = screen.getByRole("status").textContent;
      unmount();
      return (requests() as { keys: string[] }[])[0]?.keys ?? said;
    };
    expect(pressed("ß", "KeyS")).toEqual(["s"]);
    expect(pressed("Dead", "KeyE")).toEqual(["e"]);
    expect(pressed("@", "KeyL")).toEqual(["@"]);
    expect(pressed("≈", "KeyX")).toBe("No key for ≈");
    expect(pressed("ß", "KeyS", "windows")).toBe("No key for ß");
    rememberCharacters({ S: ["ы", "Ы"], R: ["p", "P"] });
    expect(pressed("ß", "KeyS")).toEqual(["s"]);
    expect(pressed("π", "KeyR")).toBe("No key for Π");
  });

  it.each(["macos", "windows", "linux"] as const)("runs a cut on a key that adds an accent to the next letter on %s", async (platform) => {
    onTestFinished(() => rememberCharacters());
    rememberCharacters({ Quote: ["'", "\""], Backquote: ["`", "~"] });
    const { menu, requests } = open(leaderWith("always", { items: [{ ...slack, key: "'" } as MenuItem] }), { platform });
    fireEvent.keyDown(menu, { key: "Dead", code: "Backquote" });
    expect(screen.getByRole("status")).toHaveTextContent("No key for `");
    fireEvent.keyDown(menu, { key: "Dead", code: "Quote" });
    expect(requests()).toEqual([{ kind: "run", leaderId: "main", keys: ["'"], leaveMs: 180 }]);
  });

  it("runs items on named keys, telling numpad digits from the top row", async () => {
    const named = (key: string, label: string): MenuItem => ({ ...slack, key, action: { ...slack.action, id: key, label } } as MenuItem);
    const items = [named("F5", "Refresh"), named("Numpad5", "Numpad five"), named("5", "Five"), named("Tab", "Switch"), named("Space", "Spacer"), named("/", "Search")];
    const { menu, requests } = open(leaderWith("always", { items }), { platform: "windows" });
    expect(screen.getByRole("button", { name: /Refresh/ })).toHaveTextContent("F5");
    expect(screen.getByRole("button", { name: /Numpad five/ })).toHaveTextContent("Num 5");
    await settle();
    const fire = async (key: string, code: string) => {
      fireEvent.keyDown(menu, { key, code });
      await after(180);
      await act(() => emit(ACTIVATE_EVENT, null));
    };
    await fire("F5", "F5");
    await fire("5", "Numpad5");
    await fire("5", "Digit5");
    await fire("Tab", "Tab");
    await fire(" ", "Space");
    await fire("/", "Slash");
    expect(requests().map((request) => (request as { keys: string[] }).keys)).toEqual([["F5"], ["Numpad5"], ["5"], ["Tab"], ["Space"], ["/"]]);
    fireEvent.keyDown(menu, { key: "?", code: "Slash" });
    fireEvent.keyDown(menu, { key: "7", code: "Numpad7" });
    expect(screen.getByRole("status")).toHaveTextContent("No key for Num 7");
    expect(requests()).toHaveLength(6);
  });

  it("runs a key as it goes down, and still plays the menu's exit", async () => {
    const animate = vi.fn();
    Object.defineProperty(HTMLElement.prototype, "animate", { value: animate, configurable: true, writable: true });
    try {
      const { menu, press, requests } = open(leaderWith("always"));
      animate.mockClear();
      press("s");
      const run = [{ kind: "run", leaderId: "main", keys: ["s"], leaveMs: 180 }];
      expect(requests()).toEqual(run);
      expect(screen.getByRole("button", { name: /Slack/ })).toHaveClass("pressed");
      expect(menu).toHaveAttribute("data-leaving", "fire");
      expect(animate).toHaveBeenCalledWith(
        [{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translateY(-9px) scale(.97)" }],
        expect.objectContaining({ duration: 122, delay: 58, fill: "both" }),
      );
      press("Escape");
      await after(400);
      expect(requests()).toEqual(run);
      expect(menu).toHaveAttribute("data-leaving", "fire");
    } finally {
      Reflect.deleteProperty(HTMLElement.prototype, "animate");
    }
  });

  it("shows a Bench's plate as its key goes down, then runs it while the menu leaves", async () => {
    const at = Date.now();
    const { menu, press, handOffs, requests } = open(leaderWith("always"), { initialPath: ["m"], revision: "rev-3" });
    press("t");
    expect(screen.getByRole("button", { name: /Desk/ })).toHaveClass("pressed");
    expect(menu).toHaveAttribute("data-leaving", "handoff");
    expect(requests()).toEqual([]);
    expect(handOffs()).toEqual([{ kind: "handOff", leaderId: "main", keys: ["m", "t"], revision: "rev-3", at: expect.any(Number) as number }]);
    expect((handOffs()[0] as { at: number }).at).toBeGreaterThanOrEqual(at);
    await settle();
    const run = [{ kind: "run", leaderId: "main", keys: ["m", "t"], revision: "rev-3", leaveMs: 180 }];
    expect(requests()).toEqual(run);
    await after(180);
    expect(requests()).toEqual(run);
  });

  it("shows no plate for a key that starts no Bench", () => {
    const { press, handOffs } = open(leaderWith("always"));
    press("s");
    expect(handOffs()).toEqual([]);
  });

  it("still runs a Bench whose plate could not show", async () => {
    const { press, requests } = open(leaderWith("always"), { initialPath: ["m"] }, {
      leader_request: ({ request }) => {
        if ((request as { kind: string }).kind === "handOff") throw "No bar.";
        return null;
      },
    });
    press("t");
    await settle();
    expect(requests()).toEqual([{ kind: "run", leaderId: "main", keys: ["m", "t"], leaveMs: 180 }]);
  });

  it.each([
    ["another leader key", () => emit(ACTIVATE_EVENT, null)],
    ["an error report", () => emit(ERROR_EVENT, "Slack could not open.")],
  ])("runs a pressed key once when %s takes the menu's place", async (_, interrupt) => {
    const { press, requests } = open(leaderWith("always"));
    await settle();
    press("s");
    const run = [{ kind: "run", leaderId: "main", keys: ["s"], leaveMs: 180 }];
    expect(requests()).toEqual(run);
    await act(interrupt);
    expect(requests()).toEqual(run);
    await after(400);
    expect(requests()).toEqual(run);
  });

  it("asks once to run or close, and nothing more when another menu takes its place", async () => {
    const first = open(leaderWith("always"));
    first.press("s");
    first.unmount();
    expect(first.requests()).toEqual([{ kind: "run", leaderId: "main", keys: ["s"], leaveMs: 180 }]);
    const second = open(leaderWith("always"));
    second.press("Escape");
    second.unmount();
    await after(400);
    expect(first.requests()).toHaveLength(1);
    expect(second.requests()).toEqual([{ kind: "dismiss", leaveMs: 122 }]);
  });

  it("sends the revision it opened on", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    const { requests } = open(leaderWith("always"), { revision: "rev-7" });
    await user.click(screen.getByRole("button", { name: /Slack/ }));
    expect(requests()).toEqual([{ kind: "run", leaderId: "main", keys: ["s"], revision: "rev-7", leaveMs: 180 }]);
  });

  it.each(["lively", "calm"] as const)("appears and goes at once with %s motion when the system asks for less", async (motion) => {
    vi.stubGlobal("matchMedia", (query: string) => ({ matches: query.includes("reduce"), media: query }));
    const animate = vi.fn();
    Object.defineProperty(HTMLElement.prototype, "animate", { value: animate, configurable: true, writable: true });
    try {
      const { menu, press, requests } = open(leaderWith("always"), { settings: { ...DEFAULT_MENU_SETTINGS, motion } });
      expect(menu).toHaveAttribute("data-motion", "off");
      press("m");
      press("Backspace");
      press("x");
      press("Escape");
      expect(requests()).toEqual([{ kind: "dismiss", leaveMs: 0 }]);
      expect(animate).not.toHaveBeenCalled();
    } finally {
      Reflect.deleteProperty(HTMLElement.prototype, "animate");
      vi.unstubAllGlobals();
    }
  });

  it("shows why the backend refused to run, once the menu's exit has played", async () => {
    const { menu, press } = open(leaderWith("delayed"), {}, {
      leader_request: () => {
        throw "This action isn’t set up on Linux.";
      },
    });
    press("s");
    await after(170);
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
    expect(menu).toHaveAttribute("data-leaving", "fire");
    await after(10);
    expect(screen.getByRole("status")).toHaveTextContent("This action isn’t set up on Linux.");
    expect(menu).not.toHaveAttribute("data-leaving");
  });

  it.each(["Escape", "Backspace"])("asks to close with %s at the top at once, and says how long it fades", async (key) => {
    const { menu, press, requests } = open(leaderWith("delayed"));
    press(key);
    expect(menu).toHaveAttribute("data-leaving", "close");
    expect(requests()).toEqual([{ kind: "dismiss", leaveMs: 122 }]);
    await after(122);
    expect(requests()).toHaveLength(1);
  });

  it("closes on a press beside the panel", async () => {
    const { menu, requests } = open(leaderWith("always"));
    fireEvent.pointerDown(screen.getByRole("button", { name: /Slack/ }));
    await after(122);
    expect(requests()).toEqual([]);
    fireEvent.pointerDown(menu);
    await after(122);
    expect(requests()).toEqual([{ kind: "dismiss", leaveMs: 122 }]);
  });

  it("ignores a failed dismiss", async () => {
    const { press } = open(leaderWith("delayed"), {}, {
      leader_request: () => {
        throw "gone";
      },
    });
    press("Escape");
    await after(122);
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
  });

  it("reopens read-only with the reason a run failed", async () => {
    const { press, requests } = open(leaderWith("always"), { initialPath: ["m"] });
    await settle();
    await act(() => emit(ERROR_EVENT, "Slack could not open."));
    expect(screen.getByRole("status")).toHaveTextContent("Slack could not open.");
    expect(screen.queryByRole("list", { name: "Options" })).not.toBeInTheDocument();
    expect(screen.queryByText(/Press a key, or/)).not.toBeInTheDocument();
    press("t");
    press("?");
    await act(async () => vi.advanceTimersByTime(500));
    expect(requests()).toEqual([]);
    expect(screen.getByRole("status")).toHaveTextContent("Slack could not open.");
    press("Backspace");
    await after(122);
    expect(requests()).toEqual([{ kind: "dismiss", leaveMs: 122 }]);
    await act(() => emit(ACTIVATE_EVENT, null));
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
    expect(screen.getByRole("list", { name: "Options" })).toHaveTextContent("Slack");
  });

  it("leaves a read-only report with Escape", async () => {
    const { press, requests } = open(leaderWith("delayed"));
    await settle();
    await act(() => emit(ERROR_EVENT, "No."));
    press("Escape");
    await after(122);
    expect(requests()).toEqual([{ kind: "dismiss", leaveMs: 122 }]);
  });

  it("starts over at the path each activation names", async () => {
    const { menu, press } = open(leaderWith("always"));
    await settle();
    press("x");
    menu.blur();
    await act(() => emit(ACTIVATE_EVENT, { path: ["m"] }));
    expect(menu).toHaveFocus();
    expect(screen.getByRole("navigation", { name: "Menu path" })).toHaveTextContent("Tools");
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
    await act(() => emit(ACTIVATE_EVENT, null));
    expect(pathShown()).not.toBeInTheDocument();
  });

  it.each([["Comma", "54px"], ["Backquote", "82px"], ["NumpadEnter", "82px"]])("fits %s in its stop in Transit", (key, width) => {
    const removeCss = applyCss("src/leader/overlay.css");
    const { menu } = open(leaderWith("always", { items: [slack, { ...slack, key }] }), { platform: "windows", look: { theme: { skin: "transit" } } as MenuLook });
    expect([...menu.querySelectorAll("kbd")].map((cap) => getComputedStyle(cap).width)).toEqual([width, width]);
    removeCss();
  });

  describe("glass", () => {
    const glass = (changes: Partial<MenuSettings>): MenuSettings => ({ place: "center", screen: "pointer", seeThrough: 30, roundness: 16, motion: "lively", ...changes });

    it("is as round and see-through as the settings say", () => {
      const { menu } = open(leaderWith("delayed"), { settings: glass({ roundness: 22, seeThrough: 60 }) });
      expect(menu.style.getPropertyValue("--round")).toBe("22px");
      expect(menu.style.getPropertyValue("--alpha")).toBe("0.4");
      expect(menu).toHaveAttribute("data-motion", "lively");
    });

    it("stays still and runs at once with motion off", async () => {
      const animate = vi.fn();
      Object.defineProperty(HTMLElement.prototype, "animate", { value: animate, configurable: true, writable: true });
      try {
        const { menu, press, requests } = open(leaderWith("delayed"), { settings: glass({ motion: "off" }) });
        expect(menu).toHaveAttribute("data-motion", "off");
        press("x");
        expect(animate).not.toHaveBeenCalled();
        press("s");
        expect(requests()).toEqual([{ kind: "run", leaderId: "main", keys: ["s"], leaveMs: 0 }]);
      } finally {
        Reflect.deleteProperty(HTMLElement.prototype, "animate");
      }
    });
  });

  describe("Pairs", () => {
    const many = (count: number): MenuItem[] => Array.from({ length: count }, (_, at) => ({ type: "workspace", key: `F${at + 1}`, label: `Desk ${at + 1}`, profileId: "desk", mode: "activate" }));
    const columns = (menu: HTMLElement) => [...menu.querySelectorAll(".ov-column")].map((column) => column.querySelectorAll("button").length);

    it.each([[1, [1]], [5, [5]], [6, [3, 3]], [9, [5, 4]], [34, [17, 17]]])("sets %i keys in balanced columns", (count, sizes) => {
      expect(columns(open(leaderWith("always", { items: many(count) })).menu)).toEqual(sizes);
    });

    it.each(["monolith", "ember", "halo", "capsule", "overdrive", "orchid", "folio", "transit", "tide"])("wears the %s bar's theme", (skin) => {
      const { menu } = open(leaderWith("always"), { look: { theme: { skin, dark: { accent: "#123456" } } } });
      expect(menu).toHaveClass(`sk-${skin}`);
      expect(menu.style.getPropertyValue("--theme-dark-accent")).toBe("#123456");
      expect(menu.style.getPropertyValue("--round")).toMatch(/^\d+px$/);
      expect(menu.querySelector(".ov-rim") !== null).toBe(skin === "halo");
    });

    it("keeps its panel size while hidden keys wait, and reveals them in place", () => {
      const { menu, press } = open(leaderWith("delayed"));
      const keys = menu.querySelector(".ov-keys")!;
      expect(keys).toHaveAttribute("inert");
      press("?");
      expect(menu.querySelector(".ov-keys")).toBe(keys);
      expect(keys).not.toHaveAttribute("inert");
    });

    it("returns to the keys that were in view when a submenu closes", () => {
      const { menu, press } = open(leaderWith("always", { items: [...many(30), tools] }));
      menu.querySelector(".ov-keys")!.scrollTop = 120;
      press("m");
      expect(menu.querySelector(".ov-keys")!.scrollTop).toBe(0);
      press("Backspace");
      expect(menu.querySelector(".ov-keys")!.scrollTop).toBe(120);
    });

    it("says why a run failed in a panel of its own, whole", async () => {
      const reason = "Couldn't start code: No such file or directory (os error 2)\nTried /usr/local/bin/code.";
      const { requests } = open(leaderWith("always"));
      await settle();
      await act(() => emit(ERROR_EVENT, reason));
      expect(screen.getByRole("status").textContent).toBe(reason);
      fireEvent.click(screen.getByRole("button", { name: /Close/ }));
      await after(122);
      expect(requests()).toEqual([{ kind: "dismiss", leaveMs: 122 }]);
    });
  });
});
