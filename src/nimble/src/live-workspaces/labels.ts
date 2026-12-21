export interface Labelled {
  name: string;
  label?: string | null;
}

export function validLabel(text: string): string | null {
  const letters = [...text.trim()];
  if (letters.length !== 1) return null;
  const upper = letters[0].toUpperCase();
  return [...upper].length === 1 && /^(?:\p{Alphabetic}|[0-9])$/u.test(letters[0]) ? upper : null;
}

function chosenLabel({ name, label }: Labelled): string | null {
  return label || (/^[0-9]+$/.test(name) ? name : null);
}

export function workspaceLabels(rows: readonly Labelled[]): string[] {
  const chosen = rows.map(chosenLabel);
  const taken = new Set(chosen.filter((label) => label !== null));
  const placed = chosen.map((label, index) => {
    const number = String(index + 1);
    if (label !== null || taken.has(number)) return label;
    taken.add(number);
    return number;
  });
  return placed.map((label, index) => {
    if (label !== null) return label;
    let number = index + 2;
    while (taken.has(String(number))) number += 1;
    taken.add(String(number));
    return String(number);
  });
}

export function labelProblem(text: string, rows: readonly Labelled[], own?: string): string | null {
  if (!text.trim()) return null;
  const label = validLabel(text);
  if (!label) return "Use one letter or digit.";
  const user = rows.find((row) => row.name !== own && chosenLabel(row) === label);
  return user ? `${user.name} already uses ${label}. Choose another label.` : null;
}
