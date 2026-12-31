const PLACE = /^(?:The configuration is not valid: )?(?:[^\n]*[\\/])?([^\\/\n:]+\.toml)[:,] ?(?:(?:TOML parse error at )?line (\d+), column (\d+):?)?\s*/;
const QUOTED_LINE = /^\s*\d*\s*\|.*$/gm;

export function brokenFile(error: string): { place: string | null; reason: string } {
  const text = error.replace(/^Error: /, "");
  const found = PLACE.exec(text);
  const reason = (found ? text.slice(found[0].length) : text).replace(QUOTED_LINE, "").replace(/\s+/g, " ").trim();
  return {
    place: found && (found[2] ? `${found[1]}, line ${found[2]}, column ${found[3]}` : found[1]),
    reason: reason.charAt(0).toUpperCase() + reason.slice(1).replace(/[^.!?]$/, "$&."),
  };
}
