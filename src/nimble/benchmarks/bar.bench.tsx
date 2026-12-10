import { emit } from "@tauri-apps/api/event";
import { mockWindows } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { BAR_STATE_EVENT } from "../src/bar/api";
import BarWindow from "../src/bar/BarWindow";
import { mockCommands } from "../src/test/mockCommands";
import { barState, deviceReading, systemReading } from "./fixtures";

function mockBar() {
  mockWindows("bar-main");
  mockCommands({
    bar_state: () => barState(),
    system_reading: () => systemReading,
    device_reading: () => deviceReading,
  });
}

const mount = async () => { await act(async () => { render(<BarWindow />); }); };
const unmount = async () => { await act(async () => { cleanup(); }); };
const current = () => screen.getAllByRole("button", { current: true }).map((button) => button.getAttribute("aria-label"));

test("Workspace bar render", async ({ bench }) => {
  mockBar();
  await mount();
  expect(screen.getAllByRole("button", { description: /100 windows$/ })).toHaveLength(2);
  expect(screen.getByRole("group", { name: "Front app" })).toHaveTextContent("Editor");
  for (const name of ["CPU: 18%", "Memory: 50%", /^Battery: 82%/, "Volume: 45%", /^Clock: 10:42/]) {
    expect(screen.getByRole("button", { name })).toBeInTheDocument();
  }
  await unmount();

  await bench("bar/200", { beforeEach: mockBar, afterEach: unmount }, mount).run();
});

test("Workspace bar follows a Workspace switch", async ({ bench }) => {
  mockBar();
  await mount();
  let revision = 1;
  // Each run switches to Workspace 2 and back, as a person flicking between two.
  const switchAndBack = async () => {
    for (const focused of [1, 0]) {
      revision += 1;
      await act(() => emit(BAR_STATE_EVENT, barState(revision, focused)));
    }
  };
  revision += 1;
  await act(() => emit(BAR_STATE_EVENT, barState(revision, 1)));
  expect(current()).toContain("Workspace Workspace 2");
  expect(current()).not.toContain("Workspace Workspace 1");
  await switchAndBack();
  expect(current()).toContain("Workspace Workspace 1");

  try {
    await bench("bar/workspace-switch", switchAndBack).run();
  } finally {
    await unmount();
  }
});
