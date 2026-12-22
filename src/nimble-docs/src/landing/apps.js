// The sample apps: live HTML, drawn for a window of any size. Everything they show is made up.
let uid = 0;
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');

/* ---------- Paper lamps, drawn once and reused by the shop, the design file and the photos ---------- */
// glow: [hot centre, paper, edge]; wall: [lit, unlit]; kind: globe | cone | tall | disc | pair
const GLOW = {
  amber: ['#fff3d6', '#ffc470', '#d9772e'],
  rose: ['#ffece4', '#f7a68e', '#b9524a'],
  moon: ['#f6f8ff', '#c3cff2', '#7183bd'],
  moss: ['#f6f9df', '#cfd890', '#7d8b45'],
};
function lamp(kind, glow = 'amber', wall = ['#5a3a26', '#1d1512'], o = {}) {
  const id = `l${++uid}`,
    [hot, paper, edge] = GLOW[glow],
    w = 200,
    h = o.h || 240,
    cx = o.x || 100;
  const defs = `<radialGradient id="${id}w" cx="${o.wx || 0.5}" cy="${o.wy || 0.45}" r=".75"><stop offset="0" stop-color="${wall[0]}"/><stop offset="1" stop-color="${wall[1]}"/></radialGradient>
    <radialGradient id="${id}g" cx=".46" cy=".5" r=".62"><stop offset="0" stop-color="${hot}"/><stop offset=".48" stop-color="${paper}"/><stop offset="1" stop-color="${edge}"/></radialGradient>
    <radialGradient id="${id}h"><stop offset="0" stop-color="${paper}" stop-opacity=".5"/><stop offset="1" stop-color="${paper}" stop-opacity="0"/></radialGradient>
    <linearGradient id="${id}t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${paper}" stop-opacity=".34"/><stop offset="1" stop-color="${wall[1]}" stop-opacity="0"/></linearGradient>`;
  const line = (d, op = 0.2, sw = 0.8) => `<path d="${d}" fill="none" stroke="${edge}" stroke-opacity="${op}" stroke-width="${sw}"/>`;
  const table = (y) =>
    `<rect y="${y}" width="200" height="${h - y}" fill="${wall[1]}"/><ellipse cx="${cx}" cy="${y + 7}" rx="84" ry="13" fill="url(#${id}h)"/><rect y="${y}" width="200" height=".8" fill="${paper}" opacity=".25"/>`;
  const globe = (x, y, r, sq = 0.92) => {
    let s = `<path d="M${x} 0V${y - r * sq}" stroke="#120d0b" stroke-width="1"/><ellipse cx="${x}" cy="${y}" rx="${r}" ry="${r * sq}" fill="url(#${id}g)"/>`;
    for (let i = 1; i < 11; i++) {
      const t = -1 + i / 5.5,
        yy = y + t * r * sq,
        rx = r * Math.sqrt(1 - t * t);
      s += line(`M${x - rx} ${yy}Q${x} ${yy + 5.5} ${x + rx} ${yy}`, 0.3);
    }
    return (
      s +
      `<ellipse cx="${x}" cy="${y - r * sq + 1}" rx="${r * 0.2}" ry="2.4" fill="#1a110d"/><ellipse cx="${x}" cy="${y + r * sq - 2}" rx="${r * 0.18}" ry="2" fill="${hot}" opacity=".85"/>`
    );
  };
  const cone = (x, y, a, b, hh) => {
    let s = `<path d="M${x - a} ${y}H${x + a}L${x + b} ${y + hh}Q${x} ${y + hh + 7} ${x - b} ${y + hh}Z" fill="url(#${id}g)"/>`;
    for (let i = 1; i < 17; i++) {
      const t = -1 + i / 8.5;
      s += line(`M${x + a * t} ${y}L${x + b * t} ${y + hh + 6 * (1 - t * t) * 0.55}`, i % 2 ? 0.34 : 0.14, 1);
    }
    return s;
  };
  let b = `<rect width="200" height="${h}" fill="url(#${id}w)"/>`;
  if (kind === 'globe') b += `<circle cx="${cx}" cy="${h * 0.46}" r="118" fill="url(#${id}h)"/>` + globe(cx, h * 0.46, 56);
  if (kind === 'pair')
    b += `<circle cx="78" cy="${h * 0.4}" r="108" fill="url(#${id}h)"/>` + globe(136, h * 0.27, 27, 0.78) + globe(80, h * 0.5, 45, 1.08);
  if (kind === 'cone')
    b +=
      table(h * 0.82) +
      `<circle cx="${cx}" cy="${h * 0.4}" r="116" fill="url(#${id}h)"/><path d="M${cx} ${h * 0.5}V${h * 0.83}" stroke="#2a1b13" stroke-width="3.4"/><ellipse cx="${cx}" cy="${h * 0.84}" rx="24" ry="4.6" fill="#2a1b13"/>` +
      cone(cx, h * 0.2, 28, 62, h * 0.34);
  if (kind === 'tall') {
    const y0 = h * 0.16,
      hh = h * 0.7;
    b += table(h * 0.85) + `<circle cx="${cx}" cy="${h * 0.5}" r="112" fill="url(#${id}h)"/>`;
    let l = `M${cx - 27} ${y0}`,
      r = '';
    for (let i = 1; i <= 12; i++) {
      l += `L${cx - 27 + (i % 2 ? -5 : 0)} ${y0 + (hh * i) / 12}`;
      r = `L${cx + 27 + (i % 2 ? 5 : 0)} ${y0 + (hh * i) / 12}` + r;
    }
    b += `<path d="${l}${r}L${cx + 27} ${y0}Z" fill="url(#${id}g)"/>`;
    for (let i = 1; i < 12; i++) {
      const yy = y0 + (hh * i) / 12,
        x = i % 2 ? 32 : 27;
      b += line(`M${cx - x} ${yy}L${cx + x} ${yy}`, i % 2 ? 0.42 : 0.2, 1);
    }
  }
  if (kind === 'disc')
    b +=
      `<circle cx="${cx}" cy="${h * 0.45}" r="120" fill="url(#${id}h)"/><circle cx="${cx}" cy="${h * 0.45}" r="56" fill="url(#${id}g)"/><circle cx="${cx}" cy="${h * 0.45}" r="34" fill="${wall[1]}"/><circle cx="${cx}" cy="${h * 0.45}" r="34" fill="${wall[0]}" opacity=".7"/><circle cx="${cx}" cy="${h * 0.45}" r="45" fill="none" stroke="${edge}" stroke-opacity=".3"/>` +
      table(h * 0.86);
  return `<svg class="lamp" viewBox="0 0 ${w} ${h}" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><defs>${defs}</defs>${b}</svg>`;
}

