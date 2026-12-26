import { emit } from "@tauri-apps/api/event";
import { act, render, renderHook, screen, waitFor } from "@testing-library/react";
import { useRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { readCss } from "../test/css";
import { mockCommands } from "../test/mockCommands";
import { followReducedMotion, REDUCED_MOTION_EVENT, reducedMotion, useFlip, useReducedMotion } from "./motion";

function List({ order }: { order: string[] }) {
  const ref = useRef<HTMLUListElement>(null);
  useFlip(ref, order.join());
  return (
    <ul ref={ref}>
      {order.map((k) => (
        <li key={k} data-k={k}>{k}</li>
      ))}
    </ul>
  );
}

function rect(top: number): DOMRect {
  return { top, left: 0, right: 0, bottom: 0, width: 0, height: 0, x: 0, y: top, toJSON: () => ({}) };
}

function matchMedia(matches: boolean) {
  return vi.fn().mockReturnValue({ matches });
}

describe("reducedMotion", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("is false without matchMedia", () => {
    vi.stubGlobal("matchMedia", undefined);
    expect(reducedMotion()).toBe(false);
  });

  it("follows the system setting", () => {
    vi.stubGlobal("matchMedia", matchMedia(true));
    expect(reducedMotion()).toBe(true);
    vi.stubGlobal("matchMedia", matchMedia(false));
    expect(reducedMotion()).toBe(false);
  });
});

