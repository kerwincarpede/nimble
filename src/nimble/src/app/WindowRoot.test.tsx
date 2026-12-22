import { render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { LeaderRequest } from "../leader/api";
import { newLeader } from "../leader/types";
import { mockCommands } from "../test/mockCommands";
import WindowRoot from "./WindowRoot";

const manager = vi.hoisted(() => ({ loads: 0 }));

vi.mock("../App", () => {
  manager.loads += 1;
  return { default: () => <h1>Nimble manager</h1> };
});

const leaderReply = ({ request }: { request: LeaderRequest }) => {
  if (request.kind === "load") return { config: { leaders: [{ ...newLeader("Leader"), name: "Main menu" }] }, revision: "r1", recoveredFrom: null };
  return null;
};

it("opens the leader menu and the drop preview without loading the manager", async () => {
  mockCommands({
    theme: () => "dark",
    runtime_request: () => "linux" as never,
    leader_request: leaderReply as never,
    dropzone_state: () => ({ label: "dropzone-0", rect: { x: 0, y: 0, width: 200, height: 100 }, swap: true }),
  });

  const menu = render(<WindowRoot which="overlay" />);
  expect(await screen.findByRole("dialog", { name: /Main menu/ })).toBeInTheDocument();
  expect(document.documentElement).toHaveAttribute("data-theme", "dark");
  menu.unmount();

  const preview = render(<WindowRoot which="dropzone" />);
  expect(await screen.findByText("Swap windows")).toBeInTheDocument();
  preview.unmount();
  expect(manager.loads).toBe(0);

  render(<WindowRoot which={null} />);
  expect(await screen.findByRole("heading", { name: "Nimble manager" })).toBeInTheDocument();
});
