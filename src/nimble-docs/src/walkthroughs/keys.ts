// The reader's own names for the modifier keys. Pages are built with the Windows and Linux names.
const NAMES = {
	mac: { Alt: '⌥', Shift: '⇧', Ctrl: '⌃', Super: '⌘', Drag: '⌘', Backspace: '⌫' },
	windows: { Super: 'Win', Drag: 'Ctrl' },
	linux: { Drag: 'Ctrl' },
} as const;
export type System = keyof typeof NAMES;

export function system(): System {
	const name = (navigator as Navigator & { userAgentData?: { platform?: string } }).userAgentData?.platform || navigator.platform;
	return /mac|iphone|ipad/i.test(name) ? 'mac' : /win/i.test(name) ? 'windows' : 'linux';
}
export const keyName = (key: string, on: System): string => (NAMES[on] as Record<string, string>)[key] ?? key;
export const chordName = (chord: string, on: System): string => chord.split('+').map((key) => keyName(key, on)).join(on === 'mac' ? ' ' : '+');

const escape = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;');
/** A step's text as HTML: `[[Alt+L]]` is a key and `**Launch**` is bold. */
export const stepHtml = (text: string): string => escape(text)
	.replace(/\[\[(.+?)\]\](?!\])/g, (_, chord: string) => `<kbd data-keys="${chord}">${chordName(chord, 'linux')}</kbd>`)
	.replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>');