describe("followReducedMotion", () => {
  const QUERY = "(prefers-reduced-motion: reduce)";
  let stop = () => {};
  let removeStyles: (() => void)[] = [];
  afterEach(() => {
    stop();
    for (const remove of removeStyles) remove();
    removeStyles = [];
    vi.unstubAllGlobals();
  });

  function addStyles() {
    const style = document.createElement("style");
    style.textContent = `.moves { transition: opacity 1s; } @media ${QUERY} { .moves { transition: none; } } @media (min-width: 1px) { .moves { color: red; } }`;
    document.head.append(style);
    removeStyles.push(() => style.remove());
    return () => [...style.sheet!.cssRules].slice(1).map((rule) => (rule as CSSMediaRule).media.mediaText);
  }

  function Page() {
    return <p>{useReducedMotion() ? "still" : "moving"}</p>;
  }

  it("turns motion off and on without a reload when Nimble says the setting changed", async () => {
    vi.stubGlobal("matchMedia", matchMedia(false));
    mockCommands({ reduced_motion: () => false });
    const queries = addStyles();
    render(<Page />);
    act(() => { stop = followReducedMotion(); });
    await waitFor(() => expect(queries()).toEqual(["not all", "(min-width: 1px)"]));
    expect(screen.getByText("moving")).toBeVisible();

    await act(() => emit(REDUCED_MOTION_EVENT, true));
    expect(screen.getByText("still")).toBeVisible();
    expect(reducedMotion()).toBe(true);
    expect(queries()).toEqual(["all", "(min-width: 1px)"]);

    await act(() => emit(REDUCED_MOTION_EVENT, false));
    expect(screen.getByText("moving")).toBeVisible();
    expect(reducedMotion()).toBe(false);
    expect(queries()).toEqual(["not all", "(min-width: 1px)"]);
  });

  it("starts from Nimble's answer when the web view's own is out of date, also in styles that load later", async () => {
    vi.stubGlobal("matchMedia", matchMedia(true));
    mockCommands({ reduced_motion: () => false });
    render(<Page />);
    expect(screen.getByText("still")).toBeVisible();
    act(() => { stop = followReducedMotion(); });
    expect(await screen.findByText("moving")).toBeVisible();
    const queries = addStyles();
    document.head.lastElementChild!.dispatchEvent(new Event("load"));
    expect(queries()).toEqual(["not all", "(min-width: 1px)"]);
  });

  it("keeps a change that arrives before the first answer", async () => {
    let answer: (reduced: boolean) => void = () => {};
    const asked = new Promise<boolean>((resolve) => { answer = resolve; });
    const calls = mockCommands({ reduced_motion: () => asked });
    render(<Page />);
    act(() => { stop = followReducedMotion(); });
    await waitFor(() => expect(calls.some(({ cmd }) => cmd === "reduced_motion")).toBe(true));
    await act(() => emit(REDUCED_MOTION_EVENT, true));
    await act(async () => answer(false));
    expect(screen.getByText("still")).toBeVisible();
  });

  it("leaves other systems to the media query", async () => {
    vi.stubGlobal("matchMedia", matchMedia(true));
    const calls = mockCommands({ reduced_motion: () => null });
    const queries = addStyles();
    act(() => { stop = followReducedMotion(); });
    await waitFor(() => expect(calls.some(({ cmd }) => cmd === "reduced_motion")).toBe(true));
    await act(async () => {});
    expect(reducedMotion()).toBe(true);
    expect(queries()).toEqual([QUERY, "(min-width: 1px)"]);
  });

  it("finds every reduced motion rule in the stylesheets", () => {
    const files = Object.keys(import.meta.glob("../**/*.css"));
    expect(files.length).toBeGreaterThan(30);
    for (const file of files) {
      const css = readCss(`src/app/${file}`);
      const named = css.match(/prefers-reduced-motion/g)?.length ?? 0;
      const reachable = css.match(/^@media \(prefers-reduced-motion: reduce\) \{/gm)?.length ?? 0;
      expect(reachable, file).toBe(named);
    }
  });
});

describe("useFlip", () => {
  const original = Element.prototype.animate;
  afterEach(() => {
    vi.unstubAllGlobals();
    Element.prototype.animate = original;
  });

  it("does not throw in jsdom, with or without a container", () => {
    const { rerender } = render(<List order={["a", "b"]} />);
    expect(() => rerender(<List order={["b", "a"]} />)).not.toThrow();
    expect(() => renderHook(() => useFlip({ current: null }, 1))).not.toThrow();
  });

  it("glides rows that moved from their old place", () => {
    vi.stubGlobal("matchMedia", matchMedia(false));
    const animate = vi.fn();
    Element.prototype.animate = animate;
    const tops: Record<string, number> = { a: 0, b: 20, c: 40 };
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      return rect(tops[(this as HTMLElement).dataset.k ?? ""] ?? 0);
    });
    const { rerender } = render(<List order={["a", "b", "c"]} />);
    expect(animate).not.toHaveBeenCalled();
    tops.a = 20;
    tops.b = 0;
    rerender(<List order={["b", "a", "c", "d"]} />);
    expect(animate).toHaveBeenCalledTimes(2);
    expect(animate.mock.calls[0][0]).toEqual([{ transform: "translate(0px, 20px)" }, { transform: "none" }]);
  });

  it("carries on from where a row is when its move is interrupted", () => {
    vi.stubGlobal("matchMedia", matchMedia(false));
    let offset = 0;
    const animate = vi.fn(() => ({ cancel: () => { offset = 0; } }));
    Element.prototype.animate = animate as unknown as typeof original;
    const tops: Record<string, number> = { a: 0 };
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const key = (this as HTMLElement).dataset.k;
      return rect(key ? (tops[key] ?? 0) + offset : 0);
    });
    const { rerender } = render(<List order={["a"]} />);
    tops.a = 40;
    rerender(<List order={["a", "b"]} />);
    offset = -30;
    tops.a = 0;
    rerender(<List order={["a"]} />);
    expect(animate).toHaveBeenLastCalledWith([{ transform: "translate(0px, 10px)" }, { transform: "none" }], expect.anything());
  });

  it("ignores the whole list moving, such as when the page scrolls", () => {
    vi.stubGlobal("matchMedia", matchMedia(false));
    const animate = vi.fn();
    Element.prototype.animate = animate;
    let scrolled = 0;
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(() => rect(-scrolled));
    const { rerender } = render(<List order={["a", "b"]} />);
    scrolled = 120;
    rerender(<List order={["b", "a"]} />);
    expect(animate).not.toHaveBeenCalled();
  });

  it("does not animate when the user asked for less motion", () => {
    vi.stubGlobal("matchMedia", matchMedia(true));
    const animate = vi.fn();
    Element.prototype.animate = animate;
    const { rerender } = render(<List order={["a", "b"]} />);
    rerender(<List order={["b", "a"]} />);
    expect(animate).not.toHaveBeenCalled();
  });
});
