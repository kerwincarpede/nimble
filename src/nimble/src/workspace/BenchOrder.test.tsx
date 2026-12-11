import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { Action, Target } from "../runtime/types";
import type { Profile } from "./api";
import BenchOrder from "./BenchOrder";

const OFF: Target = { type: "unavailable" };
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
});
