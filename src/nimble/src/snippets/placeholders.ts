export const MARKER = "{cursor}";
export const CLIPBOARD = "{clipboard}";
export const TODAY = "{today}";
export const TODAY_LONG = "{today:long}";
export const TIME = "{time}";
export const PLACEHOLDERS = /(\{cursor\}|\{clipboard\}|\{today\}|\{today:long\}|\{time\})/;

const two = (part: number) => String(part).padStart(2, "0");

export function today(now = new Date()): string {
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
}

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

const MOMENTS: Record<string, (now: Date) => string> = {
  [TODAY]: today,
  [TODAY_LONG]: (now) => `${now.getDate()} ${MONTHS[now.getMonth()]} ${now.getFullYear()}`,
  [TIME]: (now) => `${two(now.getHours())}:${two(now.getMinutes())}`,
};

export const MOMENT_NAMES = Object.keys(MOMENTS);

export function momentOf(placeholder: string, now = new Date()): string {
  return MOMENTS[placeholder](now);
}

export function dated(text: string, now = new Date()): string {
  return text.includes("{t") ? text.replace(/\{today\}|\{today:long\}|\{time\}/g, (name) => momentOf(name, now)) : text;
}

export function unmarked(text: string): string {
  return text.split(MARKER).join("");
}

const MEANT: Record<string, string> = {
  cursor: MARKER,
  clipboard: CLIPBOARD,
  today: TODAY,
  date: TODAY,
  datetoday: TODAY,
  todaydate: TODAY,
  todaysdate: TODAY,
  currentdate: TODAY,
  todaylong: TODAY_LONG,
  datelong: TODAY_LONG,
  longdate: TODAY_LONG,
  time: TIME,
  timenow: TIME,
  currenttime: TIME,
};
const LONG_ENOUGH = 5;

function oneSlip(written: string, name: string): boolean {
  let start = 0;
  while (start < written.length && written[start] === name[start]) start += 1;
  const [rest, wanted] = [written.slice(start), name.slice(start)];
  return rest.slice(1) === wanted.slice(1) || rest.slice(1) === wanted || rest === wanted.slice(1)
    || (rest.length > 1 && rest[0] === wanted[1] && rest[1] === wanted[0] && rest.slice(2) === wanted.slice(2));
}

function meantBy(written: string): string | undefined {
  const plain = written.toLowerCase().replace(/[^a-z]/g, "");
  return MEANT[plain] ?? Object.entries(MEANT).find(([name]) => name.length >= LONG_ENOUGH && oneSlip(plain, name))?.[1];
}

export interface NearMiss {
  written: string;
  meant: string;
  at: number;
}

export function nearMiss(text: string): NearMiss | null {
  for (const { 0: written, 1: name, index } of text.matchAll(/\{([A-Za-z][A-Za-z :_'’-]{2,24})\}/g)) {
    if (/[${%#\\]/.test(text[index - 1] ?? "") || text[index + written.length] === "}") continue;
    const meant = meantBy(name);
    if (meant && meant !== written) return { written, meant, at: index };
  }
  return null;
}
