// The space: springs, light and the objects hanging in it. Positions are page pixels, measured to an object's centre;
// z is depth, 0 is the page itself. A chapter sets targets, this file gets things there.
const P = 1500,
  RAD = Math.PI / 180,
  clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const KEYS = ['x', 'y', 'z', 'rx', 'ry', 'rz', 'w', 'h', 'e', 'o', 's', 'd'];
// stiffness and damping ratio: places drift in with a little overshoot, angles rock, sizes and light do not.
const SPRING = {
  x: [118, 0.84],
  y: [118, 0.84],
  z: [96, 0.7],
  rx: [104, 0.56],
  ry: [104, 0.56],
  rz: [112, 0.58],
  w: [230, 1],
  h: [230, 1],
  e: [96, 0.9],
  o: [90, 1],
  s: [80, 1],
  d: [30, 1],
};
const stage = document.querySelector('.stage'),
  casts = document.querySelector('.casts');
// A phone scrolls the page apart from scripts, and often at twice their rate, so a window that a script moves shakes
// against the page under a swipe. On a touch screen each flight is worked out ahead and handed to the browser, which
// plays it in step with the scroll. Only what a finger is moving is still drawn frame by frame.
// Samsung's phones call their screens touchpads that can hover, so the first touch settles it whatever a device says.
const touch = matchMedia('(hover: none), (pointer: coarse)').matches;
// A phone, folded or open, has too little to spare for springs and moving light, so it gets plainer flights: see hop().
// An iPad runs the whole page well, and the smallest is wider than an open phone, so it is told apart by name.
const pad = /iPad/.test(navigator.userAgent) || (/Mac/.test(navigator.platform) && navigator.maxTouchPoints > 1),
  phone = !pad && Math.min(screen.width, screen.height) < 900 && (touch || /Android|iPhone|iPod|Mobile/.test(navigator.userAgent)),
  STEP = 1000 / 60;
let ahead = false,
  lite = false;
const W = { P, objs: [], reduced: false, touch, mx: 0, my: 0, cx: 0, cy: 0, eye: 0, clamp };
// Drifting repeats after this long, so that it can be handed over as one loop.
const LOOP = 54,
  wave = (n) => (n * 2 * Math.PI) / LOOP,
  SWAY = { y: wave(6), rx: wave(5), ry: wave(4), rz: wave(3) };

