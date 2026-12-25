/// <reference types="node" />

import { existsSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it, vi } from "vitest";

type Homes = {
  createHomesFolder: () => string;
  removeHomesFolder: (path: string, options?: { limit?: number; remove?: (folder: string) => void }) => Promise<void>;
};

const homes = () => vi.importActual<Homes>("../../scripts/throwaway-folder.mjs");

it("removes the desktop tests' homes with everything in them", async () => {
  const { createHomesFolder, removeHomesFolder } = await homes();
  const folder = createHomesFolder();
  writeFileSync(join(mkdtempSync(join(folder, "nimble-desktop-home-")), "settings.toml"), "");
  await removeHomesFolder(folder);
  expect(existsSync(folder)).toBe(false);
});

it("tries again while a closing app still holds a file", async () => {
  const { removeHomesFolder } = await homes();
  const remove = vi.fn()
    .mockImplementationOnce(() => { throw new Error("EPERM"); })
    .mockImplementationOnce(() => { throw new Error("EPERM"); });
  await removeHomesFolder(join(tmpdir(), "homes"), { remove });
  expect(remove).toHaveBeenCalledTimes(3);
});

it("says which folder it left when a file is never let go", async () => {
  const { removeHomesFolder } = await homes();
  const said = vi.spyOn(console, "error").mockImplementation(() => {});
  await removeHomesFolder("held-homes", { limit: 0, remove: () => { throw new Error("EPERM"); } });
  expect(said).toHaveBeenCalledWith("Left held-homes in place: EPERM");
});
