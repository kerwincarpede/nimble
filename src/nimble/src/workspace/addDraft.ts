import { newShellCommand, type CommandSpec } from "../runtime/types";

export interface AddDraft {
  path: string;
  url: string;
  name: string;
  command: CommandSpec;
}

export function newAddDraft(): AddDraft {
  return { path: "", url: "", name: "", command: newShellCommand() };
}

export function typedSomething({ path, url, name, command }: AddDraft): boolean {
  return [path, url, name, command.mode === "shell" ? command.script : command.program, command.cwd].some((text) => text?.trim());
}