class Obj {
  constructor(el, o = {}) {
    Object.assign(this, {
      el,
      id: o.id,
      sized: !!o.sized,
      light: !!o.light,
      k: o.k || {},
      mass: 1,
      held: false,
      due: 0,
      next: null,
      later: null,
      zi: -1,
      asleep: false,
      bx: 0,
      by: 0,
      ph: W.objs.length * 1.7,
      eye: null,
      tape: null, // the flight being played: its animations, and the state at each moment of it
      cut: null, // when a flight was cut short, for the next to go on from
    });
    this.at = {};
    this.t = {};
    this.speed = {};
    KEYS.forEach((k) => {
      this.at[k] = this.t[k] = 0;
      this.speed[k] = 0;
    });
    this.at.w = this.t.w = o.w || 100;
    this.at.h = this.t.h = o.h || 100;
    stage.append(el);
    if (this.light) {
      [this.edge, this.sheen, this.shade] = ['edge', 'sheen', 'shade'].map((c) => el.querySelector(`.${c}`));
      this.cast = document.createElement('i');
      this.cast.className = 'cast';
      this.spill = document.createElement('i');
      this.spill.className = 'spill';
      this.spill.style.setProperty('--tint', o.tint);
      casts.append(this.spill, this.cast);
    }
    W.objs.push(this);
  }
  // Where it is and how fast it goes. Asking takes it out of a flight, so a push always starts from where it is seen.
  get v() {
    this.halt();
    return this.at;
  }
  get p() {
    this.halt();
    return this.speed;
  }
  // Head for a new place. Any earlier plan is dropped, and speed carries over.
  to(t, delay = 0) {
    clearTimeout(this.later);
    this.later = null;
    this.soon = false;
    const go = () => {
      this.later = null;
      this.soon = false;
      if (t.n !== undefined && t.n !== this.zi) this.el.style.zIndex = this.zi = t.n;
      // Already on its way there: starting again would only make it stumble.
      if (
        ahead &&
        !this.held &&
        !this.calm &&
        KEYS.every((k) => !(k in t) || Math.abs(t[k] - this.t[k]) < 0.5 / (k === 'o' || k === 's' || k === 'd' ? 500 : 1))
      )
        return;
      const dist = Math.hypot(t.x - this.v.x, t.y - this.v.y);
      for (const k of KEYS) if (k in t) this.t[k] = t[k];
      this.mass = clamp(((t.w || 300) * (t.h || 300)) / 170000, 0.75, 1.5);
      if (this.light && !W.reduced && !lite && dist > 40 && !this.held && !this.calm) this.p.z += Math.min(dist, 700) * 1.1; // lift off before travelling
      this.wake();
    };
    if (W.reduced || !delay) go();
    else {
      this.later = setTimeout(go, delay);
      this.soon = true; // waiting for its turn to leave, unlike a timer a chapter keeps in `later` itself
    }
    if (W.reduced) this.jump(t);
  }
  jump(t) {
    for (const k of KEYS)
      if (k in t) {
        this.v[k] = this.t[k] = t[k];
        this.p[k] = 0;
      }
    if (t.n !== undefined) this.el.style.zIndex = this.zi = t.n;
    this.wake();
  }
  wake() {
    this.asleep = false;
    W.run();
  }
  // Move the springs on. Says whether any is still going.
  move(dt) {
    const { at: v, t, speed: p } = this;
    let busy = this.held;
    const n = Math.ceil(dt / 0.006),
      h = dt / n;
    for (const k of KEYS) {
      if (this.held && (k === 'x' || k === 'y')) continue;
      let [K, z] = SPRING[k];
      const own = this.k[k];
      if (Array.isArray(own)) [K, z] = own;
      else {
        K = own || K;
        if (k === 'x' || k === 'y') K /= this.mass;
      }
      const c = 2 * z * Math.sqrt(K);
      if (v[k] === t[k] && p[k] === 0) continue;
      for (let i = 0; i < n; i++) {
        p[k] += ((t[k] - v[k]) * K - p[k] * c) * h;
        v[k] += p[k] * h;
      }
      const eps = k === 'o' || k === 's' || k === 'd' ? 0.002 : 0.04;
      if (Math.abs(t[k] - v[k]) < eps && Math.abs(p[k]) < eps * 14) {
        v[k] = t[k];
        p[k] = 0;
      } else busy = true;
    }
    // Sheets lean into the way they travel.
    const ease = 1 - Math.exp(-dt * 11);
    this.bx += (clamp(p.x * 0.013, -26, 26) - this.bx) * ease;
    this.by += (clamp(p.y * 0.009, -16, 16) - this.by) * ease;
    if (Math.abs(this.bx) + Math.abs(this.by) > 0.02) busy = true;
    else this.bx = this.by = 0;
    return busy;
  }
  step(dt, now) {
    let busy = this.move(dt);
    if (this.at.d > 0.01 && !W.reduced) busy = 'drift';
    this.size(this.at);
    this.draw(now);
    return busy;
  }
  size({ w, h }) {
    if (!this.sized) return;
    w = Math.round(w);
    h = Math.round(h);
    if (w !== this.lw) this.el.style.width = `${(this.lw = w)}px`;
    if (h !== this.lh) this.el.style.height = `${(this.lh = h)}px`;
  }
  // Nothing chases across the whole page: past a screen away, it joins from just out of sight.
  near() {
    const gap = this.t.y - this.at.y,
      far = innerHeight * 1.6;
    if (!this.held && Math.abs(gap) > far) this.at.y = this.t.y - Math.sign(gap) * far;
  }
  // Its place and its light at a moment, as styles. `full` spells a flat place out too, for a flight to end on.
  pose(now, full, lit = this.light) {
    const v = this.at,
      p = this.speed,
      f = W.reduced || lite ? 0 : v.d,
      a = now / 1000 + this.ph;
    const x = v.x,
      y = v.y + Math.sin(a * SWAY.y) * 7 * f,
      z = v.z,
      rx = v.rx - this.by + Math.sin(a * SWAY.rx) * 1.3 * f,
      ry = v.ry + this.bx + Math.cos(a * SWAY.ry) * 1.8 * f,
      rz = v.rz + Math.sin(a * SWAY.rz) * 0.6 * f;
    const w = this.sized ? Math.round(v.w) : v.w,
      h = this.sized ? Math.round(v.h) : v.h,
      // In a flight the sheet has its final size from the start, and is scaled to the size it should look.
      bw = this.sized ? this.lw : w,
      bh = this.sized ? this.lh : h,
      fit = full || bw !== w || bh !== h ? ` scale(${(v.w / bw).toFixed(4)},${(v.h / bh).toFixed(4)})` : '';
    const flat = !full && !rx && !ry && !rz && !z,
      X = x - bw / 2,
      Y = y - bh / 2,
      // From its own middle to the eye, and back.
      ox = ahead ? W.ox - x : 0,
      oy = ahead ? this.eye - y : 0,
      from = (l, t, d) =>
        ahead
          ? `translate(${(l + ox).toFixed(2)}px,${(t + oy).toFixed(2)}px) perspective(${P}px) translate3d(${(-ox).toFixed(2)}px,${(-oy).toFixed(2)}px,${d.toFixed(2)}px)`
          : `translate3d(${l.toFixed(2)}px,${t.toFixed(2)}px,${d.toFixed(2)}px)`;
    const o = v.o < 0.004 ? 0 : v.o,
      out = {
        el: {
          transform: flat
            ? `translate3d(${ahead || p.x || p.y ? X : Math.round(X)}px,${ahead || p.x || p.y ? Y : Math.round(Y)}px,0)${fit}`
            : `${from(X, Y, z)} rotateX(${rx.toFixed(3)}deg) rotateY(${ry.toFixed(3)}deg) rotateZ(${rz.toFixed(3)}deg)${fit}`,
          opacity: o,
        },
      };
    if (!lit || (lite && full)) return out;
    const sx = Math.sin(rx * RAD),
      sy = Math.sin(ry * RAD);
    // Key light from the upper left, in front. Turning away from it darkens a sheet, and distance hazes it.
    const key = -0.5 * sy + 0.55 * sx + 0.67 * Math.cos(rx * RAD) * Math.cos(ry * RAD),
      haze = z < -120 ? clamp((-z - 120) / 2700, 0, 0.7) : 0;
    out.shade = { opacity: clamp(v.s + haze + (0.67 - key) * 0.72, 0, 0.93).toFixed(3) };
    out.edge = { transform: `translate(${(-sy * 9).toFixed(2)}px,${(sx * 9).toFixed(2)}px)` };
    if (lite) return out; // a phone has no sheen, shadow or glow to place
    const t = ry - rx * 0.8 + rz * 0.5,
      turn = Math.min(1, Math.hypot(rx, ry) / 14);
    out.sheen = {
      opacity: (turn * (1 - haze) * (0.22 + 0.78 * Math.min(1, (Math.abs(p.rx) + Math.abs(p.ry) + Math.abs(this.bx) * 4) / 70))).toFixed(3),
      transform: `translate(${w * (0.5 + t * 0.032) - 60}px,${h / 2 - 60}px) rotate(18deg) scale(${(w / 90).toFixed(2)},${(h / 42).toFixed(2)})`,
    };
    const e = v.e,
      back = Math.min(z, 0) - 2;
    const behind = (dx, dy) => {
      const cx = x + dx,
        cy = y + dy;
      return ahead
        ? `translate(${(W.ox - 60).toFixed(1)}px,${(this.eye - 60).toFixed(1)}px) perspective(${P}px) translate3d(${(cx - W.ox).toFixed(1)}px,${(cy - this.eye).toFixed(1)}px,${back.toFixed(1)}px)`
        : `translate3d(${(cx - 60).toFixed(1)}px,${(cy - 60).toFixed(1)}px,${back.toFixed(1)}px)`;
    };
    out.cast = {
      transform: `${behind(e * 0.42, e * 0.8 + 6)} rotateZ(${rz.toFixed(2)}deg) scale(${((w * Math.cos(ry * RAD) + e * 0.3) / 120).toFixed(3)},${((h * Math.cos(rx * RAD) + e * 0.3) / 120).toFixed(3)})`,
      opacity: (o * clamp(0.85 - e / 260, 0.16, 1) * (1 - haze)).toFixed(3),
    };
    out.spill = {
      transform: `${behind(-sy * 160, h * 0.16)} scale(${((w * 1.7) / 120).toFixed(3)},${((h * 1.8) / 120).toFixed(3)})`,
      opacity: (o * (1 - haze) * (1 - v.s) * 0.9).toFixed(3),
    };
    return out;
  }
  draw(now) {
    const s = this.pose(now);
    if (this.cut !== null) delete s.edge; // it paints the whole sheet again, so it waits for the end of the next flight
    for (const n in s) Object.assign(this[n].style, s[n]);
    this.el.style.visibility = s.el.opacity ? '' : 'hidden';
  }

