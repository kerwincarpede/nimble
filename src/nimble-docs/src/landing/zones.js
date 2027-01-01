// Zones: the display you draw on. The maths is the app's own, so a cut, a drag or a merge here does what it does in Nimble.
import {
  dividerLabel,
  dividers,
  mergeBounds,
  mergeZones,
  moveDivider,
  neighbours,
  sliceAt,
  snapDivider,
  splitZone,
  stepDivider,
  zoneAt,
  zoneToward,
} from '../../../nimble/src/live-workspaces/zones/edits';
import { project, transpose, zoneFrame } from '../../../nimble/src/live-workspaces/zones/geometry';
import { MIN_ZONE, PRESETS, ZONE_SCALE } from '../../../nimble/src/live-workspaces/zones/presets';
import { APPS } from './apps.js';

const LAPTOP = [
  { id: 'lap-1', x: 0, y: 0, width: 6200, height: ZONE_SCALE },
  { id: 'lap-2', x: 6200, y: 0, width: 3800, height: ZONE_SCALE },
];
// The smallest share of the display a zone may take, each way. A sample window needs more room than the app asks for.
const least = { x: MIN_ZONE, y: MIN_ZONE };
const sizeOf = (zone, axis) => zone[axis === 'x' ? 'width' : 'height'];
const frame = (zone, { x, y, w, h }, gap) => {
  const f = zoneFrame(zone, { area: { x, y, width: w, height: h }, gapX: gap, gapY: gap });
  return { x: f.x, y: f.y, w: f.width, h: f.height };
};
const linesOf = (zones) =>
  dividers(zones).map((line) => {
    const of = (ids) => zones.filter((zone) => ids.includes(zone.id)),
      a = line.axis;
    return {
      ...line,
      min: Math.max(...of(line.before).map((z) => z[a] + least[a])),
      max: Math.min(...of(line.after).map((z) => z[a] + sizeOf(z, a) - least[a])),
    };
  });
// Where a cut would land, whether it snapped, and whether that is the middle.
const slice = (zones, zone, axis, position, freely) => {
  const cut = sliceAt(zones, zone, axis, position, freely),
    length = sizeOf(zone, axis);
  const low = zone[axis] + least[axis],
    high = zone[axis] + length - least[axis];
  if (!cut || low > high) return null;
  const at = Math.min(high, Math.max(low, cut.at)),
    snap = position === null || (!freely && at === cut.at && at !== Math.round(position));
  return { ...cut, at, fraction: (at - zone[axis]) / length, snap, mid: Math.abs(at - zone[axis] - length / 2) < 2 };
};

