import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import Dropdown from "./Dropdown";

const options = ["None", "Code", "Chat", "Mail"].map((label) => ({ value: label.toLowerCase(), label }));

function setup() {
  const change = vi.fn();
  const escape = vi.fn();
  function Harness() {
    const [value, setValue] = useState("none");
    return <div onKeyDown={(event) => event.key === "Escape" && escape()}><label htmlFor="landing">Landing</label>
      <Dropdown id="landing" value={value} options={options} onChange={(next) => { change(next); setValue(next); }} /><p>Outside</p></div>;
  }
  render(<Harness />);
  const button = screen.getByRole("combobox", { name: "Landing" });
  button.focus();
  return { button, change, escape };
}

const active = (button: HTMLElement) => document.getElementById(button.getAttribute("aria-activedescendant") ?? "")?.textContent;

describe("Dropdown", () => {
  it("moves with the arrows, Home and End and chooses with Enter", async () => {
    const user = userEvent.setup();
    const { button, change } = setup();
    await user.keyboard("{ArrowDown}");
    expect(active(button)).toBe("None");
    expect(screen.getByRole("option", { name: "None" })).toHaveAttribute("aria-selected", "true");
    await user.keyboard("{End}");
    expect(active(button)).toBe("Mail");
    await user.keyboard("{ArrowUp}");
    expect(active(button)).toBe("Chat");
    await user.keyboard("{Home}");
    await user.keyboard("{ArrowDown}");
    await user.keyboard("{Enter}");
    expect(change).toHaveBeenCalledExactlyOnceWith("code");
    expect(button).toHaveTextContent("Code");
    expect(button).toHaveFocus();
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("takes focus when a click opens it from elsewhere, so keys reach the list", async () => {
    const user = userEvent.setup();
    const { button, change } = setup();
    button.blur();
    expect(fireEvent.mouseDown(button)).toBe(false);
    await user.click(button);
    expect(button).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    await user.keyboard("{Enter}");
    expect(change).toHaveBeenCalledExactlyOnceWith("code");
  });

  it("finds an option by typing, and repeats one letter to step through matches", async () => {
    const user = userEvent.setup();
    const { button } = setup();
    await user.keyboard("c");
    expect(active(button)).toBe("Code");
    await user.keyboard("c");
    expect(active(button)).toBe("Chat");
    await user.keyboard("{Escape}");
  });

  it("closes with Escape without passing it on, and on a click outside, a scroll or a resize", async () => {
    const user = userEvent.setup();
    const { button, change, escape } = setup();
    await user.click(button);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    expect(escape).not.toHaveBeenCalled();
    await user.keyboard("{Escape}");
    expect(escape).toHaveBeenCalledOnce();
    for (const close of [() => user.click(screen.getByText("Outside")), () => fireEvent.scroll(document), () => fireEvent(window, new Event("resize")), () => user.tab()]) {
      await user.click(button);
      fireEvent.scroll(screen.getByRole("listbox"));
      expect(screen.getByRole("listbox").parentElement).toBe(document.body);
      await close();
      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    }
    expect(change).not.toHaveBeenCalled();
  });
});