  /* ---------- Flights worked out ahead, for touch screens ---------- */
  // Let go of the flight where it is now.
  halt() {
    const tape = this.tape;
    if (!tape) return;
    this.tape = null;
    const ms = tape.anims[0].currentTime || 0;
    if (tape.states.length > 1) this.cut = document.timeline.currentTime;
    const { states } = tape,
      j = states.findIndex((q) => q.ms > ms),
      b = states.at(j),
      a = states[j - 1] || b, // past the end, both are the last
      f = j > 0 ? (ms - a.ms) / (b.ms - a.ms) : 1,
      mix = (m, n) => m + (n - m) * f;
    for (const k of KEYS) {
      this.at[k] = mix(a.at[k], b.at[k]);
      this.speed[k] = mix(a.speed[k], b.speed[k]);
    }
    for (const k of ['bx', 'by', 'eye']) this[k] = mix(a[k], b[k]);
    this.draw(document.timeline.currentTime);
    tape.anims.forEach((n) => n.cancel());
    this.wake();
  }
  fly(now) {
    this.halt();
    this.asleep = true;
    this.eye ??= W.eye;
    this.near();
    if (Math.abs(W.eye - this.eye) > innerHeight * 1.6) this.eye = W.eye - Math.sign(W.eye - this.eye) * innerHeight * 1.6;
    const { at, t } = this,
      { cut } = this;
    this.cut = null;
    // A flat sheet lands on whole pixels of the display, so nothing shifts when the flight is over.
    if (!t.z && !t.rx && !t.ry && !t.rz) {
      const dot = (v) => Math.round(v * devicePixelRatio) / devicePixelRatio;
      if (this.sized) Object.assign(t, { w: Math.round(t.w), h: Math.round(t.h) });
      t.x = dot(t.x - t.w / 2) + t.w / 2;
      t.y = dot(t.y - t.h / 2) + t.h / 2;
    }
    if (at.o < 0.004) {
      Object.assign(at, { w: t.w, h: t.h }); // nobody sees it change size
      if (!t.o) {
        Object.assign(at, t);
        KEYS.forEach((k) => (this.speed[k] = 0));
        this.bx = this.by = 0;
        this.eye = W.eye;
      }
    }
    this.size(t);
    const states = [],
      shots = [];
    const keep = (ms) => {
      states.push({ ms, at: { ...at }, speed: { ...this.speed }, bx: this.bx, by: this.by, eye: this.eye });
      shots.push(this.pose(now + ms, true));
    };
    for (let ms = 0, busy = true; !lite; ) {
      keep(ms);
      if (!busy || ms > 4000) break;
      const dt = ms < 400 ? 1 / 60 : 1 / 30; // finer while it is quick
      busy = this.move(dt);
      const far = W.eye - this.eye;
      if (!W.reduced && Math.abs(far) > 0.3) {
        this.eye += far * (1 - Math.exp(-dt * 7));
        busy = true;
      } else this.eye = W.eye;
      ms += dt * 1000;
    }
    if (lite) this.hop(keep);
    const len = states.at(-1).ms;
    this.draw(now + len); // where it ends, for when the flight is over
    if (states.length < 3 || states.every((q) => !q.at.o)) return this.drift();
    this.el.style.visibility = '';
    const anims = ['el', 'shade', 'sheen', 'cast', 'spill']
      .filter((n) => shots[0][n])
      .map((n) =>
        this[n].animate(
          shots.map((q, i) => ({ ...q[n], offset: states[i].ms / len })),
          len,
        ),
      );
    // Cut short, it goes on from that very moment. Otherwise the browser starts it when it is ready to show it.
    if (cut !== null) anims.forEach((n) => (n.startTime = cut));
    this.tape = { anims, states };
    anims[0].onfinish = () => {
      if (this.tape?.anims !== anims) return;
      this.tape = null;
      this.el.style.visibility = at.o ? '' : 'hidden';
      this.drift();
    };
  }
  // A phone's flight: no springs, no lean and no light. A sheet slides straight to its place and slows as it arrives.
  // One left behind in another section does not cross the page: it fades where it is and comes up in the new one.
  hop(keep) {
    const { at, t } = this,
      from = { ...at },
      eye = this.eye,
      away = Math.abs(W.eye - eye) > innerHeight / 2,
      out = away && from.o > 0.004 ? 110 : 0,
      start = away ? { ...t, y: t.y + 16, o: 0 } : from,
      slide = away ? 260 : 240 + Math.min(Math.hypot(t.x - from.x, t.y - from.y), 700) * 0.2,
      land = () => {
        for (const k of KEYS) at[k] = t[k];
        this.eye = W.eye;
      };
    KEYS.forEach((k) => (this.speed[k] = 0));
    this.bx = this.by = 0;
    if (W.reduced || (!away && Math.abs(W.eye - eye) < 0.5 && KEYS.every((k) => Math.abs(t[k] - from[k]) < 1e-3))) {
      land();
      return keep(0);
    }
    for (let ms = 0; ms < out; ms += STEP) {
      at.o = from.o * (1 - ms / out);
      keep(ms);
    }
    at.o = out ? 0 : at.o;
    keep(out); // where the slide starts. For one that fades first, the last moment in the old place: the next is in the new one
    for (let ms = away ? 0 : STEP; ms < slide; ms += STEP) {
      const f = 1 - (1 - ms / slide) ** 3;
      this.eye = away ? W.eye : eye + (W.eye - eye) * f;
      for (const k of KEYS) at[k] = start[k] + (t[k] - start[k]) * f;
      keep(out + ms);
    }
    land();
    keep(out + slide);
  }
  // Afloat, until it is sent somewhere else.
  drift() {
    if (!this.at.d || !this.at.o || W.reduced || lite) return;
    const n = 72,
      loop = this.el.animate(
        Array.from({ length: n + 1 }, (_, i) => ({ transform: this.pose((i / n) * LOOP * 1000, true, false).el.transform })),
        { duration: LOOP * 1000, iterations: Infinity },
      );
    loop.startTime = 0; // the page's own clock, which pose() goes by
    this.tape = { anims: [loop], states: [{ ms: 0, at: { ...this.at }, speed: { ...this.speed }, bx: 0, by: 0, eye: this.eye }] };
  }
}
W.Obj = Obj;

