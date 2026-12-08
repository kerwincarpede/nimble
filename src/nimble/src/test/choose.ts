import { screen, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";

export async function choose(user: UserEvent, dropdown: HTMLElement, option: string | RegExp) {
  await user.click(dropdown);
  await user.click(within(screen.getByRole("listbox")).getByRole("option", { name: option }));
}