const UMBER = ['#6a4229', '#1e1411'],
  PLUM = ['#4d3345', '#191218'],
  SLATE = ['#3d465c', '#12151d'],
  FERN = ['#45492c', '#15170f'],
  CLAY = ['#7a3f30', '#221210'];
const LAMPS = [
  ['Moon jar', '£64', 'globe', 'amber', UMBER],
  ['Pleat', '£88', 'cone', 'rose', CLAY],
  ['Concertina', '£112', 'tall', 'moon', SLATE],
  ['Halfpenny', '£46', 'disc', 'moss', FERN],
  ['Two moons', '£120', 'pair', 'amber', PLUM],
  ['Night post', '£98', 'tall', 'amber', UMBER],
];

/* ---------- Icons, all on a 16 px grid ---------- */
const ic = (d, x = '') => `<svg class="i" viewBox="0 0 16 16" aria-hidden="true" ${x}>${d}</svg>`;
const p = (d) => `<path d="${d}"/>`;
const I = {
  file: ic(p('M4 1.8h5l3 3v9.4H4zM9 1.8v3h3')),
  folder: ic(p('M1.8 4h4l1.4 1.6h7v7.2H1.800z')),
  search: ic(p('M7 2.500a4.500 4.500 0 1 0 0 9 4.500 4.500 0 0 0 0-9M10.400 10.400l3.400 3.400')),
  branch: ic(
    p(
      'M4.500 5v6M4.500 2.200a1.400 1.400 0 1 0 0 2.800 1.400 1.400 0 0 0 0-2.800M4.500 11a1.400 1.400 0 1 0 0 2.800 1.400 1.400 0 0 0 0-2.800M11.500 3.200a1.400 1.400 0 1 0 0 2.800 1.400 1.400 0 0 0 0-2.800M11.500 6c0 3-7 2-7 5',
    ),
  ),
  back: ic(p('M10 3 5 8l5 5')),
  fwd: ic(p('m6 3 5 5-5 5')),
  lock: ic(p('M4 7.200h8v6H4zM5.700 7V5a2.300 2.300 0 0 1 4.600 0v2')),
  plus: ic(p('M8 3v10M3 8h10')),
  bag: ic(p('M3 5h10l.7 8.500H2.300zM5.600 5a2.400 2.400 0 0 1 4.800 0')),
  play: ic('<path d="M4.500 2.800v10.400L13 8z" fill="currentColor"/>'),
  pause: ic('<path d="M4.500 3h2.300v10H4.500zM9.200 3h2.300v10H9.200z" fill="currentColor" stroke="none"/>'),
  prev: ic('<path d="M12.500 3.500v9L6 8zM4 3.500v9" fill="currentColor"/>'),
  next: ic('<path d="M3.500 3.500v9L10 8zM12 3.500v9" fill="currentColor"/>'),
  cursor: ic(p('m3 2.500 9.500 4.200-4 1.600-1.700 4z')),
  frame: ic(p('M4.500 1.800v12.400M11.500 1.800v12.400M1.800 4.500h12.400M1.800 11.500h12.400')),
  rect: ic(p('M2.800 3.800h10.400v8.400H2.800z')),
  pen: ic(p('m3 13 1-4 7-7 3 3-7 7z')),
  text: ic(p('M3.500 4V3h9v1M8 3v10M6.500 13h3')),
  layer: ic(p('m8 2 6 3.200-6 3.200-6-3.200zM2 9l6 3.200L14 9')),
  hash: ic(p('M6 2.500 4.500 13.500M11.500 2.500 10 13.500M2.500 5.800h11M2.300 10.200h11')),
  heart: ic(p('M8 13.200S2.300 9.800 2.300 6a2.900 2.900 0 0 1 5.700-1 2.900 2.900 0 0 1 5.700 1c0 3.800-5.700 7.200-5.700 7.200')),
  grid: ic(p('M2.500 2.500h4.200v4.200H2.500zM9.300 2.500h4.200v4.200H9.300zM2.500 9.300h4.200v4.200H2.500zM9.300 9.300h4.200v4.200H9.300z')),
  side: ic(p('M2 3h12v10H2zM6 3v10')),
};