/* ---------- One clock. It stops when nothing moves. ---------- */
let last = 0,
  live = false,
  px = 0,
  py = 0,
  eye = 0,
  seen = '';
// The eye is level with a place on the page, W.eye, and not with the scroll. Browsers scroll before scripts hear of it,
// so an eye that followed the scroll would always be a frame behind, and every window with depth would shake.
const view = () => {
  if (ahead) {
    W.ox = innerWidth / 2;
    W.oy = W.eye;
    return;
  }
  W.ox = innerWidth / 2 + px * innerWidth * 0.11;
  W.oy = eye + py * innerHeight * 0.1;
  const v = `${W.ox.toFixed(1)}px ${W.oy.toFixed(1)}px`;
  if (v !== seen) stage.style.perspectiveOrigin = casts.style.perspectiveOrigin = seen = v;
};
W.look = (y, jump) => {
  const same = Math.abs(W.eye - y) < 0.5;
  W.eye = y;
  if (jump) eye = y;
  if (ahead && !same) for (const o of W.objs) o.asleep = false; // each follows the eye in its own flight
  view();
  W.run();
};
const frame = (now) => {
  const dt = Math.min(0.034, Math.max(0.001, (now - last) / 1000));
  last = now;
  let busy = false;
  const top = scrollY - innerHeight,
    bot = scrollY + innerHeight * 2;
  if (!W.reduced) {
    px += (W.mx - px) * (1 - Math.exp(-dt * 5));
    py += (W.my - py) * (1 - Math.exp(-dt * 5));
    if (Math.abs(W.mx - px) + Math.abs(W.my - py) > 0.002) busy = true;
  }
  const far = W.eye - eye;
  if (!W.reduced && Math.abs(far) > 0.3) {
    if (Math.abs(far) > innerHeight * 1.6) eye = W.eye - Math.sign(far) * innerHeight * 1.6;
    eye += (W.eye - eye) * (1 - Math.exp(-dt * 7));
    busy = true;
  } else eye = W.eye;
  view();
  for (const o of W.objs) {
    if (o.asleep) continue;
    o.near();
    const b = o.step(dt, now);
    if (!b) o.asleep = true;
    else if (b !== 'drift' || (o.v.y > top && o.v.y < bot)) busy = true;
  }
  W.after?.(now);
  if (busy && !document.hidden && !ahead) requestAnimationFrame(frame);
  else live = false;
};
W.run = () => {
  if (ahead) {
    // Before the next frame is drawn, but after whoever is asking has finished.
    if (!asked) queueMicrotask(() => send(document.timeline.currentTime));
    asked = true;
    return;
  }
  if (live) return;
  live = true;
  last = performance.now();
  requestAnimationFrame(frame);
};

