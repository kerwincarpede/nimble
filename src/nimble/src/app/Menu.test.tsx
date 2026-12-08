import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import Menu from "./Menu";

function example() {
  const select = vi.fn();
  render(
    <>
      <Menu label="More" items={[
        { label: "Rename", onSelect: select },
        { label: "Move up", disabled: true, onSelect: select },
        { label: "Remove…", danger: true, onSelect: select },
      ]} />
      <button type="button">Outside</button>
    </>,
  );
  return { trigger: screen.getByRole("button", { name: "More" }), select };
}

describe("Menu", () => {
  it("opens from the keyboard and moves focus through available choices", async () => {
    const user = userEvent.setup();
    const { trigger } = example();
    await user.tab();
    await user.keyboard("{ArrowDown}");
    const rename = screen.getByRole("menuitem", { name: "Rename" });
    const remove = screen.getByRole("menuitem", { name: "Remove…" });
    expect(rename).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(remove).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(rename).toHaveFocus();
    await user.keyboard("{ArrowUp}");
    expect(remove).toHaveFocus();
    await user.keyboard("{Home}");
    expect(rename).toHaveFocus();
    await user.keyboard("{End}");
    expect(remove).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();

    await user.keyboard("{ArrowUp}");
    const last = screen.getByRole("menuitem", { name: "Remove…" });
    expect(last).toHaveFocus();
    await user.tab();
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });

  it("closes after a choice or a pointer press outside", async () => {
    const user = userEvent.setup();
    const { trigger, select } = example();
    await user.click(trigger);
    await user.click(screen.getByRole("menuitem", { name: "Remove…" }));
    expect(select).toHaveBeenCalledOnce();
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();

    await user.click(trigger);
    await user.click(screen.getByRole("button", { name: "Outside" }));
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(trigger).toHaveAttribute("aria-expanded", "false");
  });
});
