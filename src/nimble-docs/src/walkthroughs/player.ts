// Plays a scene from scenes.ts: once when it scrolls into view, and again when the reader asks.
import { appWindow, reduced } from '../landing/kit.js';
import type { Rect } from './geometry';
import { chordName, keyName, system } from './keys';
import { scenes, type App, type Frame, type Scene, type SceneName } from './scenes';

const W = 800, H = 400;
const box = (el: HTMLElement, { x, y, w, h, z }: Rect) => {
	Object.assign(el.style, { left: `${(x / W) * 100}%`, top: `${(y / H) * 100}%`, width: `${(w / W) * 100}%`, height: `${(h / H) * 100}%` });
	if (z !== undefined) el.style.zIndex = String(z);
};
const make = (className: string, parent: HTMLElement, text = '') => {
	const el = document.createElement('div');
	el.className = className;
	el.textContent = text;
	parent.append(el);
	return el;
};
/** Everything that shows once these frames have played. */
const merge = (frames: Frame[]): Frame => frames.reduce((all, frame) => ({ ...all, ...frame, windows: { ...all.windows, ...frame.windows } }), {});

class WalkThrough extends HTMLElement {
	private scene!: Scene;
	private stage!: HTMLElement;
	private dock!: HTMLElement;
	private toggle!: HTMLButtonElement;
	private buttons!: HTMLButtonElement[];
	private windows = new Map<App, HTMLElement>();
	private menus = new Map<string, HTMLElement>();
	private bars: HTMLElement[] = [];
	private caps = new Map<string, HTMLElement>();
	private ring!: HTMLElement;
	private drop!: HTMLElement;
	private pointer!: HTMLElement;
	private outlines!: HTMLElement;
	private result?: HTMLElement;
	private timers: number[] = [];
	private step = -1;
	private playing = false;
	private on = system();

	connectedCallback() {
		if (this.scene) return;
		this.scene = scenes[this.dataset.scene as SceneName];
		this.stage = this.querySelector('.walk-stage')!;
		this.dock = this.querySelector('.walk-dock')!;
		this.toggle = this.querySelector('.walk-toggle')!;
		this.buttons = [...this.querySelectorAll<HTMLButtonElement>('.walk-steps button')];
		this.querySelectorAll<HTMLElement>('[data-keys]').forEach((key) => (key.textContent = chordName(key.dataset.keys!, this.on)));
		this.build();
		this.snap(merge([this.scene.start]));
		this.buttons.forEach((button, i) => button.addEventListener('click', () => this.play(i, false)));
		this.toggle.addEventListener('click', () => {
			if (this.playing) this.stop();
			else this.play(this.step >= this.scene.steps.length - 1 || this.step < 0 ? 0 : this.step, true);
		});
		if (reduced) return;
		const seen = new IntersectionObserver(([entry]) => {
			if (!entry.isIntersecting) return;
			seen.disconnect();
			if (this.step < 0) this.play(0, true);
		}, { threshold: .7 });
		seen.observe(this.stage);
	}

	disconnectedCallback() { this.stop(); }

	private build() {
		const { scene, stage } = this;
		for (const display of scene.board ? [] : scene.displays ?? [{ x: 0, y: 0, w: W, h: H }]) {
			const screen = make('walk-display', stage);
			box(screen, display);
			if (!display.workspaces) continue;
			const bar = make('walk-bar', screen);
			display.workspaces.forEach((n) => (make('', bar, String(n)).dataset.n = String(n)));
			this.bars.push(bar);
		}
		this.outlines = make('walk-outlines', stage);
		const frames = [scene.start, ...scene.steps.flatMap((step) => step.frames)];
		for (const app of new Set(frames.flatMap((frame) => Object.keys(frame.windows ?? {}) as App[]))) {
			const el: HTMLElement = appWindow(app);
			el.classList.add('gone');
			stage.append(el);
			this.windows.set(app, el);
		}
		this.ring = make('walk-ring', stage);
		this.drop = make('walk-drop', stage);
		for (const [name, { title, items }] of Object.entries(scene.menus ?? {})) {
			const menu = make('walk-menu', stage);
			make('walk-menu-title', menu, title);
			for (const [key, label, kind] of items) {
				const line = make('walk-menu-row', menu);
				line.dataset.k = key;
				make('kc', line, key);
				make('', line, label);
				make('walk-kind', line, kind);
			}
			this.menus.set(name, menu);
		}
		if (scene.board) {
			const board = make('walk-board', stage);
			for (const key of scene.board) {
				const sign = key === '=' || key === '+';
				const cap = make(sign ? 'walk-sign' : 'kc', board, sign ? key : keyName(key, this.on));
				if (!sign) this.caps.set(key, cap);
			}
			this.result = make('walk-result', stage);
		} else if (frames.some((frame) => frame.result)) this.result = make('walk-toast', stage);
		this.pointer = make('walk-pointer', stage);
		this.pointer.innerHTML = '<svg viewBox="0 0 24 24"><path d="M5 3l14 9-6.5 1.2L9 19z"/></svg>';
	}