/* ---------- On a touch screen: send off what has somewhere new to go, and draw only what a finger holds ---------- */
let asked = false,
  beating = false;
const send = (now, dt) => {
  asked = false;
  view();
  let busy = false;
  const began = performance.now(),
    up = W.objs.filter((o) => !o.asleep);
  // The ones cut short go first, or they would hang in the air.
  for (const o of [...up.filter((o) => o.cut !== null), ...up.filter((o) => o.cut === null)]) {
    if (o.held || o.calm) {
      if (!dt) {
        busy = true;
        continue;
      }
      o.halt();
      o.cut = null;
      o.eye = W.eye;
      if (o.step(dt, now)) busy = true;
      else o.asleep = true;
    } else if (o.later && (o.tape || (lite && o.soon)))
      continue; // about to leave: it keeps its flight until then, and on a phone it stays where it is
    // The rest can leave a frame later, so that working flights out never holds up a tap.
    else if (o.cut === null && performance.now() - began > 6) busy = true;
    else o.fly(now);
  }
  if (!busy || beating || document.hidden) return;
  beating = true;
  if (!dt) last = now;
  requestAnimationFrame(beat);
};
const beat = (now) => {
  const dt = Math.min(0.034, Math.max(0.001, (now - last) / 1000));
  last = now;
  beating = false;
  send(now, dt);
  W.after?.(now);
};
// Each sheet has its own perspective here, or moving the eye would need a script in every frame.
const lead = () => {
  if (ahead) return;
  W.ahead = ahead = true;
  lite = phone;
  document.documentElement.classList.add('ahead');
  document.documentElement.classList.toggle('lite', lite);
  stage.style.perspective = casts.style.perspective = 'none';
  for (const o of W.objs) {
    o.eye = eye;
    o.asleep = false;
  }
  if (W.objs.length) W.run();
};
if (touch) lead();
else addEventListener('touchstart', lead, { passive: true, once: true, capture: true });
document.addEventListener('visibilitychange', () => {
  if (!document.hidden) {
    if (!ahead)
      W.objs.forEach((o) => {
        o.asleep = false;
      });
    W.run();
  }
});

