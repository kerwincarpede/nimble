// Two wallpapers drawn from the palette, at any size. Both lean 17 degrees, like the bar's wedge.
(() => {
  const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  const mix = (a, b, t) => { const x = rgb(a), y = rgb(b); return `rgb(${x.map((v, i) => Math.round(v + (y[i] - v) * t)).join(' ')})`; };
  const fade = (hex, a) => `rgb(${rgb(hex).join(' ')} / ${a})`;
  const random = (seed) => () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  const LEAN = Math.tan((17 * Math.PI) / 180);

  // Overpass: a flyover seen from straight above at night, its traffic burnt into slanted trails.
  function overpass(c, w, h, p) {
    const u = h / 1080, r = random(7);
    const ground = c.createLinearGradient(0, 0, w, h);
    ground.addColorStop(0, mix(p.surface, '#000000', .34)); ground.addColorStop(.55, mix(p.surface, '#000000', .12)); ground.addColorStop(1, mix(p.surface, '#000000', .42));
    c.fillStyle = ground; c.fillRect(0, 0, w, h);
    const band = (x, width, fill) => { c.fillStyle = fill; c.beginPath(); c.moveTo(x + h * LEAN, 0); c.lineTo(x + h * LEAN + width, 0); c.lineTo(x + width, h); c.lineTo(x, h); c.closePath(); c.fill(); };
    const at = (x, y) => x + (h - y) * LEAN;
    const left = w * .46;
    band(left - 560 * u, 250 * u, fade(p.segment, .45));
    const deck = c.createLinearGradient(left, 0, left + 760 * u, 0);
    deck.addColorStop(0, fade(p.segmentHigh, .55)); deck.addColorStop(.5, fade(p.segment, .8)); deck.addColorStop(1, fade(p.segmentHigh, .35));
    c.save(); c.shadowColor = 'rgb(0 0 0 / .55)'; c.shadowBlur = 70 * u; c.shadowOffsetX = -18 * u; band(left, 620 * u, mix(p.surface, p.segment, .7)); c.restore();
    band(left, 620 * u, deck);
    band(left, 3 * u, fade(p.line, .9)); band(left + 617 * u, 3 * u, fade(p.line, .9)); band(left + 306 * u, 8 * u, mix(p.surface, '#000000', .3));
    c.save(); c.globalCompositeOperation = 'lighter';
    const trail = (x, width, alpha, from, to, colour) => { const g = c.createLinearGradient(0, from * h, 0, to * h); g.addColorStop(0, fade(colour, 0)); g.addColorStop(.35, fade(colour, alpha)); g.addColorStop(.8, fade(colour, alpha * .85)); g.addColorStop(1, fade(colour, 0)); c.strokeStyle = g; c.lineWidth = width; c.beginPath(); c.moveTo(at(x, from * h), from * h); c.lineTo(at(x, to * h), to * h); c.stroke(); };
    for (const lane of [46, 122, 198, 270]) { trail(left + lane * u, 46 * u, .07, -.1, 1.1, p.accent); for (let i = 0; i < 9; i++) { const from = r() * .7 - .2; trail(left + (lane + (r() - .5) * 34) * u, (.8 + r() * 2.6) * u, .22 + r() * .6, from, from + .35 + r() * .7, p.accent); } }
    for (const lane of [356, 430, 504, 576]) for (let i = 0; i < 6; i++) { const from = r() * .8 - .2; trail(left + (lane + (r() - .5) * 30) * u, (.7 + r() * 1.8) * u, .1 + r() * .26, from, from + .25 + r() * .5, p.ink); }
    c.restore();
    for (let y = -40; y < 1120; y += 62) { const top = y * u, tall = 30 * u, x = left + 158 * u; c.fillStyle = fade(p.ink, .2); c.beginPath(); c.moveTo(at(x, top), top); c.lineTo(at(x, top) + 4 * u, top); c.lineTo(at(x, top + tall) + 4 * u, top + tall); c.lineTo(at(x, top + tall), top + tall); c.fill(); }
    for (let i = 0; i < 12; i++) { const x = left - 520 * u, y = (i * 92 + 20) * u; c.fillStyle = fade(p.accent, i < 8 ? .5 - i * .035 : .07); c.beginPath(); c.moveTo(at(x, y), y); c.lineTo(at(x, y) + 170 * u, y); c.lineTo(at(x, y + 12 * u) + 170 * u, y + 12 * u); c.lineTo(at(x, y + 12 * u), y + 12 * u); c.fill(); }
    const glow = c.createRadialGradient(w * .66, h * .46, 0, w * .66, h * .46, h * .8);
    glow.addColorStop(0, fade(p.accent, .13)); glow.addColorStop(1, fade(p.accent, 0)); c.fillStyle = glow; c.fillRect(0, 0, w, h);
  }

  // Salt flats: a low sun cut into rungs, over a white plain with one tyre line running to it.
  function flats(c, w, h, p) {
    const u = h / 1080, horizon = h * .62, sun = { x: w * .63, y: horizon - 96 * u, r: 270 * u };
    const sky = c.createLinearGradient(0, 0, 0, horizon);
    sky.addColorStop(0, mix(p.segmentHigh, p.accent, .1)); sky.addColorStop(.55, mix(p.segment, p.accent, .05)); sky.addColorStop(1, mix(p.surface, '#ffffff', .45));
    c.fillStyle = sky; c.fillRect(0, 0, w, horizon + 1);
    c.save(); c.beginPath(); c.arc(sun.x, sun.y, sun.r, 0, Math.PI * 2); c.clip(); c.beginPath(); c.rect(0, 0, w, horizon); c.clip();
    for (let i = 0; i < 15; i++) { const y = sun.y - sun.r + i * 36 * u, gap = (2 + i * 1.35) * u; c.fillStyle = fade(p.accent, .92 - i * .03); c.fillRect(sun.x - sun.r, y, sun.r * 2, 36 * u - gap); }
    c.restore();
    const ridge = (base, tall, alpha, seed) => { const r = random(seed); c.fillStyle = mix(p.segmentHigh, p.inkMuted, alpha); c.beginPath(); c.moveTo(0, horizon); let x = -40 * u; let y = base; while (x < w + 80 * u) { c.lineTo(x, horizon - y); x += (50 + r() * 130) * u; y = base + r() * tall; } c.lineTo(w, horizon); c.closePath(); c.fill(); };
    ridge(10 * u, 44 * u, .2, 11); ridge(2 * u, 22 * u, .42, 5);
    const plain = c.createLinearGradient(0, horizon, 0, h);
    plain.addColorStop(0, mix(p.surface, '#ffffff', .7)); plain.addColorStop(.35, p.surface); plain.addColorStop(1, mix(p.segment, p.segmentHigh, .65));
    c.fillStyle = plain; c.fillRect(0, horizon, w, h - horizon);
    for (let i = 0; i < 13; i++) { const t = (i / 13) ** 2, y = horizon + (6 + t * 420) * u, half = sun.r * (.96 - i * .045); c.fillStyle = fade(p.accent, .3 - i * .02); c.fillRect(sun.x - half, y, half * 2, (2 + t * 13) * u); }
    for (let i = 1; i < 11; i++) { const y = horizon + (i / 11) ** 2.1 * (h - horizon); c.fillStyle = fade(p.inkMuted, .05 + i * .008); c.fillRect(0, y, w, Math.max(1, i * .22 * u)); }
    const road = (x0, x1, colour) => { c.fillStyle = colour; c.beginPath(); c.moveTo(sun.x - 2 * u, horizon + 2 * u); c.lineTo(sun.x - 1 * u, horizon + 2 * u); c.lineTo(x1, h); c.lineTo(x0, h); c.closePath(); c.fill(); };
    const foot = sun.x - (h - horizon) * 1.9;
    road(foot - 92 * u, foot - 34 * u, fade(p.inkMuted, .34)); road(foot + 50 * u, foot + 108 * u, fade(p.inkMuted, .34));
  }

  window.OD_WALLPAPERS = { overpass: { name: 'Overpass', scheme: 'dark', draw: overpass }, flats: { name: 'Salt flats', scheme: 'light', draw: flats } };
})();