/* ---------- Code ---------- */
const K = (s) => `<b class="k">${s}</b>`,
  F = (s) => `<b class="f">${s}</b>`,
  S = (s) => `<b class="s">"${s}"</b>`,
  N = (s) => `<b class="n">${s}</b>`,
  C = (s) => `<b class="c">${s}</b>`,
  T = (s) => `<b class="t">${s}</b>`;
const CODE = [
  `${K('import')} { fold, light } ${K('from')} ${S('./paper')};`,
  `${K('import type')} { ${T('Lamp')} } ${K('from')} ${S('./types')};`,
  '',
  C('// Fold the shade first. The bulb goes in last.'),
  `${K('export function')} ${F('makeLamp')}(lamp: ${T('Lamp')}) {`,
  `  ${K('const')} shade = ${F('fold')}(lamp.paper, {`,
  `    pleats: ${N('32')},`,
  `    grain: ${S('long')},`,
  '  });',
  '',
  `  ${K('return')} ${F('light')}(shade, {`,
  `    warmth: ${N('2700')},`,
  `    dim: hour => hour &gt; ${N('21')} ? ${N('.4')} : ${N('1')},`,
  '  });',
  '}',
  '',
  `${K('export const')} shelf: ${T('Lamp')}[] = [`,
  `  { name: ${S('Moon jar')}, price: ${N('64')} },`,
  `  { name: ${S('Pleat')}, price: ${N('88')} },`,
  `  { name: ${S('Concertina')}, price: ${N('112')} },`,
  `  { name: ${S('Halfpenny')}, price: ${N('46')} },`,
  `  { name: ${S('Two moons')}, price: ${N('120')} },`,
  '];',
  '',
  `${K('export const')} total = shelf`,
  `  .${F('map')}(lamp =&gt; lamp.price)`,
  `  .${F('reduce')}((a, b) =&gt; a + b);`,
];
const code = `<div class="a a-code">
  <aside><h6>foldlight</h6><p>${I.folder}src</p><p class="in on">${I.file}lamps.ts</p><p class="in">${I.file}paper.ts</p><p class="in">${I.file}types.ts</p><p class="in">${I.file}Shop.tsx</p><p class="in">${I.file}Basket.tsx</p><p>${I.folder}public</p><p>${I.file}package.json</p><p>${I.file}README.md</p></aside>
  <div class="ed"><pre>${CODE.map((l, i) => `<span class="ln${i === 6 ? ' cur' : ''}"><i>${i + 1}</i>${l}</span>`).join('')}<span class="ln" data-typed hidden><i>${CODE.length + 1}</i><em></em></span></pre><input class="key" data-type="code" aria-label="Type in Code" autocomplete="off" autocapitalize="off" spellcheck="false" tabindex="-1"></div>
  <footer><span>${I.branch}main</span><span class="wide">0 problems</span><span class="r">TypeScript</span></footer></div>`;

