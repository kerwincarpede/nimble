/// <reference types="node" />

import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it, vi } from "vitest";

const { putBackSettings } = await vi.importActual<{
  putBackSettings: (runSuite: (flag: string) => void, folder: string) => void;
}>("../../scripts/changed-settings.mjs");

it("puts settings back only when a stopped desktop run left a record", () => {
  const folder = mkdtempSync(join(tmpdir(), "nimble-settings-"));
  const runSuite = vi.fn();
  try {
    putBackSettings(runSuite, join(folder, "never-made"));
    putBackSettings(runSuite, folder);
    expect(runSuite).not.toHaveBeenCalled();

    writeFileSync(join(folder, "app-theme"), "0");
    putBackSettings(runSuite, folder);
    expect(runSuite).toHaveBeenCalledExactlyOnceWith("--put-back-settings");
  } finally {
    rmSync(folder, { recursive: true });
  }
});
