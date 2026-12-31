import { describe, expect, it } from "vitest";
import { brokenFile } from "./snippetError";

const folder = "The configuration is not valid: /Users/someone/Library/Application Support/com.nimble.app/";

describe("a settings file Nimble can't read", () => {
  it.each([
    ["a wrong value", `${folder}settings.toml: line 5, column 14: The snippet "Sign off" must be text, or a table with text.`, "settings.toml, line 5, column 14", 'The snippet "Sign off" must be text, or a table with text.'],
    ["a syntax error", `${folder}settings.toml: TOML parse error at line 3, column 24\n  |\n3 | Email = "me@example.com\n  |                        ^\ninvalid basic string, expected \`"\`\n`, "settings.toml, line 3, column 24", 'Invalid basic string, expected `"`.'],
    ["a Windows path", 'The configuration is not valid: C:\\Users\\someone\\AppData\\Roaming\\com.nimble.app\\work.toml: line 2, column 1: A setting is not valid.', "work.toml, line 2, column 1", "A setting is not valid."],
    ["a file with no line", `${folder}settings.toml: This file includes itself.`, "settings.toml", "This file includes itself."],
    ["another failure", "Error: The disk is full", null, "The disk is full."],
  ])("names the place and the reason for %s", (_, error, place, reason) => {
    expect(brokenFile(error)).toEqual({ place, reason });
  });
});