/* ---------- Terminal ---------- */
const term = `<div class="a a-term"><div class="out"><div><b class="p">~/foldlight</b> npm run dev</div><div>&nbsp;</div><div>  <b class="ok">ready</b> in 212 ms</div><div>  Local   <b class="u">http://localhost:4321</b></div><div>&nbsp;</div><div><b class="d">09:41:07</b>  GET  /              <b class="ok">200</b></div><div><b class="d">09:41:09</b>  GET  /lamps         <b class="ok">200</b></div><div><b class="d">09:41:15</b>  GET  /lamps/pleat   <b class="ok">200</b></div></div><label class="ps"><b class="p">~/foldlight</b><input data-type="term" aria-label="Type a command in Terminal" autocomplete="off" autocapitalize="off" spellcheck="false" tabindex="-1"></label></div>`;

/* ---------- Browser: the shop ---------- */
const shop = `<div class="a a-web"><nav><b>Foldlight</b><span>Lamps</span><span class="wide">Paper</span><span class="wide">Repairs</span><span class="r">${I.bag}Basket <em data-count>2</em></span></nav>
  <header><h4>Lamps, folded by hand.</h4><p>Mulberry paper, a warm bulb and thirty-two pleats.</p></header>
  <ul>${LAMPS.map(([n, pr, k, g, w]) => `<li><div class="pic">${lamp(k, g, w)}<button type="button" data-add="${n}" aria-label="Add ${n} to the basket" tabindex="-1">${I.plus}</button></div><b>${n}</b><span>${pr}</span></li>`).join('')}</ul></div>`;

/* ---------- Calendar: this week ---------- */
const now = new Date(),
  mon = new Date(now);
mon.setDate(now.getDate() - ((now.getDay() + 6) % 7));
const day = (i) => {
  const d = new Date(mon);
  d.setDate(mon.getDate() + i);
  return d;
};
const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri'],
  today = (now.getDay() + 6) % 7;
const EV = [
  [0, 1, 1.5, 'Paper delivery', 'c3'],
  [0, 4, 1, 'Post run', 'c4'],
  [1, 0.5, 1, 'Stand-up', 'c1'],
  [1, 2.5, 2, 'Fold with Ines', 'c2'],
  [2, 1, 2, 'Photo shoot', 'c5'],
  [2, 4, 1.5, 'Accounts', 'c4'],
  [3, 0.5, 1, 'Stand-up', 'c1'],
  [3, 2, 1.5, 'Shop call', 'c3'],
  [3, 4.2, 1.3, 'Pleat tests', 'c2'],
  [4, 1.5, 2.5, 'Open studio', 'c5'],
  [4, 4.8, 1, 'Tidy up', 'c1'],
];
const cal = `<div class="a a-cal"><div class="hd"><b>${mon.toLocaleDateString('en-GB', { month: 'long' })}</b> <span>${mon.getFullYear()}</span></div><div class="days"><i></i>${DAYS.map((d, i) => `<span class="${i === today ? 'now' : ''}">${d} <b>${day(i).getDate()}</b></span>`).join('')}</div>
  <div class="grid"><div class="hrs">${[9, 10, 11, 12, 13, 14, 15].map((h) => `<i>${h}:00</i>`).join('')}</div>${DAYS.map(
    (d, i) =>
      `<div class="col">${EV.filter((e) => e[0] === i)
        .map((e) => `<div class="ev ${e[4]}" style="--s:${e[1]};--l:${e[2]}">${e[3]}</div>`)
        .join('')}</div>`,
  ).join('')}</div></div>`;

