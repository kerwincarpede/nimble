/* Workspace bar styles, Claude Opus: draws every design from data.js, then
   wires Workspace switching, panels, the wallpaper toggle and the scaling of
   each desktop scene. */
(() => {
  'use strict';
  const { WS, WINDOWS, READ, LAYOUTS, DESIGNS } = window.OPUS;
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));

  /* ----------------------------------------------------------------- Icons
     16 × 16, 1.5 px strokes with round ends, drawn for this page. */
  const P = {
    cpu: '<rect x="3.75" y="3.75" width="8.5" height="8.5" rx="2"/><rect x="6.25" y="6.25" width="3.5" height="3.5" rx=".6"/><path d="M6.25 1.5v2.25M9.75 1.5v2.25M6.25 12.25v2.25M9.75 12.25v2.25M1.5 6.25h2.25M1.5 9.75h2.25M12.25 6.25h2.25M12.25 9.75h2.25"/>',
    mem: '<rect x="1.75" y="4.25" width="12.5" height="7" rx="1.6"/><path d="M4.75 6.75v2M7.25 6.75v2M9.75 6.75v2M3.75 11.25v1.75M12.25 11.25v1.75"/>',
    vol: '<path d="M2.25 6.1h2.4L8 3.25v9.5L4.65 9.9h-2.4z"/><path d="M10.6 5.9a3 3 0 0 1 0 4.2"/><path d="M12.4 4.1a5.6 5.6 0 0 1 0 7.8"/>',
    ai: '<path d="M8 1.9c.55 3.35 1.75 4.55 5.1 5.1-3.35.55-4.55 1.75-5.1 5.1-.55-3.35-1.75-4.55-5.1-5.1 3.35-.55 4.55-1.75 5.1-5.1z"/>',
    clock: '<circle cx="8" cy="8" r="6.25"/><path d="M8 4.75V8l2.25 1.5"/>',
    ghost: '<path d="M3.5 14V7.6a4.5 4.5 0 0 1 9 0V14l-1.5-1.1-1.5 1.1L8 12.9 6.5 14 5 12.9z"/><circle cx="6.3" cy="7.4" r=".55" fill="currentColor"/><circle cx="9.7" cy="7.4" r=".55" fill="currentColor"/>',
    code: '<path d="M5.25 4.75 2 8l3.25 3.25M10.75 4.75 14 8l-3.25 3.25M9.1 3.25 6.9 12.75"/>',
    pen: '<path d="M10.4 2.6a1.6 1.6 0 0 1 2.3 0l.7.7a1.6 1.6 0 0 1 0 2.3L6 13H3v-3z"/><path d="M9.25 3.75 12.25 6.75"/>',
    globe: '<circle cx="8" cy="8" r="6.25"/><path d="M1.75 8h12.5M8 1.75c-1.75 1.8-2.6 3.9-2.6 6.25S6.25 12.45 8 14.25c1.75-1.8 2.6-3.9 2.6-6.25S9.75 3.55 8 1.75z"/>',
    chat: '<path d="M4.5 2.75h7a2 2 0 0 1 2 2v4.5a2 2 0 0 1-2 2H7.6L4.75 13.5v-2.25h-.25a2 2 0 0 1-2-2v-4.5a2 2 0 0 1 2-2z"/>',
    music: '<path d="M6 12V3.6l7-1.35v8.4"/><circle cx="4.25" cy="12" r="1.75"/><circle cx="11.25" cy="10.65" r="1.75"/>',
    mail: '<rect x="1.75" y="3.25" width="12.5" height="9.5" rx="2"/><path d="m2.5 4.5 5.5 4.25 5.5-4.25"/>',
    cal: '<rect x="2" y="3" width="12" height="11" rx="2"/><path d="M2 6.5h12M5.25 1.5v3M10.75 1.5v3"/>',
    empty: '<rect x="2.75" y="2.75" width="10.5" height="10.5" rx="2.5" stroke-dasharray="2.2 2.2"/>',
    sun: '<circle cx="8" cy="8" r="2.75"/><path d="M8 1.5v1.5M8 13v1.5M1.5 8H3M13 8h1.5M3.4 3.4l1.05 1.05M11.55 11.55l1.05 1.05M3.4 12.6l1.05-1.05M11.55 4.45l1.05-1.05"/>',
    moon: '<path d="M13.25 9.6A5.5 5.5 0 0 1 6.4 2.75a5.5 5.5 0 1 0 6.85 6.85z"/>',
    replay: '<path d="M2.75 8a5.25 5.25 0 1 0 1.6-3.8"/><path d="M2.5 2.25v2.6h2.6"/>',
    bolt: '<path d="M9 1.75 3.75 9h4l-1 5.25L12.25 7h-4z"/>',
  };
  /* 12 × 12 micro glyphs for the inside of a reading ring: fewer strokes, so
     they stay sharp at 1x where the 16 px icons would fill in. */
  const PM = {
    cpu: '<rect x="3" y="3" width="6" height="6" rx="1.25"/><path d="M4.75 1v1.25M7.25 1v1.25M4.75 9.75V11M7.25 9.75V11M1 4.75h1.25M1 7.25h1.25M9.75 4.75H11M9.75 7.25H11" stroke-width="1.25"/>',
    mem: '<rect x="1" y="3.25" width="10" height="5" rx="1"/><path d="M3.25 8.25v2M6 8.25v2M8.75 8.25v2" stroke-width="1.25"/>',
    vol: '<path d="M1.75 4.5h1.75L6.25 2.25v7.5L3.5 7.5H1.75z"/><path d="M8.5 4a2.75 2.75 0 0 1 0 4"/>',
    bat: '<path d="M6.9 1.25 3 6.6h3l-.9 4.15L9 5.4H6z" fill="currentColor"/>',
    ai: '<path d="M6 1.5c.4 2.5 1.5 3.6 4 4-2.5.4-3.6 1.5-4 4-.4-2.5-1.5-3.6-4-4 2.5-.4 3.6-1.5 4-4z" fill="currentColor" stroke="none"/>',
  };
  const micro = (name, cls = '') => `<svg class="i i-micro ${cls}" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${PM[name]}</svg>`;
  const icon = (name, cls = '') => `<svg class="i ${cls}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${P[name]}</svg>`;

  let uid = 0;
  let demo = false;
  function battery(level, charging = true) {
    const id = `bm${++uid}`;
    const bolt = 'M10.3 3.4 7 8.6h2.5l-.8 4L12 7.4H9.5z';
    const w = (11 * level / 100).toFixed(2);
    return `<svg class="i i-bat" viewBox="0 0 20 16" fill="none" aria-hidden="true">
      <defs><mask id="${id}" maskUnits="userSpaceOnUse"><rect width="20" height="16" fill="#fff"/>${charging ? `<path d="${bolt}" fill="#000" stroke="#000" stroke-width="2.2" stroke-linejoin="round"/>` : ''}</mask></defs>
      <rect x="1.25" y="3.75" width="15" height="8.5" rx="2.5" stroke="currentColor" stroke-width="1.5"/>
      <path d="M18.4 6.6v2.8" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>
      <rect class="bat-fill" x="3" y="5.5" width="${w}" height="5" rx="1.1" fill="currentColor" mask="url(#${id})"/>
      ${charging ? `<path class="bat-bolt" d="${bolt}" fill="var(--bolt, currentColor)"/>` : ''}
    </svg>`;
  }

  /* A progress ring. With grad, the value arc is stroked with a gradient
     between the design's --g1 and --g2. */
  function ring(pct, size, stroke, cls = '', grad = false) {
    const c = size / 2;
    const r = (size - stroke) / 2;
    const id = `rg${++uid}`;
    const defs = grad ? `<defs><linearGradient id="${id}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" style="stop-color:var(--g1)"/><stop offset="1" style="stop-color:var(--g2)"/></linearGradient></defs>` : '';
    return `<svg class="ring ${cls}" viewBox="0 0 ${size} ${size}" width="${size}" height="${size}" aria-hidden="true">${defs}
      <circle class="ring-t" cx="${c}" cy="${c}" r="${r}" fill="none" stroke-width="${stroke}"/>
      <circle class="ring-v" cx="${c}" cy="${c}" r="${r}" fill="none" stroke-width="${stroke}" pathLength="100" stroke-dasharray="${pct} 100" stroke-linecap="round" transform="rotate(-90 ${c} ${c})"${grad ? ` style="stroke:url(#${id})"` : ''}/>
    </svg>`;
  }

  /* The Nimble mark, on its 120 grid, for Orchid's lead chip and the page. */
  const mark = (cls = '') => `<svg class="mark ${cls}" viewBox="0 0 120 120" aria-hidden="true">
    <rect x="14" y="16" width="42" height="88" rx="11" fill="currentColor"/>
    <rect x="64" y="64" width="42" height="40" rx="11" fill="currentColor" opacity=".38"/>
    <rect x="64" y="16" width="42" height="40" rx="11" fill="var(--mark-tile, #8297ff)" transform="translate(6 -7) rotate(-13 85 36)"/>
  </svg>`;

  /* ------------------------------------------------------------ Bar parts */
  const state = new Map();

  function slotFace(d, w) {
    if (d.ws === 'icon') return icon(w.icon) + (d.wsNum ? `<span class="ws-n num" aria-hidden="true">${w.n}</span>` : '');
    if (d.ws === 'dot') return `<i class="pip"></i>${d.reveal ? `<span class="fig" aria-hidden="true">${w.n}</span>` : ''}`;
    return `<span class="fig">${w.n}</span>`;
  }

  function wsGroup(d, ctx) {
    const cur = 1;
    const slots = WS.map((w) => {
      const s = w.n === cur ? 'cur' : (WINDOWS[w.n].length ? 'occ' : 'emp');
      const label = `Workspace ${w.n}, ${w.name}${s === 'emp' ? ', empty' : ''}`;
      return `<button class="slot" type="button" data-n="${w.n}" data-s="${s}" ${s === 'cur' ? 'aria-current="true"' : ''} aria-label="${label}" title="${w.n} ${w.name}"${ctx.inert ? ' tabindex="-1"' : ''}>${slotFace(d, w)}</button>`;
    }).join('');
    return `<div class="ws" role="group" aria-label="Workspaces"><span class="ws-mark" aria-hidden="true"></span>${slots}</div>`;
  }

  /* The current Workspace's number and name, for designs that draw
     Workspaces as glyphs or put the name beside the notch. */
  const wsName = (cls = '') => `<span class="ws-name ${cls}" aria-hidden="true"><span class="ws-num num">${WS[0].n}</span><span class="ws-name-t">${WS[0].name}</span><span class="ws-count num">2</span></span>`;

  function appFace(n, d) {
    const wins = WINDOWS[n];
    const f = wins.find((w) => w.focus);
    if (!f) return `<span class="app-ic is-empty">${icon('empty')}</span><span class="app-name is-empty">No windows</span>`;
    const title = d.appTitle && d.layout !== 'rail' ? `<span class="app-title">${esc(f.title)}</span>` : '';
    return `<span class="app-ic">${icon(f.icon)}</span><span class="app-name">${esc(f.app)}</span>${title}`;
  }

  function reading(d, k, ctx) {
    const r = READ[k];
    const pct = r.pct;
    const v = `<span class="rd-v"><span class="num">${pct}</span><span class="pc">%</span></span>`;
    const glyph = k === 'bat' ? battery(pct) : icon(r.icon);
    let face;
    if (d.layout === 'rail' && d.read === 'ringnum') {
      /* Verdant: the reading's glyph inside its ring, the figure under it. */
      face = `<span class="rd-ic rd-ringic rd-ring">${ring(pct, 26, 2.25)}<span class="ring-g">${micro(k)}</span></span>${v}`;
    } else if (d.read === 'ring' || (k === 'ai' && d.ai === 'ring')) {
      /* Tide's readings, and the AI ring in both pills: a micro glyph inside
         says what the ring measures. Halo's ring carries its gradient. */
      const halo = d.cls === 'd-halo';
      const size = k === 'ai' ? (halo ? 18 : 16) : 22;
      face = `<span class="rd-ic rd-ringic">${ring(pct, size, k === 'ai' ? 1.5 : 1.75, '', halo && k === 'ai')}<span class="ring-g">${micro(k)}</span></span>${v}`;
    } else if (d.read === 'label' && k !== 'ai') {
      face = `<span class="rd-l">${r.label}</span>${v}`;
    } else {
      face = `<span class="rd-ic">${glyph}</span>${v}`;
    }
    return `<button class="rd rd-${k}" type="button" data-k="${k}" data-panel="${k}" aria-label="${r.aria}" title="${r.name} ${pct}%" aria-haspopup="dialog" aria-expanded="false"${ctx.inert ? ' tabindex="-1"' : ''}>${face}</button>`;
  }

  function clock(d, ctx) {
    const t = ctx.inert ? ' tabindex="-1"' : '';
    if (d.layout === 'rail') {
      return `<button class="rd clock" type="button" data-panel="clock" aria-label="Monday 14 December, 09:41" aria-haspopup="dialog" aria-expanded="false"${t}><span class="ck-h num">09</span><span class="ck-m num">41</span><span class="ck-d">Mon 14</span></button>`;
    }
    if (d.id === 'opus-pill-minimal') {
      return `<button class="rd clock" type="button" data-panel="clock" aria-label="Monday 14 December, 09:41" aria-haspopup="dialog" aria-expanded="false"${t}><span class="ck-t num">09:41</span></button>`;
    }
    const ic = d.chips ? `<span class="chip chip-clock">${icon('clock')}</span>` : '';
    return `<button class="rd clock" type="button" data-panel="clock" aria-label="Monday 14 December, 09:41" aria-haspopup="dialog" aria-expanded="false"${t}>${ic}<span class="ck-d">Mon 14 Dec</span><span class="ck-t num">09:41</span></button>`;
  }

  function item(d, k, ctx) {
    if (k === 'ws') return wsGroup(d, ctx);
    if (k === 'app') {
      const lead = d.appWs ? `${wsName('ws-lead')}<i class="app-sep" aria-hidden="true"></i>` : '';
      return `<button class="app" type="button" data-panel="app" aria-haspopup="dialog" aria-expanded="false" aria-label="Front app"${ctx.inert ? ' tabindex="-1"' : ''}>${lead}<span class="app-face">${appFace(1, d)}</span></button>`;
    }
    if (k === 'clock') return clock(d, ctx);
    if (k === 'logo') return `<span class="chip chip-logo" aria-hidden="true">${mark()}</span>`;
    return reading(d, k, ctx);
  }

  const LABEL = {
    left: 'Left', centre: 'Centre', right: 'Right', top: 'Top', middle: 'Middle', bottom: 'Bottom',
  };

  function zone(d, name, groups, ctx, label) {
    if (!groups) return `<div class="zone z-${name}"></div>`;
    const inner = groups.map((g, i) => `<div class="grp" style="--i:${i}">${g.map((k) => item(d, k, ctx)).join('')}</div>`).join('');
    return `<div class="zone z-${name}"><span class="piece-label" aria-hidden="true">${label || LABEL[name]}</span>${inner}</div>`;
  }

  function sleeve(d, ctx) {
    return `<div class="zone z-centre sleeve"><span class="piece-label" aria-hidden="true">${ctx.variant === 'tab' ? 'Tab at the top' : 'Round the notch'}</span>
      <div class="ear ear-l">${wsGroup(d, ctx)}</div>
      <div class="cam" aria-hidden="true"><i></i></div>
      <div class="ear ear-r">${wsName()}</div>
    </div>`;
  }

  function barHTML(d, ctx) {
    const z = d.zones;
    const attrs = `class="bar L-${d.layout}${d.float ? ' is-float' : ''}" data-variant="${ctx.variant || 'notch'}"`;
    if (d.layout === 'nimble') {
      const side = ctx.variant === 'tab' ? '' : ' of the notch';
      return `<div ${attrs}>${zone(d, 'left', z.left, ctx, `Left${side}`)}${sleeve(d, ctx)}${zone(d, 'right', z.right, ctx, `Right${side}`)}</div>`;
    }
    if (d.layout === 'rail') {
      return `<div ${attrs}>${zone(d, 'top', z.top, ctx)}${zone(d, 'middle', z.middle, ctx)}${zone(d, 'bottom', z.bottom, ctx)}</div>`;
    }
    if (d.layout === 'pill') {
      return `<div ${attrs}>${zone(d, 'centre', z.centre, ctx, 'The pill')}</div>`;
    }
    return `<div ${attrs}>${zone(d, 'left', z.left, ctx)}${zone(d, 'centre', z.centre, ctx)}${zone(d, 'right', z.right, ctx)}</div>`;
  }

  /* --------------------------------------------------------------- Windows */
  const T = (cls, s) => `<span class="${cls}">${s}</span>`;
  function winBody(k) {
    switch (k) {
      case 'term': return `<div class="term">
        <div>${T('c-a', '~/dev/nimble')} ${T('c-d', 'on')} ${T('c-m', 'main')} ${T('c-d', 'took 3s')}</div>
        <div>${T('c-g', '❯')} cargo test --workspace</div>
        <div class="c-d">   Compiling nimble v0.42.0 (src-tauri)</div>
        <div class="c-d">    Finished test profile in 8.41s</div>
        <div>     Running 214 tests</div>
        <div>test bar::preset::clamps_values ... ${T('c-g', 'ok')}</div>
        <div>test bar::motion::marker_glides ... ${T('c-g', 'ok')}</div>
        <div>test tiling::split_even ... ${T('c-g', 'ok')}</div>
        <div>test tiling::reserve_bar_space ... ${T('c-g', 'ok')}</div>
        <div>test workspace::switch_keeps_focus ... ${T('c-g', 'ok')}</div>
        <div>&nbsp;</div>
        <div>test result: ${T('c-g', 'ok')}. 214 passed; 0 failed</div>
        <div>&nbsp;</div>
        <div>${T('c-a', '~/dev/nimble')} ${T('c-d', 'on')} ${T('c-m', 'main')}</div>
        <div>${T('c-g', '❯')} <i class="cursor"></i></div></div>`;
      case 'code': return `<div class="code">
        <div><b>1</b>${T('c-k', 'export const')} ${T('c-f', 'DEFAULT_PRESET')}: ${T('c-t', 'PresetValues')} = {</div>
        <div><b>2</b>  theme: ${T('c-s', '"glass"')}, group: ${T('c-s', '"grouped"')},</div>
        <div><b>3</b>  blur: ${T('c-n', '32')}, tint: ${T('c-n', '0.2')}, sat: ${T('c-n', '1.45')},</div>
        <div><b>4</b>  capH: ${T('c-n', '32')}, capR: ${T('c-n', '10')}, gap: ${T('c-n', '6')},</div>
        <div><b>5</b>  cur: ${T('c-s', '"pill"')}, curFill: ${T('c-s', '"ink"')},</div>
        <div><b>6</b>  font: ${T('c-s', '"geist"')}, size: ${T('c-n', '13')},</div>
        <div><b>7</b>  speed: ${T('c-n', '1.5')}, bounce: ${T('c-n', '1')},</div>
        <div><b>8</b>  effects: ${T('c-s', '"nimble"')},</div>
        <div><b>9</b>};</div>
        <div><b>10</b></div>
        <div><b>11</b>${T('c-c', '// One row: inset, capsule and shadow room.')}</div>
        <div><b>12</b>${T('c-k', 'export function')} ${T('c-f', 'capsuleRow')}(v, notched) {</div>
        <div><b>13</b>  ${T('c-k', 'const')} caps = v.inset + v.capH + ${T('c-n', '8')};</div>
        <div><b>14</b>  ${T('c-k', 'return')} Math.${T('c-f', 'ceil')}(caps);</div>
        <div><b>15</b>}</div></div>`;
      case 'doc': return `<div class="doc">
        <h4>Workspace bar styles</h4>
        <p>The bar is the one piece of Nimble that is always on screen, so it should feel finished from every angle: calm when you are working, clear when you look for it.</p>
        <p class="ln"><i style="width:92%"></i><i style="width:88%"></i><i style="width:64%"></i></p>
        <h5>Markers</h5>
        <p class="ln"><i style="width:90%"></i><i style="width:95%"></i><i style="width:72%"></i><i style="width:84%"></i><i style="width:40%"></i></p></div>`;
      case 'notes': return `<div class="notes">
        <div class="nt"><i class="ck on"></i>Six layouts</div><div class="nt"><i class="ck on"></i>Minimal and Riced</div>
        <div class="nt"><i class="ck"></i>Light wallpaper pass</div><div class="nt"><i class="ck"></i>Motion review</div>
        <div class="nt"><i class="ck"></i>Spec tables</div></div>`;
      case 'web': return `<div class="web">
        <div class="url"><i></i><span>kerwincarpede.github.io/nimble/workspace-bar</span></div>
        <div class="hero"><h4>Workspace bar</h4><p class="ln"><i style="width:70%"></i><i style="width:54%"></i></p></div>
        <div class="cards"><i></i><i></i><i></i></div>
        <p class="ln"><i style="width:96%"></i><i style="width:90%"></i><i style="width:93%"></i><i style="width:60%"></i></p></div>`;
      case 'chat': return `<div class="chat">
        <div class="side"><b># design</b><span># nimble</span><span># releases</span><span># random</span></div>
        <div class="msgs">
          <div class="m"><i class="av a1"></i><div><b>Kai</b><p class="ln"><i style="width:80%"></i><i style="width:52%"></i></p></div></div>
          <div class="m"><i class="av a2"></i><div><b>Rin</b><p class="ln"><i style="width:66%"></i></p></div></div>
          <div class="m"><i class="av a3"></i><div><b>Sam</b><p class="ln"><i style="width:88%"></i><i style="width:70%"></i><i style="width:30%"></i></p></div></div>
          <div class="compose"></div></div></div>`;
      case 'mail': return `<div class="mail">${[78, 64, 70, 52].map((w, i) => `<div class="row${i < 3 ? ' unread' : ''}"><i class="dot"></i><p class="ln"><i style="width:${w}%"></i><i style="width:${w - 18}%"></i></p></div>`).join('')}</div>`;
      case 'cal': return `<div class="cal">${['Mon', 'Tue', 'Wed', 'Thu', 'Fri'].map((day, i) => `<div class="col"><b>${day} ${14 + i}</b>${i === 0 ? '<i class="ev e1" style="top:18%;height:22%"></i><i class="ev e2" style="top:52%;height:16%"></i>' : ''}${i === 1 ? '<i class="ev e3" style="top:30%;height:30%"></i>' : ''}${i === 3 ? '<i class="ev e1" style="top:10%;height:18%"></i><i class="ev e2" style="top:60%;height:24%"></i>' : ''}</div>`).join('')}</div>`;
      default: return '';
    }
  }

  function winHTML(w, r) {
    const pos = r ? ` style="left:${r.x}px;top:${r.y}px;width:${r.w}px;height:${r.h}px"` : '';
    return `<div class="win${w.focus ? ' focus' : ''} k-${w.k}"${pos}>
      <div class="win-bar"><span class="wb"><i></i><i></i><i></i></span><span class="wt">${esc(w.title)}</span></div>
      <div class="win-body">${winBody(w.k)}</div></div>`;
  }

  function rects(n, a, g) {
    const half = (f) => Math.round((a.w - g) * f);
    switch (n) {
      case 1: { const w1 = half(0.5); return [{ x: a.x, y: a.y, w: w1, h: a.h }, { x: a.x + w1 + g, y: a.y, w: a.w - w1 - g, h: a.h }]; }
      case 2: { const w1 = half(0.6); return [{ x: a.x, y: a.y, w: w1, h: a.h }, { x: a.x + w1 + g, y: a.y, w: a.w - w1 - g, h: a.h }]; }
      case 3: return [{ ...a }];
      case 4: {
        const w1 = half(0.42); const rx = a.x + w1 + g; const rw = a.w - w1 - g; const h1 = Math.round((a.h - g) * 0.56);
        return [{ x: a.x, y: a.y, w: w1, h: a.h }, { x: rx, y: a.y, w: rw, h: h1 }, { x: rx, y: a.y + h1 + g, w: rw, h: a.h - h1 - g }];
      }
      default: return [];
    }
  }

  function desksHTML(d, W, H) {
    const r = { t: 0, r: 0, b: 0, l: 0, ...d.reserve };
    const o = d.tile.outer;
    const a = { x: r.l + o, y: r.t + o, w: W - r.l - r.r - 2 * o, h: H - r.t - r.b - 2 * o };
    return WS.map((w) => {
      const rs = rects(w.n, a, d.tile.gap);
      return `<div class="desk${w.n === 1 ? ' on' : ''}" data-n="${w.n}">${WINDOWS[w.n].map((win, i) => winHTML(win, rs[i])).join('')}</div>`;
    }).join('');
  }

  /* A horizontal bar's close-up shows the tops of its windows, laid out by
     a grid so they follow the frame's width. */
  function gridDesksHTML() {
    return WS.map((w) => `<div class="desk g-${w.n}${w.n === 1 ? ' on' : ''}" data-n="${w.n}">${WINDOWS[w.n].map((win) => winHTML(win, null)).join('')}</div>`).join('');
  }

  /* A rail's close-up shows the focused window cropped beside the rail. */
  function cropDesksHTML(d, H) {
    const r = { l: 0, ...d.reserve };
    const o = d.tile.outer;
    return WS.map((w) => {
      const f = WINDOWS[w.n].find((x) => x.focus);
      const body = f ? winHTML(f, { x: r.l + o, y: o, w: 1800, h: H - 2 * o }) : '';
      return `<div class="desk${w.n === 1 ? ' on' : ''}" data-n="${w.n}">${body}</div>`;
    }).join('');
  }

  /* ----------------------------------------------------------- Page parts */
  // Punctuation after a swatch rides in its chip, so no line starts with it.
  const swatch = (s) => s.replace(/\{(#[0-9A-Fa-f]{6})\}([,;:.)]*)/g, (m, c, p) => `<span class="sw"><i style="background:${c}"></i><code>${c}</code>${p ? `<span class="sw-p">${p}</span>` : ''}</span>`);

  function specHTML(d) {
    return `<table class="spec"><caption>Preset values</caption><tbody>${d.spec.map(([k, v]) => `<tr><th scope="row">${k}</th><td>${swatch(v)}</td></tr>`).join('')}</tbody></table>`;
  }

  function closeupHTML(d, variant) {
    if (d.layout === 'rail') {
      return `<div class="closeup wall w-${d.wall} is-rail" data-d="${d.id}">
        <div class="desks crop">${cropDesksHTML(d, d.id === 'opus-rail-riced' ? 620 : 560)}</div>
        ${barHTML(d, { variant })}
        <div class="panel" role="dialog" aria-modal="false" hidden></div>
        ${replayBtn()}</div>`;
    }
    const t = (d.reserve.t || 0) + d.tile.outer;
    return `<div class="closeup wall w-${d.wall} is-${d.layout}" data-d="${d.id}" data-variant="${variant || 'notch'}" style="--ct:${t}px;--co:${d.tile.outer}px;--cg:${d.tile.gap}px">
      <div class="desks cdesks">${gridDesksHTML()}</div>
      ${barHTML(d, { variant })}
      <div class="panel" role="dialog" aria-modal="false" hidden></div>
      ${replayBtn()}</div>`;
  }

  const replayBtn = () => `<button class="replay" type="button" aria-label="Replay the opening">${icon('replay')}<span>Replay opening</span></button>`;

  function sceneHTML(d) {
    const mac = d.layout === 'nimble';
    const W = mac ? 1512 : 1440;
    const H = mac ? 982 : 900;
    return `<div class="scene${mac ? ' is-mac' : ''}" style="aspect-ratio:${W}/${H}" data-w="${W}" aria-label="Desktop with ${d.name}">
      <div class="stage wall w-${d.wall}" style="width:${W}px;height:${H}px">
        <div class="desks">${desksHTML(d, W, H)}</div>
        ${barHTML(d, { inert: true, variant: 'notch' })}
      </div></div>`;
  }

  function modeToggle(d) {
    return `<div class="seg" role="group" aria-label="Wallpaper for ${d.name}">
      <button type="button" data-mode="dark" aria-pressed="true">${icon('moon')}<span>Dark</span></button>
      <button type="button" data-mode="light" aria-pressed="false">${icon('sun')}<span>Light</span></button></div>`;
  }

  function designHTML(d) {
    const tab = d.layout === 'nimble'
      ? `<p class="cap-label"><span>External display · no notch · real size</span></p>${closeupHTML(d, 'tab')}`
      : '';
    const what = d.layout === 'rail' ? 'Close-up · real size, beside a cropped window' : (d.layout === 'nimble' ? 'Close-up · MacBook notch · real size' : 'Close-up · real size');
    return `<article class="design ${d.cls} is-${d.kind.toLowerCase()}${d.tall ? ' tile-focus' : ''}" id="${d.id}" data-mode="dark" data-layout="${d.layout}" aria-labelledby="${d.id}-name">
      <header class="dh">
        <div class="dh-top">
          <div class="dh-name"><h3 id="${d.id}-name">${d.name}</h3>
            <span class="tag tag-${d.kind.toLowerCase()}">${d.kind}</span><span class="tag tag-layout">${LAYOUTS.find((l) => l.key === d.layout).name}</span><code class="tag tag-id">${d.id}</code></div>
          ${modeToggle(d)}
        </div>
        <p class="pitch">${d.pitch}</p>
        <p class="who"><span>For</span>${d.who}</p>
      </header>
      <p class="cap-label"><span>${what}</span><span class="hint"><span class="hint-l">Tap a Workspace, the front app or a reading</span><span class="hint-s">Tap anything</span></span></p>
      ${closeupHTML(d)}
      ${tab}
      <div class="lower">
        <figure class="scene-fig"><figcaption class="cap-label"><span>${d.layout === 'nimble' ? 'Desktop · MacBook Pro 14″, 1512 × 982' : 'Desktop · 1440 × 900'}</span></figcaption>${sceneHTML(d)}</figure>
        ${specHTML(d)}
      </div>
    </article>`;
  }

  /* ?only=strip (a layout) or ?only=opus-strip-minimal (a design) draws just
     that part, which keeps review screenshots small. */
  const only = new URLSearchParams(location.search).get('only');
  const shown = (d) => !only || d.layout === only || d.id === only;

  function render() {
    const main = document.getElementById('designs');
    main.innerHTML = LAYOUTS.filter((l) => DESIGNS.some((d) => d.layout === l.key && shown(d))).map((l) => {
      const ds = DESIGNS.filter((d) => d.layout === l.key && shown(d));
      return `<section class="layout" id="${l.key}" aria-labelledby="${l.key}-h">
        <header class="lh">
          <p class="eyebrow">Layout ${LAYOUTS.indexOf(l) + 1} of 6</p>
          <h2 id="${l.key}-h">${l.name}</h2>
          <p class="lh-shape">${l.shape}</p>
          <dl class="lh-meta"><div><dt>Positions</dt><dd>${l.positions}</dd></div><div><dt>Capsules</dt><dd>${l.capsules}</dd></div></dl>
          <nav class="lh-list" aria-label="${l.name} designs">${ds.map((d) => `<a href="#${d.id}"><span class="tag tag-${d.kind.toLowerCase()}">${d.kind}</span>${d.name}</a>`).join('')}</nav>
        </header>
        ${ds.map(designHTML).join('')}
      </section>`;
    }).join('');
  }

  /* -------------------------------------------------------------- Panels */
  function calendar() {
    const days = ['M', 'T', 'W', 'T', 'F', 'S', 'S'];
    let cells = days.map((x) => `<b>${x}</b>`).join('') + '<span></span>';
    for (let i = 1; i <= 31; i++) cells += `<span class="${i === 14 ? 'today' : ''}${[16, 18, 22].includes(i) ? ' ev' : ''}">${i}</span>`;
    return `<div class="p-cal">${cells}</div>`;
  }

  const spark = (pts) => {
    const w = 220; const h = 40; const step = w / (pts.length - 1);
    const line = pts.map((p, i) => `${(i * step).toFixed(1)},${(h - (p / 100) * h).toFixed(1)}`).join(' ');
    return `<svg class="p-spark" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" aria-hidden="true"><polyline points="0,${h} ${line} ${w},${h}" class="area"/><polyline points="${line}" class="line"/></svg>`;
  };

  function panelHTML(d, key) {
    const st = state.get(d.id);
    const head = (ic, title, val) => `<div class="p-h"><span class="p-ic">${ic}</span><span class="p-t">${title}</span>${val ? `<span class="p-v num">${val}</span>` : ''}</div>`;
    const bar = (pct, cls = '') => `<div class="p-bar ${cls}"><i style="width:${pct}%"></i></div>`;
    const rows = (rs) => `<div class="p-rows">${rs.map(([a, b]) => `<div><span>${a}</span><span class="num">${b}</span></div>`).join('')}</div>`;
    switch (key) {
      case 'cpu': return head(icon('cpu'), 'CPU', '23%') + spark([18, 22, 30, 26, 19, 24, 41, 35, 22, 20, 27, 23]) + rows([['cargo', '11%'], ['Firefox', '6%'], ['Ghostty', '3%'], ['Nimble', '0.4%']]);
      case 'mem': return head(icon('mem'), 'Memory', '61%') + bar(61) + `<p class="p-sub num">9.8 of 16 GB used</p>` + rows([['Firefox', '3.1 GB'], ['Zed', '1.4 GB'], ['Slack', '0.9 GB']]);
      case 'bat': return head(battery(84), 'Battery', '84%') + bar(84, 'is-ok') + `<p class="p-sub">Charging · full in 38 min</p>` + rows([['Power adapter', '96 W'], ['Condition', 'Normal']]);
      case 'vol': return head(icon('vol'), 'Volume', `${st.vol}%`) + `<input class="p-range" type="range" min="0" max="100" value="${st.vol}" aria-label="Volume" style="--v:${st.vol}%">` + `<p class="p-sub">MacBook Pro Speakers</p>`;
      case 'clock': return head(icon('cal'), 'Monday 14 December', '') + `<p class="p-sub">December 2026 · week 51</p>` + calendar();
      case 'ai': return head(icon('ai'), 'Claude', '42%') + bar(42, 'is-ai') + `<p class="p-sub">42% of the 5-hour limit</p>` + rows([['Resets in', '2 h 10 min'], ['Checked', '3 min ago']]);
      case 'app': {
        const w = WS[st.cur - 1];
        const wins = WINDOWS[w.n];
        const list = wins.length
          ? `<div class="p-wins">${wins.map((x) => `<div class="${x.focus ? 'is-focus' : ''}"><span class="p-ic">${icon(x.icon)}</span><span><b>${esc(x.app)}</b><small>${esc(x.title)}</small></span></div>`).join('')}</div>`
          : '<p class="p-sub">No windows on this Workspace.</p>';
        return head(icon(w.icon), `${w.n} ${w.name}`, wins.length ? `${wins.length} window${wins.length > 1 ? 's' : ''}` : '') + list;
      }
      default: return '';
    }
  }

  function closePanel(frame, instant) {
    const panel = frame.querySelector(':scope > .panel');
    if (!panel || panel.hidden) return;
    const btn = frame.querySelector('[aria-expanded="true"]');
    if (btn) btn.setAttribute('aria-expanded', 'false');
    const done = () => { panel.hidden = true; panel.dataset.key = ''; frame.style.minHeight = ''; };
    if (instant || reduced.matches) { done(); return; }
    const a = panel.animate([{ opacity: 1, transform: 'none' }, { opacity: 0, transform: 'scale(.96)' }], { duration: 120, easing: 'ease-in' });
    a.onfinish = done;
  }

  function openPanel(d, btn) {
    const frame = btn.closest('.closeup');
    const panel = frame.querySelector(':scope > .panel');
    const key = btn.dataset.panel;
    const same = !panel.hidden && panel.dataset.key === key && btn.getAttribute('aria-expanded') === 'true';
    frame.querySelectorAll('[aria-expanded="true"]').forEach((b) => b.setAttribute('aria-expanded', 'false'));
    if (same) { closePanel(frame); return; }
    if (!demo) closeAllPanels(frame);
    panel.innerHTML = panelHTML(d, key);
    panel.dataset.key = key;
    // A ringed reading opens its panel in the ring's own colour.
    const ringC = d.panelRing ? getComputedStyle(btn).getPropertyValue('--ring-c').trim() : '';
    if (ringC) {
      panel.style.setProperty('--panel-accent', ringC);
      panel.style.setProperty('--panel-chip', `color-mix(in oklab, ${ringC} 14%, transparent)`);
    } else {
      panel.style.removeProperty('--panel-accent');
      panel.style.removeProperty('--panel-chip');
    }
    panel.setAttribute('aria-label', btn.getAttribute('aria-label') || key);
    panel.hidden = false;
    btn.setAttribute('aria-expanded', 'true');
    placePanel(d, frame, panel, btn);
    const m = d.motion.panel;
    if (!reduced.matches) {
      const rail = d.layout === 'rail';
      panel.animate([
        { opacity: 0, transform: rail ? 'translateX(-6px) scale(.94)' : 'translateY(-6px) scale(.94)' },
        { opacity: 1, transform: 'none' },
      ], { duration: m.dur, easing: m.ease });
    }
    const range = panel.querySelector('.p-range');
    if (range) range.addEventListener('input', () => setVolume(d, +range.value, range));
  }

  function placePanel(d, frame, panel, btn) {
    const fr = frame.getBoundingClientRect();
    const br = btn.getBoundingClientRect();
    const pw = panel.offsetWidth;
    const ph = panel.offsetHeight;
    const pad = 12;
    let x; let y; let ox; let oy;
    if (d.layout === 'rail') {
      x = br.right - fr.left + 10;
      y = Math.round(br.top - fr.top + br.height / 2 - ph / 2);
      y = Math.max(pad, Math.min(y, frame.clientHeight - ph - pad));
      ox = 0; oy = br.top - fr.top + br.height / 2 - y;
    } else {
      const cx = br.left - fr.left + br.width / 2;
      x = Math.round(cx - pw / 2);
      x = Math.max(pad, Math.min(x, frame.clientWidth - pw - pad));
      const edge = d.motion.panel.flush ? (frame.classList.contains('split') ? btn.closest('.zone') : btn.closest('.bar')).getBoundingClientRect().bottom : br.bottom + 8;
      y = Math.round(edge - fr.top);
      ox = cx - x; oy = 0;
      const need = y + ph + 16;
      if (need > frame.clientHeight) frame.style.minHeight = `${need}px`;
    }
    panel.style.left = `${Math.round(x)}px`;
    panel.style.top = `${Math.round(y)}px`;
    panel.style.transformOrigin = `${Math.round(ox)}px ${Math.round(oy)}px`;
  }

  function closeAllPanels(except) {
    document.querySelectorAll('.closeup').forEach((f) => { if (f !== except) closePanel(f, true); });
  }

  function setVolume(d, v, range) {
    const st = state.get(d.id);
    st.vol = v;
    range.style.setProperty('--v', `${v}%`);
    const art = document.getElementById(d.id);
    art.querySelectorAll('.rd-vol').forEach((b) => {
      b.setAttribute('aria-label', `Volume ${v}%`);
      b.title = `Volume ${v}%`;
      b.querySelectorAll('.num').forEach((n) => { n.textContent = v; });
      b.querySelectorAll('.ring-v').forEach((c) => c.setAttribute('stroke-dasharray', `${v} 100`));
    });
    const pv = range.closest('.panel').querySelector('.p-v');
    if (pv) pv.textContent = `${v}%`;
  }

  /* --------------------------------------------------------- Switching */
  function placeMarks(root, animate, d, from) {
    root.querySelectorAll('.ws').forEach((ws) => {
      const markEl = ws.querySelector('.ws-mark');
      const cur = ws.querySelector('.slot[data-s="cur"]');
      if (!markEl || !cur) return;
      const to = `translate(${cur.offsetLeft}px, ${cur.offsetTop}px)`;
      /* Start from where the marker is now, not from where it was going: a
         second switch mid-flight turns the marker round instead of jumping. */
      const running = markEl.getAnimations();
      const prev = running.length ? getComputedStyle(markEl).transform : markEl.style.transform;
      running.forEach((a) => a.cancel());
      markEl.style.width = `${cur.offsetWidth}px`;
      markEl.style.height = `${cur.offsetHeight}px`;
      markEl.style.transform = to;
      if (!animate || !prev || prev === 'none' || prev === to || reduced.matches || !markEl.offsetParent) return;
      const m = d.motion.mark;
      const vertical = d.layout === 'rail';
      const frames = [{ transform: prev }, { transform: to }];
      if (m.stretch) {
        const a = translateOf(prev);
        const b = translateOf(to);
        const mid = `translate(${(a[0] + b[0]) / 2}px, ${(a[1] + b[1]) / 2}px) ${vertical ? `scaleY(${m.stretch})` : `scaleX(${m.stretch})`}`;
        frames.splice(1, 0, { transform: mid, offset: 0.5 });
      }
      markEl.animate(frames, { duration: m.dur, easing: m.stretch ? 'cubic-bezier(.45,0,.2,1)' : m.ease });
    });
  }

  /* The x and y of a translate() or a computed matrix(). */
  function translateOf(t) {
    const n = t.match(/-?[\d.e]+/g).map(Number);
    return t.startsWith('matrix(') ? [n[4], n[5]] : [n[0], n[1]];
  }

  /* The front app's capsule eases to its new width instead of snapping, so
     the island or capsule round it never jumps. */
  function sizeApps(d, apps, before) {
    apps.forEach((a, i) => {
      const w = a.offsetWidth;
      if (reduced.matches || !a.offsetParent || Math.abs(w - before[i]) < 1) return;
      a.classList.add('sizing');
      const an = a.animate([{ width: `${before[i]}px` }, { width: `${w}px` }], { duration: Math.max(240, Math.min(320, d.motion.mark.dur)), easing: 'cubic-bezier(.3,.7,.1,1)' });
      an.onfinish = () => a.classList.remove('sizing');
      an.oncancel = () => a.classList.remove('sizing');
    });
  }

  /* Show a Workspace's number and name in its label: the current one, or the
     one under the pointer or keyboard focus while previewing. */
  function showName(art, n, preview) {
    const w = WS[n - 1];
    art.querySelectorAll('.ws-name').forEach((e) => {
      e.querySelector('.ws-num').textContent = w.n;
      e.querySelector('.ws-name-t').textContent = w.name;
      const c = WINDOWS[n].length;
      e.querySelector('.ws-count').textContent = c;
      e.classList.toggle('is-empty', !c);
      e.classList.toggle('is-preview', preview);
      if (preview) e.style.setProperty('--pv', w.hue); else e.style.removeProperty('--pv');
    });
  }

  function retrigger(el, cls) {
    el.classList.remove(cls);
    void el.offsetWidth;
    el.classList.add(cls);
  }

  function switchTo(d, n) {
    const st = state.get(d.id);
    if (st.cur === n) return;
    const prev = st.cur;
    st.cur = n;
    const art = document.getElementById(d.id);
    const w = WS[n - 1];
    st.preview = 0;
    art.style.setProperty('--hue', w.hue);
    art.style.setProperty('--hue-ink', w.hueInk);
    art.dataset.ws = n;
    art.querySelectorAll('.slot').forEach((s) => {
      const k = +s.dataset.n;
      const sv = k === n ? 'cur' : (WINDOWS[k].length ? 'occ' : 'emp');
      s.dataset.s = sv;
      if (k === n) s.setAttribute('aria-current', 'true'); else s.removeAttribute('aria-current');
    });
    const apps = d.layout === 'rail' ? [] : [...art.querySelectorAll('.app')];
    const before = apps.map((a) => { const x = a.offsetWidth; a.getAnimations().forEach((an) => an.cancel()); return x; });
    art.querySelectorAll('.app-face').forEach((f) => { f.innerHTML = appFace(n, d); retrigger(f, 'swap'); });
    showName(art, n, false);
    art.querySelectorAll('.ws-name').forEach((e) => retrigger(e, 'swap'));
    sizeApps(d, apps, before);
    placeMarks(art, true, d, prev);
    if (d.cls === 'd-halo') {
      st.turn += (n - prev) * 72;
      art.style.setProperty('--turn', `${st.turn}deg`);
    }
    art.querySelectorAll('.desks').forEach((desks) => swapDesk(d, desks, prev, n));
    art.querySelectorAll('.closeup').forEach((f) => {
      const p = f.querySelector(':scope > .panel');
      if (p && !p.hidden && p.dataset.key === 'app') {
        p.innerHTML = panelHTML(d, 'app');
      }
    });
  }

  function swapDesk(d, desks, from, to) {
    const a = desks.querySelector(`.desk[data-n="${from}"]`);
    const b = desks.querySelector(`.desk[data-n="${to}"]`);
    if (!a || !b) return;
    desks.querySelectorAll('.desk').forEach((x) => { x.getAnimations().forEach((an) => an.cancel()); x.classList.remove('on', 'leaving'); });
    b.classList.add('on');
    if (reduced.matches) return;
    a.classList.add('leaving');
    const m = d.motion.desk;
    const dir = Math.sign(to - from);
    const dist = (m.dist || 0) * dir;
    let inF; let outF;
    if (m.type === 'slide-x') {
      inF = [{ opacity: 0, transform: `translateX(${dist}px)` }, { opacity: 1, transform: 'none' }];
      outF = [{ opacity: 1, transform: 'none' }, { opacity: 0, transform: `translateX(${-dist}px)` }];
    } else if (m.type === 'slide-y') {
      inF = [{ opacity: 0, transform: `translateY(${dist}px)` }, { opacity: 1, transform: 'none' }];
      outF = [{ opacity: 1, transform: 'none' }, { opacity: 0, transform: `translateY(${-dist}px)` }];
    } else if (m.type === 'rise') {
      inF = [{ opacity: 0, transform: `translateY(${m.dist}px) scale(.985)` }, { opacity: 1, transform: 'none' }];
      outF = [{ opacity: 1 }, { opacity: 0 }];
    } else {
      inF = [{ opacity: 0 }, { opacity: 1 }];
      outF = [{ opacity: 1 }, { opacity: 0 }];
    }
    b.animate(inF, { duration: m.dur, easing: m.ease });
    const out = a.animate(outF, { duration: Math.round(m.dur * 0.7), easing: 'cubic-bezier(.4,0,1,1)', fill: 'forwards' });
    out.onfinish = () => { a.classList.remove('leaving'); out.cancel(); };
  }

  /* ---------------------------------------------------------- Wallpaper */
  function setMode(art, mode) {
    art.dataset.mode = mode;
    art.querySelectorAll('.seg button').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.mode === mode)));
  }

  function setAllModes(mode) {
    document.querySelectorAll('.design').forEach((a) => setMode(a, mode));
    document.querySelectorAll('.global-seg button').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.mode === mode)));
    document.documentElement.dataset.mode = mode;
  }

  /* ------------------------------------------------------- Fitting */
  function fit() {
    document.querySelectorAll('.scene').forEach((sc) => {
      const k = sc.clientWidth / +sc.dataset.w;
      sc.style.setProperty('--k', k);
    });
    document.querySelectorAll('.closeup').forEach((f) => {
      const d = DESIGNS.find((x) => x.id === f.dataset.d);
      const split = Boolean(d.splitMin && f.clientWidth < d.splitMin);
      if (f.classList.contains('split') !== split) {
        closePanel(f, true);
        f.classList.toggle('split', split);
      }
    });
    DESIGNS.filter(shown).forEach((d) => placeMarks(document.getElementById(d.id), false, d));
    snapZones();
  }

  // Right-aligned and centred zones can land between pixels, which softens
  // 1.5 px strokes on a 1x display; nudge each onto a whole pixel.
  function snapZones() {
    document.querySelectorAll('.closeup :is(.z-right, .z-centre)').forEach((z) => {
      if (z.getAnimations({ subtree: false }).length) return;
      z.style.translate = '';
      const left = z.getBoundingClientRect().left;
      const dx = Math.round(left) - left;
      if (Math.abs(dx) > .01) z.style.translate = `${dx.toFixed(3)}px 0`;
    });
  }

  function intro(f) {
    const bar = f.querySelector('.bar');
    if (!bar || reduced.matches) return;
    retrigger(bar, 'intro');
  }

  /* ---------------------------------------------------------------- Wire */
  function wire() {
    DESIGNS.filter(shown).forEach((d) => {
      state.set(d.id, { cur: 1, vol: 40, turn: 0 });
      const art = document.getElementById(d.id);
      art.style.setProperty('--hue', WS[0].hue);
      art.style.setProperty('--hue-ink', WS[0].hueInk);
      art.dataset.ws = 1;
      art.addEventListener('click', (e) => {
        const slot = e.target.closest('.slot');
        if (slot) { switchTo(d, +slot.dataset.n); return; }
        const seg = e.target.closest('.seg button');
        if (seg) { setMode(art, seg.dataset.mode); return; }
        const rp = e.target.closest('.replay');
        if (rp) { intro(rp.closest('.closeup')); return; }
        const pb = e.target.closest('[data-panel]');
        if (pb && pb.closest('.closeup')) { openPanel(d, pb); }
      });
      /* Glyph Workspaces say which is which: the label previews the number
         and name of the Workspace under the pointer or keyboard focus. */
      if (d.preview) {
        const st = state.get(d.id);
        const enter = (e) => {
          const slot = e.target.closest('.closeup .slot');
          if (!slot || +slot.dataset.n === st.cur) { if (st.preview) { st.preview = 0; showName(art, st.cur, false); } return; }
          st.preview = +slot.dataset.n;
          showName(art, st.preview, true);
        };
        const leave = (e) => {
          const slot = e.target.closest('.closeup .slot');
          if (!slot || (e.relatedTarget && e.relatedTarget.closest && e.relatedTarget.closest('.slot') && e.relatedTarget.closest('.ws') === slot.closest('.ws'))) return;
          st.preview = 0;
          showName(art, st.cur, false);
        };
        art.addEventListener('pointerover', enter);
        art.addEventListener('pointerout', leave);
        art.addEventListener('focusin', (e) => { if (e.target.matches('.slot:focus-visible')) enter(e); });
        art.addEventListener('focusout', leave);
      }
      art.addEventListener('keydown', (e) => {
        const slot = e.target.closest('.slot');
        if (!slot) return;
        const vertical = d.layout === 'rail';
        const next = vertical ? ['ArrowDown', 'ArrowRight'] : ['ArrowRight', 'ArrowDown'];
        const back = vertical ? ['ArrowUp', 'ArrowLeft'] : ['ArrowLeft', 'ArrowUp'];
        let n = +slot.dataset.n;
        if (next.includes(e.key)) n = Math.min(5, n + 1);
        else if (back.includes(e.key)) n = Math.max(1, n - 1);
        else return;
        e.preventDefault();
        switchTo(d, n);
        slot.parentElement.querySelector(`.slot[data-n="${n}"]`).focus();
      });
    });

    document.addEventListener('click', (e) => {
      if (e.target.closest('.panel, [data-panel]')) return;
      document.querySelectorAll('.closeup').forEach((f) => closePanel(f));
    });
    document.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape') return;
      document.querySelectorAll('.closeup').forEach((f) => {
        const b = f.querySelector('[aria-expanded="true"]');
        closePanel(f);
        if (b) b.focus();
      });
    });
    document.querySelectorAll('.global-seg button').forEach((b) => b.addEventListener('click', () => setAllModes(b.dataset.mode)));

    const ro = new ResizeObserver(() => fit());
    ro.observe(document.body);
    fit();
    if (document.fonts) document.fonts.ready.then(() => fit());

    const io = new IntersectionObserver((entries) => {
      entries.forEach((en) => { if (en.isIntersecting) { intro(en.target); io.unobserve(en.target); } });
    }, { threshold: 0.6 });
    document.querySelectorAll('.closeup').forEach((f) => io.observe(f));

    /* Active section in the nav. */
    const links = [...document.querySelectorAll('.nav-links a')];
    const so = new IntersectionObserver((entries) => {
      entries.forEach((en) => {
        if (!en.isIntersecting) return;
        links.forEach((a) => a.toggleAttribute('aria-current', a.getAttribute('href') === `#${en.target.id}`));
      });
    }, { rootMargin: '-45% 0px -50% 0px' });
    document.querySelectorAll('.layout').forEach((s) => so.observe(s));
  }

  render();
  document.querySelectorAll('.brand-mark').forEach((m) => { m.innerHTML = mark(); });
  wire();
  const q = new URLSearchParams(location.search);
  if (q.get('mode') === 'light') setAllModes('light');
  if (q.get('demo') === 'panels') {
    demo = true;
    DESIGNS.filter(shown).forEach((d) => {
      const b = document.querySelector(`#${d.id} .closeup .${d.layout === 'pill' ? 'rd-ai' : 'clock'}`);
      if (b) openPanel(d, b);
    });
  }
  if (q.get('ws')) DESIGNS.filter(shown).forEach((d) => switchTo(d, +q.get('ws')));
})();