/* ---------- The display you draw on ---------- */
export const makeZones = ({ W, O, els, st, div, arrange, marks, live, waiting, barAt, bar, IDS, env, paint }) => {
  const $ = (s) => document.querySelector(s),
    $$ = (s) => [...document.querySelectorAll(s)];
  const QUEUE = ['cal', 'browser', 'code', 'music', 'chat', 'notes', 'term', 'design', 'photos', 'nimble', 'files'],
    SIZE = { wide: [3440, 1440], lap: [1512, 982], tall: [1440, 2560] };
  const pane = new W.Obj(div('obj pane zpane'), { sized: true }),
    under = new W.Obj(div('obj zu'), { sized: true }),
    over = new W.Obj(div('obj zo'), { sized: true, k: { o: 400 } });
  const beam = div('beam', '<i></i><b></b>');
  over.el.append(beam);
  const wash = div('wash');
  under.el.append(wash);
  over.el.setAttribute('role', 'group');
  over.el.setAttribute('aria-label', 'Zones on this display');
  const P = {
    wide: { zones: PRESETS[0].zones, put: { 'whole-1': ['cal'] }, hist: [], front: 'whole-1' },
    lap: { zones: LAPTOP, put: {}, hist: [], front: 'lap-1' },
  };
  const S = { place: 'wide', turn: false, played: false, touched: false, auto: 0, R: null, D: null, uid: 0, aim: null, line: null };
  const cur = () => P[S.place],
    openIds = () => cur().zones.flatMap((z) => cur().put[z.id] || []),
    nextUp = () => QUEUE.find((id) => !openIds().includes(id));
  const keep = () => {
    const c = cur();
    c.hist.push(JSON.stringify([c.zones, c.put, c.front]));
    if (c.hist.length > 50) c.hist.shift();
  };
  const numberOf = (id) => cur().zones.findIndex((z) => z.id === id) + 1,
    stackOf = (id) => cur().put[id] || [],
    zoneOf = (win) => cur().zones.find((z) => stackOf(z.id).includes(win));
  const NOTE = {
    start: 'Click anywhere on the display to cut it.',
    cut: 'Now drag a line. The windows on both sides follow.',
    size: 'Drag one window onto another to stack them.',
    stack: 'Click the count to flip through the stack.',
    close: 'Its place stays. Open a window and it fills the gap.',
    open: 'New windows land in number order.',
    merge: 'One zone again, with its windows stacked.',
    small: 'No room for another cut there.',
    place: 'Same windows, with a layout of their own here.',
  };
  let told = '';
  const say = (k) => {
    if (told === k) return;
    told = k;
    const t = NOTE[k] ?? k;
    $('[data-znote]').textContent = W.touch ? t.replace('Click', 'Tap') : t;
  };

  /* Where everything goes */
  const arr = (Q) => {
    const c = cur(),
      sm = env.small,
      p = sm ? 7 : 12,
      lap = S.place === 'lap';
    let w = Q.w,
      h = Q.h;
    if (lap) {
      h = Math.min(Q.h, Q.w * 0.64);
      w = Math.min(Q.w, h * 1.56);
    } else if (!sm) h = Math.min(Q.h, Q.w / 2.12);
    const D = (S.D = { x: Math.round(Q.x + (Q.w - w) / 2), y: Math.round(Q.y + (Q.h - h) * (sm ? 0.5 : 0.35)), w: Math.round(w), h: Math.round(h) }),
      top = p + (sm ? 40 : 42),
      R = (S.R = { x: D.x + p, y: D.y + top, w: D.w - p * 2, h: D.h - top - p });
    least.x = Math.max(MIN_ZONE, Math.round(((sm ? 92 : 128) / R.w) * ZONE_SCALE));
    least.y = Math.max(MIN_ZONE, Math.round(((sm ? 76 : 96) / R.h) * ZONE_SCALE));
    const out = {
      zpane: W.flat(D, { n: 30 }),
      zu: W.flat(R, { n: 40, o: st.loose ? 0 : 1 }),
      zo: W.flat(R, { n: 320, o: st.loose ? 0 : 1 }),
      bar: barAt({ x: R.x, y: D.y + p, w: R.w }),
    };
    IDS.forEach((id, i) => {
      out[id] = { ...waiting(Q, id, i), z: -1500 };
    });
    for (const z of c.zones) {
      const f = frame(z, R, env.gap),
        s = stackOf(z.id),
        m = Math.min(s.length - 1, 2),
        lip = sm ? 11 : 15;
      s.forEach((id, k) => {
        const j = Math.min(k, 2);
        out[id] = W.flat(
          { x: f.x + j * 9, y: f.y + lip * (m - Math.min(j, m)), w: f.w - j * 18, h: f.h - lip * Math.max(0, m) },
          { z: 0, s: j * 0.22, n: 130 - k, o: k > 2 ? 0 : 1, e: 12 },
        );
      });
    }
    draw();
    return out;
  };

  /* Lines, numbers and counts, kept in step with the zones. Elements are reused, so focus and drags survive. */
  const chips = new Map(),
    lines = new Map(),
    beds = new Map();
  const sync = (map, keys, make) => {
    for (const [k, e] of map)
      if (!keys.includes(k)) {
        (Array.isArray(e) ? e : [e]).forEach((x) => x.remove());
        map.delete(k);
      }
    for (const k of keys) if (!map.has(k)) map.set(k, make(k));
  };
  const box = (e, f) => {
    const s = e.style;
    s.left = `${f.x - S.R.x}px`;
    s.top = `${f.y - S.R.y}px`;
    s.width = `${f.w}px`;
    s.height = `${f.h}px`;
  };
  function draw() {
    const c = cur(),
      R = S.R,
      g = env.gap,
      D = linesOf(c.zones),
      res = SIZE[env.small && S.place === 'wide' ? 'tall' : S.place];
    sync(
      beds,
      c.zones.map((z) => z.id),
      (id) => {
        const b = div('bed', '<span></span>');
        b.dataset.z = id;
        under.el.append(b);
        return b;
      },
    );
    sync(
      chips,
      c.zones.map((z) => z.id),
      (id) => {
        const b = div('zc', '<em></em><button type="button" class="zf"></button><button type="button" class="zn"></button>');
        b.dataset.z = id;
        over.el.append(b);
        return b;
      },
    );
    sync(
      lines,
      D.map((l) => l.id),
      (id) => {
        const b = div('zl', '<button type="button" class="zg" role="slider"></button><button type="button" class="zm">Merge</button><b></b>');
        b.dataset.l = id;
        over.el.append(b);
        return b;
      },
    );
    c.zones.forEach((z, i) => {
      const f = frame(z, R, g),
        s = stackOf(z.id),
        bed = beds.get(z.id),
        ch = chips.get(z.id),
        n = ch.querySelector('.zn'),
        fl = ch.querySelector('.zf');
      box(bed, f);
      bed.classList.toggle('empty', !s.length);
      bed.firstChild.textContent = i + 1;
      box(ch, f);
      ch.classList.toggle('empty', !s.length);
      n.textContent = i + 1;
      n.setAttribute(
        'aria-label',
        `Zone ${i + 1}, ${s.length ? s.map((w) => APPS[w].title).join(', ') : 'empty'}. V or H cuts it, M merges it, X closes its window.`,
      );
      n.classList.toggle('on', z.id === c.front);
      fl.hidden = s.length < 2;
      fl.innerHTML = `<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M3 1h8v8M1 3h8v8H1z"/></svg>${s.length}`;
      fl.setAttribute('aria-label', `Flip through ${s.length} windows stacked in zone ${i + 1}`);
      ch.querySelector('em').textContent = `${project(z.width, res[0])} × ${project(z.height, res[1])}`;
      ch.style.setProperty('--lip', `${(env.small ? 11 : 15) * Math.min(Math.max(0, s.length - 1), 2)}px`);
    });
    for (const l of D) {
      const e = lines.get(l.id),
        v = l.axis === 'x',
        a = project(l.at, v ? R.w : R.h),
        b0 = project(l.from, v ? R.h : R.w),
        b1 = project(l.to, v ? R.h : R.w),
        k = e.querySelector('.zg'),
        t = 18;
      e.line = l;
      e.classList.toggle('v', v);
      Object.assign(
        e.style,
        v
          ? { left: `${a - t / 2}px`, top: `${b0}px`, width: `${t}px`, height: `${b1 - b0}px` }
          : { left: `${b0}px`, top: `${a - t / 2}px`, width: `${b1 - b0}px`, height: `${t}px` },
      );
      k.setAttribute('aria-orientation', v ? 'horizontal' : 'vertical');
      k.setAttribute('aria-valuemin', Math.round(l.min / 100));
      k.setAttribute('aria-valuemax', Math.round(l.max / 100));
      k.setAttribute('aria-valuenow', Math.round(l.at / 100));
      k.setAttribute('aria-label', `Line at ${dividerLabel(l.at)}`);
      e.querySelector('b').textContent = dividerLabel(l.at);
      e.querySelector('.zm').hidden = !mergeBounds(c.zones, [...l.before, ...l.after]);
      e.querySelector('.zm').setAttribute('aria-label', `Merge the zones beside the line at ${dividerLabel(l.at)}`);
    }
    $('[data-zundo]').disabled = !c.hist.length;
    $('[data-zopen]').disabled = !nextUp();
  }

  /* Springs: both edges of a window move as one, so the edge that should stay put does. */
  const tune = (k) =>
      IDS.forEach((id) => {
        O[id].k = k ? { x: k, y: k, w: k, h: k, o: 260, s: 200 } : {};
        O[id].calm = k?.[0] > 1000;
      }),
    EASY = [170, 0.86],
    TIGHT = [2400, 1];
  const go = (o = {}) => {
    if (!o.tight) tune(EASY);
    arrange(o);
  };
  const nudge = (at, axis, force) => {
    if (W.reduced) return;
    for (const id of openIds()) {
      const o = O[id],
        c = axis === 'x' ? o.t.x : o.t.y,
        far = (c - at) / 420,
        f = Math.exp(-far * far) * force;
      o.p.z -= 330 * f;
      o.p[axis === 'x' ? 'ry' : 'rx'] += (axis === 'x' ? 1 : -1) * Math.sign(c - at || 1) * 95 * f;
      o.wake();
    }
  };
  const fly = (id, f, i = 0) => {
    if (W.reduced) return;
    const o = O[id];
    o.jump({
      x: f.x + f.w / 2,
      y: f.y + f.h / 2 + 46,
      z: -1250 - i * 80,
      rx: 16,
      ry: f.x + f.w / 2 < S.R.x + S.R.w / 2 ? 22 : -22,
      rz: 3,
      w: Math.max(240, f.w),
      h: Math.max(200, f.h),
      o: 0,
      s: 0.5,
      d: 0,
    });
  };

  /* Cut */
  const point = (cx, cy) => {
    const [X, Y] = W.at(cx, cy, 0),
      R = S.R;
    return { x: ((X - R.x) / R.w) * ZONE_SCALE, y: ((Y - R.y) / R.h) * ZONE_SCALE, in: X > R.x && X < R.x + R.w && Y > R.y && Y < R.y + R.h };
  };
  const aimAt = (p, shift, free) => {
    const z = zoneAt(cur().zones, p);
    if (!z) return null;
    const f = frame(z, S.R, env.gap),
      a = f.w >= f.h !== (S.turn !== !!shift) ? 'x' : 'y';
    return slice(cur().zones, z, a, p[a], free);
  };
  const showBeam = (s) => {
    S.aim = s;
    beam.classList.toggle('on', !!s);
    wash.classList.toggle('on', !!s);
    if (!s) return;
    const R = S.R,
      f = frame(s.zone, R, 0),
      v = s.axis === 'x',
      a = project(s.at, v ? R.w : R.h),
      st0 = beam.style;
    beam.className = `beam on ${v ? 'v' : 'h'}${s.snap ? ' snap' : ''}`;
    if (v) {
      st0.left = `${a}px`;
      st0.top = `${f.y - R.y}px`;
      st0.height = `${f.h}px`;
      st0.width = '0px';
    } else {
      st0.top = `${a}px`;
      st0.left = `${f.x - R.x}px`;
      st0.width = `${f.w}px`;
      st0.height = '0px';
    }
    beam.lastChild.textContent = s.mid ? '1/2' : `${Math.round(s.fraction * 100)}%`;
  };
  function cut(s, quiet) {
    if (!s) {
      say('small');
      const id = openIds()[0];
      if (id) {
        O[id].p.rz += 60;
        O[id].wake();
      }
      return false;
    }
    const c = cur(),
      id = `z${++S.uid}`,
      had = stackOf(s.zone.id);
    keep();
    const next = splitZone(c.zones, s.zone, s.axis, s.fraction, id);
    if (next === c.zones) {
      c.hist.pop();
      say('small');
      return false;
    }
    c.zones = next;
    const spare = had.length > 1 ? had.splice(1, 1)[0] : null,
      w = spare || (had.length ? nextUp() : null);
    c.put = { ...c.put, [s.zone.id]: had };
    if (w) c.put[id] = [w];
    c.front = w ? id : s.zone.id;
    if (w) st.focus = w;
    flash(s);
    go({});
    const at = s.axis === 'x' ? S.R.x + project(s.at, S.R.w) : S.R.y + project(s.at, S.R.h);
    if (w && !spare) {
      const o = O[w],
        t = { ...o.t };
      clearTimeout(o.later);
      fly(
        w,
        frame(
          c.zones.find((z) => z.id === id),
          S.R,
          env.gap,
        ),
      );
      if (!W.reduced) o.to({ ...t, n: 131 });
    }
    nudge(at, s.axis, 1);
    marks();
    if (!quiet) {
      say('cut');
      live(`Cut. ${c.zones.length} zones.`);
    }
    showBeam(null);
    return true;
  }
  const flash = (s) => {
    if (W.reduced) return;
    const f = div(`beam flash ${s.axis === 'x' ? 'v' : 'h'}`, '<i></i>');
    f.style.cssText = beam.style.cssText;
    const R = S.R,
      z = frame(s.zone, R, 0);
    if (s.axis === 'x') Object.assign(f.style, { left: `${project(s.at, R.w)}px`, top: `${z.y - R.y}px`, height: `${z.h}px`, width: '0px' });
    else Object.assign(f.style, { top: `${project(s.at, R.h)}px`, left: `${z.x - R.x}px`, width: `${z.w}px`, height: '0px' });
    over.el.append(f);
    setTimeout(() => f.remove(), 620);
    over.el.classList.add('fresh');
    flash.at = performance.now();
  };
  // The new line keeps quiet until a hand moves again, so nothing covers the cut.
  ['pointermove', 'focusin'].forEach((n) =>
    addEventListener(n, () => {
      if (flash.at && performance.now() - flash.at > 700) {
        flash.at = 0;
        over.el.classList.remove('fresh');
      }
    }),
  );

  /* Merge, open, close, stack, undo, start again */
  function join(ids) {
    const c = cur(),
      b = mergeBounds(c.zones, ids);
    if (!b) return;
    keep();
    const order = c.zones.filter((z) => ids.includes(z.id)),
      k = order[0].id,
      all = order.flatMap((z) => stackOf(z.id));
    c.zones = mergeZones(c.zones, ids);
    const put = { ...c.put };
    ids.forEach((i) => delete put[i]);
    put[k] = all;
    c.put = put;
    c.front = k;
    st.focus = all[0] || st.focus;
    go();
    marks();
    say('merge');
    focusZone(k);
  }
  function open() {
    const c = cur(),
      w = nextUp();
    if (!w) return;
    keep();
    const z = c.zones.find((q) => !stackOf(q.id).length) || c.zones.find((q) => q.id === c.front) || c.zones[0];
    c.put = { ...c.put, [z.id]: [w, ...stackOf(z.id)] };
    c.front = z.id;
    st.focus = w;
    go();
    const o = O[w],
      t = { ...o.t };
    clearTimeout(o.later);
    fly(w, frame(z, S.R, env.gap));
    if (!W.reduced) o.to(t);
    marks();
    say(stackOf(z.id).length > 1 ? 'stack' : 'open');
    live(`${APPS[w].title} opened in zone ${numberOf(z.id)}`);
  }
  function close(win) {
    const c = cur(),
      z = zoneOf(win);
    if (!z) return;
    keep();
    c.put = { ...c.put, [z.id]: stackOf(z.id).filter((x) => x !== win) };
    c.front = z.id;
    st.focus = stackOf(z.id)[0] || openIds()[0] || st.focus;
    go();
    marks();
    say(stackOf(z.id).length ? 'cut' : 'close');
    live(`${APPS[win].title} closed. Zone ${numberOf(z.id)} ${stackOf(z.id).length ? 'shows the next window' : 'keeps its place'}.`);
  }
  function flip(id, win) {
    const c = cur(),
      s = [...stackOf(id)];
    if (s.length > 1) {
      if (win) {
        s.splice(s.indexOf(win), 1);
        s.unshift(win);
      } else s.push(s.shift());
      O[s[0]].p.z += 260;
      O[s[0]].p.rx -= 60;
    }
    c.put = { ...c.put, [id]: s };
    c.front = id;
    if (s[0]) st.focus = s[0];
    go();
    marks();
  }
  function undo() {
    const c = cur(),
      h = c.hist.pop();
    if (!h) return;
    [c.zones, c.put, c.front] = JSON.parse(h);
    st.focus = stackOf(c.front)[0] || openIds()[0] || st.focus;
    go();
    marks();
    live('Undone');
  }
  const deal = (list, zones) => {
    const put = {};
    list.forEach((w, i) => {
      const z = zones[i] || zones[0];
      (put[z.id] ||= []).push(w);
    });
    return put;
  };
  function start(k) {
    const c = cur(),
      p = PRESETS.find((x) => x.id === k);
    keep();
    const list = openIds();
    while (list.length < p.zones.length && QUEUE.some((id) => !list.includes(id))) list.push(QUEUE.find((id) => !list.includes(id)));
    c.zones = env.small && S.place === 'wide' ? p.zones.map(transpose) : p.zones;
    c.put = deal(list, c.zones);
    c.front = c.zones[0].id;
    st.focus = list[0];
    go({ stagger: 40 });
    marks();
    say(list.length > c.zones.length ? 'stack' : 'cut');
    live(p.name);
  }
  function place(k) {
    if (k === S.place) return;
    const list = openIds(),
      focus = st.focus;
    S.place = k;
    const c = cur(),
      put = {};
    for (const z of c.zones) put[z.id] = stackOf(z.id).filter((w) => list.includes(w));
    for (const w of list)
      if (!Object.values(put).some((s) => s.includes(w))) {
        const z = c.zones.find((q) => !put[q.id].length) || c.zones[0];
        put[z.id].push(w);
      }
    c.put = put;
    c.front = (c.zones.find((z) => put[z.id].includes(focus)) || c.zones[0]).id;
    showBeam(null);
    lines.forEach((e) => e.remove());
    lines.clear();
    go({ stagger: 26 });
    paint();
    marks();
    say('place');
    live(k === 'lap' ? 'Laptop display' : 'Ultrawide display');
  }
  const focusZone = (id) => {
    if (over.el.contains(document.activeElement) || document.activeElement === document.body)
      chips.get(id)?.querySelector('.zn').focus({ preventScroll: true });
  };
  const turn = () => {
    S.turn = !S.turn;
    $$('[data-zturn]').forEach((b) => b.setAttribute('aria-pressed', S.turn));
    if (S.last) hover(S.last);
  };

  /* Pointer */
  const active = () => st.ch === 'zones' && !st.loose,
    hands = () => {
      if (S.touched) return;
      S.touched = true;
      S.auto++;
      S.auto0 = false;
      showBeam(null);
      if (S.R) say('start');
    };
  const hover = (e) => {
    S.last = e;
    if (!active() || S.auto0 || S.drag || S.busy) return;
    const t = e.target.closest?.('.win, .zu, .zo'),
      p = point(e.clientX, e.clientY);
    showBeam(t && p.in && !e.target.closest('.tb, .zl, .zc button') ? aimAt(p, e.shiftKey, e.altKey) : null);
  };
  addEventListener('pointermove', (e) => {
    if (st.ch !== 'zones') return;
    if (S.auto0 && !(Math.abs(e.movementX) + Math.abs(e.movementY) > 2 && e.target.closest?.('.stage'))) return;
    if (S.auto0) hands();
    if (S.drag) return pull(e);
    if (e.pointerType === 'mouse') hover(e);
  });
  addEventListener('keydown', (e) => {
    if (e.key === 'Shift' && active() && S.last) hover({ ...pick(S.last), shiftKey: true });
  });
  addEventListener('keyup', (e) => {
    if (e.key === 'Shift' && active() && S.last) hover({ ...pick(S.last), shiftKey: false });
  });
  const pick = (e) => ({ target: e.target, clientX: e.clientX, clientY: e.clientY, altKey: e.altKey });
  function tap(e, target) {
    if (!active()) return;
    hands();
    const win = target.closest('.win'),
      id = win?.dataset.id;
    if (win && target.closest('.tb')) {
      if (target.matches('.tb > i:first-child')) close(id);
      else {
        const z = zoneOf(id);
        if (z) flip(z.id, id);
      }
      return;
    }
    const p = point(e.clientX, e.clientY);
    if (p.in) cut(aimAt(p, e.shiftKey, e.altKey));
    S.last = null; // the next line waits for the pointer to move
  }
  under.el.addEventListener('pointerup', (e) => {
    if (!e.button) tap(e, e.target);
  });
  over.el.addEventListener('pointerdown', (e) => {
    const g = e.target.closest('.zg');
    if (!g || e.button) return;
    hands();
    const l = g.parentNode.line,
      p = point(e.clientX, e.clientY);
    g.setPointerCapture(e.pointerId);
    S.drag = { l, el: g.parentNode, id: e.pointerId, off: l.at - p[l.axis], zones: cur().zones, moved: false };
    showBeam(null);
    g.parentNode.classList.add('on');
    over.el.classList.add('sizing');
  });
  function pull(e) {
    const d = S.drag;
    if (e.pointerId !== d.id) return;
    const at = snapDivider(d.l, point(e.clientX, e.clientY)[d.l.axis] + d.off, d.l.axis === 'x' ? S.R.w : S.R.h, [], e.altKey).at,
      was = d.at ?? d.l.at;
    if (at === was) return;
    if (!d.moved) {
      keep();
      d.moved = true;
    }
    d.at = at;
    cur().zones = moveDivider(d.zones, d.l, at);
    [...d.l.before, ...d.l.after].forEach((z) => chips.get(z)?.classList.add('sized'));
    tune(TIGHT);
    go({ tight: true });
  }
  const letGo = (e) => {
    const d = S.drag;
    if (!d || e.pointerId !== d.id) return;
    S.drag = null;
    over.el.classList.remove('sizing');
    lines.forEach((x) => x.classList.remove('on'));
    chips.forEach((x) => x.classList.remove('sized'));
    if (d.moved) {
      say('size');
      go();
    }
  };
  addEventListener('pointerup', letGo);
  addEventListener('pointercancel', letGo);
  over.el.addEventListener('click', (e) => {
    const b = e.target.closest('button');
    if (!b) return;
    hands();
    const z = b.closest('.zc')?.dataset.z;
    if (b.matches('.zf')) flip(z);
    else if (b.matches('.zn')) flip(z);
    else if (b.matches('.zm')) {
      const l = b.parentNode.line;
      join([...l.before, ...l.after]);
    }
  });

  /* A window in the hand: the zones light up, and a full one stacks. */
  const carry = (cx, cy) => {
    const p = point(cx, cy),
      z = p.in ? zoneAt(cur().zones, p) : null;
    S.over = z?.id || null;
    over.el.classList.add('carry');
    chips.forEach((e, id) => e.classList.toggle('hot', id === S.over));
    return S.over;
  };
  const land = (win) => {
    over.el.classList.remove('carry');
    chips.forEach((e) => e.classList.remove('hot'));
    const c = cur(),
      from = zoneOf(win),
      to = S.over;
    S.over = null;
    if (to && from?.id !== to) {
      keep();
      c.put = { ...c.put, ...(from ? { [from.id]: stackOf(from.id).filter((x) => x !== win) } : {}), [to]: [win, ...stackOf(to)] };
      c.front = to;
      say(stackOf(to).length > 1 ? 'stack' : 'close');
      live(`${APPS[win].title} moved to zone ${numberOf(to)}`);
    }
    go();
    marks();
  };

  /* Keys: the same as the app's editor, on a zone's number or a line. */
  function key(e, k) {
    if (!active()) return false;
    const a = document.activeElement,
      zn = a?.matches?.('.zn') ? a.parentNode.dataset.z : null,
      ln = a?.matches?.('.zg') ? a.parentNode.line : null,
      z = zn && cur().zones.find((q) => q.id === zn);
    if (ln && /^Arrow/.test(k)) {
      const v = ln.axis === 'x';
      if (v !== /Left|Right/.test(k)) return false;
      hands();
      if (!e.repeat) keep();
      const at = stepDivider(ln, v ? S.R.w : S.R.h, /Right|Down/.test(k) ? 1 : -1, e.shiftKey, e.altKey);
      cur().zones = moveDivider(cur().zones, ln, at);
      go();
      say('size');
      return true;
    }
    if (e.altKey || e.repeat) return false;
    if (z) {
      if (/^Arrow/.test(k)) {
        const n = zoneToward(cur().zones, zn, k);
        if (n) chips.get(n.id).querySelector('.zn').focus({ preventScroll: true });
        return true;
      }
      if (k === 'V' || k === 'H') {
        hands();
        cut(slice(cur().zones, z, k === 'V' ? 'x' : 'y', null));
        focusZone(zn);
        return true;
      }
      if (k === 'M' || k === 'Backspace' || k === 'Delete') {
        hands();
        const n = neighbours(cur().zones, zn)[0];
        if (n) join([zn, n.id]);
        return true;
      }
      if (k === 'X') {
        hands();
        const w = stackOf(zn)[0];
        if (w) close(w);
        return true;
      }
    }
    if (k === 'U') {
      hands();
      undo();
      return true;
    }
    if (k === 'O') {
      hands();
      open();
      return true;
    }
    return false;
  }

  /* For someone who only scrolls: it draws itself once, and stops the moment it is touched. */
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  async function play() {
    const t = ++S.auto,
      sm = env.small,
      ok = () => t === S.auto && st.ch === 'zones' && !st.loose,
      c = P.wide;
    if (S.place !== 'wide') return;
    S.auto0 = true;
    c.zones = PRESETS[0].zones;
    c.put = { 'whole-1': [sm ? 'browser' : 'cal'] };
    c.hist = [];
    c.front = 'whole-1';
    st.focus = sm ? 'browser' : 'cal';
    tune(EASY);
    arrange({});
    say('Draw a line, and the next window takes the new space.');
    const steps = sm
      ? [
          ['y', 5400, 5000],
          ['x', 5000, 7800],
        ]
      : [
          ['x', 2500, 5000],
          ['x', 7500, 5000],
          ['y', 5000, 8800],
        ];
    if (W.reduced) {
      for (const [a, at, o] of steps) {
        const z = zoneAt(c.zones, a === 'x' ? { x: at, y: o } : { x: o, y: at });
        cut(slice(c.zones, z, a, at), true);
      }
    } else {
      await wait(900);
      for (const [a, at, o] of steps) {
        if (!ok()) break;
        const z0 = zoneAt(c.zones, a === 'x' ? { x: at, y: o } : { x: o, y: at }),
          from = Math.min(z0[a] + sizeOf(z0, a) - 400, at + 2300),
          t0 = performance.now();
        while (ok()) {
          const u = Math.min(1, (performance.now() - t0) / 640),
            v = from + (at - from) * (1 - (1 - u) ** 3);
          showBeam(slice(c.zones, z0, a, v, u < 0.9));
          if (u >= 1) break;
          await new Promise(requestAnimationFrame);
        }
        if (!ok()) break;
        await wait(170);
        if (!ok()) break;
        cut(slice(c.zones, z0, a, at), true);
        await wait(820);
      }
    }
    if (t === S.auto) {
      S.auto0 = false;
      S.played = true;
      c.hist = [];
      showBeam(null);
      draw();
      if (st.ch === 'zones') say('Your turn. Click anywhere to cut.');
    }
  }
  const touch0 = hands;
  // A narrow page stacks the zones a wide one sets side by side, so crossing that width turns them.
  let narrow = env.small;
  const fit = () => {
    if (env.small === narrow) return;
    narrow = env.small;
    const c = P.wide;
    c.zones = c.zones.map(transpose);
    c.hist = c.hist.map((h) => {
      const [zones, ...rest] = JSON.parse(h);
      return JSON.stringify([zones.map(transpose), ...rest]);
    });
    showBeam(null);
    if (S.auto0 && st.ch === 'zones') play();
  };
  const enter = () => {
      fit();
      tune(EASY);
      if (!S.played && !S.touched) play();
    },
    leave = () => {
      S.auto++;
      S.auto0 = false;
      showBeam(null);
      S.drag = null;
      over.el.classList.remove('sizing', 'carry');
      IDS.forEach((id) => {
        O[id].k = {};
        O[id].calm = false;
      });
    };
  $('[data-zstart]').innerHTML = PRESETS.map(
    (p) =>
      `<button type="button" data-zpre="${p.id}" aria-label="Start from ${p.name}" title="${p.name}"><span>${p.zones.map((z) => `<i style="flex:${z.width};order:${z.x}"></i>`).join('')}</span></button>`,
  ).join('');
  document.addEventListener('click', (e) => {
    const b = e.target.closest('button');
    if (!b || (st.ch !== 'zones' && !b.closest('#zones'))) return;
    const d = b.dataset;
    if (!('zturn' in d || 'zundo' in d || 'zopen' in d || d.zpre || d.zplace)) return;
    S.auto0 = false;
    touch0();
    if (st.loose) st.loose = false;
    if ('zturn' in d) turn();
    else if ('zundo' in d) undo();
    else if ('zopen' in d) open();
    else if (d.zpre) start(d.zpre);
    else place(d.zplace);
  });
  return {
    arr,
    tap,
    carry,
    land,
    key,
    enter,
    leave,
    fit,
    S,
    P,
    objs: { zpane: pane, zu: under, zo: over },
    front: () => stackOf(cur().front)[0] || openIds()[0] || 'cal',
    hide: () => showBeam(null),
  };
};