/* ---------- Notes ---------- */
const todo = (t, d) =>
  `<li><button type="button" role="checkbox" aria-checked="${!!d}" aria-label="${t}" tabindex="-1"></button><span>${t}</span></li>`;
const notes = `<div class="a a-notes"><aside><p class="on"><b>Before Friday</b><span>Fold eight Moon jars</span></p><p><b>Paper</b><span>Mulberry, 40 gsm, cream</span></p><p><b>Repairs</b><span>Two shades to re-glue</span></p></aside><div class="pg"><h4>Before Friday</h4><ul>${todo('Fold eight Moon jars', 1)}${todo('Photograph the Pleat', 1)}${todo('Price the Two moons')}${todo('Write the shop page')}${todo('Order more cord')}</ul><textarea data-type="notes" rows="3" aria-label="Type in Notes" placeholder="Write something" spellcheck="false" tabindex="-1"></textarea></div></div>`;

/* ---------- Music ---------- */
const cover = () => {
  const id = `m${++uid}`;
  return `<svg viewBox="0 0 200 200" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><defs><linearGradient id="${id}a" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#23304a"/><stop offset=".55" stop-color="#b4705a"/><stop offset="1" stop-color="#f0b46a"/></linearGradient><linearGradient id="${id}b" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#7c3f3c"/><stop offset="1" stop-color="#2a1820"/></linearGradient><linearGradient id="${id}c" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#3a2430"/><stop offset="1" stop-color="#120d16"/></linearGradient></defs><rect width="200" height="200" fill="url(#${id}a)"/><circle cx="128" cy="84" r="30" fill="#ffe3b0"/><path d="M0 128Q52 92 104 122T200 112V200H0Z" fill="url(#${id}b)"/><path d="M0 164Q66 128 128 158T200 148V200H0Z" fill="url(#${id}c)"/></svg>`;
};
const music = `<div class="a a-music"><div class="art">${cover()}</div><div class="np"><div class="tt"><b>Slow Daylight</b><span>The Paper Moons</span></div><div class="tr"><i></i></div><div class="tm"><span data-t0>1:24</span><span>4:07</span></div><div class="ct"><button type="button" aria-label="Previous song" tabindex="-1">${I.prev}</button><button type="button" class="pp" data-play aria-label="Play or pause" tabindex="-1">${I.pause}</button><button type="button" aria-label="Next song" tabindex="-1">${I.next}</button></div></div>
  <ol>${[
    ['Slow Daylight', '4:07'],
    ['Thirty-Two Folds', '3:18'],
    ['Lamp Oil', '2:56'],
    ['Leave the Hall Light On', '5:21'],
    ['Half Past Quiet', '3:44'],
  ]
    .map(([a, b], i) => `<li class="${i ? '' : 'on'}"><i>${i + 1}</i><b>${a}</b><span>${b}</span></li>`)
    .join('')}</ol></div>`;

/* ---------- Design ---------- */
const design = `<div class="a a-design"><aside><h6>Layers</h6>${[
  ['frame', 'Poster, autumn'],
  ['text', 'Heading'],
  ['rect', 'Moon jar', 1],
  ['rect', 'Glow'],
  ['frame', 'Card, front'],
  ['text', 'Price'],
  ['rect', 'Pleat'],
  ['frame', 'Card, back'],
]
  .map(([i, n, on], k) => `<p class="${on ? 'on' : ''} ${i === 'frame' ? '' : 'in'}">${I[i]}${n}</p>`)
  .join('')}</aside>
  <div class="cv"><div class="bd"><div class="ab big">${lamp('globe', 'amber', ['#8a4a2a', '#2a1610'], { h: 280 })}<strong>Leave a<br>light on.</strong><small>Foldlight, autumn</small><u class="sel"><i></i><i></i><i></i><i></i><em>112 × 104</em></u></div><div class="ab">${lamp('cone', 'rose', CLAY, { h: 180 })}<strong>Pleat</strong></div><div class="ab">${lamp('tall', 'moon', SLATE, { h: 180 })}<strong>Concertina</strong></div></div><div class="tools">${I.cursor}${I.frame}${I.rect}${I.pen}${I.text}</div></div>
  <aside class="ins"><h6>Moon jar</h6><dl><dt>X</dt><dd>44</dd><dt>Y</dt><dd>58</dd><dt>W</dt><dd>112</dd><dt>H</dt><dd>104</dd></dl><h6>Fill</h6><p><s style="background:#fff3d6"></s>FFF3D6</p><p><s style="background:#ffc470"></s>FFC470</p><p><s style="background:#d9772e"></s>D9772E</p></aside></div>`;

