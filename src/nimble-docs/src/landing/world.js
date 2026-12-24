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
const W = { P, objs: [], reduced: false, mx: 0, my: 0, cx: 0, cy: 0, eye: 0, clamp };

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
    });
    this.v = {};
    this.t = {};
    this.p = {};
    KEYS.forEach((k) => {
      this.v[k] = this.t[k] = 0;
      this.p[k] = 0;
    });
    this.v.w = this.t.w = o.w || 100;
    this.v.h = this.t.h = o.h || 100;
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
  // Head for a new place. Any earlier plan is dropped, and speed carries over.
  to(t, delay = 0) {
    clearTimeout(this.later);
    this.later = null;
    const go = () => {
      const dist = Math.hypot(t.x - this.v.x, t.y - this.v.y);
      for (const k of KEYS) if (k in t) this.t[k] = t[k];
      this.mass = clamp(((t.w || 300) * (t.h || 300)) / 170000, 0.75, 1.5);
      if (this.light && !W.reduced && dist > 40 && !this.held && !this.calm) this.p.z += Math.min(dist, 700) * 1.1; // lift off before travelling
      if (t.n !== undefined && t.n !== this.zi) this.el.style.zIndex = this.zi = t.n;
      this.wake();
    };
    if (W.reduced || !delay) go();
    else this.later = setTimeout(go, delay);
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
  step(dt, now) {
    const { v, t, p } = this;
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
    if (v.d > 0.01 && !W.reduced) busy = 'drift';
    this.draw(now);
    return busy;
  }
  draw(now) {
    const v = this.v,
      f = W.reduced ? 0 : v.d,
      a = now / 1000 + this.ph;
    const x = v.x,
      y = v.y + Math.sin(a * 0.7) * 7 * f,
      z = v.z,
      rx = v.rx - this.by + Math.sin(a * 0.53) * 1.3 * f,
      ry = v.ry + this.bx + Math.cos(a * 0.41) * 1.8 * f,
      rz = v.rz + Math.sin(a * 0.37) * 0.6 * f;
    const s = this.el.style;
    let w = v.w,
      h = v.h;
    if (this.sized) {
      w = Math.round(w);
      h = Math.round(h);
      if (w !== this.lw) s.width = `${(this.lw = w)}px`;
      if (h !== this.lh) s.height = `${(this.lh = h)}px`;
    }
    const flat = !rx && !ry && !rz && !z,
      X = x - w / 2,
      Y = y - h / 2;
    s.transform = flat
      ? `translate3d(${this.p.x || this.p.y ? X : Math.round(X)}px,${this.p.x || this.p.y ? Y : Math.round(Y)}px,0)`
      : `translate3d(${X.toFixed(2)}px,${Y.toFixed(2)}px,${z.toFixed(2)}px) rotateX(${rx.toFixed(3)}deg) rotateY(${ry.toFixed(3)}deg) rotateZ(${rz.toFixed(3)}deg)`;
    const o = v.o < 0.004 ? 0 : v.o;
    s.opacity = o;
    s.visibility = o ? '' : 'hidden';
    if (!this.light) return;
    const sx = Math.sin(rx * RAD),
      sy = Math.sin(ry * RAD);
    // Key light from the upper left, in front. Turning away from it darkens a sheet, and distance hazes it.
    const lit = -0.5 * sy + 0.55 * sx + 0.67 * Math.cos(rx * RAD) * Math.cos(ry * RAD),
      haze = z < -120 ? clamp((-z - 120) / 2700, 0, 0.7) : 0;
    this.shade.style.opacity = clamp(v.s + haze + (0.67 - lit) * 0.72, 0, 0.93).toFixed(3);
    const t = ry - rx * 0.8 + rz * 0.5,
      turn = Math.min(1, Math.hypot(rx, ry) / 14);
    this.sheen.style.opacity = (
      turn *
      (1 - haze) *
      (0.22 + 0.78 * Math.min(1, (Math.abs(this.p.rx) + Math.abs(this.p.ry) + Math.abs(this.bx) * 4) / 70))
    ).toFixed(3);
    this.sheen.style.transform = `translate(${w * (0.5 + t * 0.032) - 60}px,${h / 2 - 60}px) rotate(18deg) scale(${(w / 90).toFixed(2)},${(h / 42).toFixed(2)})`;
    this.edge.style.transform = `translate(${(-sy * 9).toFixed(2)}px,${(sx * 9).toFixed(2)}px)`;
    const e = v.e,
      back = Math.min(z, 0) - 2;
    this.cast.style.transform = `translate3d(${(x + e * 0.42 - 60).toFixed(1)}px,${(y + e * 0.8 + 6 - 60).toFixed(1)}px,${back.toFixed(1)}px) rotateZ(${rz.toFixed(2)}deg) scale(${((w * Math.cos(ry * RAD) + e * 0.3) / 120).toFixed(3)},${((h * Math.cos(rx * RAD) + e * 0.3) / 120).toFixed(3)})`;
    this.cast.style.opacity = (o * clamp(0.85 - e / 260, 0.16, 1) * (1 - haze)).toFixed(3);
    this.spill.style.transform = `translate3d(${(x - sy * 160 - 60).toFixed(1)}px,${(y + h * 0.16 - 60).toFixed(1)}px,${back.toFixed(1)}px) scale(${((w * 1.7) / 120).toFixed(3)},${((h * 1.8) / 120).toFixed(3)})`;
    this.spill.style.opacity = (o * (1 - haze) * (1 - v.s) * 0.9).toFixed(3);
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
  W.ox = innerWidth / 2 + px * innerWidth * 0.11;
  W.oy = eye + py * innerHeight * 0.1;
  const v = `${W.ox.toFixed(1)}px ${W.oy.toFixed(1)}px`;
  if (v !== seen) stage.style.perspectiveOrigin = casts.style.perspectiveOrigin = seen = v;
};
W.look = (y, jump) => {
  W.eye = y;
  if (jump) eye = y;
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
    // Nothing chases across the whole page: past a screen away, it joins from just out of sight.
    const gap = o.t.y - o.v.y;
    if (!o.held && Math.abs(gap) > innerHeight * 1.6) o.v.y = o.t.y - Math.sign(gap) * innerHeight * 1.6;
    const b = o.step(dt, now);
    if (!b) o.asleep = true;
    else if (b !== 'drift' || (o.v.y > top && o.v.y < bot)) busy = true;
  }
  W.after?.(now);
  if (busy && !document.hidden) requestAnimationFrame(frame);
  else live = false;
};
W.run = () => {
  if (live) return;
  live = true;
  last = performance.now();
  requestAnimationFrame(frame);
};
document.addEventListener('visibilitychange', () => {
  if (!document.hidden) {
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
