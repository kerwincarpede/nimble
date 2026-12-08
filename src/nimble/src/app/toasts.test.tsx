import { act, render, renderHook, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useToast } from "./toast";
import { ToastProvider } from "./toasts";

function Buttons() {
  const toast = useToast();
  return (
    <>
      <button type="button" onClick={() => toast("Saved")}>Save</button>
      <button type="button" onClick={() => toast("Check the folder", "warn")}>Warn</button>
      <button type="button" onClick={() => toast("Copied", "info")}>Copy</button>
    </>
  );
}

describe("toasts", () => {
  beforeEach(() => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("shows a toast of each kind and hides it after about three seconds", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    render(
      <ToastProvider>
        <Buttons />
      </ToastProvider>,
    );
    const status = screen.getByRole("status");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await user.click(screen.getByRole("button", { name: "Warn" }));
    expect(status).toHaveTextContent("Saved");
    expect(status).toHaveTextContent("Check the folder");
    expect(status.querySelector("i.ok")).not.toBeNull();
    expect(status.querySelector("i.warn")).not.toBeNull();
    act(() => {
      vi.advanceTimersByTime(3200);
    });
    expect(status).toBeEmptyDOMElement();
  });

  it("keeps only the newest three", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    render(
      <ToastProvider>
        <Buttons />
      </ToastProvider>,
    );
    await user.click(screen.getByRole("button", { name: "Save" }));
    await user.click(screen.getByRole("button", { name: "Warn" }));
    await user.click(screen.getByRole("button", { name: "Copy" }));
    await user.click(screen.getByRole("button", { name: "Save" }));
    const status = screen.getByRole("status");
    expect(status.querySelectorAll(".toast")).toHaveLength(3);
    expect(status.querySelector("i.info")).not.toBeNull();
    expect(status.querySelector(".toast")).toHaveTextContent("Check the folder");
  });

  it("leaves no timer behind when it unmounts", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    const { unmount } = render(
      <ToastProvider>
        <Buttons />
      </ToastProvider>,
    );
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(vi.getTimerCount()).toBe(1);
    unmount();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("does nothing outside a provider", () => {
    const { result } = renderHook(() => useToast());
    expect(() => result.current("Nowhere")).not.toThrow();
  });
});
