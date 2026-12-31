import { useState } from "react";
import { act, render, renderHook, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import Dialog from "./Dialog";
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

  it("shows a toast of each kind and hides a success after about three seconds", async () => {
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
    expect(status).not.toHaveTextContent("Saved");
    expect(status).toHaveTextContent("Check the folder");
  });

  it("keeps a warning on screen long enough to read and announces it straight away", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    render(
      <ToastProvider>
        <Buttons />
      </ToastProvider>,
    );
    await user.click(screen.getByRole("button", { name: "Warn" }));
    act(() => {
      vi.advanceTimersByTime(3200);
    });
    expect(screen.getByRole("alert")).toHaveTextContent("Check the folder");
    act(() => {
      vi.advanceTimersByTime(4800);
    });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("waits while the keyboard is on it, then gives focus back when it closes", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    render(
      <ToastProvider>
        <Buttons />
      </ToastProvider>,
    );
    const warn = screen.getByRole("button", { name: "Warn" });
    await user.click(warn);
    act(() => screen.getByRole("button", { name: "Copy" }).focus());
    await user.tab();
    expect(screen.getByRole("button", { name: "Dismiss" })).toHaveFocus();
    act(() => {
      vi.advanceTimersByTime(20_000);
    });
    expect(screen.getByRole("alert")).toBeInTheDocument();
    await user.keyboard("{Enter}");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy" })).toHaveFocus();

    await user.click(warn);
    act(() => screen.getByRole("button", { name: "Copy" }).focus());
    await user.tab();
    await user.tab({ shift: true });
    act(() => {
      vi.advanceTimersByTime(8000);
    });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("announces inside the dialog in front, where Tab reaches its buttons, and moves out when it closes", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    function Dialogs() {
      const [open, setOpen] = useState(0);
      return (
        <>
          <button type="button" onClick={() => setOpen(1)}>Settings</button>
          {open > 0 && <Dialog title="Settings" onClose={() => setOpen(0)}><button type="button" onClick={() => setOpen(2)}>More</button><Buttons /></Dialog>}
          {open > 1 && <Dialog title="More" onClose={() => setOpen(1)}><Buttons /></Dialog>}
        </>
      );
    }
    render(<ToastProvider><Dialogs /></ToastProvider>);
    await user.click(screen.getByRole("button", { name: "Settings" }));
    const settings = within(screen.getByRole("dialog", { name: "Settings" }));
    const area = settings.getByRole("status");
    await user.click(settings.getByRole("button", { name: "Warn" }));
    expect(area).toHaveTextContent("Check the folder");
    expect(screen.getAllByText("Check the folder")).toHaveLength(1);
    await user.tab();
    await user.tab();
    expect(settings.getByRole("button", { name: "Dismiss" })).toHaveFocus();
    await user.tab();
    expect(settings.getByRole("button", { name: "Close" })).toHaveFocus();

    await user.click(settings.getByRole("button", { name: "More" }));
    const more = within(screen.getByRole("dialog", { name: "More" }));
    expect(more.getByRole("status")).toHaveTextContent("Check the folder");
    await user.hover(more.getByText("Check the folder"));
    act(() => more.getByRole("button", { name: "Dismiss" }).focus());
    await user.keyboard("{Escape}");
    expect(area).toHaveTextContent("Check the folder");
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Check the folder");
    act(() => {
      vi.advanceTimersByTime(8000);
    });
    expect(screen.queryByText("Check the folder")).not.toBeInTheDocument();
  });

  it("closes a warning when you dismiss it", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    render(
      <ToastProvider>
        <Buttons />
      </ToastProvider>,
    );
    await user.click(screen.getByRole("button", { name: "Warn" }));
    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(screen.queryByText("Check the folder")).not.toBeInTheDocument();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("waits while the pointer rests on a toast", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    render(
      <ToastProvider>
        <Buttons />
      </ToastProvider>,
    );
    await user.click(screen.getByRole("button", { name: "Save" }));
    await user.hover(screen.getByText("Saved"));
    act(() => {
      vi.advanceTimersByTime(10000);
    });
    expect(screen.getByText("Saved")).toBeInTheDocument();
    await user.unhover(screen.getByText("Saved"));
    act(() => {
      vi.advanceTimersByTime(3200);
    });
    expect(screen.queryByText("Saved")).not.toBeInTheDocument();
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

  it("shows the same words once, for as long as the last time", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    render(
      <ToastProvider>
        <Buttons />
      </ToastProvider>,
    );
    await user.click(screen.getByRole("button", { name: "Save" }));
    act(() => { vi.advanceTimersByTime(2000); });
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(screen.getAllByText("Saved")).toHaveLength(1);
    act(() => { vi.advanceTimersByTime(2000); });
    expect(screen.getByText("Saved")).toBeInTheDocument();
    act(() => { vi.advanceTimersByTime(1200); });
    expect(screen.queryByText("Saved")).not.toBeInTheDocument();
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
