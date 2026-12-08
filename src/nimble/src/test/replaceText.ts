import type { UserEvent } from "@testing-library/user-event";

export async function replaceText(user: UserEvent, field: HTMLElement, value: string) {
  if (!value) {
    await user.clear(field);
    return;
  }
  await user.click(field);
  await user.keyboard("{Control>}a{/Control}");
  await user.paste(value);
}
