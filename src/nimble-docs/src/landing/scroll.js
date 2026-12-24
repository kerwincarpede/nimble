// How the page moves from section to section, so each scroll ends with a heading and its windows in view.
// Swipes use the browser's own snapping, which stops them at the next section. A mouse wheel moves in steps too short
// for that, and the browser would put the page back after each one, so a wheel or a key starts one unbroken glide here.
const root = document.documentElement,
  GAP = 140, // ms without a wheel step that ends a gesture
  AGAIN = 600, // ms between sections while a wheel keeps turning
  NEAR = 60, // px from a section where snapping can start without a visible jump
  PULL = 9.5; // how hard a glide is drawn to its section: it arrives in about 0.6 s

// A trackpad reports pixels, three units of wheelDelta to each, though Safari can round one off. A wheel reports lines,
// another ratio, or fractions of a pixel on a Mac. When unsure this says no, because a wheel must never reach the
// browser's snapping.
const precise = (e, mac) => e.deltaMode === 0 && Math.abs(e.wheelDeltaY + e.deltaY * 3) <= 1 && (!mac || Number.isInteger(e.deltaY));

// Whether something under the pointer still has room to scroll that way itself.
const inner = (n, dir) => {
  for (; n && n !== document.body && n !== root; n = n.parentElement) {
    if (n.matches('dialog')) return true;
    const room = dir > 0 ? n.scrollHeight - n.clientHeight - n.scrollTop : n.scrollTop;
    if (room > 1 && /auto|scroll/.test(getComputedStyle(n).overflowY)) return true;
  }
  return false;
};

