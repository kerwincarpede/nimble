export type WorkspaceGlyphName =
  | "code" | "terminal" | "web" | "chat" | "mail" | "music" | "video" | "photo" | "design" | "notes" | "files" | "calendar" | "game" | "work" | "home" | "chart" | "read" | "ai" | "build";

const WORDS: [WorkspaceGlyphName, string][] = [
  ["code", "code coding dev develop development editor ide program programming project"],
  ["terminal", "terminal term shell console ssh server servers ops infra"],
  ["web", "web browser browse browsing internet research search surf"],
  ["chat", "chat chats message messages messaging talk team teams slack discord social comms call calls meet meeting meetings"],
  ["mail", "mail email inbox post"],
  ["music", "music audio sound podcast podcasts spotify"],
  ["video", "video videos film films movie movies media tv stream streaming watch"],
  ["photo", "photo photos picture pictures image images gallery camera"],
  ["design", "design designs draw drawing art figma sketch creative"],
  ["notes", "note notes write writing draft drafts journal text plan planning todo tasks"],
  ["files", "file files folder folders doc docs document documents finder"],
  ["calendar", "calendar agenda schedule week day today"],
  ["game", "game games gaming play steam"],
  ["work", "work office job client clients admin"],
  ["home", "home main personal general life"],
  ["chart", "chart charts data finance money budget numbers stats analytics monitor monitoring"],
  ["read", "read reading book books study learn learning school"],
  ["ai", "ai agent agents assistant claude codex copilot"],
  ["build", "build builds test tests testing tools debug"],
];

const BY_WORD = new Map(WORDS.flatMap(([glyph, words]) => words.split(" ").map((word) => [word, glyph] as const)));

export function workspaceGlyph(name: string): WorkspaceGlyphName | null {
  for (const word of name.toLowerCase().split(/[^\p{L}]+/u)) {
    const glyph = BY_WORD.get(word);
    if (glyph) return glyph;
  }
  return null;
}

export function repeatedGlyphs(names: string[]): Set<string> {
  const byGlyph = new Map<WorkspaceGlyphName, string[]>();
  for (const name of names) {
    const glyph = workspaceGlyph(name);
    if (glyph) byGlyph.set(glyph, [...(byGlyph.get(glyph) ?? []), name]);
  }
  return new Set([...byGlyph.values()].filter((sharing) => sharing.length > 1).flat());
}
