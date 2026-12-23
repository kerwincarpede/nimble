// The keyboard map, as one sheet. In Leader Cuts it holds the leader and its cuts; in Hyper key, Caps Lock takes over.
const mac = /Mac|iP(hone|ad|od)/.test(navigator.platform || navigator.userAgent),
  linux = !mac && /Linux|Android/.test(navigator.platform || '');
// On Windows a tap of the Windows key opens Start, and a page cannot stop it, so right Ctrl leads there.
export const KEYS = {
  mac,
  lead: mac ? 'MetaRight' : 'ControlRight',
  leadName: mac ? 'Right ⌘' : 'Right Ctrl',
  mods: mac ? ['⌃', '⌥', '⇧', '⌘'] : ['Ctrl', 'Alt', 'Shift', linux ? 'Super' : 'Win'],
};

// What each key opens. The page starts with these, and adds the visitor's own.
export const CUTS = {
  main: {
    name: 'Main',
    keys: {
      B: { t: 'app', id: 'browser', n: 'Browser' },
      C: { t: 'app', id: 'code', n: 'Code' },
      M: { t: 'app', id: 'music', n: 'Music' },
      F: { t: 'app', id: 'photos', n: 'Photos' },
      A: { t: 'app', id: 'cal', n: 'Agenda' },
      T: { t: 'app', id: 'term', n: 'Server' },
      S: { t: 'launch', bench: 'shop', n: 'Online shop', s: 'Shop' },
      W: { t: 'launch', bench: 'week', n: 'Week ahead', s: 'Week' },
      D: { t: 'cmd', n: 'Dim the lights', s: 'Lights' },
      P: { t: 'menu', to: 'projects', n: 'Projects' },
    },
  },
  projects: {
    name: 'Projects',
    keys: {
      N: { t: 'app', id: 'notes', n: 'Notes' },
      F: { t: 'folder', id: 'files', n: 'Shop files', s: 'Files' },
      S: { t: 'url', id: 'browser', n: 'Shop, orders, stats', s: '3 sites' },
      E: { t: 'launch', bench: 'photo', n: 'Photo edit', s: 'Photos' },
    },
  },
};
const KIND = { app: 'App', folder: 'Folder', url: 'Website', cmd: 'Command', launch: 'Bench', menu: 'Menu' };
const OFFER = [
  [{ t: 'app', id: 'chat', n: 'Chat' }, 'App'],
  [{ t: 'app', id: 'design', n: 'Design' }, 'App'],
  [{ t: 'folder', id: 'files', n: 'Shop files', s: 'Files' }, 'Folder'],
  [{ t: 'url', id: 'browser', n: 'Shop, orders, stats', s: '3 sites' }, '3 websites'],
  [{ t: 'cmd', n: 'Dim the lights', s: 'Lights' }, 'Command'],
  [{ t: 'launch', bench: 'photo', n: 'Photo edit', s: 'Photos' }, 'Bench'],
];

