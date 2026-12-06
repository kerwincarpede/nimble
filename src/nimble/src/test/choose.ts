import { fireEvent, screen, within } from "@testing-library/react";

export function choose(dropdown: HTMLElement, option: string | RegExp) {
  fireEvent.click(dropdown);
  fireEvent.click(within(screen.getByRole("listbox")).getByRole("option", { name: option }));
}