// sections: their elements in order. still(): true when the page must not move, such as during a drag.
export function makeScroll({ sections, mac, reduced, still }) {
  let timer,
    turned = -GAP,
    size = 0,
    peak = 0, // the largest step of this gesture
    stepped = 0,
    swiping = false,
    firm = false, // at rest on a section
    rest = 0,
    kept, // where keep() put the page
    target = null,
    to = null, // where a glide is going, as a stop
    y = 0,
    v = 0,
    last = 0;
  const end = () => root.scrollHeight - innerHeight,
    stops = () => [...sections.map((s) => Math.min(s.offsetTop, end())), end()],
    nearest = (at = stops()) => at.reduce((best, p, i) => (Math.abs(p - scrollY) < Math.abs(at[best] - scrollY) ? i : best), 0),
    aligned = () => Math.abs(stops()[nearest()] - scrollY) < NEAR,
    // Sections taller than the display need free scrolling, or their ends could never be read.
    fits = () => !reduced() && sections.every((s) => s.offsetHeight <= innerHeight + 1);
  const snap = (on) => {
    if (on === root.classList.contains('snaps')) return;
    if (on && (reduced() || !aligned())) return;
    root.classList.toggle('snaps', on);
  };

  /* ---------- The glide: a spring with no overshoot, moved by each frame, that keeps its speed when it is sent on ---------- */
  const tick = (now) => {
    if (still()) to = null;
    if (to === null) return;
    const goal = stops()[to],
      dt = Math.min(0.034, Math.max(0.001, (now - last) / 1000)),
      x = y - goal,
      b = v + PULL * x,
      k = Math.exp(-PULL * dt);
    last = now;
    y = goal + (x + b * dt) * k;
    v = (v - PULL * b * dt) * k;
    const there = Math.abs(y - goal) < 1 && Math.abs(v) < 40;
    if (there) {
      y = goal;
      to = null;
    }
    scrollTo({ top: y, behavior: 'instant' });
    if (!there) requestAnimationFrame(tick);
  };
  const glide = (i) => {
    const fresh = to === null;
    snap(false); // the browser would pull each frame back to a section
    to = i;
    stepped = performance.now();
    if (!fresh) return;
    y = scrollY;
    v = 0;
    last = stepped;
    requestAnimationFrame(tick);
  };
  // The next stop that way, counted from the glide's own when there is one.
  const step = (dir) => {
    const at = stops();
    let i = to;
    if (i === null) {
      i = dir > 0 ? at.findIndex((p) => p > scrollY + 2) : at.findLastIndex((p) => p < scrollY - 2);
      if (i < 0) return;
    } else i = Math.min(at.length - 1, Math.max(0, i + dir));
    if (i !== to) glide(i);
  };
  const stop = () => {
    to = null;
    target = null;
  };

  const settled = (ms) => {
    firm = false;
    clearTimeout(timer);
    timer = setTimeout(() => {
      target = null;
      rest = nearest();
      firm = aligned();
    }, ms);
  };
  addEventListener(
    'wheel',
    (e) => {
      if (e.ctrlKey || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
      const now = performance.now(),
        first = now - turned > GAP,
        dir = Math.sign(e.deltaY),
        was = size;
      turned = now;
      size = Math.abs(e.deltaY);
      peak = first ? size : Math.max(peak, size);
      // The first step of a gesture decides. A whole notch is 120, which a swipe can also pass through later on, and a
      // fast wheel sends the odd step that looks like a swipe.
      if (first) swiping = precise(e, mac) && e.wheelDeltaY % 120 !== 0;
      else if (!precise(e, mac)) swiping = false;
      if (swiping) {
        stop();
        if (first) snap(true);
        return;
      }
      snap(false);
      if (!fits() || still() || inner(e.target, dir)) {
        stop();
        return;
      }
      e.preventDefault();
      const since = now - stepped,
        back = to !== null && Math.sign(stops()[to] - scrollY) === -dir;
      // One turn of the wheel is one section. It goes on when the wheel keeps turning, but not while it only runs down.
      const more = since > AGAIN && size > 3 && size >= was && size > peak / 2;
      if (more || back || (first && (to === null || since > AGAIN / 2))) {
        target = null;
        step(dir);
      }
    },
    { passive: false },
  );
  addEventListener(
    'touchstart',
    () => {
      stop();
      snap(true);
    },
    { passive: true },
  );
  // Taking hold of the scroll bar, which belongs to the page itself, ends a glide. Other clicks let it arrive.
  addEventListener('pointerdown', (e) => {
    if (e.target === root) to = null;
  });
  addEventListener('keydown', (e) => {
    if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return;
    if (e.key === 'Home' || e.key === 'End') to = null; // the browser goes there itself
    const n = e.target,
      down = e.key === 'ArrowDown' || e.key === 'PageDown' || (e.key === ' ' && !e.shiftKey),
      up = e.key === 'ArrowUp' || e.key === 'PageUp' || (e.key === ' ' && e.shiftKey);
    if (!(down || up) || !fits() || still() || document.querySelector('dialog[open]')) return;
    if (n.closest?.('input, textarea, select, [contenteditable]') || (e.key === ' ' && n.closest?.('a, button'))) return;
    e.preventDefault();
    if (e.repeat && performance.now() - stepped < AGAIN) return;
    target = null;
    step(down ? 1 : -1);
  });
  addEventListener(
    'scroll',
    () => {
      if (!firm || scrollY !== kept) settled(GAP);
    },
    { passive: true },
  );
  rest = nearest();
  firm = aligned();
  if (matchMedia('(hover: none), (pointer: coarse)').matches) snap(true);
  return {
    // The section a link is heading for, until the page arrives or someone scrolls.
    get target() {
      return target;
    },
    head(id) {
      stop();
      target = id;
      settled(GAP * 2);
    },
    // After a resize the sections have moved, so a page at rest goes back to the one it was on.
    keep() {
      if (!firm || reduced() || root.classList.contains('snaps')) return;
      const at = stops()[rest];
      // A page already there may be setting off for a link's section, which another scroll would cancel.
      if (Math.abs(at - scrollY) < 1) return;
      scrollTo({ top: at, behavior: 'instant' });
      kept = scrollY;
    },
  };
}
