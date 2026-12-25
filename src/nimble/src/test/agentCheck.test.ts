/// <reference types="node" />

import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, it, vi } from "vitest";

const { rustModuleFilters } = await vi.importActual<{
  rustModuleFilters: (modules: string[], listing: string) => string[];
}>("../../scripts/agent-check.mjs");

const PROCESSES = { timeout: 60_000 };

it("runs related tests for paths unique to each Git state and for edits that cancel out", PROCESSES, () => {
  const root = mkdtempSync(join(tmpdir(), "nimble-agent-check-"));
  const stagedThenRestored = "src/nimble/src/Bench & Workspace.test.tsx";
  const committedThenRestored = "src/nimble/src/Workspace.ts";
  const committedOnly = "src/nimble/src/Committed.ts";
  const stagedOnly = "src/nimble/src/Staged.ts";
  const unstagedOnly = "src/nimble/src/Unstaged.ts";
  const untracked = "src/nimble/src/Added.ts";
  const gitConfig = [
    "-c", "user.name=Nimble tests", "-c", "user.email=nimble@example.test",
    "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false",
  ];
  const git = (...args: string[]) => execFileSync("git", [...gitConfig, ...args], { cwd: root, encoding: "utf8" });
  try {
    git("init", "--initial-branch=main");
    for (const file of [stagedThenRestored, committedThenRestored, committedOnly, stagedOnly, unstagedOnly]) {
      mkdirSync(dirname(join(root, file)), { recursive: true });
      writeFileSync(join(root, file), "original\n");
    }
    git("add", ".");
    git("commit", "-m", "Initial files");
    git("switch", "--quiet", "-c", "change");
    for (const file of [committedThenRestored, committedOnly]) {
      writeFileSync(join(root, file), "branch change\n");
    }
    git("add", "--", committedThenRestored, committedOnly);
    git("commit", "-m", "Change Workspace");
    writeFileSync(join(root, committedThenRestored), "original\n");

    for (const file of [stagedThenRestored, stagedOnly]) {
      writeFileSync(join(root, file), "staged change\n");
    }
    git("add", "--", stagedThenRestored, stagedOnly);
    writeFileSync(join(root, stagedThenRestored), "original\n");

    expect(git("diff", "--name-only", "main", "--", committedThenRestored, stagedThenRestored)).toBe("");
    writeFileSync(join(root, unstagedOnly), "unstaged change\n");
    writeFileSync(join(root, untracked), "untracked change\n");

    const app = join(root, "src", "nimble");
    const script = join(app, "scripts", "agent-check.mjs");
    mkdirSync(dirname(script), { recursive: true });
    copyFileSync(join(dirname(fileURLToPath(import.meta.url)), "../../scripts/agent-check.mjs"), script);
    const vitest = join(app, "node_modules", "vitest");
    mkdirSync(vitest, { recursive: true });
    writeFileSync(join(vitest, "package.json"), '{"name":"vitest"}');
    writeFileSync(join(vitest, "vitest.mjs"), "console.log(JSON.stringify(process.argv.slice(2)))");

    const output = execFileSync(process.execPath, [script, "changed"], { cwd: app, encoding: "utf8" });
    expect(output).toContain(JSON.stringify([
      "related", "--run",
      "src/Added.ts",
      "src/Bench & Workspace.test.tsx",
      "src/Committed.ts",
      "src/Staged.ts",
      "src/Unstaged.ts",
      "src/Workspace.ts",
    ]));
    expect(output).toContain("PASS Frontend");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

it("runs enclosing Rust tests for a leaf with no tests and keeps covered leaves narrow", () => {
  const listing = [
    "tiling::tests::a_pointer_drop_assigns_the_zone: test",
    "tiling::rules::tests::display_rules_match_by_stable_id: test",
    "workspace::tests::loads_the_bench: test",
  ].join("\n");
  expect(rustModuleFilters(["tiling::placement::"], listing)).toEqual(["tiling::"]);
  expect(rustModuleFilters(["tiling::rules::"], listing)).toEqual(["tiling::rules::"]);
  expect(rustModuleFilters(["appearance::"], listing)).toEqual([]);
  expect(() => rustModuleFilters(["tiling::placement::"], "")).toThrow(/No Rust unit tests/);
});
