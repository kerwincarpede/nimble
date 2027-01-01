import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { HostContext } from "../app/platform";
import type { Action } from "../runtime/types";
import { mockCommands } from "../test/mockCommands";
import type { Displays, OpenWindows, Profile, WorkspaceDisplay } from "./api";
import NewWorkspace, { type Start } from "./NewWorkspace";

const OFF = { type: "unavailable" } as const;
const FIGMA = { kind: "bundleId", id: "com.figma.Desktop" } as const;
const SLACK = { kind: "bundleId", id: "com.tinyspeck.slackmacgap" } as const;
const builtIn: WorkspaceDisplay = { id: "d1", name: "Built-in", workArea: { x: 0, y: 0, width: 1512, height: 944 }, primary: true };
const displays: Displays = { platform: "macos", displays: [builtIn], wayland: false, unavailable: null };

const notes: Action = { id: "notes", label: "Notes", targets: { macos: { type: "folder", path: "~/Notes" }, windows: OFF, linux: OFF } };
const existing: Profile[] = [{ id: "work", name: "Client work", items: [notes], color: 1 }];

const windowsOpen: OpenWindows = {
  available: true,
  reason: null,
  displays: [builtIn],
  windows: [
    { id: "w1", app: FIGMA, appName: "Figma", title: "Homepage", displayId: "d1", rect: { x: 0, y: 0, width: 50, height: 100 } },
    { id: "w2", app: FIGMA, appName: "Figma", title: "Icons", displayId: "d1", rect: { x: 50, y: 0, width: 50, height: 100 } },
    { id: "w3", app: SLACK, appName: "Slack", title: "", displayId: "d9", rect: { x: 0, y: 0, width: 100, height: 100 } },
  ],
};

