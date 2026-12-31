import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { ConfirmBlock, InlineConfirm, NameField } from "./forms";

describe("ConfirmBlock", () => {
  function Example({ onConfirm, onOuterKey }: { onConfirm: () => void; onOuterKey: (key: string) => void }) {
    const [asking, setAsking] = useState(true);
    return (
      <div onKeyDown={(event) => onOuterKey(event.key)}>
        {asking ? (
          <ConfirmBlock confirmLabel="Delete" onConfirm={onConfirm} onKeep={() => setAsking(false)}>
            Delete <b>Studio</b>? This can't be undone.
          </ConfirmBlock>
        ) : <p>Kept</p>}
      </div>
    );
  }

  it("announces the question as an alert and starts on Keep", () => {
    render(<Example onConfirm={() => {}} onOuterKey={() => {}} />);
    expect(screen.getByRole("alert")).toHaveTextContent("Delete Studio? This can't be undone.");
    expect(screen.getByRole("button", { name: "Keep" })).toHaveFocus();
    expect(screen.getByRole("button", { name: "Delete" })).toHaveClass("danger");
  });

  it("confirms only from the danger button", async () => {
    const user = userEvent.setup();
    const onConfirm = vi.fn();
    render(<Example onConfirm={onConfirm} onOuterKey={() => {}} />);
    await user.click(screen.getByRole("button", { name: "Delete" }));
    expect(onConfirm).toHaveBeenCalledOnce();
  });

  it("keeps on Keep", async () => {
    const user = userEvent.setup();
    const onConfirm = vi.fn();
    render(<Example onConfirm={onConfirm} onOuterKey={() => {}} />);
    await user.click(screen.getByRole("button", { name: "Keep" }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByText("Kept")).toBeInTheDocument();
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it("keeps on Escape without letting the page see the key", async () => {
    const user = userEvent.setup();
    const onConfirm = vi.fn();
    const onOuterKey = vi.fn();
    render(<Example onConfirm={onConfirm} onOuterKey={onOuterKey} />);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(onOuterKey).not.toHaveBeenCalled();
    expect(onConfirm).not.toHaveBeenCalled();
  });
});

describe("ConfirmBlock focus", () => {
  it("gives the focus back to what asked when you keep", async () => {
    const user = userEvent.setup();
    function Asked() {
      const [asking, setAsking] = useState(false);
      return <>
        <button type="button" onClick={() => setAsking(true)}>Leave</button>
        {asking && <ConfirmBlock confirmLabel="Discard" onConfirm={() => {}} onKeep={() => setAsking(false)}>Discard it?</ConfirmBlock>}
      </>;
    }
    render(<Asked />);
    await user.click(screen.getByRole("button", { name: "Leave" }));
    expect(screen.getByRole("button", { name: "Keep" })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.getByRole("button", { name: "Leave" })).toHaveFocus();
  });
});

describe("InlineConfirm", () => {
  it("keeps on Escape where nothing around it needs the key", async () => {
    const user = userEvent.setup();
    const onOuterKey = vi.fn();
    render(<div onKeyDown={(event) => onOuterKey(event.key)}><InlineConfirm action="Delete…" confirmLabel="Delete" escapeKeeps onConfirm={() => {}} /></div>);
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.keyboard("{Escape}");
    expect(screen.getByRole("button", { name: "Delete…" })).toHaveFocus();
    expect(onOuterKey).not.toHaveBeenCalled();
  });

  it("asks from its action button, starting on Keep, and confirms from the danger button", async () => {
    const user = userEvent.setup();
    const onConfirm = vi.fn();
    render(<InlineConfirm action="Delete…" confirmLabel="Delete with 2 items" onConfirm={onConfirm} />);
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    expect(screen.getByRole("button", { name: "Keep" })).toHaveFocus();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete with 2 items" }));
    expect(onConfirm).toHaveBeenCalledOnce();
  });

  it("shows its question beside the buttons when it has one", async () => {
    const user = userEvent.setup();
    render(<InlineConfirm action="Remove leader…" confirmLabel="Remove" question="Remove Main and its menu?" onConfirm={() => {}} />);
    expect(screen.queryByText("Remove Main and its menu?")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Remove leader…" }));
    expect(screen.getByText("Remove Main and its menu?")).toBeVisible();
  });

  it("returns focus to its action button on Keep", async () => {
    const user = userEvent.setup();
    const onConfirm = vi.fn();
    render(<InlineConfirm action="Delete…" confirmLabel="Delete" onConfirm={onConfirm} />);
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Keep" }));
    expect(screen.getByRole("button", { name: "Delete…" })).toHaveFocus();
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it("does not take the action button's focus when it first appears", () => {
    render(<InlineConfirm action="Delete…" confirmLabel="Delete" onConfirm={() => {}} />);
    expect(screen.getByRole("button", { name: "Delete…" })).not.toHaveFocus();
  });

  it("leaves Escape to the page around it", async () => {
    const user = userEvent.setup();
    const onOuterKey = vi.fn();
    render(<div onKeyDown={(event) => onOuterKey(event.key)}><InlineConfirm action="Delete…" confirmLabel="Delete" onConfirm={() => {}} /></div>);
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.keyboard("{Escape}");
    expect(onOuterKey).toHaveBeenCalledWith("Escape");
    expect(screen.getByRole("button", { name: "Keep" })).toBeInTheDocument();
  });
});

describe("NameField", () => {
  it("labels the field and shows no problem while there is none", () => {
    render(<NameField id="name" label="Name" value="Studio" problem={null} onChange={() => {}} />);
    const field = screen.getByRole("textbox", { name: "Name" });
    expect(field).toHaveAttribute("aria-invalid", "false");
    expect(field).not.toHaveAttribute("aria-describedby");
    expect(field).toHaveAttribute("autocomplete", "off");
  });

  it("marks the field invalid and describes it with the problem, quietly by default", () => {
    render(<NameField id="name" label="Leader name" value="" problem="Name this leader." onChange={() => {}} />);
    const field = screen.getByRole("textbox", { name: "Leader name" });
    expect(field).toHaveAttribute("aria-invalid", "true");
    expect(field).toHaveAccessibleDescription("Name this leader.");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("announces the problem as an alert when asked", () => {
    render(<NameField id="name" label="Name" value="" problem="Name this Bench to create it." announce onChange={() => {}} />);
    expect(screen.getByRole("alert")).toHaveTextContent("Name this Bench to create it.");
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveAccessibleDescription("Name this Bench to create it.");
  });

  it("passes typing, keys and focus through to the input", async () => {
    const user = userEvent.setup();
    const onEnter = vi.fn();
    function Example() {
      const [name, setName] = useState("");
      return <NameField id="name" label="Name" value={name} maxLength={5} autoFocus problem={null} onChange={(event) => setName(event.target.value)} onKeyDown={(event) => event.key === "Enter" && onEnter()} />;
    }
    render(<Example />);
    const field = screen.getByRole("textbox", { name: "Name" });
    expect(field).toHaveFocus();
    await user.keyboard("Client work{Enter}");
    expect(field).toHaveValue("Clien");
    expect(onEnter).toHaveBeenCalledOnce();
  });
});
