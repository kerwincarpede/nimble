import { fireEvent, render, screen } from "@testing-library/react";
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
  it("moves with the arrows, Home and End and chooses with Enter", () => {
    const { button, change } = setup();
    fireEvent.keyDown(button, { key: "ArrowDown" });
    expect(active(button)).toBe("None");
    expect(screen.getByRole("option", { name: "None" })).toHaveAttribute("aria-selected", "true");
    fireEvent.keyDown(button, { key: "End" });
    expect(active(button)).toBe("Mail");
    fireEvent.keyDown(button, { key: "ArrowUp" });
    expect(active(button)).toBe("Chat");
    fireEvent.keyDown(button, { key: "Home" });
    fireEvent.keyDown(button, { key: "ArrowDown" });
    fireEvent.keyDown(button, { key: "Enter" });
    expect(change).toHaveBeenCalledExactlyOnceWith("code");
    expect(button).toHaveTextContent("Code");
    expect(button).toHaveFocus();
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("takes focus when a click opens it from elsewhere, so keys reach the list", () => {
    const { button, change } = setup();
    button.blur();
    expect(fireEvent.mouseDown(button)).toBe(false);
    fireEvent.click(button);
    expect(button).toHaveFocus();
    fireEvent.keyDown(document.activeElement!, { key: "ArrowDown" });
    fireEvent.keyDown(document.activeElement!, { key: "Enter" });
    expect(change).toHaveBeenCalledExactlyOnceWith("code");
  });

  it("finds an option by typing, and repeats one letter to step through matches", () => {
    const { button } = setup();
    fireEvent.keyDown(button, { key: "c" });
    expect(active(button)).toBe("Code");
    fireEvent.keyDown(button, { key: "c" });
    expect(active(button)).toBe("Chat");
    fireEvent.keyDown(button, { key: "Escape" });
  });

  it("closes with Escape without passing it on, and on a click outside, a scroll or a resize", () => {
    const { button, change, escape } = setup();
    fireEvent.click(button);
    fireEvent.keyDown(button, { key: "Escape" });
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    expect(escape).not.toHaveBeenCalled();
    fireEvent.keyDown(button, { key: "Escape" });
    expect(escape).toHaveBeenCalledOnce();
    for (const close of [() => fireEvent.pointerDown(screen.getByText("Outside")), () => fireEvent.scroll(document), () => fireEvent(window, new Event("resize")), () => fireEvent.keyDown(button, { key: "Tab" })]) {
      fireEvent.click(button);
      fireEvent.scroll(screen.getByRole("listbox"));
      expect(screen.getByRole("listbox").parentElement).toBe(document.body);
      close();
      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    }
    expect(change).not.toHaveBeenCalled();
  });
});