/* ---------- Chat ---------- */
const say = (n, c, t, m) => `<div class="m"><em class="${c}">${n[0]}</em><p><b>${n}</b><time>${t}</time><span>${esc(m)}</span></p></div>`;
const chat = `<div class="a a-chat"><aside><h6>Foldlight</h6><p class="on">${I.hash}studio</p><p>${I.hash}orders</p><p>${I.hash}photos</p><p>${I.hash}repairs</p></aside><div class="rm"><div class="ms">${say('Priya', 'c2', '08:51', 'Morning. Cord arrived, all forty metres of it.')}${say('Tom', 'c3', '08:56', 'Black or brown?')}${say('Priya', 'c2', '08:57', 'Black. The brown is for the Pleat.')}${say('Ines', 'c5', '09:12', 'The new shades are dry. Eight Moon jars, no creases.')}${say('Tom', 'c3', '09:14', 'Photos at eleven? The light is good by the window.')}${say('Ines', 'c5', '09:15', 'Yes. Bring the Pleat too, it glows on slate.')}${say('Priya', 'c2', '09:38', 'Shop page is up on my machine. Have a look before I ship it.')}</div><label class="sb"><input data-type="chat" placeholder="Message studio" aria-label="Type a message in Chat" autocomplete="off" tabindex="-1"></label></div></div>`;

/* ---------- Photos ---------- */
const PH = [
  ['pair', 'amber', PLUM, 'xl'],
  ['cone', 'rose', CLAY],
  ['tall', 'moon', SLATE, 't'],
  ['globe', 'amber', UMBER],
  ['disc', 'moss', FERN],
  ['globe', 'moon', SLATE, 'w'],
  ['tall', 'amber', UMBER],
  ['cone', 'amber', PLUM],
  ['pair', 'rose', CLAY],
  ['disc', 'amber', UMBER],
];
const photos = `<div class="a a-photos">${PH.map(([k, g, w, c]) => `<div class="${c || ''}">${lamp(k, g, w)}</div>`).join('')}</div>`;

const nimble = '<div class="a a-nimble"></div>';
const files = `<div class="a a-files"><h6><span>Name</span><span>Changed</span></h6>${[
  ['folder', 'Product photos', 'Today'],
  ['folder', 'Paper samples', 'Yesterday'],
  ['folder', 'Labels', '14 Dec'],
  ['file', 'Prices, spring', 'Today'],
  ['file', 'Paper order', '18 Dec'],
  ['file', 'Shipping rates', '11 Dec'],
  ['file', 'Shop hours', '2 Dec'],
]
  .map(([i, n, d], k) => `<p class="${i} ${k ? '' : 'on'}">${I[i]}<span>${n}</span><small>${d}</small></p>`)
  .join('')}</div>`;

// chrome: what sits in the title bar beside the window buttons. size: how big the window is when nothing arranges it.
export const APPS = {
  code: {
    title: 'Code',
    key: 'C',
    size: [540, 430],
    tint: '92 112 190',
    html: code,
    bar: '<span class="tab on">lamps.ts</span><span class="tab wide">Shop.tsx</span>',
  },
  browser: {
    title: 'Browser',
    key: 'B',
    size: [600, 450],
    tint: '214 128 62',
    html: shop,
    bar: `<span class="nv">${I.back}${I.fwd}</span><span class="ts"><span class="tab on">Shop</span><span class="tab">Orders</span><span class="tab">Stats</span></span><span class="url">${I.lock}foldlight.example</span>`,
  },
  term: { title: 'Terminal', key: 'T', size: [460, 290], tint: '84 150 128', html: term },
  cal: { title: 'Calendar', key: 'A', size: [500, 380], tint: '176 86 94', html: cal },
  notes: { title: 'Notes', size: [340, 380], tint: '196 154 62', html: notes },
  music: { title: 'Music', key: 'M', size: [300, 420], tint: '196 116 84', html: music },
  design: { title: 'Design', size: [620, 430], tint: '198 104 58', html: design, bar: `<span class="tab on">Autumn poster</span>` },
  chat: { title: 'Chat', size: [380, 420], tint: '132 104 176', html: chat },
  photos: { title: 'Photos', key: 'F', size: [520, 380], tint: '170 104 72', html: photos },
  nimble: { title: 'Nimble', size: [660, 446], tint: '130 151 255', html: nimble },
  files: { title: 'Shop files', size: [440, 340], tint: '176 138 74', html: files },
};