function backend(open: () => OpenWindows = () => windowsOpen) {
  return mockCommands({
    workspace_request: ({ request }) => {
      if (request.kind === "openWindows") return open();
      if (request.kind === "checkApps") return request.apps.map(() => true);
      if (request.kind === "apps") return [];
      throw new Error(`Unexpected ${request.kind}`);
    },
    runtime_request: ({ request }) => {
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
}

function show(start: Start | undefined, profiles: Profile[] = existing) {
  const onCreate = vi.fn<(profile: Profile) => void>();
  const onClose = vi.fn();
  render(
    <HostContext.Provider value={{ platform: "macos", wayland: false }}>
      <NewWorkspace profiles={profiles} displays={displays} start={start} onCreate={onCreate} onClose={onClose} />
    </HostContext.Provider>,
  );
  return { onCreate, onClose };
}

const create = () => screen.getByText("Create Bench", { selector: "button" });
const tab = (name: RegExp) => within(screen.getByRole("navigation", { name: "Steps" })).getByRole("button", { name });

describe("NewWorkspace", () => {
  it("keeps a started Bench open when you click outside the dialog", async () => {
    const user = userEvent.setup();
    backend();
    const { onClose } = show("blank");
    await user.click(screen.getByTestId("scrim"));
    expect(onClose).toHaveBeenCalledTimes(1);
    onClose.mockClear();

    await user.type(screen.getByRole("textbox", { name: "Name" }), "Writing");
    await user.click(screen.getByTestId("scrim"));
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog", { name: "Writing" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("offers both starts and counts what is open now", async () => {
    const user = userEvent.setup();
    backend();
    const { onClose } = show(undefined);
    expect(screen.getByRole("dialog", { name: "How do you want to start?" })).toBeInTheDocument();
    expect(screen.getByText("Looking…")).toBeInTheDocument();
    expect(await screen.findByText("3 windows open")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onClose).toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: /Blank/ }));
    expect(screen.getByRole("dialog", { name: "Untitled Bench" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(await screen.findByRole("dialog", { name: "How do you want to start?" })).toBeInTheDocument();
    await act(async () => {});
  });

  it("returns focus to the kind button after adding something or closing the form", async () => {
    const user = userEvent.setup();
    backend();
    show("blank");
    await user.type(screen.getByLabelText("Name"), "Writing{Enter}");
    const website = screen.getByRole("button", { name: /Website/ });
    await user.click(website);
    await user.type(screen.getByLabelText("Address"), "https://linear.app{Enter}");
    expect(screen.getByRole("list", { name: "Things to open" })).toHaveTextContent("linear.app");
    await waitFor(() => expect(website).toHaveFocus());
    const command = screen.getByRole("button", { name: /Command/ });
    await user.click(command);
    await user.click(within(screen.getByText("Add a command").parentElement!).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(command).toHaveFocus());
  });

  it("returns focus to the kind button after removing the only item", async () => {
    const user = userEvent.setup();
    backend();
    show("blank");
    await user.type(screen.getByLabelText("Name"), "Writing{Enter}");
    const website = screen.getByRole("button", { name: /Website/ });
    await user.click(website);
    await user.type(screen.getByLabelText("Address"), "https://linear.app{Enter}");
    await waitFor(() => expect(website).toHaveFocus());
    await user.click(screen.getByRole("button", { name: "Remove linear.app" }));
    expect(screen.getByRole("list", { name: "Things to open" })).not.toHaveTextContent("linear.app");
    await waitFor(() => expect(website).toHaveFocus());
  });

  it("closes only the add form when Escape is pressed in it", async () => {
    const user = userEvent.setup();
    backend();
    const { onClose } = show("blank");
    await user.type(screen.getByLabelText("Name"), "Writing{Enter}");
    const website = screen.getByRole("button", { name: /Website/ });
    await user.click(website);
    await user.type(screen.getByLabelText("Address"), "https://linear");
    await user.keyboard("{Escape}");
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog", { name: "Writing" })).toBeInTheDocument();
    expect(screen.queryByLabelText("Address")).not.toBeInTheDocument();
    await waitFor(() => expect(website).toHaveFocus());
  });

  it("walks a blank bench through Name, What opens and Arrange windows", async () => {
    const user = userEvent.setup();
    vi.spyOn(crypto, "randomUUID").mockReturnValue("1-2-3-4-5");
    backend();
    const { onCreate } = show("blank");
    const name = screen.getByLabelText("Name");
    expect(screen.queryByRole("button", { name: "Back" })).not.toBeInTheDocument();
    expect(create()).toBeDisabled();
    expect(create()).toHaveAttribute("title", "Name this Bench to create it.");
    expect(screen.getByText("Name this Bench to create it.")).toBeVisible();
    expect(tab(/Name/)).toHaveTextContent("Needs a name");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    await user.type(name, " client WORK ");
    expect(screen.getByRole("alert")).toHaveTextContent("Another Bench is already called “client WORK”. Choose another name.");
    expect(name).toHaveAttribute("aria-invalid", "true");
    expect(name).toHaveAccessibleDescription("Another Bench is already called “client WORK”. Choose another name.");
    expect(tab(/Name/)).toHaveTextContent("Name already used");

    await user.clear(name);
    expect(screen.getByRole("alert")).toHaveTextContent("Name this Bench to create it.");

    await user.type(name, " Writing ");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Writing" })).toBeInTheDocument();
    expect(tab(/Name/)).toHaveTextContent("Writing");
    expect(screen.getByText("Add something to open first.")).toBeVisible();

    const colours = screen.getByRole("radiogroup", { name: "Colour" });
    expect(within(colours).getByRole("radio", { name: "Teal" })).toHaveAttribute("aria-checked", "true");
    await user.click(within(colours).getByRole("radio", { name: "Ochre" }));
    expect(within(colours).getByRole("radio", { name: "Ochre" })).toHaveAttribute("aria-checked", "true");
    const marks = screen.getByRole("radiogroup", { name: "Mark" });
    expect(within(marks).getByRole("radio", { name: "Ring" })).toHaveAttribute("aria-checked", "true");
    await user.click(within(marks).getByRole("radio", { name: "Diamond" }));
    expect(within(marks).getByRole("radio", { name: "Diamond" })).toHaveAttribute("aria-checked", "true");

    expect(within(colours).getByRole("radio", { name: "Ochre" })).toHaveAttribute("tabindex", "0");
    expect(within(colours).getByRole("radio", { name: "Teal" })).toHaveAttribute("tabindex", "-1");
    within(colours).getByRole("radio", { name: "Ochre" }).focus();
    await user.keyboard("{ArrowRight}");
    expect(within(colours).getByRole("radio", { name: "Brick" })).toHaveAttribute("aria-checked", "true");
    expect(within(colours).getByRole("radio", { name: "Brick" })).toHaveFocus();
    await user.tab();
    expect(within(marks).getByRole("radio", { name: "Diamond" })).toHaveFocus();
    await user.keyboard("{ArrowLeft}");
    expect(within(marks).getByRole("radio", { name: "Diamond" })).toHaveAttribute("aria-checked", "false");
    expect(within(marks).getByRole("radio", { checked: true })).toHaveFocus();
    await user.click(within(colours).getByRole("radio", { name: "Ochre" }));
    await user.click(within(marks).getByRole("radio", { name: "Diamond" }));

    name.focus();
    await user.keyboard("{Enter}");
    expect(screen.getByRole("heading", { name: "What should open?" })).toBeInTheDocument();
    expect(tab(/What opens/)).toHaveTextContent("Nothing yet");
    expect(screen.getByText(/Nothing here yet/)).toBeInTheDocument();

    const website = screen.getByRole("button", { name: /Website/ });
    await user.click(website);
    expect(website).toHaveAttribute("aria-pressed", "true");
    await user.click(website);
    expect(website).toHaveAttribute("aria-pressed", "false");
    await user.click(website);
    await user.type(screen.getByLabelText("Address"), "https://linear.app/acme");
    await user.click(screen.getByRole("button", { name: "Add website" }));
    expect(screen.queryByLabelText("Address")).not.toBeInTheDocument();
    const list = screen.getByRole("list", { name: "Things to open" });
    expect(within(list).getByText("linear.app")).toBeInTheDocument();
    expect(tab(/What opens/)).toHaveTextContent("1 thing");
    expect(screen.getByText("Ready to create")).toBeVisible();
    expect(create()).toBeEnabled();

    await user.click(screen.getByRole("button", { name: "Remove linear.app" }));
    expect(screen.getByText("Add something to open first.")).toBeVisible();
    await user.click(screen.getByRole("button", { name: /Folder/ }));
    await user.type(screen.getByLabelText("Folder"), "~/Writing");
    await user.click(screen.getByRole("button", { name: "Add folder" }));
    await user.click(screen.getByRole("button", { name: /Command/ }));
    expect(screen.getByRole("textbox", { name: "Command" })).toHaveFocus();
    await user.tab({ shift: true });
    await user.keyboard("{Enter}");
    expect(screen.queryByText("Add a command")).not.toBeInTheDocument();
    expect(within(screen.getByRole("list", { name: "Things to open" })).getByText("Writing")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Next/ }));
    expect(screen.getByRole("heading", { name: "Arrange windows" })).toBeInTheDocument();
    expect(tab(/Arrange windows/)).toHaveTextContent("Optional");
    expect(screen.queryByRole("button", { name: /Next/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Use connected displays" }));
    expect(tab(/Arrange windows/)).toHaveTextContent("1 setup · 0 windows");

    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("heading", { name: "What should open?" })).toBeInTheDocument();
    await user.click(tab(/Name/));
    expect(tab(/Name/)).toHaveAttribute("aria-current", "step");
    expect(screen.getByLabelText("Name")).toHaveValue(" Writing ");

    await user.click(create());
    expect(onCreate).toHaveBeenCalledWith(
      expect.objectContaining({
        name: "Writing",
        color: 4,
        glyph: "diamond",
        items: [expect.objectContaining({ label: "Writing", targets: expect.objectContaining({ macos: { type: "folder", path: "~/Writing" } }) })],
        layouts: [expect.objectContaining({ platform: "macos", displays: ["d1"] })],
      }),
    );
    await act(async () => {});
  });

  it("falls back to Moss when every colour is taken", () => {
    backend();
    const taken = [1, 2, 3, 4, 5, 6].map((color) => ({ id: `p${color}`, name: `P${color}`, items: [], color }));
    show("blank", taken);
    expect(screen.getByRole("radio", { name: "Moss" })).toHaveAttribute("aria-checked", "true");
  });

  it("keeps the ticked windows from what's open now", async () => {
    const user = userEvent.setup();
    let n = 0;
    vi.spyOn(crypto, "randomUUID").mockImplementation(() => `0-0-0-0-${(n += 1)}`);
    const calls = backend();
    const { onCreate } = show("capture");
    expect(screen.getByRole("dialog", { name: "Keep what you have open" })).toBeInTheDocument();
    expect(screen.getByText(/Looking at what's open/)).toBeInTheDocument();
    const list = await screen.findByRole("list", { name: "Open now" });
    expect(calls.map((call) => call.payload)).toContainEqual({ request: { kind: "openWindows" } });
    const boxes = within(list).getAllByRole("checkbox");
    expect(boxes).toHaveLength(3);
    for (const box of boxes) {
      expect(box).toHaveAttribute("aria-checked", "false");
      await user.click(box);
    }
    expect(screen.getByLabelText("Capture Workspace and order")).not.toBeChecked();
    expect(boxes[0]).toHaveTextContent("Homepage · Built-in");
    expect(boxes[2]).not.toHaveTextContent("·");
    expect(screen.getByRole("button", { name: "Continue with 2 things" })).toBeEnabled();

    await user.click(boxes[2]);
    expect(boxes[2]).toHaveAttribute("aria-checked", "false");
    expect(screen.getByRole("button", { name: "Continue with 1 thing" })).toBeEnabled();
    await user.click(boxes[0]);
    await user.click(boxes[1]);
    expect(screen.getByRole("button", { name: "Continue with 0 things" })).toBeDisabled();
    await user.click(boxes[1]);
    await user.click(boxes[2]);

    await user.click(screen.getByRole("button", { name: "Continue with 2 things" }));
    expect(screen.getByRole("dialog", { name: "Untitled Bench" })).toBeInTheDocument();
    expect(tab(/What opens/)).toHaveTextContent("2 things");
    expect(tab(/Arrange windows/)).toHaveTextContent("1 setup · 2 windows");

    await user.click(screen.getByRole("button", { name: "Back" }));
    const again = await screen.findByRole("list", { name: "Open now" });
    expect(within(again).getAllByRole("checkbox").map((box) => box.getAttribute("aria-checked"))).toEqual(["false", "true", "true"]);
    await user.click(screen.getByRole("button", { name: "Continue with 2 things" }));

    await user.type(screen.getByLabelText("Name"), "Design");
    await user.click(tab(/What opens/));
    const items = screen.getByRole("list", { name: "Things to open" });
    expect(within(items).getByText("Figma")).toBeInTheDocument();
    expect(within(items).getByText("Slack")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Remove Slack" }));
    await user.click(create());
    const made = onCreate.mock.lastCall?.[0];
    expect(made?.name).toBe("Design");
    expect(made?.items.map((item) => item.label)).toEqual(["Figma"]);
    expect(made?.layouts?.[0].placements).toEqual([expect.objectContaining({ title: "Icons", displayId: "d1", rect: { x: 50, y: 0, width: 50, height: 100 } })]);

    await act(async () => {});
  });

  it("keeps what you added and removed when you go back to change the ticks", async () => {
    const user = userEvent.setup();
    backend();
    const { onCreate } = show("capture");
    const box = async (name: RegExp) => within(await screen.findByRole("list", { name: "Open now" })).getByRole("checkbox", { name });
    await user.click(await box(/Homepage/));
    await user.click(await box(/Slack/));
    await user.click(screen.getByRole("button", { name: "Continue with 2 things" }));
    await user.type(screen.getByLabelText("Name"), "Design");
    await user.click(tab(/What opens/));
    await user.click(screen.getByRole("button", { name: /Website/ }));
    await user.type(screen.getByLabelText("Address"), "https://example.com{Enter}");
    expect(tab(/What opens/)).toHaveTextContent("3 things");

    await user.click(tab(/Name/));
    await user.click(screen.getByRole("button", { name: "Back" }));
    await box(/Homepage/);
    await user.click(screen.getByRole("button", { name: "Continue with 2 things" }));
    expect(tab(/What opens/)).toHaveTextContent("3 things");

    await user.click(screen.getByRole("button", { name: "Back" }));
    await user.click(await box(/Slack/));
    await user.click(await box(/Icons/));
    await user.click(screen.getByRole("button", { name: "Continue with 1 thing" }));
    await user.click(create());
    const made = onCreate.mock.lastCall?.[0];
    expect(made?.items.map((item) => item.label)).toEqual(["Figma", "example.com"]);
    expect(made?.layouts?.[0].placements.map(({ title }) => title)).toEqual(["Homepage", "Icons"]);
    await act(async () => {});
  });

  it("captures workspace and order only for ticked rows when opted in", async () => {
    const user = userEvent.setup();
    backend(() => ({ ...windowsOpen, windows: windowsOpen.windows.map((window, index) => ({ ...window, assignment: { state: "managed", desk: "Code", order: 2 - index } })) }));
    const { onCreate } = show("capture");
    const rows = within(await screen.findByRole("list", { name: "Open now" })).getAllByRole("checkbox");
    await user.click(rows[0]);
    await user.click(rows[1]);
    await user.click(screen.getByLabelText("Capture Workspace and order"));
    await user.click(screen.getByRole("button", { name: "Continue with 1 thing" }));
    await user.type(screen.getByLabelText("Name"), "Coding");
    await user.click(create());
    expect(onCreate.mock.lastCall?.[0].layouts?.[0].placements.map((p) => [p.title, p.desk])).toEqual([["Icons", "Code"], ["Homepage", "Code"]]);
  });

  it("goes from the capture screen back to the start screen", async () => {
    const user = userEvent.setup();
    backend();
    show(undefined);
    await user.click(await screen.findByRole("button", { name: /From what's open now/ }));
    await screen.findByRole("list", { name: "Open now" });
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("dialog", { name: "How do you want to start?" })).toBeInTheDocument();
    await act(async () => {});
  });

  it("says when there are no windows open", async () => {
    backend(() => ({ ...windowsOpen, windows: [] }));
    show("capture");
    expect(await screen.findByText("No windows are open.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Continue with 0 things" })).toBeDisabled();
  });

  it("explains why capture is unavailable and offers to start blank", async () => {
    const user = userEvent.setup();
    backend(() => ({ available: false, reason: "Wayland doesn't share window positions.", displays: [], windows: [] }));
    show(undefined);
    expect(await screen.findByText("Not available here")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /From what's open now/ }));
    expect(await screen.findByText(/Wayland doesn't share window positions\./)).toBeInTheDocument();
    expect(screen.queryByRole("list", { name: "Open now" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Start blank" }));
    expect(screen.getByRole("dialog", { name: "Untitled Bench" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("dialog", { name: "How do you want to start?" })).toBeInTheDocument();
    await act(async () => {});
  });

  it("shows a failed or unexplained capture", async () => {
    backend(() => {
      throw new Error("No window list");
    });
    show("capture");
    expect(await screen.findByText(/No window list/)).toBeInTheDocument();
  });

  it("uses a general reason when the backend gives none", async () => {
    backend(() => ({ available: false, reason: null, displays: [], windows: [] }));
    show("capture");
    await waitFor(() => expect(screen.getByText(/Nimble can't see the open windows here\./)).toBeInTheDocument());
  });
});

describe("focus in New Bench", () => {
  it("stays in the dialog when Enter ends the name", async () => {
    const user = userEvent.setup();
    backend();
    show("blank");
    await user.type(screen.getByRole("textbox", { name: "Name" }), "Writing{Enter}");
    await waitFor(() => expect(screen.getByRole("dialog")).toContainElement(document.activeElement as HTMLElement));
  });

  it("stays in the dialog when the last Next goes away", async () => {
    const user = userEvent.setup();
    backend();
    show("blank");
    await user.type(screen.getByRole("textbox", { name: "Name" }), "Writing");
    await user.click(screen.getByRole("button", { name: "Next" }));
    await user.click(screen.getByRole("button", { name: "Next" }));
    await waitFor(() => expect(screen.getByRole("dialog")).toContainElement(document.activeElement as HTMLElement));
  });
});

it("keeps a started Bench on Escape and says how to leave", async () => {
  const user = userEvent.setup();
  backend();
  const { onClose } = show("blank");
  await user.type(screen.getByRole("textbox", { name: "Name" }), "Writing");
  await user.keyboard("{Escape}");
  expect(onClose).not.toHaveBeenCalled();
  expect(screen.getByRole("textbox", { name: "Name" })).toHaveValue("Writing");
  expect(screen.getByText(/isn’t created yet/)).toBeVisible();
  await user.clear(screen.getByRole("textbox", { name: "Name" }));
  await user.keyboard("{Escape}");
  expect(onClose).toHaveBeenCalledOnce();
});

describe("something typed but not added yet", () => {
  for (const [kind, field, text, button, noun] of [
    [/Command/, "Command", "docker compose up", "Add command", "command"],
    [/Website/, "Address", "https://linear.app", "Add website", "website"],
  ] as const) it(`keeps the ${noun} between steps, and asks for it before creating the Bench`, async () => {
    const user = userEvent.setup();
    backend();
    const { onCreate } = show("blank");
    await user.type(screen.getByLabelText("Name"), "Dev{Enter}");
    await user.click(screen.getByRole("button", { name: /Folder/ }));
    await user.type(screen.getByLabelText("Folder"), "~/Dev");
    await user.click(screen.getByRole("button", { name: "Add folder" }));
    expect(create()).toBeEnabled();

    await user.click(screen.getByRole("button", { name: kind }));
    await user.type(screen.getByRole("textbox", { name: field }), text);
    expect(screen.getByText(`Add the ${noun} you started first, or close it.`)).toBeInTheDocument();
    expect(create()).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Next" }));
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("textbox", { name: field })).toHaveValue(text);

    await user.click(screen.getByRole("button", { name: button }));
    await user.click(create());
    expect(onCreate.mock.lastCall?.[0].items).toHaveLength(2);
  });

  it("lets you close it instead", async () => {
    const user = userEvent.setup();
    backend();
    show("blank");
    await user.type(screen.getByLabelText("Name"), "Dev{Enter}");
    await user.click(screen.getByRole("button", { name: /Command/ }));
    await user.type(screen.getByRole("textbox", { name: "Command" }), "make");
    await user.click(screen.getByRole("button", { name: /Website/ }));
    expect(screen.getByText("Add the command you started first, or close it.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Command/ }));
    expect(screen.getByRole("textbox", { name: "Command" })).toHaveValue("make");
    await user.click(within(screen.getByRole("textbox", { name: "Command" }).closest("form")!).getByRole("button", { name: "Close" }));
    expect(screen.getByText("Add something to open first.")).toBeInTheDocument();
  });
});
