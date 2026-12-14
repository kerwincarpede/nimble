import { describe, expect, it } from "vitest";
import type { WhatShows } from "../../bar/api";
import { blocksOf, movedText, stepped, withBlockOrder } from "./capsuleOrder";

const row = (id: WhatShows["id"], zone: WhatShows["zone"]): WhatShows => ({ id, zone, enabled: true });

describe("capsule order", () => {
  it("puts a place's new order back into the slots its capsules held", () => {
    expect(withBlockOrder(["cpu", "workspaces", "memory", "clock"], ["memory", "cpu"])).toEqual(["memory", "workspaces", "cpu", "clock"]);
  });

  it("steps within a place and stops at either end", () => {
    expect(stepped(["cpu", "memory"], "memory", -1)).toEqual(["memory", "cpu"]);
    expect(stepped(["cpu", "memory"], "cpu", -1)).toBeNull();
    expect(stepped(["cpu", "memory"], "memory", 1)).toBeNull();
  });

  it("says what a moved capsule now sits next to", () => {
    const name = (id: string) => id.toUpperCase();
    expect(movedText(["memory", "cpu"], "memory", name)).toBe("MEMORY moved above CPU.");
    expect(movedText(["cpu", "memory"], "memory", name)).toBe("MEMORY moved below CPU.");
  });

  it("splits a group into the zones the preset places together", () => {
    expect(blocksOf([row("frontApp", "start"), row("ai", "start"), row("cpu", "end"), row("clock", "end")])).toEqual([["frontApp", "ai"], ["cpu", "clock"]]);
  });
});
