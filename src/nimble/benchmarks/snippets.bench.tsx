import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import Overlay from "../src/leader/Overlay";
import type { SnippetSelector } from "../src/leader/snippetFilter";
import type { Leader } from "../src/leader/types";
import { mockCommands } from "../src/test/mockCommands";

const COUNT = 1000;
const HERE = 100;

const leader: Leader = {
  id: "main", name: "Main", trigger: { key: "MetaRight", mode: "tap", holdMs: 300 }, helpMode: "never", helpDelayMs: 2000,
  items: [{ type: "snippets", key: "s", label: "Snippets" }],
};

const saved = Array.from({ length: COUNT }, (_, at) => ({
  name: `Réply ${at + 1} to a customer`,
  text: `Hello,\n\nThanks for writing about order ${at + 1}. ${"We will answer within a working day. ".repeat(6)}`,
  apps: at < HERE ? ["Mail"] : [],
}));

const answer = (): SnippetSelector => {
  const [here, everywhere] = [saved.slice(0, HERE), saved.slice(HERE)].map((snippets) => snippets.map((snippet) => ({ ...snippet })));
  return { groups: [{ title: "Mail", snippets: here }, { title: "Everywhere", snippets: everywhere }], elsewhere: [], total: COUNT, problem: null };
};

async function open() {
  mockCommands({ leader_request: ({ request }) => (request.kind === "snippets" ? answer() : null) });
  render(<Overlay leader={leader} platform="macos" initialPath={["s"]} />);
  await act(async () => { await new Promise((resolve) => setImmediate(resolve)); });
}

test("Snippets open", async ({ bench }) => {
  await open();
  expect(screen.getByRole("option", { selected: true })).toHaveAttribute("aria-setsize", String(COUNT));
  cleanup();
  await bench("snippets/open-1000", { afterEach: cleanup }, open).run();
});

test("Snippets filter", async ({ bench }) => {
  await open();
  const filter = screen.getByRole("combobox");
  const type = (value: string) => fireEvent.change(filter, { target: { value } });
  type("reply 99");
  expect(screen.getByRole("option", { selected: true })).toHaveAttribute("aria-label", "Réply 99 to a customer");
  await bench("snippets/filter-1000", () => {
    for (const value of ["r", "re", "reply", "reply 9", "order 99", ""]) type(value);
  }).run();
  cleanup();
});

test("Snippets choose", async ({ bench }) => {
  await open();
  const filter = screen.getByRole("combobox");
  const press = () => fireEvent.keyDown(filter, { key: "ArrowDown" });
  press();
  expect(screen.getByRole("option", { selected: true })).toHaveAttribute("aria-posinset", "2");
  await bench("snippets/choose-1000", press).run();
  cleanup();
});