// Where a pointer is on the plane at depth z.
W.at = (cx, cy, z) => {
  const k = (P - z) / P,
    X = cx + scrollX,
    Y = cy + scrollY;
  return [W.ox + (X - W.ox) * k, W.oy + (Y - W.oy) * k];
};

// The part of the page a target covers, with its tilt and depth.
W.box = (t) => {
  const [a, b, c] = [t.rx, t.ry, t.rz].map((d) => (d || 0) * RAD),
    out = { l: 1e9, t: 1e9, r: -1e9, b: -1e9 };
  for (const [i, j] of [
    [-1, -1],
    [1, -1],
    [1, 1],
    [-1, 1],
  ]) {
    const u = (i * t.w) / 2,
      v = (j * t.h) / 2,
      x1 = u * Math.cos(c) - v * Math.sin(c),
      y1 = u * Math.sin(c) + v * Math.cos(c),
      z1 = -x1 * Math.sin(b),
      k = P / (P - (t.z || 0) - y1 * Math.sin(a) - z1 * Math.cos(a)),
      X = innerWidth / 2 + (t.x + x1 * Math.cos(b) - innerWidth / 2) * k,
      Y = W.eye + (t.y + y1 * Math.cos(a) - z1 * Math.sin(a) - W.eye) * k;
    out.l = Math.min(out.l, X);
    out.r = Math.max(out.r, X);
    out.t = Math.min(out.t, Y);
    out.b = Math.max(out.b, Y);
  }
  return out;
};