	/** Shows what a frame names and leaves the rest alone. */
	private show(frame: Frame) {
		for (const [app, rect] of Object.entries(frame.windows ?? {}) as [App, Rect | null][]) {
			const el = this.windows.get(app)!;
			if (rect && el.classList.contains('gone')) {
				// Opens where it belongs instead of flying in from its last place.
				el.style.transition = 'none';
				box(el, rect);
				void el.offsetWidth;
				el.style.transition = '';
			} else if (rect) box(el, rect);
			el.classList.toggle('gone', !rect);
			if (rect && el.dataset.focus !== undefined) box(this.ring, { ...rect, z: rect.z ?? 1 });
		}
		if (frame.focus !== undefined) {
			for (const [app, el] of this.windows) {
				if (app === frame.focus) el.dataset.focus = '';
				else delete el.dataset.focus;
			}
			const el = frame.focus && this.windows.get(frame.focus);
			if (el) {
				const { left, top, width, height, zIndex } = el.style;
				Object.assign(this.ring.style, { left, top, width, height, zIndex });
			}
			this.ring.classList.toggle('on', !!el);
		}
		if (frame.outlines) {
			this.outlines.replaceChildren();
			for (const { label = '', ...rect } of frame.outlines) box(make('walk-outline', this.outlines, label), rect);
		}
		if (frame.drop !== undefined) {
			if (frame.drop) box(this.drop, { ...frame.drop, z: 15 });
			this.drop.classList.toggle('on', !!frame.drop);
		}
		if (frame.pointer !== undefined) {
			const at = frame.pointer;
			if (at) {
				if (!this.pointer.classList.contains('on')) this.pointer.style.transition = 'opacity .2s';
				Object.assign(this.pointer.style, { left: `${(at.x / W) * 100}%`, top: `${(at.y / H) * 100}%` });
				void this.pointer.offsetWidth;
				this.pointer.style.transition = '';
			}
			this.pointer.classList.toggle('on', !!at);
			this.pointer.classList.toggle('down', !!at?.down);
		}
		if (frame.bar) this.bars.forEach((bar, i) => [...bar.children].forEach((slot) => slot.classList.toggle('on', (slot as HTMLElement).dataset.n === String(frame.bar![i]))));
		if (frame.menu !== undefined) this.menus.forEach((menu, name) => menu.classList.toggle('on', name === frame.menu));
		if (frame.hot !== undefined) this.menus.forEach((menu) => [...menu.children].forEach((line) => line.classList.toggle('hot', (line as HTMLElement).dataset.k === frame.hot && menu.classList.contains('on'))));
		if (frame.lit) this.caps.forEach((cap, key) => cap.classList.toggle('lit', frame.lit!.includes(key)));
		if (frame.result !== undefined && this.result) this.result.textContent = frame.result;
	}

	/** Shows a frame with no movement. */
	private snap(frame: Frame) {
		this.stage.classList.add('still');
		this.show({ pointer: null, drop: null, outlines: [], menu: null, hot: null, ...frame });
		void this.stage.offsetWidth;
		this.stage.classList.remove('still');
	}

	private play(index: number, on: boolean) {
		this.clear();
		const { start, steps } = this.scene, step = steps[index];
		// The same apps always start a step from the same places, however the reader got here.
		const gone = Object.fromEntries([...this.windows.keys()].map((app) => [app, null]));
		const before = merge([{ windows: gone }, start, ...steps.slice(0, index).flatMap((earlier) => earlier.frames)]);
		if (index !== this.step + 1 || index === 0) this.snap(before);
		else if (!step.frames.some((frame) => frame.pointer)) this.show({ pointer: null });
		this.step = index;
		this.playing = on;
		this.label();
		this.buttons.forEach((button, i) => (i === index ? button.setAttribute('aria-current', 'step') : button.removeAttribute('aria-current')));
		this.keys(step.keys ?? [], step.hold);
		if (reduced) this.show(merge(step.frames));
		else for (const frame of step.frames) frame.at ? this.later(frame.at, () => this.show(frame)) : this.show(frame);
		if (!on) return;
		const last = step.frames.at(-1)?.at ?? 0;
		this.later(Math.max(last + 1900, 1200 + step.text.length * 38), () => {
			if (index + 1 < steps.length) this.play(index + 1, true);
			else this.stop();
		});
	}

	private keys(keys: string[], hold?: boolean | number) {
		this.dock.replaceChildren();
		let turn = 0;
		for (const key of keys) {
			if (key === 'then') {
				turn += 1;
				make('walk-then', this.dock, 'then');
				continue;
			}
			const cap = make(`kc${key === 'Leader' ? ' lead' : ''}`, this.dock, keyName(key, this.on));
			if (reduced) continue;
			this.later(80 + turn * 850, () => cap.classList.add('press'));
			if (typeof hold === 'number') {
				cap.style.setProperty('--hold', `${hold}ms`);
				cap.classList.add('fill');
			}
			if (hold !== true) this.later(80 + turn * 850 + (hold || 320), () => cap.classList.remove('press'));
		}
	}

	private later(ms: number, run: () => void) { this.timers.push(window.setTimeout(run, ms)); }
	private clear() {
		this.timers.forEach(clearTimeout);
		this.timers = [];
	}
	private stop() {
		this.clear();
		this.playing = false;
		this.label();
	}
	private label() {
		const ended = this.step >= this.scene.steps.length - 1;
		this.toggle.textContent = this.playing ? 'Pause' : this.step < 0 || !ended ? 'Play' : 'Play again';
	}
}
customElements.define('walk-through', WalkThrough);
