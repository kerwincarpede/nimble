import { invoke } from "@tauri-apps/api/core";

/** What Settings shows about Nimble's GNOME extension. */
export type GnomeExtensionState =
  | { state: "notNeeded" }
  | { state: "unsupported"; shell: number | null; supported: number[] }
  | { state: "notInstalled" }
  | { state: "updateAvailable"; installed: number; bundled: number }
  | { state: "signInNeeded" }
  | { state: "off" }
  | { state: "ready" };

export const gnomeExtension = () => invoke<GnomeExtensionState>("gnome_extension");
export const installGnomeExtension = () => invoke<GnomeExtensionState>("gnome_extension_install");
export const removeGnomeExtension = () => invoke<GnomeExtensionState>("gnome_extension_remove");
