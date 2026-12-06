import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { AppTile } from "../runtime/TargetFields";
import type { AppId } from "../runtime/types";
import { mockCommands } from "../test/mockCommands";
import { forgetAppIcons } from "./appIcons";

const app = (id: string): AppId => ({ kind: "bundleId", id });

describe("app icons", () => {
  beforeEach(forgetAppIcons);

  it("shows initials until the icon arrives, and asks once for many tiles", async () => {
    const calls = mockCommands({ workspace_request: ({ request }) => request.kind === "appIcons"
      ? request.apps.map((found) => found.kind === "bundleId" && found.id === "safari" ? "data:image/png;base64,AA==" : null) : null });
    const { container } = render(<><AppTile name="Safari" app={app("safari")} /><AppTile name="Safari" app={app("safari")} /><AppTile name="Zed" app={app("zed")} /></>);
    expect(screen.getAllByText("Sa")).toHaveLength(2);
    await waitFor(() => expect(container.querySelectorAll("img")).toHaveLength(2));
    expect(screen.getByText("Ze")).toBeInTheDocument();
    expect(calls.map(({ payload }) => payload)).toEqual([{ request: { kind: "appIcons", apps: [app("safari"), app("zed")] } }]);
  });

  it("asks again the next time an app without an icon is shown", async () => {
    let icon: string | null = null;
    const calls = mockCommands({ workspace_request: () => [icon] });
    const first = render(<AppTile name="News" app={app("news")} />);
    await waitFor(() => expect(calls).toHaveLength(1));
    first.unmount();
    icon = "data:image/png;base64,AA==";
    const { container } = render(<AppTile name="News" app={app("news")} />);
    await waitFor(() => expect(container.querySelector("img")).toHaveAttribute("src", icon));
  });

  it("keeps the initials when icons can't be read", async () => {
    const calls = mockCommands({ workspace_request: () => { throw new Error("no icons"); } });
    render(<AppTile name="Safari" app={app("safari")} />);
    await waitFor(() => expect(calls).toHaveLength(1));
    expect(screen.getByText("Sa")).toBeInTheDocument();
  });
});
