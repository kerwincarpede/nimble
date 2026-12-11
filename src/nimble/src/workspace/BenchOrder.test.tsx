import { cleanup, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { Action, Target } from "../runtime/types";
import type { Profile } from "./api";
import BenchOrder from "./BenchOrder";

const OFF: Target = { type: "unavailable" };
const app = (id: string, label: string): Action => ({ id, label, targets: { macos: { type: "app", app: { kind: "bundleId", id: `com.example.${id}` } }, windows: OFF, linux: OFF } });
const notes: Action = { id: "notes", label: "Notes", targets: { macos: { type: "folder", path: "~/Notes" }, windows: OFF, linux: OFF } };

function renderOrder(profile: Profile, query: string) {
  render(
    <BenchOrder profile={profile} platform="macos" wayland={false} compact={false} displays={null} excluded={new Set()}
      health={() => ({ kind: "ok", text: "Ready" })} failed={() => false} onSelect={vi.fn()} onEdit={vi.fn()} onRemove={vi.fn()}
      onShowMap={vi.fn()} onReorder={vi.fn()} onEnabled={vi.fn()} order={null} onDrag={vi.fn()} add={null} editor={null}
      heading={null} itemRef={vi.fn()} query={query} onQuery={vi.fn()} />,
  );
}

describe("BenchOrder", () => {
  it("counts a search result against one item in the singular", () => {
    renderOrder({ id: "work", name: "Client work", items: [notes] }, "notes");
    expect(screen.getByText("1 of 1 item")).toBeInTheDocument();
  });

  it("only tells you to use the arrow keys on an app's handle when they reorder", () => {
    const profile: Profile = { id: "work", name: "Client work", items: [app("figma", "Figma"), app("mail", "Mail")] };
    renderOrder(profile, "");
    expect(screen.getByRole("button", { name: "Move Figma. Use the arrow keys." })).toBeEnabled();
    cleanup();
    renderOrder(profile, "fig");
    expect(screen.getByRole("button", { name: "Move Figma" })).toBeEnabled();
  });

  it("only offers the reorder shortcut on an item when it reorders", () => {
    const profile: Profile = { id: "work", name: "Client work", items: [notes, app("mail", "Mail")] };
    renderOrder(profile, "");
    expect(screen.getByRole("button", { name: /^1\. Notes/ })).toHaveAttribute("aria-keyshortcuts", "Alt+ArrowUp Alt+ArrowDown");
    cleanup();
    renderOrder(profile, "notes");
    expect(screen.getByRole("button", { name: /^1\. Notes/ })).not.toHaveAttribute("aria-keyshortcuts");
    cleanup();
    renderOrder({ id: "work", name: "Client work", items: [notes] }, "");
    expect(screen.getByRole("button", { name: /^1\. Notes/ })).not.toHaveAttribute("aria-keyshortcuts");
  });
});
