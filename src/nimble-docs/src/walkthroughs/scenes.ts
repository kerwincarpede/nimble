// The animated walkthroughs in the docs. Each is a small desktop and a list of steps; <Walkthrough scene="…" /> plays it.
//
// To add one, add an entry to `scenes`:
// - Places are in a stage 800 wide and 400 high. Use the helpers in geometry.ts, so windows go where Nimble puts them.
// - `start` is what shows before step 1. Each step keeps what came before and changes only what its frames name.
// - A step's `frames` play in order, `at` milliseconds after the step starts. `null` closes a window.
// - In `text` and `keys`, Alt, Shift, Ctrl, Super and Drag become the reader's own keys (⌥ ⇧ ⌃ ⌘ on a Mac).
//   Write `[[Alt+L]]` for keys and `**Launch**` for names in the app.
// Keep steps short: the text has to make sense without the picture, for people who can't see it or have motion turned off.
import { accordion, column, stacked, strip, tiles, type Rect } from './geometry';

export type App = 'editor' | 'browser' | 'chat' | 'notes' | 'terminal' | 'calendar' | 'music';
export interface Frame {
	at?: number;
	windows?: Partial<Record<App, Rect | null>>;
	/** The window with focus, drawn with an outline. */
	focus?: App | null;
	pointer?: { x: number; y: number; down?: boolean } | null;
	/** Where a dragged window will land. */
	drop?: Rect | null;
	/** Saved places or zones, drawn as dashed outlines. */
	outlines?: (Rect & { label?: string })[];
	/** The Workspace that shows on each display's bar. */
	bar?: number[];
	menu?: string | null;
	/** The key chosen in the open menu. */
	hot?: string | null;
	/** Keys that are lit on the `board`. */
	lit?: string[];
	/** What the `board` shows, or a message over the desktop in other scenes. */
	result?: string | null;
}
export interface Step {
	text: string;
	/** Keys drawn under the desktop, with 'then' between ones pressed in turn. `hold` keeps them down, and a number fills them up over that many milliseconds. */
	keys?: string[];
	hold?: boolean | number;
	frames: Frame[];
}
export interface Scene {
	label: string;
	displays?: (Rect & { workspaces?: number[] })[];
	menus?: Record<string, { title: string; items: [key: string, label: string, kind: string][] }>;
	board?: string[];
	start: Frame;
	steps: Step[];
}

const whole = { x: 0, y: 0, w: 800, h: 400 };
const inside = ({ x, y, w, h }: Rect, bar = false): Rect => ({ x: x + 10, y: y + (bar ? 40 : 10), w: w - 20, h: h - (bar ? 50 : 20) });
const area = inside(whole);
const place = (apps: App[], rects: Rect[]): Partial<Record<App, Rect>> => Object.fromEntries(apps.map((app, i) => [app, rects[i]]));
const row = (apps: App[], weights = apps.map(() => 1), within = area) => place(apps, tiles(within, weights));
/** The middle of a window's title bar, where a drag starts. */
const title = (r: Rect) => ({ x: r.x + r.w / 2, y: r.y + 16 });
const middle = (r: Rect) => ({ x: r.x + r.w / 2, y: r.y + r.h / 2 });
/** A window under the pointer that holds it by the title bar. */
const held = (r: Rect, at: { x: number; y: number }, w = r.w, h = r.h): Rect => ({ x: at.x - w / 2, y: at.y - 16, w, h, z: 20 });
/** Press on a window's title bar, drag it and let go. `after` is what the drop does. */
function drag(app: App, from: Rect, to: { x: number; y: number }, drop: Rect | null, after: Frame, during: Frame = {}): Frame[] {
	return [
		{ pointer: title(from) },
		{ at: 650, pointer: { ...title(from), down: true }, focus: app, windows: { [app]: { ...from, z: 20 } } },
		{ at: 1000, ...during, pointer: { ...to, down: true }, windows: { [app]: held(from, to) } },
		{ at: 1750, drop },
		{ at: 2500, pointer: to, drop: null, ...after },
	];
}

