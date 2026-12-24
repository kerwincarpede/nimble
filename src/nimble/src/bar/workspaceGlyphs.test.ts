import { describe, expect, it } from "vitest";
import { workspaceGlyph } from "./workspaceGlyphs";

describe("a Workspace's picture", () => {
  it.each([["Code", "code"], ["WEB", "web"], ["2: mail", "mail"], ["Client photos", "work"], ["dev-server", "code"], ["Écrire", null], ["1", null], ["", null], ["Codeword", null]])(
    "reads %s as %s", (name, glyph) => { expect(workspaceGlyph(name)).toBe(glyph); },
  );
});
