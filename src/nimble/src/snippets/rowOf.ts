export function rowOf(list: HTMLElement | null, name: string): HTMLButtonElement | null {
  return list?.querySelector<HTMLButtonElement>(`[data-snippet="${CSS.escape(name)}"]`) ?? null;
}