export const makeWindow = (id) => {
  const a = APPS[id],
    el = document.createElement('div');
  el.className = 'win';
  el.dataset.id = id;
  el.setAttribute('role', 'group');
  el.setAttribute('aria-label', `Sample ${a.title} window`);
  el.innerHTML = `<div class="edge"></div><div class="sheet"><div class="zoom"><div class="tb"><i></i><i></i><i></i>${a.bar || `<span class="tn">${a.title}</span>`}</div><div class="body">${a.html}</div></div><div class="sheen"></div><div class="shade"></div></div><div class="rim"></div><div class="mark"></div>`;
  return el;
};

/* ---------- What the windows do when you use them ---------- */
export const wireApps = (wins) => {
  const q = (id, s) => wins[id].querySelector(s),
    out = q('term', '.out');
  const print = (html) => {
    const d = document.createElement('div');
    d.innerHTML = html;
    out.append(d);
    while (out.children.length > 40) out.firstChild.remove();
  };
  const time = () => new Date().toTimeString().slice(0, 8);
  let basket = 2,
    playing = true,
    secs = 84;

  wins.browser.addEventListener('click', (e) => {
    const b = e.target.closest('[data-add]');
    if (!b) return;
    q('browser', '[data-count]').textContent = ++basket;
    b.classList.remove('hit');
    void b.offsetWidth;
    b.classList.add('hit');
    print(`<b class="d">${time()}</b>  POST /basket        <b class="ok">200</b>`); // The shop runs on the terminal's server.
  });
  wins.notes.addEventListener('click', (e) => {
    const b = e.target.closest('[role=checkbox]');
    if (b) b.setAttribute('aria-checked', b.getAttribute('aria-checked') !== 'true');
  });

  const tick = () => {
    q('music', '[data-t0]').textContent = `${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, '0')}`;
    q('music', '.tr i').style.transform = `scaleX(${secs / 247})`;
  };
  tick();
  setInterval(() => {
    if (playing && !document.hidden) {
      secs = (secs + 1) % 247;
      tick();
    }
  }, 1000);
  wins.music.addEventListener('click', (e) => {
    const b = e.target.closest('button');
    if (!b) return;
    if ('play' in b.dataset) {
      playing = !playing;
      b.innerHTML = playing ? I.pause : I.play;
    } else {
      secs = 0;
      tick();
    }
  });

  q('term', 'input').addEventListener('keydown', (e) => {
    if (e.key !== 'Enter') return;
    const v = e.target.value.trim(),
      [c] = v.split(' ');
    e.target.value = '';
    print(`<b class="p">~/foldlight</b> ${esc(v)}`);
    if (c === 'clear') out.innerHTML = '';
    else if (c === 'ls') print('README.md  package.json  public  src');
    else if (c === 'date') print(new Date().toString().slice(0, 24));
    else if (c === 'help') print('Try ls, date or clear. This terminal is a sample.');
    else if (c === 'curl' || c === 'brew') print('This terminal is a sample. Paste that into your own.');
    else if (c) print(`command not found: ${esc(c)}`);
  });
  q('chat', 'input').addEventListener('keydown', (e) => {
    if (e.key !== 'Enter' || !e.target.value.trim()) return;
    const box = q('chat', '.ms');
    box.insertAdjacentHTML('beforeend', say('You', 'c1', time().slice(0, 5), e.target.value.trim()));
    e.target.value = '';
    while (box.children.length > 12) box.firstChild.remove();
  });
  const typed = q('code', '[data-typed]');
  q('code', 'input').addEventListener('input', (e) => {
    typed.hidden = false;
    typed.lastElementChild.textContent = e.target.value;
    q('code', '.ed pre').scrollTop = 9999;
  });
};
export { I as ICONS };