export const makeBoard = ({ W, st, div, on, env }) => {
  const el = div('obj board');
  el.setAttribute('role', 'group');
  const O = new W.Obj(el, { sized: true, k: { o: 260, x: 130, y: 130 } });
  let mode = 'leader',
    free = null,
    built = '';
  const fix = (label, w, cls = '', mod = '') => ({ label, w, cls, mod }),
    L = (s) => [...s].map((c) => ({ k: c, w: 1 }));
  const rows = () => {
    const [ct, al, sh, me] = KEYS.mods,
      hy = mode === 'hyper',
      caps = { mod: 'caps', w: 1.9, label: 'caps lock' },
      lead = { mod: 'lead', w: 1.35, label: mac ? '⌘' : 'Ctrl' };
    if (env.small)
      return [
        L('QWERTYUIOP'),
        [fix('', 0.5, 'gap'), ...L('ASDFGHJKL'), fix('', 0.5, 'gap')],
        [fix('', 1.5, 'gap'), ...L('ZXCVBNM'), fix('', 1.5, 'gap')],
        hy
          ? [{ ...caps, w: 3.4 }, fix('', 0.3, 'gap'), fix(ct, 1.5, '', 'm0'), fix(al, 1.5, '', 'm1'), fix(sh, 1.5, '', 'm2'), fix(me, 1.5, '', 'm3')]
          : [fix('', 1.4), fix('space', 4.6), { ...lead, w: 2.6 }, fix('', 1.4)],
      ];
    return [
      [fix('tab', 1.5), ...L('QWERTYUIOP'), fix('[', 1), fix(']', 1), fix('\\', 1.5)],
      [hy ? caps : fix('caps lock', 1.9), ...L('ASDFGHJKL'), fix(';', 1), fix("'", 1), fix(mac ? 'return' : 'enter', 2.1)],
      [fix(mac ? '⇧' : 'Shift', 2.4, '', 'm2'), ...L('ZXCVBNM'), fix(',', 1), fix('.', 1), fix('/', 1), fix(mac ? '⇧' : 'Shift', 2.6)],
      [
        fix(mac ? 'fn' : 'Fn', 1.1),
        fix(ct, 1.1, '', 'm0'),
        fix(mac ? al : me, 1.1, '', mac ? 'm1' : 'm3'),
        fix(mac ? me : al, 1.35, '', mac ? 'm3' : 'm1'),
        fix('', 5.35),
        hy ? fix(mac ? '⌘' : 'Ctrl', 1.35) : lead,
        fix(mac ? '⌥' : 'Alt', 1.1),
        fix('◂', 0.85),
        fix('▴ ▾', 0.85),
        fix('▸', 0.85),
      ],
    ];
  };
  const menu = () => CUTS[mode === 'hyper' ? 'main' : st.node || 'main'],
    proxy = () => (mode === 'hyper' ? 'H' : 'L');
  const keyHTML = (q) => {
    if (q.mod === 'lead')
      return `<button type="button" class="ky ld" data-mod="lead" tabindex="-1" style="flex-grow:${q.w}" aria-label="Leader key. Tap it, or hold it and press more keys"><b>${q.label}</b><small>Leader</small></button>`;
    if (q.mod === 'caps')
      return `<button type="button" class="ky hy" data-mod="caps" tabindex="-1" style="flex-grow:${q.w}" aria-label="Hold Caps Lock as the Hyper key"><b>${q.label}</b><small>${KEYS.mods.join(mac ? ' ' : '+')}</small></button>`;
    if (!q.k)
      return `<span class="ky fx ${q.cls}"${q.mod ? ` data-m="${q.mod}"` : ''} style="flex-grow:${q.w}" aria-hidden="true"><b>${q.label}</b></span>`;
    const c = menu().keys[q.k],
      p = q.k === proxy();
    if (p)
      return `<button type="button" class="ky px" data-key="${q.k}" tabindex="-1" style="flex-grow:1" aria-label="${q.k} stands in for the ${mode === 'hyper' ? 'Hyper key' : 'leader'} on this page"><b>${q.k}</b><small>${mode === 'hyper' ? 'Hyper' : 'Leader'}</small></button>`;
    return `<button type="button" class="ky ${c ? `cu t-${c.t}${c.own ? ' own' : ''}` : 'fr'}" data-key="${q.k}" tabindex="-1" style="flex-grow:1" aria-label="${q.k}, ${c ? `${c.n}, ${KIND[c.t]}` : 'free. Choose what it opens'}"><b>${q.k}</b><small>${c ? c.s || c.n : ''}</small></button>`;
  };
  function render(force) {
    const sig = [mode, st.node, env.small, JSON.stringify(CUTS)].join('|');
    if (sig === built && !force) return;
    built = sig;
    const had = el.contains(document.activeElement) ? document.activeElement.dataset.key || document.activeElement.dataset.mod : null;
    closePick();
    const m = menu(),
      sub = mode === 'leader' && st.node && st.node !== 'main';
    el.setAttribute('aria-label', mode === 'hyper' ? 'Keyboard map, Hyper key' : `Keyboard map, ${m.name} menu`);
    el.innerHTML = `<div class="bh"><span class="tr">${mode === 'hyper' ? '<b>Hyper key</b>' : sub ? `<button type="button" data-back tabindex="-1" aria-label="Back to Main">Main</button> <i>›</i> <b>${m.name}</b>` : '<b>Main</b>'}</span><span class="kd">${['app', 'folder', 'url', 'cmd', 'launch'].map((t) => `<span class="t-${t}">${KIND[t]}</span>`).join('')}</span></div><div class="kb">${rows()
      .map((r) => `<div class="kr">${r.map(keyHTML).join('')}</div>`)
      .join('')}</div>`;
    const first = el.querySelector(had ? `[data-key="${had}"], [data-mod="${had}"]` : '[data-mod]');
    if (first) {
      first.tabIndex = 0;
      if (had) first.focus({ preventScroll: true });
    }
    ghosts();
  }
  // The four modifiers leave their places and close up into one key.
  let gh = [];
  function ghosts() {
    gh = [];
    if (mode !== 'hyper') return;
    const kb = el.querySelector('.kb'),
      caps = el.querySelector('[data-mod=caps]');
    const at = (n) => {
      let x = 0,
        y = 0,
        q = n;
      while (q && q !== kb) {
        x += q.offsetLeft;
        y += q.offsetTop;
        q = q.offsetParent;
      }
      return [x, y, n.offsetWidth, n.offsetHeight];
    };
    const [cx, cy, cw, ch] = at(caps);
    ['m0', 'm1', 'm2', 'm3'].forEach((m, i) => {
      const n = kb.querySelector(`[data-m=${m}]`);
      if (!n) return;
      n.classList.add('src');
      const [x, y, w, h] = at(n),
        g = document.createElement('span');
      g.className = 'ghost';
      g.innerHTML = `<b>${KEYS.mods[i]}</b>`;
      g.style.cssText = `left:${x}px;top:${y}px;width:${w}px;height:${h}px;--dx:${(cx + cw * (0.2 + i * 0.2) - x - w / 2).toFixed(1)}px;--dy:${(cy + ch * 0.5 - y - h / 2).toFixed(1)}px;transition-delay:${i * 28}ms`;
      kb.append(g);
      gh.push(g);
    });
  }
  const find = (k) => el.querySelector(`[data-key="${k}"]`),
    mod = () => el.querySelector('[data-mod]');
  // A pressed key goes down, and the sheet gives a little under it.
  const down = (n, hold) => {
    if (!n) return;
    n.classList.add('dn');
    clearTimeout(n.t);
    if (!hold) n.t = setTimeout(() => n.classList.remove('dn'), 150);
    if (W.reduced) return;
    const x = (n.offsetLeft + n.offsetWidth / 2) / el.offsetWidth - 0.5,
      y = ((n.offsetParent === el ? 0 : n.parentNode.offsetTop) + n.offsetHeight / 2) / el.offsetHeight - 0.5;
    O.p.z -= 110;
    O.p.ry += x * 34;
    O.p.rx -= y * 26;
    O.wake();
  };
  const hold = (v) => {
    const n = mod(),
      p = find(proxy());
    [n, p].forEach((q) => q?.classList.toggle('dn', v));
    el.classList.toggle('armed', v);
    if (v) down(n, true);
  };

  /* Give a dashed key something to open */
  function openPick(k) {
    closePick();
    const n = find(k);
    if (!n || !n.classList.contains('fr')) return;
    free = k;
    n.classList.add('pick');
    const d = div(
      'cho',
      `<h3><kbd>${k}</kbd> opens</h3>${OFFER.map(([c, t], i) => `<button type="button" data-offer="${i}" class="t-${c.t}"><i></i><span>${c.n}</span><small>${t}</small></button>`).join('')}`,
    );
    d.setAttribute('role', 'dialog');
    d.setAttribute('aria-label', `Choose what ${k} opens`);
    el.append(d);
    const r = n.offsetLeft + n.offsetWidth / 2,
      x = Math.max(6, Math.min(el.offsetWidth - d.offsetWidth - 6, r - d.offsetWidth / 2)),
      kb = el.querySelector('.kb'),
      top = kb.offsetTop + n.parentNode.offsetTop;
    d.style.left = `${x}px`;
    d.style.bottom = `${el.offsetHeight - top + 10}px`;
    d.style.setProperty('--ax', `${r - x}px`);
    el.classList.add('choosing');
    d.querySelector('button').focus({ preventScroll: true });
    on.pick?.(k);
  }
  function closePick() {
    const d = el.querySelector('.cho');
    if (!d) return false;
    const k = free,
      back = d.contains(document.activeElement);
    d.remove();
    el.classList.remove('choosing');
    find(k)?.classList.remove('pick');
    if (back) find(k)?.focus({ preventScroll: true });
    free = null;
    return true;
  }
  function give(k, i) {
    const c = { ...OFFER[i][0], own: true };
    menu().keys[k] = c;
    closePick();
    render();
    const n = find(k);
    n?.focus({ preventScroll: true });
    if (n) {
      n.classList.add('new');
      down(n);
    }
    on.made?.(k, c);
  }

  /* Pointers act on the way down, so a second finger works while the first holds a key. */
  const mods = new Map();
  let tap = null; // the key under a lone finger, which may turn out to be a swipe that scrolls the page
  el.addEventListener('pointerdown', (e) => {
    tap = null;
    if (e.button) return;
    const o = e.target.closest('[data-offer]'),
      b = e.target.closest('.ky'),
      m = b?.dataset.mod;
    if (o || e.target.closest('.cho, [data-back]')) return;
    if (!b) {
      closePick();
      return;
    }
    if (m) {
      e.preventDefault();
      b.setPointerCapture(e.pointerId);
      mods.set(e.pointerId, m);
      on.mod(m, true, e.pointerType);
      return;
    }
    if (b.dataset.key === proxy()) {
      b.setPointerCapture(e.pointerId);
      mods.set(e.pointerId, mode === 'hyper' ? 'caps' : 'lead');
      on.mod(mode === 'hyper' ? 'caps' : 'lead', true, e.pointerType);
      return;
    }
    if (b.dataset.key) {
      if (e.pointerType === 'touch' && !mods.size) {
        tap = b;
        return;
      }
      e.preventDefault();
      down(b);
      on.key(b.dataset.key);
    }
  });
  const up = (e) => {
    const m = mods.get(e.pointerId);
    if (!m) return;
    mods.delete(e.pointerId);
    on.mod(m, false, e.pointerType, e.type === 'pointercancel');
  };
  addEventListener('pointerup', up);
  addEventListener('pointercancel', up);
  el.addEventListener('contextmenu', (e) => {
    if (e.target.closest('.ky')) e.preventDefault();
  }); // a long press is a hold here
  el.addEventListener('click', (e) => {
    const o = e.target.closest('[data-offer]');
    if (o) {
      give(free, +o.dataset.offer);
      return;
    }
    if (e.target.closest('[data-back]')) {
      on.back();
      return;
    }
    const b = e.target.closest('.ky');
    if (!b || (e.detail && b !== tap)) return;
    if (b.dataset.mod || b.dataset.key === proxy()) on.toggle(mode === 'hyper' ? 'caps' : 'lead');
    else if (b.dataset.key) {
      down(b);
      on.key(b.dataset.key);
    }
  });
  document.addEventListener('pointerdown', (e) => {
    if (free && !el.contains(e.target)) closePick();
  });
  // One stop for Tab; the arrows move around the keys.
  el.addEventListener('keydown', (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const d = e.target.closest('.cho');
    if (d) {
      const all = [...d.querySelectorAll('button')],
        i = all.indexOf(document.activeElement);
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        all[(i + (e.key === 'ArrowDown' ? 1 : -1) + all.length) % all.length].focus({ preventScroll: true });
      }
      if (/^(Arrow|Escape)/.test(e.key) || e.key.length === 1) e.stopPropagation();
      if (e.key === 'Escape') closePick();
      return;
    }
    const n = e.target.closest('button.ky');
    if (!n || !/^Arrow/.test(e.key)) return;
    e.preventDefault();
    e.stopPropagation();
    const a = n.getBoundingClientRect(),
      ax = a.x + a.width / 2,
      ay = a.y + a.height / 2,
      [dx, dy] = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    let best,
      bd = 1e9;
    el.querySelectorAll('button.ky').forEach((q) => {
      const r = q.getBoundingClientRect(),
        vx = r.x + r.width / 2 - ax,
        vy = r.y + r.height / 2 - ay,
        f = vx * dx + vy * dy,
        s = Math.abs(vx * dy) + Math.abs(vy * dx);
      if (q !== n && f > 4 && f + s * 2.4 < bd && s < f * 1.6 + 6) {
        bd = f + s * 2.4;
        best = q;
      }
    });
    if (best) {
      n.tabIndex = -1;
      best.tabIndex = 0;
      best.focus({ preventScroll: true });
    }
  });
  return {
    O,
    el,
    render,
    down,
    hold,
    find,
    mod,
    openPick,
    closePick,
    set: (m) => {
      if (m === mode) return;
      mode = m;
      render();
    },
    size: () => render(true),
    get picking() {
      return free;
    },
    get mode() {
      return mode;
    },
  };
};