/* ---------- Layouts ---------- */
// spec: a slot number, or ['h' | 'v', [share, spec], ...]
W.split = (r, spec, gap, out = []) => {
  if (typeof spec === 'number') {
    out[spec] = r;
    return out;
  }
  const [dir, ...parts] = spec,
    sum = parts.reduce((a, p) => a + p[0], 0),
    h = dir === 'h',
    len = (h ? r.w : r.h) - gap * (parts.length - 1);
  let at = h ? r.x : r.y;
  parts.forEach(([share, sub], i) => {
    const end = i === parts.length - 1 ? (h ? r.x + r.w : r.y + r.h) : Math.round(at + (len * share) / sum),
      n = end - at;
    W.split(h ? { x: at, y: r.y, w: n, h: r.h } : { x: r.x, y: at, w: r.w, h: n }, sub, gap, out);
    at = end + gap;
  });
  return out;
};
// A rectangle as a target: flat, square to the page and close to the wall.
W.flat = (r, o = {}) => ({ x: r.x + r.w / 2, y: r.y + r.h / 2, z: 0, rx: 0, ry: 0, rz: 0, w: r.w, h: r.h, e: 12, o: 1, s: 0, d: 0, n: 100, ...o });
// Tip a whole layout about one point, as one board.
W.tip = (t, cx, cy, rx, ry, dz = 0) => {
  const dx = t.x - cx,
    dy = t.y - cy,
    a = rx * RAD,
    b = ry * RAD,
    y1 = dy * Math.cos(a),
    z1 = dy * Math.sin(a);
  return { ...t, x: cx + dx * Math.cos(b) + z1 * Math.sin(b), y: cy + y1, z: t.z - dx * Math.sin(b) + z1 * Math.cos(b) + dz, rx, ry };
};