const [third1, third2, third3] = [0, 1, 2].map((i) => column(area, i, 3));
const [left, right] = [column(area, 0, 2), column(area, 1, 2)];
const zone = { main: tiles(area, [25, 50, 25])[1], left: tiles(area, [25, 50, 25])[0], right: tiles(area, [25, 50, 25])[2] };
const zones = [{ ...zone.main, label: '1' }, { ...zone.left, label: '2' }, { ...zone.right, label: '3' }];

const shared = strip(area, 3, 1);
const loose = { x: 90, y: 50, w: 380, h: 250, z: 2 };
const floating = { x: 430, y: 110, w: 320, h: 230, z: 5 };

const saved = {
	editor: tiles(area, [58, 42])[0],
	browser: stacked(tiles(area, [58, 42])[1], 0, 2),
	terminal: stacked(tiles(area, [58, 42])[1], 1, 2),
};
const moved = { editor: { x: 250, y: 60, w: 400, h: 290, z: 1 }, browser: { x: 90, y: 130, w: 330, h: 230, z: 2 } };
const beforeRun: Frame = { windows: { ...moved, terminal: null }, outlines: [saved.editor, saved.browser, saved.terminal], focus: null };

const first = { x: 0, y: 0, w: 470, h: 400, workspaces: [1, 2] }, second = { x: 490, y: 50, w: 310, h: 300, workspaces: [3, 4] };
const onFirst = inside(first, true), onSecond = inside(second, true);
const desk = inside(whole, true);
const bar = [{ ...whole, workspaces: [1, 2, 3] }];

const mainMenu: Record<string, { title: string; items: [string, string, string][] }> = {
	main: { title: 'Main', items: [['B', 'Browser', 'App'], ['S', 'Online shop', 'Bench'], ['T', 'Start server', 'Command'], ['W', 'Writing …', 'Menu']] },
	writing: { title: 'Main › Writing', items: [['C', 'Calendar', 'App'], ['D', 'Drafts', 'Folder'], ['N', 'Notes', 'App']] },
};
const desktop: Frame = { windows: { editor: { x: 60, y: 30, w: 470, h: 330, z: 1 } }, focus: 'editor' };
const opened = { browser: { x: 350, y: 50, w: 400, h: 320, z: 2 }, notes: { x: 480, y: 90, w: 270, h: 260, z: 3 } };

