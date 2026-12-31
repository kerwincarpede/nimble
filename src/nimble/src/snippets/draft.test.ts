import { describe, expect, it } from "vitest";
import { copyName, cursorTooFar, draftOf, reconciled, withApps, withMarker } from "./draft";

const address = { name: "Address", text: "1 Main Road", apps: ["Slack"] };

describe("draft", () => {
  it("counts what the cursor has to move over", () => {
    expect(cursorTooFar(`{cursor}${"a".repeat(5000)}`)).toBe(false);
    expect(cursorTooFar(`{cursor}${"a".repeat(5001)}`)).toBe(true);
    expect(cursorTooFar(`${"a".repeat(6000)}{cursor}`)).toBe(false);
    expect(cursorTooFar(`{cursor}${"e\u0301".repeat(4000)}`)).toBe(false);
    expect(cursorTooFar("a".repeat(6000))).toBe(false);
  });

  it("keeps one marker, where you put it", () => {
    expect(withMarker("a{cursor}bc", 10, 10)).toEqual({ text: "ab{cursor}c", caret: 10 });
  });

  it("adds each app once, whatever its case", () => {
    expect(withApps(["Slack"], [" slack", "", "Teams "])).toEqual(["Slack", "Teams"]);
  });

  it("finds a free name for a copy", () => {
    expect(copyName("Address", [address])).toBe("Address copy");
    expect(copyName("Address", [{ ...address, name: "Address copy" }, { ...address, name: "Address copy 2" }])).toBe("Address copy 3");
  });

  it("follows the file only where you have no edits", () => {
    const draft = draftOf(address);
    const moved = { ...address, text: "2 Main Road" };
    expect(reconciled(draft, [address])).toBe(draft);
    expect(reconciled(draft, [moved])).toMatchObject({ id: draft.id, text: "2 Main Road", opened: moved });
    const mine = { ...draft, text: "3 Main Road" };
    expect(reconciled(mine, [moved])).toBe(mine);
    expect(reconciled({ ...draft, text: moved.text }, [moved])).toMatchObject({ opened: moved });
    expect(reconciled(draft, [])).toBeNull();
    expect(reconciled(mine, [])).toBe(mine);
  });
});