/* ---------- The wall: a dark plane with light raking across it from a tall window out of frame ---------- */
const SKY = {
  monolith: ['#1b1b1e', '#0e0f11', '255,240,218'],
  ember: ['#1d1814', '#0f0d0b', '236,178,120'],
  halo: ['#161c1e', '#0c1011', '150,214,210'],
  capsule: ['#171923', '#0d0e14', '168,182,236'],
  overdrive: ['#1b1713', '#0c0b0a', '255,190,110'],
  orchid: ['#1d1922', '#100e13', '216,180,232'],
  folio: ['#1c1b19', '#0f0f0e', '245,240,228'],
  transit: ['#13201f', '#0a1011', '190,236,190'],
  tide: ['#111c26', '#090f16', '120,214,226'],
};
const skies = [...document.querySelectorAll('.sky canvas')];
let cur = 0;
W.sky = (theme) => {
  const c = skies[(cur ^= 1)],
    [hi, lo, sun] = SKY[theme],
    w = (c.width = 900),
    h = (c.height = 760),
    g = c.getContext('2d', { willReadFrequently: true });
  const bg = g.createLinearGradient(0, 0, w * 0.75, h);
  bg.addColorStop(0, hi);
  bg.addColorStop(1, lo);
  g.fillStyle = bg;
  g.fillRect(0, 0, w, h);
  const far = g.createRadialGradient(w * 0.16, -40, 0, w * 0.16, -40, w * 0.9);
  far.addColorStop(0, `rgba(${sun},.13)`);
  far.addColorStop(1, `rgba(${sun},0)`);
  g.fillStyle = far;
  g.fillRect(0, 0, w, h);
  // The window is an area, so its edges soften the further the light falls.
  const N = 70,
    L = document.createElement('canvas');
  L.width = w;
  L.height = h;
  const l = L.getContext('2d');
  for (let i = 0; i < N; i++) {
    const a = i * 2.39996,
      r = Math.sqrt(i / N),
      jx = Math.cos(a) * r,
      jy = Math.sin(a) * r;
    for (let u = 0; u < 3; u++)
      for (let v = 0; v < 4; v++) {
        const pt = (U, V) => {
            const k = 5 + V * 5;
            return [60 + U * 128 + V * 118 + jx * k, -60 + V * 150 + U * 52 + jy * k];
          },
          q = [pt(u + 0.055, v + 0.05), pt(u + 0.945, v + 0.05), pt(u + 0.945, v + 0.95), pt(u + 0.055, v + 0.95)];
        l.fillStyle = `rgba(${sun},${1.6 / N})`;
        l.beginPath();
        q.forEach(([X, Y], k) => (k ? l.lineTo(X, Y) : l.moveTo(X, Y)));
        l.fill();
      }
  }
  // It fades along its length, and across.
  l.globalCompositeOperation = 'destination-in';
  const fd = l.createRadialGradient(190, 60, 60, 250, 150, 620);
  fd.addColorStop(0, 'rgba(0,0,0,.21)');
  fd.addColorStop(0.5, 'rgba(0,0,0,.12)');
  fd.addColorStop(1, 'rgba(0,0,0,0)');
  l.fillStyle = fd;
  l.fillRect(0, 0, w, h);
  g.drawImage(L, 0, 0);
  const d = g.getImageData(0, 0, w, h),
    D = d.data;
  for (let i = 0; i < D.length; i += 4) {
    const n = (Math.random() - 0.5) * 3.4;
    D[i] += n;
    D[i + 1] += n;
    D[i + 2] += n;
  }
  g.putImageData(d, 0, 0);
  skies.forEach((s) => s.classList.toggle('on', s === c));
};
export { W as World };
