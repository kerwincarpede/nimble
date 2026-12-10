import { within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";

export async function choose(user: UserEvent, dropdown: HTMLElement, option: string | RegExp) {
  await user.click(dropdown);
  const list = document.getElementById(dropdown.getAttribute("aria-controls") ?? "");
  if (!list) throw new Error("The dropdown did not open its list");
  await user.click(within(list).getByRole("option", { name: option }));
}