export const scenes = {
	leader: {
		label: 'Opening things from a leader menu',
		menus: mainMenu,
		start: desktop,
		steps: [
			{ text: 'Tap your leader key. The menu opens over what you’re doing.', keys: ['Leader'], frames: [{ at: 300, menu: 'main' }] },
			{ text: 'Press a key to go. [[B]] opens the browser, and the menu closes.', keys: ['B'], frames: [{ at: 250, hot: 'B' }, { at: 700, menu: null, hot: null }, { at: 900, windows: { browser: opened.browser }, focus: 'browser' }] },
			{ text: 'A key can open another menu. Here, [[W]] holds everything for writing.', keys: ['Leader', 'then', 'W'], frames: [{ at: 300, menu: 'main' }, { at: 1100, hot: 'W' }, { at: 1500, menu: 'writing', hot: null }] },
			{ text: 'Press a key in that menu, or [[Backspace]] to go back. [[Esc]] closes it.', keys: ['N'], frames: [{ at: 400, hot: 'N' }, { at: 850, menu: null, hot: null }, { at: 1050, windows: { notes: opened.notes }, focus: 'notes' }] },
		],
	},
	chord: {
		label: 'Choosing cuts without the menu',
		start: desktop,
		steps: [
			{ text: 'Hold your leader key and press [[B]]. The browser opens, and no menu shows.', keys: ['Leader', 'then', 'B'], hold: true, frames: [{ at: 1250, windows: { browser: opened.browser }, focus: 'browser' }] },
			{ text: 'Keep holding and press [[M]] as well. Each cut opens in turn.', keys: ['Leader', 'M'], hold: true, frames: [{ at: 600, windows: { music: { x: 130, y: 120, w: 300, h: 240, z: 3 } }, focus: 'music' }] },
		],
	},
	toggle: {
		label: 'Bringing an app forward, then hiding it',
		menus: mainMenu,
		start: { windows: { browser: { ...opened.browser, z: 0 }, editor: { x: 60, y: 30, w: 470, h: 330, z: 1 } }, focus: 'editor' },
		steps: [
			{ text: 'The browser is open behind your editor. Its cut, [[B]], brings it forward.', keys: ['Leader', 'then', 'B'], frames: [{ at: 300, menu: 'main' }, { at: 1100, hot: 'B' }, { at: 1450, menu: null, hot: null }, { at: 1600, windows: { browser: { ...opened.browser, z: 3 } }, focus: 'browser' }] },
			{ text: 'Press [[B]] again while the browser is in front. It goes away, and you’re back in your editor.', keys: ['Leader', 'then', 'B'], frames: [{ at: 300, menu: 'main' }, { at: 1100, hot: 'B' }, { at: 1450, menu: null, hot: null }, { at: 1600, windows: { browser: null }, focus: 'editor' }] },
			{ text: 'Press it once more to bring the browser back.', keys: ['Leader', 'then', 'B'], frames: [{ at: 300, menu: 'main' }, { at: 1100, hot: 'B' }, { at: 1450, menu: null, hot: null }, { at: 1600, windows: { browser: { ...opened.browser, z: 3 } }, focus: 'browser' }] },
		],
	},
	trigger: {
		label: 'Three ways to open a leader menu',
		menus: mainMenu,
		start: desktop,
		steps: [
			{ text: '**Tap:** press the key and let go. The menu opens when you release it.', keys: ['Leader'], frames: [{ menu: null }, { at: 450, menu: 'main' }] },
			{ text: '**Hold:** keep the key down, for 300 ms to begin with. A quicker press types the key as usual.', keys: ['Space'], hold: 900, frames: [{ menu: null }, { at: 950, menu: 'main' }] },
			{ text: '**Shortcut:** press a few keys together, such as [[Ctrl+Alt+Space]].', keys: ['Ctrl', 'Alt', 'Space'], frames: [{ menu: null }, { at: 350, menu: 'main' }] },
		],
	},
	hyper: {
		label: 'What the Hyper key sends',
		board: ['Caps Lock', '=', 'Ctrl', 'Alt', 'Shift', 'Super', '+', 'E'],
		start: { lit: [], result: 'Nothing pressed' },
		steps: [
			{ text: 'Hold your Hyper key. Apps see all four modifiers held down.', frames: [{ at: 300, lit: ['Caps Lock'] }, { at: 650, lit: ['Caps Lock', 'Ctrl', 'Alt', 'Shift', 'Super'], result: 'Hyper is down' }] },
			{ text: 'Press another key with it. Few apps use shortcuts with four modifiers, so it’s nearly always free.', frames: [{ at: 500, lit: ['Caps Lock', 'Ctrl', 'Alt', 'Shift', 'Super', 'E'], result: 'Hyper + E opens your editor' }] },
			{ text: 'Tap it on its own for **Quick Press**, such as **Escape**.', frames: [{ lit: [], result: null }, { at: 600, lit: ['Caps Lock'] }, { at: 850, lit: [], result: 'Escape' }] },
		],
	},
	'bench-run': {
		label: 'Launch, Switch and Rearrange compared',
		start: beforeRun,
		steps: [
			{ text: '**Launch** opens what’s closed, here the terminal, and puts every window in its saved place.', keys: ['Launch'], frames: [beforeRun, { at: 1200, windows: saved, focus: 'editor' }] },
			{ text: '**Switch** opens only what’s closed. Windows you already have open stay where they are.', keys: ['Switch'], frames: [beforeRun, { at: 1200, windows: { terminal: { ...saved.terminal, z: 3 } }, focus: 'terminal' }] },
			{ text: '**Rearrange** moves the open windows back to their places, and opens nothing.', keys: ['Rearrange'], frames: [beforeRun, { at: 1200, windows: { editor: saved.editor, browser: saved.browser }, focus: 'editor' }] },
		],
	},
	'bench-launch': {
		label: 'How a Launch opens and places windows',
		start: { windows: {}, focus: null, outlines: [{ ...saved.editor, label: '1' }, { ...saved.browser, label: '2' }, { ...saved.terminal, label: '3' }] },
		steps: [
			{ text: 'Items open in order. The editor opens wherever it likes, and Nimble moves its window to its saved place.', keys: ['Launch'], frames: [{ at: 300, windows: { editor: { x: 230, y: 60, w: 380, h: 270, z: 1 } }, focus: 'editor' }, { at: 1300, windows: { editor: saved.editor } }] },
			{ text: 'The browser is slow to start. After a second without its window, Nimble opens the next item.', frames: [{ at: 1300, windows: { terminal: { x: 380, y: 150, w: 300, h: 200, z: 3 } }, focus: 'terminal' }, { at: 2200, windows: { terminal: saved.terminal } }] },
			{ text: 'When the browser’s window turns up, Nimble still puts it in its place. It keeps watching for late windows for 15 seconds after the last item.', frames: [{ at: 500, windows: { browser: { x: 110, y: 40, w: 420, h: 300, z: 4 } }, focus: 'browser' }, { at: 1500, windows: { browser: saved.browser } }] },
		],
	},
	workspaces: {
		label: 'Switching Workspaces and sending a window',
		displays: bar,
		start: { windows: row(['editor', 'terminal'], [1, 1], desk), focus: 'editor', bar: [1] },
		steps: [
			{ text: 'Press [[Alt+2]] to go to Workspace 2. The windows on Workspace 1 wait out of sight.', keys: ['Alt', '2'], frames: [{ at: 400, windows: { editor: null, terminal: null, ...row(['browser', 'notes'], [1, 1], desk) }, focus: 'notes', bar: [2] }] },
			{ text: 'Press [[Alt+Shift+1]] to send the window you’re using to Workspace 1 and follow it there.', keys: ['Alt', 'Shift', '1'], frames: [{ at: 400, windows: { browser: null, ...row(['editor', 'terminal', 'notes'], [1, 1, 1], desk) }, focus: 'notes', bar: [1] }] },
			{ text: 'Back on Workspace 2, the browser has the space to itself.', keys: ['Alt', '2'], frames: [{ at: 400, windows: { editor: null, terminal: null, notes: null, browser: desk }, focus: 'browser', bar: [2] }] },
		],
	},
	displays: {
		label: 'Workspaces on two displays',
		displays: [first, second],
		start: { windows: { ...row(['editor', 'terminal'], [1, 1], onFirst), chat: onSecond }, focus: 'editor', bar: [1, 3] },
		steps: [
			{ text: 'Workspaces 1 and 2 live on the left display, 3 and 4 on the right. [[Alt+2]] changes only the left one.', keys: ['Alt', '2'], frames: [{ at: 400, windows: { editor: null, terminal: null, browser: onFirst }, focus: 'browser', bar: [2, 3] }] },
			{ text: '[[Alt+4]] changes only the right one.', keys: ['Alt', '4'], frames: [{ at: 400, windows: { chat: null, calendar: onSecond }, focus: 'calendar', bar: [2, 4] }] },
			{ text: 'To take a window to the other display, send it to a Workspace that lives there. From the browser, [[Alt+Shift+4]] does it.', keys: ['Alt', 'Shift', '4'], frames: [{ focus: 'browser' }, { at: 800, windows: place(['calendar', 'browser'], tiles(onSecond, [1, 1])), focus: 'browser', bar: [2, 4] }] },
			{ text: 'Or press [[Alt+Shift+O]] to take it to the next display, onto the Workspace showing there.', keys: ['Alt', 'Shift', 'O'], frames: [{ at: 400, windows: { browser: onFirst, calendar: onSecond }, focus: 'browser' }] },
			{ text: 'At the edge of a display, the focus and move keys carry on to the next one. [[Alt+L]] from the browser focuses the calendar.', keys: ['Alt', 'L'], frames: [{ at: 300, focus: 'calendar' }] },
		],
	},
	'workspace-actions': {
		label: 'Actions that run when you switch Workspaces',
		displays: bar,
		start: { windows: row(['editor', 'terminal'], [1, 1], desk), focus: 'editor', bar: [1], result: null },
		steps: [
			{ text: 'Press [[Alt+2]]. Workspace 2’s **When you switch to** actions run in order. Here, two **Open an app** actions open the browser and your notes.', keys: ['Alt', '2'], frames: [
				{ at: 400, windows: { editor: null, terminal: null }, focus: null, bar: [2] },
				{ at: 1000, windows: { browser: desk }, focus: 'browser', result: 'Opened · Browser' },
				{ at: 1800, windows: row(['browser', 'notes'], [1, 1], desk), focus: 'notes', result: 'Opened · Notes' },
				{ at: 3000, result: null },
			] },
			{ text: 'Press [[Alt+1]]. Workspace 2’s **When you leave** actions run first, such as a command that saves your draft, then Workspace 1’s own.', keys: ['Alt', '1'], frames: [
				{ at: 400, windows: { browser: null, notes: null, ...row(['editor', 'terminal'], [1, 1], desk) }, focus: 'editor', bar: [1] },
				{ at: 1000, result: 'Ran · exit 0' },
				{ at: 2600, result: null },
			] },
			{ text: 'Press [[Alt+3]] and then [[Alt+2]] straight away. You only passed through Workspace 3, so its actions don’t run.', keys: ['Alt', '3', 'then', 'Alt', '2'], frames: [
				{ at: 300, windows: { editor: null, terminal: null, chat: desk }, focus: 'chat', bar: [3] },
				{ at: 1150, windows: { chat: null, ...row(['browser', 'notes'], [1, 1], desk) }, focus: 'notes', bar: [2] },
			] },
		],
	},
	'window-keys': {
		label: 'Focusing, moving and resizing windows from the keyboard',
		start: { windows: row(['editor', 'browser', 'chat']), focus: 'editor' },
		steps: [
			{ text: '[[Alt+L]] focuses the window on the right. [[J]], [[I]] and [[K]] go left, up and down, like arrow keys.', keys: ['Alt', 'L'], frames: [{ at: 300, focus: 'browser' }] },
			{ text: 'Add [[Shift]] to move the window. It swaps places with its neighbour.', keys: ['Alt', 'Shift', 'L'], frames: [{ at: 300, windows: row(['editor', 'chat', 'browser']) }] },
			{ text: '[[Alt+=]] grows the window and [[Alt+-]] shrinks it. The window beside it makes up the difference.', keys: ['Alt', '='], frames: [{ at: 300, windows: row(['editor', 'chat', 'browser'], [1, .8, 1.2]) }] },
			{ text: '[[Alt+0]] makes every window the same size again.', keys: ['Alt', '0'], frames: [{ at: 300, windows: row(['editor', 'chat', 'browser']) }] },
			{ text: '[[Alt+F]] fills the display. Press it again to go back.', keys: ['Alt', 'F'], frames: [{ at: 300, windows: { browser: { ...area, z: 5 } } }, { at: 2000, windows: { browser: { ...third3, z: 5 } } }] },
		],
	},
	groups: {
		label: 'Making a group of windows and taking it apart',
		start: { windows: row(['editor', 'browser', 'chat']), focus: 'chat' },
		steps: [
			{ text: 'Tiles starts as one row. With Chat focused, **Join left** stacks it under the window on its left. Press [[Alt+Shift+;]], then [[J]].', keys: ['Alt', 'Shift', ';', 'then', 'J'], frames: [{ at: 400, windows: { editor: left, browser: stacked(right, 0, 2), chat: stacked(right, 1, 2) } }] },
			{ text: '**Tiles or Accordion** ([[Alt+T]]) changes only that group. Its windows now overlap, and the editor stays put.', keys: ['Alt', 'T'], frames: [{ at: 400, windows: place(['browser', 'chat'], accordion(right, 2, 1, 34, true)) }] },
			{ text: '**Flatten the layout** puts every window back in one row. Press [[Alt+Shift+;]], then [[F]].', keys: ['Alt', 'Shift', ';', 'then', 'F'], frames: [{ at: 400, windows: row(['editor', 'browser', 'chat']) }] },
		],
	},
	drag: {
		label: 'Rearranging tiles with the mouse',
		start: { windows: row(['editor', 'browser', 'chat']), focus: 'editor' },
		steps: [
			{ text: 'Drag a window to the **centre** of another to swap them.', frames: drag('chat', third3, middle(third1), third1, { windows: row(['chat', 'browser', 'editor']) }) },
			{ text: 'Drop it on an **edge** to insert it there. The bottom edge splits that tile in two.', frames: drag('editor', third3, { x: 400, y: 355 }, stacked(third2, 1, 2), { windows: { chat: left, browser: stacked(right, 0, 2), editor: stacked(right, 1, 2) } }) },
			{ text: 'Drag a **border** to resize. The windows beside it take up the space.', frames: [
				{ pointer: { x: left.x + left.w, y: 190 } }, { at: 650, pointer: { x: left.x + left.w, y: 190, down: true } },
				{ at: 900, pointer: { x: 265, y: 190, down: true }, windows: { chat: tiles(area, [1, 2])[0], browser: stacked(tiles(area, [1, 2])[1], 0, 2), editor: stacked(tiles(area, [1, 2])[1], 1, 2) } },
				{ at: 1800, pointer: { x: 265, y: 190 } },
			] },
		],
	},
	float: {
		label: 'Floating a window above the tiles and tiling it again',
		start: { windows: row(['editor', 'browser', 'chat']), focus: 'chat' },
		steps: [
			{ text: '**Float or tile** takes the window out of the layout: [[Alt+X]] with the Nimble keys. It floats above, and the others share its space.', keys: ['Alt', 'X'], frames: [{ at: 300, windows: { ...row(['editor', 'browser']), chat: floating } }] },
			{ text: 'Drag it wherever you like. It stays above the tiles, and hides and comes back with its Workspace.', frames: drag('chat', floating, { x: 300, y: 70 }, null, { windows: { chat: { ...held(floating, { x: 300, y: 70 }), z: 5 } } }) },
			{ text: 'Press [[Alt+X]] again to tile it in its old place.', keys: ['Alt', 'X'], frames: [{ pointer: null }, { at: 300, windows: row(['editor', 'browser', 'chat']) }] },
		],
	},
	scrolling: {
		label: 'Scrolling through a strip of windows',
		start: { windows: place(['editor', 'browser', 'chat', 'notes'], strip(area, 4, 1)), focus: 'browser' },
		steps: [
			{ text: 'The window you’re using sits in the centre. [[Alt+L]] scrolls the next one in.', keys: ['Alt', 'L'], frames: [{ at: 300, windows: place(['editor', 'browser', 'chat', 'notes'], strip(area, 4, 2)), focus: 'chat' }] },
			{ text: '[[Alt+H]] goes back the other way. With Nimble keys, it’s [[Alt+J]].', keys: ['Alt', 'H'], frames: [{ at: 300, windows: place(['editor', 'browser', 'chat', 'notes'], strip(area, 4, 1)), focus: 'browser' }] },
			{ text: 'Or click a window at the side to bring it to the centre.', frames: [{ pointer: { x: 760, y: 210 } }, { at: 650, pointer: { x: 760, y: 210, down: true } }, { at: 850, pointer: { x: 760, y: 210 }, windows: place(['editor', 'browser', 'chat', 'notes'], strip(area, 4, 2)), focus: 'chat' }] },
			{ text: '[[Alt+=]] gives the main window more room and [[Alt+-]] gives it less.', keys: ['Alt', '='], frames: [{ pointer: null }, { at: 300, windows: place(['editor', 'browser', 'chat', 'notes'], strip(area, 4, 2, .06)) }] },
		],
	},
	columns: {
		label: 'Working in columns with the Scrolling keys',
		start: { windows: place(['editor', 'browser', 'chat', 'notes'], strip(area, 4, 1)), focus: 'browser' },
		steps: [
			{ text: '[[Alt+[]] takes the next window into this column. The two share it, and scroll together.', keys: ['Alt', '['], frames: [{ at: 300, windows: { browser: { ...stacked(shared[1], 0, 2), z: 4 }, chat: { ...stacked(shared[1], 1, 2), z: 4 }, notes: shared[2] } }] },
			{ text: '[[Alt+]]] takes the window you’re using out again, into a column of its own.', keys: ['Alt', ']'], frames: [{ at: 300, windows: place(['editor', 'chat', 'browser', 'notes'], strip(area, 4, 2)) }] },
			{ text: '[[Alt+R]] steps the column through half the display, two-thirds and the width in your settings.', keys: ['Alt', 'R'], frames: [{ at: 300, windows: place(['editor', 'chat', 'browser', 'notes'], strip(area, 4, 2, .25)) }, { at: 1900, windows: place(['editor', 'chat', 'browser', 'notes'], strip(area, 4, 2, 1 / 6)) }, { at: 3000, windows: place(['editor', 'chat', 'browser', 'notes'], strip(area, 4, 2)) }] },
			{ text: '[[Alt+F]] gives the column the whole display. Press it again to go back.', keys: ['Alt', 'F'], frames: [{ at: 300, windows: { ...place(['editor', 'chat', 'notes'], [area, area, area]), browser: { ...area, z: 5 } } }, { at: 2000, windows: place(['editor', 'chat', 'browser', 'notes'], strip(area, 4, 2)) }] },
		],
	},
	snap: {
		label: 'Snapping a window to part of the display',
		start: { windows: { editor: { x: 300, y: 130, w: 440, h: 240, z: 1 }, browser: loose }, focus: 'browser' },
		steps: [
			{ text: '[[Ctrl+Alt+←]] fills the left half. The other arrows fill the other halves.', keys: ['Ctrl', 'Alt', '←'], frames: [{ at: 300, windows: { browser: { x: 0, y: 0, w: 400, h: 400, z: 2 } } }] },
			{ text: '[[Ctrl+Alt+I]] fills the top right corner. [[U]], [[J]] and [[K]] are the other three.', keys: ['Ctrl', 'Alt', 'I'], frames: [{ at: 300, windows: { browser: { x: 400, y: 0, w: 400, h: 200, z: 2 } } }] },
			{ text: '[[Ctrl+Alt+E]] fills the left two-thirds.', keys: ['Ctrl', 'Alt', 'E'], frames: [{ at: 300, windows: { browser: { x: 0, y: 0, w: 533, h: 400, z: 2 } } }] },
			{ text: '[[Ctrl+Alt+Backspace]] puts the window back where it was before you snapped it.', keys: ['Ctrl', 'Alt', 'Backspace'], frames: [{ at: 300, windows: { browser: loose } }] },
		],
	},
	'zone-drag': {
		label: 'Dropping windows into zones',
		start: { windows: { browser: zone.main, editor: zone.left }, focus: 'editor' },
		steps: [
			{ text: 'Hold [[Drag]] while you drag a window. The zones appear, and the window lands in the one you drop it on.', keys: ['Drag'], hold: true, frames: drag('editor', zone.left, middle(zone.right), zone.right, { windows: { editor: zone.right }, outlines: [] }, { outlines: zones }) },
			{ text: 'Drop it on a zone that’s in use and the windows stack, with the new one in front.', keys: ['Drag'], hold: true, frames: drag('editor', zone.right, middle(zone.main), zone.main, { windows: { editor: { ...zone.main, z: 3 } }, outlines: [] }, { outlines: zones }) },
			{ text: 'Drag a window out without the key to float it above the layout.', frames: drag('editor', { ...zone.main, z: 3 }, { x: 600, y: 32 }, null, { windows: { editor: { ...held(zone.main, { x: 600, y: 32 }), z: 3 } } }) },
		],
	},
} satisfies Record<string, Scene>;
export type SceneName = keyof typeof scenes;
