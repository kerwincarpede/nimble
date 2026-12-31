import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import Marked from "./Marked";
import type { Mark } from "./snippetFilter";

function drawn(text: string, { marks = [], tags = true }: { marks?: Mark[]; tags?: boolean } = {}) {
  const { container } = render(<Marked text={text} marks={marks} tags={tags} />);
  const all = (selector: string) => [...container.querySelectorAll(selector)].map(({ textContent }) => textContent);
  return { text: container.textContent, tags: all(".snippet-tag"), marks: all("mark") };
}

describe("Marked", () => {
  it("tags the clipboard only where it is pasted", () => {
    expect(drawn("Re {clipboard} now")).toEqual({ text: "Re Clipboard now", tags: ["Clipboard"], marks: [] });
    expect(drawn("{!clipboard} ${clipboard} {{clipboard}}")).toEqual({ text: "{clipboard} ${clipboard} {{clipboard}}", tags: [], marks: [] });
    expect(drawn("{clipboard}", { tags: false }).text).toBe("{clipboard}");
  });

  it("keeps the marks on their letters after an escaped name", () => {
    const text = "At {!time} for tea";
    const at = text.indexOf("tea");
    expect(drawn(text, { marks: [[4, 8], [at, at + 3]] })).toEqual({ text: "At {time} for tea", tags: [], marks: ["tim", "tea"] });
  });

  it("closes the gap between a tag and the punctuation after it", () => {
    expect(drawn("{clipboard} , {clipboard} .").text).toBe("Clipboard, Clipboard.");
    expect(drawn("{clipboard} .env and {time} , then").text).toBe("Clipboard .env and {time} , then");
  });
});
