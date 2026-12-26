import { describe, expect, it } from "vitest";
import { MAX_URLS, blankTarget, linksOf, linksTarget, targetProblem, unquoted } from "./types";

describe("pasted paths", () => {
  it("drops the quotes File Explorer copies a path with, on Windows only", () => {
    expect(unquoted("\"C:\\My Apps\\run.exe\"", "windows")).toBe("C:\\My Apps\\run.exe");
    expect(unquoted("C:\\My Apps ", "windows")).toBe("C:\\My Apps ");
    expect(unquoted("\"", "windows")).toBe("\"");
    expect(unquoted("\"/tmp/a\"", "linux")).toBe("\"/tmp/a\"");
  });
});

describe("website lists", () => {
  it("keeps one address a website and makes more a list", () => {
    expect(linksTarget(["https://a.example"])).toEqual({ type: "url", url: "https://a.example" });
    expect(linksTarget(["https://a.example", "https://b.example"])).toEqual({ type: "urls", urls: ["https://a.example", "https://b.example"] });
    expect(linksOf({ type: "url", url: "https://a.example" })).toEqual(["https://a.example"]);
    expect(linksOf({ type: "urls", urls: ["x:1", "y:2"] })).toEqual(["x:1", "y:2"]);
    expect(blankTarget("urls", "linux")).toEqual({ type: "urls", urls: ["", ""] });
  });

  it("needs two to fifty full addresses, as the backend does", () => {
    const good = "https://a.example";
    expect(targetProblem({ type: "urls", urls: [good, good] }, "macos")).toBeNull();
    expect(targetProblem({ type: "urls", urls: [good] }, "macos")).toBe("Add at least two websites.");
    expect(targetProblem({ type: "urls", urls: [good, "example.com"] }, "macos")).toMatch(/every website/);
    expect(targetProblem({ type: "urls", urls: Array(MAX_URLS + 1).fill(good) }, "macos")).toBe("Open at most 50 websites with one action.");
  });
});

describe("addresses", () => {
  it.each(["localhost:3000", "example.com:8080/x", "192.168.1.4:80", "https://", "http:/"])("does not take %s for a full address", (url) => {
    expect(targetProblem({ type: "url", url }, "linux")).toMatch(/full address/);
  });

  it.each(["http://localhost:3000", "https://example.com", "mailto:me@example.com", "vscode://file/a:1", "tel:123"])("takes %s", (url) => {
    expect(targetProblem({ type: "url", url }, "linux")).toBeNull();
  });
});

describe("commands", () => {
  it("states the output limit in the same unit as its field", () => {
    const command = { mode: "shell" as const, script: "make", cwd: null, env: [], timeoutMs: 1000, maxOutputBytes: 1024 * 1024 };
    expect(targetProblem({ type: "command", command }, "linux")).toBeNull();
    expect(targetProblem({ type: "command", command: { ...command, maxOutputBytes: 1024 * 1024 + 1 } }, "linux")).toBe("Keep at most 1024 KB of output.");
  });
});
