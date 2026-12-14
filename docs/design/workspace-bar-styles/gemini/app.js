/* ==========================================================================
   Nimble Workspace Bar Styles — Gemini Interactive Prototype Engine (Round 2)
   Non-destructive anchored panels, live SVG rings, directional window motion
   ========================================================================== */

(() => {
  "use strict";

  const WORKSPACES = [
    {
      id: 1,
      name: "Code",
      occupied: true,
      frontApp: "Ghostty",
      frontWin: "nimble — zsh",
      layout: "layout-2col",
      windows: [
        {
          title: "Ghostty — nimble — zsh",
          focused: true,
          lines: [
            `<span class="code-acc">~/dev/nimble</span> <span class="code-ok">main</span> <span class="code-dim">❯</span> cargo test --manifest-path src-tauri/Cargo.toml`,
            `<span class="code-dim">   Compiling nimble v0.14.2 (/Volumes/data/dev/nimble/src-tauri)</span>`,
            `<span class="code-ok">    Finished</span> test [unoptimized + debuginfo] target(s) in 1.42s`,
            `<span class="code-ok">     Running</span> unittests src/lib.rs`,
            `test bar::preset::tests::roundtrips_every_field ... <span class="code-ok">ok</span>`,
            `test tiling::zones::tests::respects_bar_inset ... <span class="code-ok">ok</span>`,
            `test workspace::switch::tests::zero_layout_shift ... <span class="code-ok">ok</span>`,
            `<span class="code-dim">test result: ok. 84 passed; 0 failed; 0 ignored</span>`,
            ``,
            `<span class="code-acc">~/dev/nimble</span> <span class="code-ok">main</span> <span class="code-dim">❯</span> git status -sb`,
            `## feature/bar-styles...origin/main`,
            ` <span class="code-warn">M</span> src/nimble/src/bar/preset.ts`,
            ` <span class="code-warn">M</span> src/nimble/src/bar/bar.css`,
            `<span class="code-acc">~/dev/nimble</span> <span class="code-ok">main</span> <span class="code-dim">❯</span> ▌`
          ]
        },
        {
          title: "Zed — src/nimble/src/bar/preset.ts",
          focused: false,
          lines: [
            `<span class="code-acc">export type</span> PresetMarker = <span class="code-ok">"pill"</span> | <span class="code-ok">"ring"</span> | <span class="code-ok">"bar"</span> | <span class="code-ok">"dot"</span>;`,
            `<span class="code-acc">export type</span> PresetEffects = <span class="code-ok">"nimble"</span> | <span class="code-ok">"quiet"</span> | <span class="code-ok">"rise"</span> | <span class="code-ok">"spread"</span>;`,
            ``,
            `<span class="code-acc">export const</span> DEFAULT_PRESET: PresetValues = {`,
            `  theme: <span class="code-ok">"glass"</span>, group: <span class="code-ok">"grouped"</span>, sleeve: <span class="code-ok">"black"</span>,`,
            `  blur: <span class="code-warn">32</span>, tint: <span class="code-warn">0.2</span>, sat: <span class="code-warn">1.45</span>, capH: <span class="code-warn">32</span>,`,
            `  font: <span class="code-ok">"geist"</span>, size: <span class="code-warn">13</span>, nums: <span class="code-ok">"tabular"</span>,`,
            `};`
          ]
        },
        {
          title: "Preview — Bar Inspector",
          focused: false,
          lines: [
            `<span class="code-dim">DISPLAY</span>   Built-in Retina · 1512 × 982`,
            `<span class="code-dim">RESERVED</span>  Top inset synced with Nimble tiling`,
            `<span class="code-dim">CONTRAST</span>  WCAG AA verified · Dark &amp; Light`,
            `<span class="code-dim">SHIFT</span>     0.00 px on workspace switch`
          ]
        }
      ]
    },
    {
      id: 2,
      name: "Writing",
      occupied: true,
      frontApp: "Obsidian",
      frontWin: "bar-presets.md",
      layout: "layout-split",
      windows: [
        {
          title: "Obsidian — docs/bar-presets.md",
          focused: true,
          lines: [
            `<span class="code-acc"># Workspace bar presets</span>`,
            ``,
            `Every layout keeps its geometry recognisable while`,
            `offering two voices: a calm Minimal look that gets`,
            `out of the way, and an expressive Riced look with`,
            `micro-telemetry and deliberate depth.`,
            ``,
            `<span class="code-ok">- [x]</span> Pixel-aligned 1:1 spacing rhythm`,
            `<span class="code-ok">- [x]</span> Adaptive dark &amp; light wallpaper contrast`,
            `<span class="code-ok">- [x]</span> Zero layout shift across all 5 workspaces`
          ]
        },
        {
          title: "Preview — Release Notes Draft",
          focused: false,
          lines: [
            `<span class="code-dim">NIMBLE 0.15 · EDGE CHANNEL</span>`,
            ``,
            `New Workspace bar presets ship across macOS,`,
            `Windows, X11, Hyprland, Sway, KDE, and GNOME.`,
            ``,
            `<span class="code-dim">Word count: 412 · Reading time: 2 min</span>`
          ]
        }
      ]
    },
    {
      id: 3,
      name: "Web",
      occupied: true,
      frontApp: "Arc",
      frontWin: "r/unixporn — Top",
      layout: "layout-split",
      windows: [
        {
          title: "Arc — reddit.com/r/unixporn",
          focused: true,
          lines: [
            `<span class="code-acc">[Hyprland]</span> Noctalia + Quickshell · 2.4k ↑`,
            `<span class="code-dim">  Rounded islands, concave frame, tabular clock</span>`,
            ``,
            `<span class="code-acc">[macOS]</span> SketchyBar monochrome glass · 1.9k ↑`,
            `<span class="code-dim">  Notch-wrapped workspace pills &amp; telemetry</span>`,
            ``,
            `<span class="code-acc">[Niri]</span> Caelestia vertical spine · 1.6k ↑`,
            `<span class="code-dim">  48 px left rail with circular SVG rings</span>`
          ]
        },
        {
          title: "Docs — kerwincarpede.github.io/nimble",
          focused: false,
          lines: [
            `<span class="code-ok">GET /nimble/workspace-bar/</span>  200 OK`,
            ``,
            `Switch projects, rearrange windows and inspect`,
            `readings straight from the edge of the screen.`,
            ``,
            `<span class="code-dim">Layouts: Nimble · Strip · Card · Islands · Pill · Rail</span>`
          ]
        }
      ]
    },
    {
      id: 4,
      name: "Chat",
      occupied: true,
      frontApp: "Discord",
      frontWin: "#nimble-design",
      layout: "layout-split",
      windows: [
        {
          title: "Discord — #nimble-design",
          focused: true,
          lines: [
            `<span class="code-acc">kerwin</span> <span class="code-dim">09:34</span>`,
            `Let’s make sure the light wallpaper is genuinely bright,`,
            `not just a medium grey.`,
            ``,
            `<span class="code-ok">fable</span> <span class="code-dim">09:38</span>`,
            `Checking 1440 px and 390 px shots next. Optical alignment`,
            `and zero layout shift are weighted heavily.`,
            ``,
            `<span class="code-acc">kerwin</span> <span class="code-dim">09:41</span>`,
            `Love the concave fillets on Strip and Rail.`
          ]
        },
        {
          title: "Linear — NIM-284 Workspace Bar Styles",
          focused: false,
          lines: [
            `<span class="code-warn">IN REVIEW</span>  NIM-284 · Preset visual overhaul`,
            ``,
            `<span class="code-dim">Assignee</span>   Design Systems`,
            `<span class="code-dim">Target</span>     6 layouts × Minimal &amp; Riced`,
            `<span class="code-dim">Platforms</span>  macOS · Windows · Linux`
          ]
        }
      ]
    },
    {
      id: 5,
      name: "Music",
      occupied: false,
      frontApp: "Desktop",
      frontWin: "No windows",
      layout: "layout-empty",
      windows: []
    }
  ];

  // Crisp inline SVG icon library (consistent stroke weight, even integer sizes)
  const ICONS = {
    ghostty(size = 14) {
      return `<svg width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 13.5V7.5a5 5 0 0 1 10 0v6l-2-1.2-2 1.2-1-.6-1 .6-2-1.2-2 1.2Z"/><path d="M6 6.8l1.3 1L6 8.8"/><path d="M8.8 8.8h1.6"/></svg>`;
    },
    obsidian(size = 14) {
      return `<svg width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 2 13 5.2 11.4 13.6 5.2 14 3 8.2 8 2Z"/><path d="M8 2 7 8.5l4.4 5.1"/></svg>`;
    },
    arc(size = 14) {
      return `<svg width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="8" cy="8" r="5.8"/><path d="M2.6 8h10.8"/><path d="M8 2.2c1.8 1.7 2.6 3.7 2.6 5.8S9.8 12.1 8 13.8c-1.8-1.7-2.6-3.7-2.6-5.8S6.2 3.9 8 2.2Z"/></svg>`;
    },
    discord(size = 14) {
      return `<svg width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.2 4.2A2 2 0 0 1 5.2 2.5h5.6a2 2 0 0 1 2 1.7l.7 4.4a2 2 0 0 1-2 2.3H9.2l-2.4 2.4V10.9H4.5a2 2 0 0 1-2-2.3l.7-4.4Z"/><circle cx="6.2" cy="6.8" r="0.8" fill="currentColor" stroke="none"/><circle cx="9.8" cy="6.8" r="0.8" fill="currentColor" stroke="none"/></svg>`;
    },
    desktop(size = 14) {
      return `<svg width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2.2" y="3" width="11.6" height="8.2" rx="1.6"/><path d="M5.5 13.5h5"/></svg>`;
    },
    cpu(size = 14) {
      return `<svg width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="4.2" y="4.2" width="7.6" height="7.6" rx="1.5"/><rect x="6.5" y="6.5" width="3" height="3" rx="0.5"/><path d="M6.2 2v2M9.8 2v2M6.2 12v2M9.8 12v2M2 6.2h2M2 9.8h2M12 6.2h2M12 9.8h2"/></svg>`;
    },
    memory(size = 14) {
      return `<svg width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2.2" y="4.5" width="11.6" height="6" rx="1.4"/><path d="M5.2 7.5h.01M8 7.5h.01M10.8 7.5h.01"/><path d="M4.5 10.5v2M8 10.5v2M11.5 10.5v2"/></svg>`;
    },
    battery(size = 16) {
      return `<svg width="${size}" height="${size}" viewBox="0 0 18 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="1.5" y="4" width="13" height="8" rx="2"/><path d="M16.2 6.6v2.8"/><rect x="3.2" y="5.6" width="8.4" height="4.8" rx="0.8" fill="currentColor" stroke="none" opacity="0.28"/><path class="bat-bolt" d="M8.5 5.4 6.7 8.2h1.9l-.9 2.4 2.3-3H8.1l.4-2.2Z" fill="currentColor" stroke="none"/></svg>`;
    },
    volume(size = 14) {
      return `<svg width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2.5 6.3h2.4l3.1-2.6v8.6L4.9 9.7H2.5a.8.8 0 0 1-.8-.8V7.1a.8.8 0 0 1 .8-.8Z"/><path d="M10.5 5.8a3.2 3.2 0 0 1 0 4.4"/><path d="M12.4 4.1a5.5 5.5 0 0 1 0 7.8" opacity="0.45"/></svg>`;
    },
    // Soft geometric 4-point Claude spark (replaces 8-point asterisk)
    claude(size = 12) {
      return `<svg width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" aria-hidden="true"><path d="M8 1.5C8.55 5.15 10.85 7.45 14.5 8 10.85 8.55 8.55 10.85 8 14.5 7.45 10.85 5.15 8.55 1.5 8 5.15 7.45 7.45 5.15 8 1.5Z" fill="currentColor"/></svg>`;
    },
    ring(percent, color, size = 14, stroke = 2, extraAttr = "") {
      const r = (size - stroke) / 2;
      const c = 2 * Math.PI * r;
      const offset = c * (1 - percent / 100);
      return `<svg width="${size}" height="${size}" viewBox="0 0 ${size} ${size}" aria-hidden="true">
        <circle class="ring-track" cx="${size / 2}" cy="${size / 2}" r="${r}" fill="none" stroke="currentColor" stroke-opacity="0.2" stroke-width="${stroke}"/>
        <circle class="ring-arc" ${extraAttr} data-ring-circ="${c.toFixed(2)}" data-ring-target="${offset.toFixed(2)}" cx="${size / 2}" cy="${size / 2}" r="${r}" fill="none" stroke="${color}" stroke-width="${stroke}" stroke-linecap="round" stroke-dasharray="${c.toFixed(2)}" stroke-dashoffset="${offset.toFixed(2)}" transform="rotate(-90 ${size / 2} ${size / 2})"/>
      </svg>`;
    },
    close(size = 12) {
      return `<svg width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8"/></svg>`;
    }
  };

  function appIconFor(ws, size = 14) {
    if (ws.id === 1) return ICONS.ghostty(size);
    if (ws.id === 2) return ICONS.obsidian(size);
    if (ws.id === 3) return ICONS.arc(size);
    if (ws.id === 4) return ICONS.discord(size);
    return ICONS.desktop(size);
  }

  // All 12 flagship designs (IDs stable)
  const DESIGNS = [
    {
      id: "gemini-nimble-minimal",
      name: "Monolith",
      layout: "Nimble",
      layoutKey: "nimble",
      tier: "Minimal",
      wsDur: 220,
      wsSlide: 16,
      panelGap: 8,
      pitch: "Precision 38 px machined matte-obsidian notch sleeve clearing the MacBook camera with balanced ends, flanked by quiet monochrome glass wings.",
      audience: "MacBook users who want the camera notch to feel purpose-built without any colour or visual noise.",
      reserve: "top-nimble",
      isMacbook: true,
      spec: {
        geometry: "Sleeve 38 px high (content-sized halves around 184 px centred camera gap, 8 px balanced ends, 10 px concave flares), 28×38 px slots, 30 px capsules, 14 px icons.",
        radius: "Sleeve bottom 12 px · Capsules 9 px · Workspace marker & hover 6 px · Popovers 10 px.",
        material: "Machined obsidian sleeve with unbroken 1 px bottom hairline; no-notch tab & side capsules use smoked/pearl glass blur 28 px, saturate 1.35×.",
        palette: "Dark: smoked glass rgba(17,19,24,0.72) + #f0f2f7 ink. Light: pearl glass rgba(250,251,254,0.84) + #111318 ink; monochrome panel accents.",
        type: "Geist 13 px (weight 500, active 700), tabular-nums; date weight 400 at 58% ink.",
        markers: "Current: solid #f4f5f8 26×24 px pill (#090a0d ink); hover matches marker shape. Occupied: 88% numeral + 6×2 px dash. Empty: 34% numeral.",
        motion: "Drop-and-glide: 220 ms cubic-bezier(.22, 1, .36, 1) indicator slide across notch + directional window crossfade; zero bounce.",
        newFields: ["occupiedStyle (\"dash\" | \"dot\")", "cameraClearancePx", "noNotchTabMaterial (\"glass\" | \"black\")", "lightGlassTint"]
      }
    },
    {
      id: "gemini-nimble-riced",
      name: "Periwinkle Horizon",
      layout: "Nimble",
      layoutKey: "nimble",
      tier: "Riced",
      wsDur: 260,
      wsSlide: 20,
      panelGap: 8,
      pitch: "Hardware-fused 38 px dynamic notch with an unbroken periwinkle bottom rim below the camera, balanced ends, and disciplined periwinkle-tinted wings.",
      audience: "Power users who want a flagship SketchyBar/Quickshell macOS look anchored in Nimble’s #8297ff accent.",
      reserve: "top-nimble",
      isMacbook: true,
      spec: {
        geometry: "Sleeve 38 px high (2 px below 36 px camera housing for unbroken rim; content-sized halves with 8 px ends, 14 px concave flares), 32 px side capsules, 14 px icons.",
        radius: "Sleeve bottom 14 px · Capsules 10 px · Workspace marker & hover 7 px · Popovers 12 px.",
        material: "Obsidian notch sleeve with unbroken 1 px #8297ff bottom rim; side capsules blur 34 px, saturate 1.65×, quiet 14% periwinkle edge.",
        palette: "Dark: deep slate rgba(18,21,34,0.8) + #8297ff accent + 80% periwinkle icons (green charging bolt only). Light: porcelain glass + #4a60e0 accent.",
        type: "Geist 13 px (weight 500, active 700) + Geist Mono 11 px tracking-free active workspace capsule (82 px, 0 px shift).",
        markers: "Current: glowing #8297ff 26×24 px pill (#090b14 ink); hover matches marker shape. Occupied: 90% numeral + 4 px periwinkle dot. Empty: 34% numeral.",
        motion: "Spring glide 260 ms cubic-bezier(.34, 1.38, .64, 1) + 380 ms directional periwinkle light-sweep along notch bottom + window slide.",
        newFields: ["sleeveRimColor", "cameraClearancePx", "accentGlowStrength", "wsActiveLabelCapsule"]
      }
    },
    {
      id: "gemini-strip-minimal",
      name: "Carbon Hairline",
      layout: "Strip",
      layoutKey: "strip",
      tier: "Minimal",
      wsDur: 120,
      wsSlide: 0,
      panelGap: 0,
      pitch: "Razor-thin 28 px solid architectural strip inspired by Dieter Rams and i3bar—pure monochrome, gliding 12×2 px ink bar, flush square panels.",
      audience: "Focused engineers and writers who want a rock-solid, zero-distraction status strip with full-height edge targets.",
      reserve: "top-strip",
      isMacbook: false,
      spec: {
        geometry: "Full-span flush edge to edge, 28 px high (inset bottom hairline for exact 28 px inner height), 28×28 px workspace cells, full 28 px Fitts-edge targets, 14 px icon.",
        radius: "0 px surface, 0 px workspace cells, 2 px inset hover backing, 2 px flush ink-only popovers.",
        material: "100% opaque matte surface, 0 px blur, single 1 px inset hairline along the window edge; flush opaque panels.",
        palette: "Dark: #0e0f12 surface, #eceef4 primary ink, #8a90a2 muted. Light: #f5f6f8 surface, #12141a ink, #5a6070 muted.",
        type: "Geist 12 px for front app; Geist Mono 12 px tabular with tightened date spacing, cap-aligned 10 px tags, 700 time.",
        markers: "Current: 700-weight ink + sliding 12×2 px solid underbar (no box fill). Occupied: muted numeral + 3 px dot. Empty: 30% numeral.",
        motion: "Quiet 120 ms linear underbar glide and window crossfade; inset focus rings keep all edges unclipped.",
        newFields: ["opaqueSurfaceColor", "readingTagStyle (\"mono-label\" | \"icon\")", "wsUnderbarWidthPx", "panelFlush"]
      }
    },
    {
      id: "gemini-strip-riced",
      name: "Noctalia Tape",
      layout: "Strip",
      layoutKey: "strip",
      tier: "Riced",
      wsDur: 200,
      wsSlide: 18,
      panelGap: 8,
      pitch: "32 px satin edge-to-edge ribbon with Caelestia concave window-frame fillets, 24 px recessed trays, and unified 18 px icon-in-ring gauges.",
      audience: "Wayland & macOS ricers who want a solid full-span bar with Noctalia/Caelestia depth and instant colour + icon telemetry.",
      reserve: "top-strip-riced",
      isMacbook: false,
      spec: {
        geometry: "Full-span 32 px high, 12 px concave screen fillets, 24 px recessed trays with 24 px readings and full 32 px edge-to-edge Fitts hit targets.",
        radius: "0 px outer strip · 12 px concave screen fillets · 7 px inner trays · 5 px workspace pill & hover · 8 px opaque tray popovers.",
        material: "Satin opaque frame (#11131b dark / #dde4f2 light with 1 px bottom hairline) + recessed tonal capsule wells and opaque tray panels.",
        palette: "Dark: #11131b frame, #1b1e2b wells, #8297ff CPU/active, #58d1dc Mem, #f2b866 Vol. Light: #dde4f2 frame, #ffffff wells, deep semantic inks.",
        type: "Geist 12 px tabular + Geist Mono 11 px 700 centred active workspace slot (54 px, zero shift).",
        markers: "Current: gliding 22×18 px #8297ff pill + 700 active name; hover matches pill shape. Occupied: numeral + 6×2 px accent underbar. Empty: dimmed numeral.",
        motion: "Snappy 200 ms cubic-bezier(.2, .9, .3, 1) sliding indicator + 300 ms animated 18 px icon-in-ring arcs + live volume tracking.",
        newFields: ["concaveEdgeCorners (px)", "innerCapsuleWell", "readingRingColors", "wsActiveLabelSlot"]
      }
    },
    {
      id: "gemini-card-minimal",
      name: "Vellum",
      layout: "Card",
      layoutKey: "card",
      tier: "Minimal",
      wsDur: 220,
      wsSlide: 14,
      panelGap: 8,
      pitch: "One calm 36 px floating frosted glass card with Swiss optical spacing, a glass-on-glass hairline ring marker, and matching frosted monochrome panels.",
      audience: "Users who love KDE Plasma 6 and macOS floating bars that feel refined, airy, and timeless.",
      reserve: "top-card",
      isMacbook: false,
      spec: {
        geometry: "36 px high, 8 px inset from top and sides, 28×28 px workspace slots (26×26 px inset ring & hover for 2 px neighbour air), 26 px readings, 14 px icons.",
        radius: "12 px card & popover corners · 7 px workspace ring & reading hover.",
        material: "Frosted neutral glass: blur 32 px, saturate 1.4×, 1 px top specular rim, 1 px perimeter hairline, glass-on-glass ring specular highlight.",
        palette: "Dark: rgba(20,22,28,0.77) + #f1f3f8 ink. Light: rgba(252,253,255,0.84) + #12151e ink; monochrome panel badges.",
        type: "Geist 13 px (weight 500, active 700), tabular-nums; unified 14 px stroke icons.",
        markers: "Current: gliding 26×26 px hairline ring with top highlight + 6% ink fill. Occupied: lifted numeral + clear 4 px dot at bottom 3 px. Empty: 32% ink.",
        motion: "Rise profile: 220 ms cubic-bezier(.2, .8, .2, 1) ring glide + backing-only press feedback (zero numeral hop).",
        newFields: ["lightGlassTint", "specularRimOpacity", "ringFillOpacity"]
      }
    },
    {
      id: "gemini-card-riced",
      name: "Keycap Deck",
      layout: "Card",
      layoutKey: "card",
      tier: "Riced",
      wsDur: 180,
      wsSlide: 16,
      panelGap: 8,
      pitch: "Tactile 38 px two-layer machined deck where raised periwinkle-lit workspace switches contrast against two flat recessed OLED wells.",
      audience: "Mechanical keyboard enthusiasts and Nimble power users who want the bar to feel like a physical hardware deck.",
      reserve: "top-card",
      isMacbook: false,
      spec: {
        geometry: "38 px high, 8 px inset, 26×24 px raised workspace keycaps, 26 px recessed OLED app well + single unified 26 px right readout & clock well.",
        radius: "12 px anodised chassis · 6 px machined keycaps, recessed wells & chassis popovers.",
        material: "Two-layer machined anodised chassis with 2 px hard bottom bevel lip; keycaps are the sole raised surface.",
        palette: "Dark: #1c1f28 chassis, #ffffff brightest current legend on lit periwinkle cap, #f2b866 amber time & today only. Light: silver chassis, #1c2a8a current legend.",
        type: "Geist Mono 12 px tabular with tightened date spacing; Geist 12 px for OLED window title, 14 px front-app icon.",
        markers: "Current: brightest legend (#ffffff / #1c2a8a) on illuminated periwinkle cap + 2 px bottom LED bar. Occupied: 78% legend + dash. Empty: unlit 35% key.",
        motion: "Physical keycap sink (+2 px down on press, 90 ms) + 140 ms bottom LED hover; periwinkle-accented chassis panels (amber for today).",
        newFields: ["surfaceFinish (\"keycap-deck\")", "keyBevelDepthPx", "clockTimeAccentRole", "recessedReadingsWell"]
      }
    },
    {
      id: "gemini-islands-minimal",
      name: "Pebbles",
      layout: "Islands",
      layoutKey: "islands",
      tier: "Minimal",
      wsDur: 210,
      wsSlide: 16,
      panelGap: 8,
      pitch: "Three feather-light 34 px full-pill frosted islands with concentric 28 px inner geometry, an inverted disc marker, and 17 px-radius monochrome panels.",
      audience: "Minimalists who want functional zones separated in space so their wallpaper breathes between groups.",
      reserve: "top-islands",
      isMacbook: false,
      spec: {
        geometry: "No bar surface; three unified 34 px islands inset 8 px top / 10 px sides; concentric 3 px padding around 28 px workspace slots and readings, 14 px icons.",
        radius: "999 px full-pill islands · 999 px workspace disc · 17 px popovers.",
        material: "Translucent neutral glass: blur 28 px, saturate 1.4×, 1 px top rim, 1 px edge hairline, anchored glass panels.",
        palette: "Dark: rgba(18,20,26,0.74) + #f1f3f8 ink, inverted #f1f3f8 disc + 24% glow. Light: rgba(255,255,255,0.84) + #12151e ink, dark disc.",
        type: "Geist 13 px tabular; centre island highlights 13 px 700 time.",
        markers: "Current: gliding 26×26 px inverted disc with soft halo (2 px air to hover disc). Occupied: lifted numeral + clear 4 px dot inside disc. Empty: 32% numeral.",
        motion: "Spread profile: 210 ms cubic-bezier(.22, 1, .36, 1) disc glide + backing-only press feedback; steady islands.",
        newFields: ["islandRadius (px | \"pill\")", "centerIslandHeightPx", "currentDiscGlowOpacity"]
      }
    },
    {
      id: "gemini-islands-riced",
      name: "HyprGlass Aurora",
      layout: "Islands",
      layoutKey: "islands",
      tier: "Riced",
      wsDur: 260,
      wsSlide: 20,
      panelGap: 8,
      pitch: "Flagship r/unixporn Waybar + HyprPanel islands—1 px periwinkle-to-cyan gradient rims, recessed workspace well, and chip-tinted anchored panels.",
      audience: "Desktop ricers who want an r/unixporn front-page screenshot that stays effortless to scan all day.",
      reserve: "top-islands",
      isMacbook: false,
      spec: {
        geometry: "No bar surface; three 36 px sculpted islands inset 8 px top / 10 px sides; 24 px nested semantic chips and clock target.",
        radius: "14 px islands & popovers · 10 px workspace well · 9 px reading chips · 8 px active workspace pill.",
        material: "Refractive glass: blur 36 px, saturate 1.8×, 1 px periwinkle→cyan gradient inner border, 12% translucent semantic chip fills.",
        palette: "Dark: deep indigo glass + neutral date chip + periwinkle CPU, cyan Memory, amber Volume. Light: porcelain glass + deep semantic inks.",
        type: "Geist 13 px + Geist 14 px 700 tabular clock (zero glyph collision) + Geist Mono 11 px neutral date chip.",
        markers: "Current: glowing #8297ff gradient pill (#080a14 ink, 0 px numeral hop). Occupied: bright numeral + 4 px periwinkle dot. Empty: 34% numeral.",
        motion: "Overshoot spring 260 ms cubic-bezier(.34, 1.45, .64, 1) workspace glide + window slide; chip-tinted anchored panels.",
        newFields: ["islandGradientBorder", "semanticChipPalette", "panelChipTinting", "accentGlowStrength"]
      }
    },
    {
      id: "gemini-pill-minimal",
      name: "Aperture",
      layout: "Pill",
      layoutKey: "pill",
      tier: "Minimal",
      wsDur: 220,
      wsSlide: 14,
      panelGap: 8,
      pitch: "One whisper-compact 30 px centred pill holding workspaces with occupied dots, clock, and a Claude spark + quota ring—unfolding pill-width panels.",
      audience: "Ultrawide display owners and deep-work minimalists who want pure canvas and one quiet focal anchor.",
      reserve: "top-pill",
      isMacbook: false,
      spec: {
        geometry: "Centred fit-to-content pill (snapped to even whole pixels, true 1:1 on phone), 30 px high, 24×30 px workspace slots, 1×12 px hairline dividers.",
        radius: "999 px full pill · 6 px gliding ink backing + 3 px bar · 15 px pill-width popovers.",
        material: "Smoked matte glass: blur 28 px, saturate 1.4×, tint 0.84 dark / 0.88 light, 1 px rim & edge.",
        palette: "Dark: rgba(15,16,20,0.84) + #f2f4f9 ink + #8297ff Claude spark/arc (14% track). Light: rgba(252,253,255,0.88) + #11131a ink + #485fdf arc.",
        type: "Geist 12 px tabular (weight 500, active 700).",
        markers: "Current: 700-weight ink + gliding 24×22 px ink backing & 14×2 px bottom bar. Occupied: 62% ink + 3 px dot. Empty: 34% ink. Hover: 14 px preview bar.",
        motion: "Morph profile: 220 ms cubic-bezier(.2, .85, .25, 1) sliding backing + bar; panels unfold from top centre at the pill’s exact width.",
        newFields: ["separatorStyle (\"line\" | \"none\")", "occupiedDot", "aiSparkWithRing", "panelMatchPillWidth"]
      }
    },
    {
      id: "gemini-pill-riced",
      name: "Dynamic Capsule",
      layout: "Pill",
      layoutKey: "pill",
      tier: "Riced",
      wsDur: 270,
      wsSlide: 20,
      panelGap: 8,
      pitch: "Sculpted 34 px liquid-glass capsule with 26×26 px recessed slots, double specular rim, and a 4-point Claude spark inside a 16 px quota ring chip.",
      audience: "Fans of single-pill Dynamic Island rices who want a jewel-like focal bar that unfolds matching double-rimmed drawers.",
      reserve: "top-pill",
      isMacbook: false,
      spec: {
        geometry: "Centred fit-to-content capsule (~330 px wide, true 1:1 on phone), 34 px high, 26×26 px workspace slots (22 px glowing disc inside).",
        radius: "999 px outer capsule & inner track · 18 px double-rimmed popovers matching capsule width.",
        material: "Deep crystal glass: blur 36 px, saturate 1.7×, top white specular + bottom periwinkle bounce rim, 1 px edge.",
        palette: "Dark: obsidian crystal rgba(12,15,24,0.92) + #8297ff pill & Claude chip. Light: porcelain crystal rgba(248,250,255,0.9) + #485fdf accents.",
        type: "Geist 12 px tabular (600–700 active); 4-point Claude spark inside 16 px quota ring + 42%.",
        markers: "Current: glowing #8297ff 22 px disc (0 px numeral hop). Occupied: bright numeral + 3 px periwinkle dot. Empty: 34% numeral.",
        motion: "Elastic spring 270 ms cubic-bezier(.34, 1.42, .64, 1) active disc glide; double-rimmed panels unfold from capsule centre.",
        newFields: ["doubleSpecularRim", "wsRecessedTrack", "aiChipStyle (\"spark-ring\")", "panelMatchPillWidth"]
      }
    },
    {
      id: "gemini-rail-minimal",
      name: "Margin",
      layout: "Rail",
      layoutKey: "rail",
      tier: "Minimal",
      wsDur: 200,
      wsSlide: 14,
      panelGap: 0,
      pitch: "Quiet 44 px flush side column with whole-pixel slot geometry, a highlighted edge-bar cursor, unclipped app readout, and a bold 16 px stacked clock anchor.",
      audience: "Multi-monitor and laptop users who want full vertical screen height and a disciplined, architectural side rail.",
      reserve: "left-rail",
      isMacbook: false,
      spec: {
        geometry: "44 px wide flush column (inset 1 px edge so 36 px slots sit at x = 4, 38 px readings at x = 3), 14 px reading icons, trigger-aligned flush side panels.",
        radius: "0 px rail · 6 px internal slots · 0 6px 6px 0 flush side panels.",
        material: "Opaque matte surface (#0d0e12 dark / #f4f5f8 light), 0 px blur, single 1 px inset hairline edge; matching opaque monochrome panels.",
        palette: "Dark: #0d0e12 surface, #eef0f6 full-ink readings, #848a9c muted icons. Light: #f4f5f8 surface, #12141c ink, #5a6072 icons.",
        type: "Geist 12 px workspaces, Geist 16 px 700 stacked clock (minutes 62% ink), Geist 9 px 500 unclipped app label (82% ink); Geist Mono 11 px values & 9 px MON 14.",
        markers: "Current: unified 3 px edge bar + 9% slot fill with 1 px inner top highlight. Occupied: muted numeral + 3 px dot.",
        motion: "Slide profile: 200 ms cubic-bezier(.2, .8, .2, 1) unified cursor glide; trigger-aligned flush panels.",
        newFields: ["opaqueSurfaceColor", "unifiedEdgeCursor", "railAppDock (\"under-ws\" | \"center\")", "panelFlush"]
      }
    },
    {
      id: "gemini-rail-riced",
      name: "Caelestia Spine",
      layout: "Rail",
      layoutKey: "rail",
      tier: "Riced",
      wsDur: 240,
      wsSlide: 18,
      panelGap: 8,
      pitch: "48 px Quickshell-inspired vertical spine with concave fillets, integer-locked trays, a named front-app tile with hover chip, and 24 px icon-in-ring gauges.",
      audience: "Hyprland, Niri, and macOS rail fans who admire Caelestia & Noctalia’s sculpted side shells.",
      reserve: "left-rail-riced",
      isMacbook: false,
      spec: {
        geometry: "48 px wide spine, 14 px concave fillets, 36 px trays on exact integer y (fixed 10 px top gap + margin-top auto lower group), 36×44 px named app tile, 24 px ring gauges.",
        radius: "0 px outer spine · 14 px concave fillets · 12 px inner trays & opaque tray popovers · 8 px active workspace tile.",
        material: "Satin opaque frame (#121520 dark / #dde3f2 light) with elevated tonal trays and matching opaque tray panels.",
        palette: "Dark: #121520 spine, #1b2030 trays, #8297ff CPU/active/minutes, #58d1dc Mem, #f2b866 Vol. Light: #dde3f2 spine, #ffffff trays.",
        type: "Geist 14 px 700 stacked clock (primary HH / accent MM), Geist 9 px 600 date & app label + hover/focus chip; Geist Mono 10 px gauge values.",
        markers: "Current: centred glowing #8297ff gliding tile. Occupied: tinted 22×20 px chip. Empty: 16×16 px dashed box. Hover: 24% periwinkle tint.",
        motion: "Spring glide 240 ms cubic-bezier(.34, 1.4, .64, 1) + 300 ms animated ring arcs + live volume ring + trigger-aligned tray panels.",
        newFields: ["concaveEdgeCorners (px)", "railGaugeStyle (\"icon-in-ring-below-val\")", "panelRingHeadlinePx", "clockSplitAccent"]
      }
    }
  ];

  // Runtime state per design
  const stateByDesign = new Map();
  let globalWp = "dark";
  let currentVolume = 40;
  let activePopoverEntry = null; // { design, cardEl, hostEl, popoverEl, triggerBtn, scope, kind, frameEl }

  function getState(id) {
    if (!stateByDesign.has(id)) {
      stateByDesign.set(id, {
        activeWs: 1,
        sceneWp: globalWp,
        nimbleMode: "notched" // notched | nonotch | side
      });
    }
    return stateByDesign.get(id);
  }

  // Build workspace buttons markup (fixed dimensions -> 0px layout shift)
  function renderWorkspaceButtons(design, activeWs, ids) {
    return ids.map((num) => {
      const ws = WORKSPACES[num - 1];
      const isCur = ws.id === activeWs;
      const occ = ws.occupied ? "true" : "false";
      const label = `Workspace ${ws.id}: ${ws.name}${isCur ? " (current)" : ws.occupied ? " (occupied)" : " (empty)"}`;
      if (design.id === "gemini-rail-riced") {
        return `<button type="button" class="nbar-ws-btn" data-ws="${ws.id}" data-occupied="${occ}" aria-current="${isCur ? "true" : "false"}" aria-label="${label}" title="${ws.id} · ${ws.name}"><span class="rr-ws-shape">${ws.id}</span></button>`;
      }
      return `<button type="button" class="nbar-ws-btn" data-ws="${ws.id}" data-occupied="${occ}" aria-current="${isCur ? "true" : "false"}" aria-label="${label}" title="${ws.id} · ${ws.name}">${ws.id}</button>`;
    }).join("");
  }

  // Reusable Nimble no-notch top tab (live buttons + gliding indicator)
  function renderNimbleNoNotchTab(design, activeWs) {
    const sweep = design.id === "gemini-nimble-riced"
      ? `<span class="nm-sweep-layer" aria-hidden="true"><i class="nm-sweep-beam"></i></span>`
      : "";
    return `
      <nav class="nm-nonotch-tab" aria-label="Workspaces">
        ${sweep}
        <div class="nbar-ws-track" data-indicator="x-inset">
          <span class="nbar-ws-indicator" aria-hidden="true"></span>
          ${renderWorkspaceButtons(design, activeWs, [1, 2, 3, 4, 5])}
        </div>
      </nav>`;
  }

  // Reusable Nimble side capsules column (full set: App, CPU, Mem, Bat, Vol, Clock)
  function renderNimbleSideColumn(design, ws) {
    const isRiced = design.id === "gemini-nimble-riced";
    const cCpu = isRiced ? ' class="nr-icon-cpu"' : "";
    const cMem = isRiced ? ' class="nr-icon-mem"' : "";
    const cBat = isRiced ? ' class="nr-icon-bat"' : "";
    const cVol = isRiced ? ' class="nr-icon-vol"' : "";
    return `
      <div class="nm-side-cap">
        <button type="button" class="nbar-reading nm-side-reading" data-panel="app" aria-expanded="false" aria-label="Front app: ${ws.frontApp}" title="${ws.frontApp} — ${ws.frontWin}">
          <span data-side-app-icon>${appIconFor(ws, 16)}</span>
        </button>
      </div>
      <div class="nm-side-cap">
        <button type="button" class="nbar-reading nm-side-reading" data-panel="cpu" aria-expanded="false" aria-label="CPU 23%">
          <span${cCpu}>${ICONS.cpu(12)}</span><span class="nbar-reading-val">23%</span>
        </button>
        <button type="button" class="nbar-reading nm-side-reading" data-panel="memory" aria-expanded="false" aria-label="Memory 61%">
          <span${cMem}>${ICONS.memory(12)}</span><span class="nbar-reading-val">61%</span>
        </button>
      </div>
      <div class="nm-side-cap">
        <button type="button" class="nbar-reading nm-side-reading" data-panel="battery" aria-expanded="false" aria-label="Battery 84% charging">
          <span${cBat}>${ICONS.battery(14)}</span><span class="nbar-reading-val">84%</span>
        </button>
        <button type="button" class="nbar-reading nm-side-reading" data-panel="volume" aria-expanded="false" aria-label="Volume ${currentVolume}%">
          <span${cVol}>${ICONS.volume(12)}</span><span class="nbar-reading-val" data-vol-val>${currentVolume}%</span>
        </button>
        <button type="button" class="nbar-reading nm-side-reading" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41">
          <strong style="font-weight:700;font-size:12px;">09</strong>
          <span style="opacity:.72;font-size:12px;">41</span>
        </button>
      </div>`;
  }

  // Build bar HTML for each of the 12 designs
  function renderBarHTML(design, state, scope, nimbleVariant = "notched") {
    const ws = WORKSPACES[state.activeWs - 1];
    const wideClass = design.layoutKey === "pill" || design.layoutKey === "rail" ? "" : " is-wide-bar";

    // 1A. Nimble — Minimal ("Monolith")
    if (design.id === "gemini-nimble-minimal") {
      const centerHTML = nimbleVariant === "nonotch"
        ? renderNimbleNoNotchTab(design, state.activeWs)
        : `
          <nav class="nm-sleeve" aria-label="Workspaces">
            <div class="nbar-ws-track nm-notch-track" data-indicator="x-inset">
              <span class="nbar-ws-indicator" aria-hidden="true"></span>
              <div class="nm-ws-half-left">
                ${renderWorkspaceButtons(design, state.activeWs, [1, 2, 3])}
              </div>
              <span class="nm-cam-gap" aria-hidden="true"></span>
              <div class="nm-ws-half-right">
                ${renderWorkspaceButtons(design, state.activeWs, [4, 5])}
              </div>
            </div>
          </nav>`;

      return `
        <div class="nbar${wideClass}" data-theme="${design.id}" data-scope="${scope}">
          <div class="nm-zone-left">
            <div class="nm-cap nm-cap-front">
              <span class="nbar-front">${appIconFor(ws, 14)}<span class="nbar-front-app">${ws.frontApp}</span><span class="nbar-front-win">${ws.frontWin}</span></span>
            </div>
          </div>
          ${centerHTML}
          <div class="nm-zone-right">
            <div class="nm-cap">
              <button type="button" class="nbar-reading" data-panel="cpu" aria-expanded="false" aria-label="CPU 23%">${ICONS.cpu(14)}<span class="nbar-reading-val">23%</span></button>
              <span class="nbar-div" aria-hidden="true"></span>
              <button type="button" class="nbar-reading" data-panel="memory" aria-expanded="false" aria-label="Memory 61%">${ICONS.memory(14)}<span class="nbar-reading-val">61%</span></button>
            </div>
            <div class="nm-cap">
              <button type="button" class="nbar-reading" data-panel="battery" aria-expanded="false" aria-label="Battery 84% charging">${ICONS.battery(16)}<span class="nbar-reading-val">84%</span></button>
              <span class="nbar-div" aria-hidden="true"></span>
              <button type="button" class="nbar-reading" data-panel="volume" aria-expanded="false" aria-label="Volume ${currentVolume}%">${ICONS.volume(14)}<span class="nbar-reading-val" data-vol-val>${currentVolume}%</span></button>
              <span class="nbar-div" aria-hidden="true"></span>
              <button type="button" class="nbar-reading" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41"><span class="nm-date">Mon 14 Dec</span><span class="nm-time">09:41</span></button>
            </div>
          </div>
        </div>`;
    }

    // 1B. Nimble — Riced ("Periwinkle Horizon")
    if (design.id === "gemini-nimble-riced") {
      const centerHTML = nimbleVariant === "nonotch"
        ? renderNimbleNoNotchTab(design, state.activeWs)
        : `
          <nav class="nm-sleeve" aria-label="Workspaces">
            <span class="nm-sweep-layer" aria-hidden="true"><i class="nm-sweep-beam"></i></span>
            <div class="nbar-ws-track nm-notch-track" data-indicator="x-inset">
              <span class="nbar-ws-indicator" aria-hidden="true"></span>
              <div class="nm-ws-half-left">
                ${renderWorkspaceButtons(design, state.activeWs, [1, 2, 3])}
              </div>
              <span class="nm-cam-gap" aria-hidden="true"></span>
              <div class="nm-ws-half-right">
                ${renderWorkspaceButtons(design, state.activeWs, [4, 5])}
              </div>
            </div>
          </nav>`;

      return `
        <div class="nbar${wideClass}" data-theme="${design.id}" data-scope="${scope}">
          <div class="nm-zone-left">
            <span class="nm-ws-name-cap" data-ws-name>${ws.id} ${ws.name}</span>
            <div class="nm-cap nm-cap-front">
              <span class="nm-app-chip">${appIconFor(ws, 14)}</span>
              <span class="nbar-front"><span class="nbar-front-app">${ws.frontApp}</span><span class="nbar-front-win">${ws.frontWin}</span></span>
            </div>
          </div>
          ${centerHTML}
          <div class="nm-zone-right">
            <div class="nm-cap">
              <button type="button" class="nbar-reading" data-panel="cpu" aria-expanded="false" aria-label="CPU 23%">
                <span class="nr-icon-cpu">${ICONS.cpu(14)}</span><span class="nbar-reading-val">23%</span>
              </button>
              <span class="nbar-div" aria-hidden="true"></span>
              <button type="button" class="nbar-reading" data-panel="memory" aria-expanded="false" aria-label="Memory 61%">
                <span class="nr-icon-mem">${ICONS.memory(14)}</span><span class="nbar-reading-val">61%</span>
              </button>
            </div>
            <div class="nm-cap">
              <button type="button" class="nbar-reading" data-panel="battery" aria-expanded="false" aria-label="Battery 84% charging">
                <span class="nr-icon-bat">${ICONS.battery(16)}</span><span class="nbar-reading-val">84%</span>
              </button>
              <span class="nbar-div" aria-hidden="true"></span>
              <button type="button" class="nbar-reading" data-panel="volume" aria-expanded="false" aria-label="Volume ${currentVolume}%">
                <span class="nr-icon-vol">${ICONS.volume(14)}</span><span class="nbar-reading-val" data-vol-val>${currentVolume}%</span>
              </button>
              <span class="nbar-div" aria-hidden="true"></span>
              <button type="button" class="nbar-reading" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41">
                <span style="opacity:.62;margin-right:3px;">Mon 14 Dec</span><strong style="font-weight:700;">09:41</strong>
              </button>
            </div>
          </div>
        </div>`;
    }

    // 2A. Strip — Minimal ("Carbon Hairline")
    if (design.id === "gemini-strip-minimal") {
      return `
        <div class="nbar${wideClass}" data-theme="${design.id}" data-scope="${scope}">
          <div class="st-left">
            <nav class="nbar-ws-track" data-indicator="x-bar-12" aria-label="Workspaces">
              <span class="nbar-ws-indicator" aria-hidden="true"></span>
              ${renderWorkspaceButtons(design, state.activeWs, [1, 2, 3, 4, 5])}
            </nav>
            <span class="st-sep" aria-hidden="true"></span>
            <span class="nbar-front">${appIconFor(ws, 14)}<span class="nbar-front-app">${ws.frontApp}</span><span class="nbar-front-win">${ws.frontWin}</span></span>
          </div>
          <div class="st-right">
            <button type="button" class="nbar-reading" data-panel="cpu" aria-expanded="false" aria-label="CPU 23%"><span class="st-tag">CPU</span><span class="nbar-reading-val">23%</span></button>
            <button type="button" class="nbar-reading" data-panel="memory" aria-expanded="false" aria-label="Memory 61%"><span class="st-tag">MEM</span><span class="nbar-reading-val">61%</span></button>
            <button type="button" class="nbar-reading" data-panel="volume" aria-expanded="false" aria-label="Volume ${currentVolume}%"><span class="st-tag">VOL</span><span class="nbar-reading-val" data-vol-val>${currentVolume}%</span></button>
            <span class="st-sep" style="margin:0 4px;" aria-hidden="true"></span>
            <button type="button" class="nbar-reading" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41"><span class="st-date">Mon 14 Dec</span><strong style="font-weight:700;">09:41</strong></button>
          </div>
        </div>`;
    }

    // 2B. Strip — Riced ("Noctalia Tape")
    if (design.id === "gemini-strip-riced") {
      return `
        <div class="nbar${wideClass}" data-theme="${design.id}" data-scope="${scope}">
          <div class="sr-group">
            <nav class="sr-tray" aria-label="Workspaces">
              <div class="nbar-ws-track" data-indicator="x-inset">
                <span class="nbar-ws-indicator" aria-hidden="true"></span>
                ${renderWorkspaceButtons(design, state.activeWs, [1, 2, 3, 4, 5])}
              </div>
              <span class="sr-ws-label" data-ws-name>${ws.name}</span>
            </nav>
            <div class="sr-tray" style="padding:0 9px;">
              <span class="nbar-front">${appIconFor(ws, 14)}<span class="nbar-front-app">${ws.frontApp}</span><span class="nbar-front-win">${ws.frontWin}</span></span>
            </div>
          </div>
          <div class="sr-group">
            <div class="sr-tray sr-readings-tray">
              <button type="button" class="nbar-reading" data-panel="cpu" aria-expanded="false" aria-label="CPU 23%">
                <span class="sr-ring-wrap">
                  ${ICONS.ring(23, "var(--t-acc)", 18, 2)}
                  <span class="sr-ring-ico" style="color:var(--t-acc);">${ICONS.cpu(10)}</span>
                </span>
                <span class="nbar-reading-val">23%</span>
              </button>
              <button type="button" class="nbar-reading" data-panel="memory" aria-expanded="false" aria-label="Memory 61%">
                <span class="sr-ring-wrap">
                  ${ICONS.ring(61, "var(--t-cyan)", 18, 2)}
                  <span class="sr-ring-ico" style="color:var(--t-cyan);">${ICONS.memory(10)}</span>
                </span>
                <span class="nbar-reading-val">61%</span>
              </button>
              <button type="button" class="nbar-reading" data-panel="volume" aria-expanded="false" aria-label="Volume ${currentVolume}%">
                <span class="sr-ring-wrap">
                  ${ICONS.ring(currentVolume, "var(--t-amber)", 18, 2, 'data-vol-ring')}
                  <span class="sr-ring-ico" style="color:var(--t-amber);">${ICONS.volume(10)}</span>
                </span>
                <span class="nbar-reading-val" data-vol-val>${currentVolume}%</span>
              </button>
            </div>
            <div class="sr-tray sr-clock-tray">
              <button type="button" class="nbar-reading" style="padding:0 5px;" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41">
                <span style="opacity:.62;font-weight:400;margin-right:4px;">Mon 14 Dec</span><strong style="font-weight:700;">09:41</strong>
              </button>
            </div>
          </div>
        </div>`;
    }

    // 3A. Card — Minimal ("Vellum")
    if (design.id === "gemini-card-minimal") {
      return `
        <div class="nbar${wideClass}" data-theme="${design.id}" data-scope="${scope}">
          <div class="cm-surface">
            <div class="cm-left">
              <nav class="nbar-ws-track" data-indicator="x-inset" aria-label="Workspaces">
                <span class="nbar-ws-indicator" aria-hidden="true"></span>
                ${renderWorkspaceButtons(design, state.activeWs, [1, 2, 3, 4, 5])}
              </nav>
              <span class="nbar-div" aria-hidden="true"></span>
              <span class="nbar-front">${appIconFor(ws, 14)}<span class="nbar-front-app">${ws.frontApp}</span><span class="nbar-front-win">${ws.frontWin}</span></span>
            </div>
            <div class="cm-right">
              <button type="button" class="nbar-reading" data-panel="cpu" aria-expanded="false" aria-label="CPU 23%">${ICONS.cpu(14)}<span class="nbar-reading-val">23%</span></button>
              <button type="button" class="nbar-reading" data-panel="memory" aria-expanded="false" aria-label="Memory 61%">${ICONS.memory(14)}<span class="nbar-reading-val">61%</span></button>
              <button type="button" class="nbar-reading" data-panel="battery" aria-expanded="false" aria-label="Battery 84% charging">${ICONS.battery(16)}<span class="nbar-reading-val">84%</span></button>
              <button type="button" class="nbar-reading" data-panel="volume" aria-expanded="false" aria-label="Volume ${currentVolume}%">${ICONS.volume(14)}<span class="nbar-reading-val" data-vol-val>${currentVolume}%</span></button>
              <span class="nbar-div" aria-hidden="true"></span>
              <button type="button" class="nbar-reading" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41"><span style="opacity:.6;margin-right:4px;">Mon 14 Dec</span><strong style="font-weight:700;">09:41</strong></button>
            </div>
          </div>
        </div>`;
    }

    // 3B. Card — Riced ("Keycap Deck")
    if (design.id === "gemini-card-riced") {
      return `
        <div class="nbar${wideClass}" data-theme="${design.id}" data-scope="${scope}">
          <div class="ck-surface">
            <div class="ck-left">
              <nav class="nbar-ws-track" aria-label="Workspaces">
                ${renderWorkspaceButtons(design, state.activeWs, [1, 2, 3, 4, 5])}
              </nav>
              <div class="ck-oled">
                <span class="ck-ws-badge" data-ws-name>${ws.name}</span>
                <span class="nbar-front">${appIconFor(ws, 14)}<span class="nbar-front-app">${ws.frontApp}</span><span class="nbar-front-win">${ws.frontWin}</span></span>
              </div>
            </div>
            <div class="ck-right">
              <div class="ck-well">
                <button type="button" class="nbar-reading" data-panel="cpu" aria-expanded="false" aria-label="CPU 23%">${ICONS.cpu(12)}<span class="nbar-reading-val">23%</span></button>
                <button type="button" class="nbar-reading" data-panel="memory" aria-expanded="false" aria-label="Memory 61%">${ICONS.memory(12)}<span class="nbar-reading-val">61%</span></button>
                <button type="button" class="nbar-reading" data-panel="battery" aria-expanded="false" aria-label="Battery 84% charging">${ICONS.battery(14)}<span class="nbar-reading-val">84%</span></button>
                <button type="button" class="nbar-reading" data-panel="volume" aria-expanded="false" aria-label="Volume ${currentVolume}%">${ICONS.volume(12)}<span class="nbar-reading-val" data-vol-val>${currentVolume}%</span></button>
                <span class="ck-well-div" aria-hidden="true"></span>
                <button type="button" class="nbar-reading ck-clock-btn" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41">
                  <span class="ck-clock-date">Mon 14 Dec</span><span class="ck-clock-time">09:41</span>
                </button>
              </div>
            </div>
          </div>
        </div>`;
    }

    // 4A. Islands — Minimal ("Pebbles")
    if (design.id === "gemini-islands-minimal") {
      return `
        <div class="nbar${wideClass}" data-theme="${design.id}" data-scope="${scope}">
          <div class="im-island im-left">
            <nav class="nbar-ws-track" data-indicator="x-inset" aria-label="Workspaces">
              <span class="nbar-ws-indicator" aria-hidden="true"></span>
              ${renderWorkspaceButtons(design, state.activeWs, [1, 2, 3, 4, 5])}
            </nav>
            <span class="nbar-div" aria-hidden="true"></span>
            <span class="nbar-front">${appIconFor(ws, 14)}<span class="nbar-front-app">${ws.frontApp}</span><span class="nbar-front-win">${ws.frontWin}</span></span>
          </div>
          <div class="im-island im-center">
            <button type="button" class="nbar-reading" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41">
              <span style="opacity:.62;">Mon 14 Dec</span><span style="opacity:.35;">·</span><strong style="font-weight:700;">09:41</strong>
            </button>
          </div>
          <div class="im-island im-right">
            <button type="button" class="nbar-reading" data-panel="cpu" aria-expanded="false" aria-label="CPU 23%">${ICONS.cpu(14)}<span class="nbar-reading-val">23%</span></button>
            <button type="button" class="nbar-reading" data-panel="memory" aria-expanded="false" aria-label="Memory 61%">${ICONS.memory(14)}<span class="nbar-reading-val">61%</span></button>
            <button type="button" class="nbar-reading" data-panel="volume" aria-expanded="false" aria-label="Volume ${currentVolume}%">${ICONS.volume(14)}<span class="nbar-reading-val" data-vol-val>${currentVolume}%</span></button>
          </div>
        </div>`;
    }

    // 4B. Islands — Riced ("HyprGlass Aurora")
    if (design.id === "gemini-islands-riced") {
      return `
        <div class="nbar${wideClass}" data-theme="${design.id}" data-scope="${scope}">
          <div class="ir-island ir-left">
            <nav class="ir-ws-well" aria-label="Workspaces">
              <div class="nbar-ws-track" data-indicator="x">
                <span class="nbar-ws-indicator" aria-hidden="true"></span>
                ${renderWorkspaceButtons(design, state.activeWs, [1, 2, 3, 4, 5])}
              </div>
            </nav>
            <span class="nbar-front">${appIconFor(ws, 14)}<span class="nbar-front-app">${ws.frontApp}</span><span class="nbar-front-win">${ws.frontWin}</span></span>
          </div>
          <div class="ir-island ir-center">
            <button type="button" class="nbar-reading ir-clock-btn" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41">
              <span class="ir-clock-date">Mon 14 Dec</span>
              <span class="ir-clock-time">09:41</span>
            </button>
          </div>
          <div class="ir-island ir-right">
            <button type="button" class="nbar-reading ir-chip ir-chip-cpu" data-panel="cpu" aria-expanded="false" aria-label="CPU 23%">${ICONS.cpu(12)}<span class="nbar-reading-val">23%</span></button>
            <button type="button" class="nbar-reading ir-chip ir-chip-mem" data-panel="memory" aria-expanded="false" aria-label="Memory 61%">${ICONS.memory(12)}<span class="nbar-reading-val">61%</span></button>
            <button type="button" class="nbar-reading ir-chip ir-chip-vol" data-panel="volume" aria-expanded="false" aria-label="Volume ${currentVolume}%">${ICONS.volume(12)}<span class="nbar-reading-val" data-vol-val>${currentVolume}%</span></button>
          </div>
        </div>`;
    }

    // 5A. Pill — Minimal ("Aperture")
    if (design.id === "gemini-pill-minimal") {
      return `
        <div class="nbar" data-theme="${design.id}" data-scope="${scope}">
          <div class="pm-pill">
            <nav class="nbar-ws-track" data-indicator="x" aria-label="Workspaces">
              <span class="nbar-ws-indicator" aria-hidden="true"></span>
              ${renderWorkspaceButtons(design, state.activeWs, [1, 2, 3, 4, 5])}
            </nav>
            <span class="pm-sep" aria-hidden="true"></span>
            <button type="button" class="nbar-reading" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41"><span style="opacity:.62;">Mon 14 Dec</span><strong style="font-weight:700;">09:41</strong></button>
            <span class="pm-sep" aria-hidden="true"></span>
            <button type="button" class="nbar-reading" data-panel="ai" aria-expanded="false" aria-label="Claude AI usage 42%">
              <span class="pm-ai-badge">${ICONS.ring(42, "var(--t-acc)", 16, 2)}<span class="pm-ai-spark">${ICONS.claude(8)}</span></span><span class="nbar-reading-val">42%</span>
            </button>
          </div>
        </div>`;
    }

    // 5B. Pill — Riced ("Dynamic Capsule")
    if (design.id === "gemini-pill-riced") {
      return `
        <div class="nbar" data-theme="${design.id}" data-scope="${scope}">
          <div class="pr-pill">
            <nav class="pr-ws-well" aria-label="Workspaces">
              <div class="nbar-ws-track" data-indicator="x-inset-2">
                <span class="nbar-ws-indicator" aria-hidden="true"></span>
                ${renderWorkspaceButtons(design, state.activeWs, [1, 2, 3, 4, 5])}
              </div>
            </nav>
            <button type="button" class="nbar-reading pr-clock-btn" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41">
              <span style="opacity:.62;">Mon 14 Dec</span><strong style="font-weight:700;">09:41</strong>
            </button>
            <button type="button" class="nbar-reading pr-ai-chip" data-panel="ai" aria-expanded="false" aria-label="Claude AI usage 42%">
              <span class="pm-ai-badge">${ICONS.ring(42, "currentColor", 16, 2)}<span class="pm-ai-spark" style="color:currentColor;">${ICONS.claude(8)}</span></span><span>42%</span>
            </button>
          </div>
        </div>`;
    }

    // 6A. Rail — Minimal ("Margin")
    if (design.id === "gemini-rail-minimal") {
      return `
        <div class="nbar" data-theme="${design.id}" data-scope="${scope}">
          <div class="rm-top">
            <nav class="nbar-ws-track" data-indicator="y-full" aria-label="Workspaces">
              <span class="nbar-ws-indicator" aria-hidden="true"></span>
              ${renderWorkspaceButtons(design, state.activeWs, [1, 2, 3, 4, 5])}
            </nav>
            <span class="rm-rule" aria-hidden="true"></span>
            <button type="button" class="nbar-reading rm-app-btn" data-panel="app" aria-expanded="false" title="${ws.frontApp} — ${ws.frontWin}" aria-label="Front app: ${ws.frontApp}">
              <span data-rail-app-icon>${appIconFor(ws, 16)}</span>
              <span class="rm-app-name" data-rail-app-name>${ws.frontApp}</span>
            </button>
          </div>
          <div class="rm-bottom">
            <button type="button" class="nbar-reading rm-reading" data-panel="cpu" aria-expanded="false" aria-label="CPU 23%">${ICONS.cpu(14)}<span class="rm-val">23%</span></button>
            <button type="button" class="nbar-reading rm-reading" data-panel="memory" aria-expanded="false" aria-label="Memory 61%">${ICONS.memory(14)}<span class="rm-val">61%</span></button>
            <button type="button" class="nbar-reading rm-reading" data-panel="volume" aria-expanded="false" aria-label="Volume ${currentVolume}%">${ICONS.volume(14)}<span class="rm-val" data-vol-val>${currentVolume}%</span></button>
            <span class="rm-rule" aria-hidden="true"></span>
            <button type="button" class="nbar-reading rm-clock" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41">
              <span class="rm-hh">09</span>
              <span class="rm-mm">41</span>
              <span class="rm-day">MON 14</span>
            </button>
          </div>
        </div>`;
    }

    // 6B. Rail — Riced ("Caelestia Spine")
    return `
      <div class="nbar" data-theme="${design.id}" data-scope="${scope}">
        <nav class="rr-tray" aria-label="Workspaces">
          <div class="nbar-ws-track" data-indicator="y-tile">
            <span class="nbar-ws-indicator" aria-hidden="true"></span>
            ${renderWorkspaceButtons(design, state.activeWs, [1, 2, 3, 4, 5])}
          </div>
        </nav>
        <button type="button" class="nbar-reading rr-app-tile" data-panel="app" aria-expanded="false" title="${ws.frontApp} — ${ws.frontWin}" aria-label="Front app: ${ws.frontApp}">
          <span data-rail-app-icon>${appIconFor(ws, 16)}</span>
          <span class="rr-app-name" data-rail-app-name>${ws.frontApp}</span>
          <span class="rr-app-tooltip" role="tooltip" data-rail-app-tooltip><strong>${ws.frontApp}</strong><span>${ws.frontWin}</span></span>
        </button>
        <div class="rr-lower">
          <div class="rr-tray">
            <button type="button" class="nbar-reading rr-ring-btn" data-panel="cpu" aria-expanded="false" aria-label="CPU 23%">
              <span class="rr-ring-wrap">
                ${ICONS.ring(23, "var(--t-acc)", 24, 2)}
                <span class="rr-ring-ico" style="color:var(--t-acc);">${ICONS.cpu(10)}</span>
              </span>
              <span class="rr-ring-val">23%</span>
            </button>
            <button type="button" class="nbar-reading rr-ring-btn" data-panel="memory" aria-expanded="false" aria-label="Memory 61%">
              <span class="rr-ring-wrap">
                ${ICONS.ring(61, "var(--t-cyan)", 24, 2)}
                <span class="rr-ring-ico" style="color:var(--t-cyan);">${ICONS.memory(10)}</span>
              </span>
              <span class="rr-ring-val">61%</span>
            </button>
            <button type="button" class="nbar-reading rr-ring-btn" data-panel="volume" aria-expanded="false" aria-label="Volume ${currentVolume}%">
              <span class="rr-ring-wrap">
                ${ICONS.ring(currentVolume, "var(--t-amber)", 24, 2, 'data-vol-ring')}
                <span class="rr-ring-ico" style="color:var(--t-amber);">${ICONS.volume(10)}</span>
              </span>
              <span class="rr-ring-val" data-vol-val>${currentVolume}%</span>
            </button>
          </div>
          <button type="button" class="nbar-reading rr-clock" data-panel="clock" aria-expanded="false" aria-label="Monday 14 December 09:41">
            <span class="rr-hh">09</span>
            <span class="rr-mm">41</span>
            <span class="rr-day">Mon 14</span>
          </button>
        </div>
      </div>`;
  }

  // Bespoke theme-adapted Popover Panels
  function renderPopoverHTML(design, kind, isRail, ws) {
    const isRingPanel = design.id === "gemini-rail-riced" || design.id === "gemini-strip-riced";
    const ringSize = design.id === "gemini-rail-riced" ? 56 : 44;
    const ringStroke = design.id === "gemini-rail-riced" ? 4 : 3;
    const cls = `bar-popover${isRail ? " is-rail" : ""}`;
    const attrs = `class="${cls}" data-panel-theme="${design.id}" data-panel-kind="${kind}" role="dialog"`;

    if (kind === "app") {
      return `
        <div ${attrs} aria-label="Front application">
          <div class="pop-head">
            <span class="pop-title">${ws.frontApp}</span>
            <div style="display:flex;align-items:center;gap:6px;">
              <span class="pop-badge">WS ${ws.id}</span>
              <button type="button" class="pop-close" data-close-pop aria-label="Close panel">${ICONS.close(12)}</button>
            </div>
          </div>
          <div class="pop-row"><span class="pop-muted">Window</span><span>${ws.frontWin}</span></div>
          <div class="pop-row"><span class="pop-muted">Workspace</span><span>${ws.id} · ${ws.name}</span></div>
          <div class="pop-row"><span class="pop-muted">Windows open</span><span>${ws.windows.length}</span></div>
        </div>`;
    }

    if (kind === "cpu") {
      const hero = isRingPanel
        ? `
          <div class="pop-ring-hero">
            <div class="pop-ring-wrap">
              ${ICONS.ring(23, "var(--p-accent)", ringSize, ringStroke)}
              <span class="pop-ring-center">23%</span>
            </div>
            <div class="pop-ring-meta">
              <strong style="font-size:13px;">Apple M3 Pro · 12 cores</strong>
              <span class="pop-ring-sub">Load avg 1.42 · 41 °C</span>
            </div>
          </div>`
        : `
          <svg width="100%" height="44" viewBox="0 0 240 44" fill="none" aria-hidden="true" style="margin-bottom:8px;">
            <path d="M0 36 L24 31 L48 34 L72 24 L96 27 L120 19 L144 26 L168 29 L192 22 L216 27 L240 30 L240 44 L0 44 Z" fill="var(--p-accent)" fill-opacity="0.16"/>
            <path d="M0 36 L24 31 L48 34 L72 24 L96 27 L120 19 L144 26 L168 29 L192 22 L216 27 L240 30" stroke="var(--p-accent)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
          </svg>`;
      return `
        <div ${attrs} aria-label="CPU details">
          <div class="pop-head">
            <span class="pop-title">CPU Usage</span>
            <div style="display:flex;align-items:center;gap:6px;">
              <span class="pop-badge">23%</span>
              <button type="button" class="pop-close" data-close-pop aria-label="Close panel">${ICONS.close(12)}</button>
            </div>
          </div>
          ${hero}
          <div class="pop-row"><span class="pop-muted">Ghostty</span><span>11.4%</span></div>
          <div class="pop-row"><span class="pop-muted">rust-analyzer</span><span>7.2%</span></div>
          <div class="pop-row"><span class="pop-muted">Arc Helper</span><span>4.4%</span></div>
        </div>`;
    }

    if (kind === "memory") {
      const hero = isRingPanel
        ? `
          <div class="pop-ring-hero">
            <div class="pop-ring-wrap">
              ${ICONS.ring(61, "var(--p-accent)", ringSize, ringStroke)}
              <span class="pop-ring-center">61%</span>
            </div>
            <div class="pop-ring-meta">
              <strong style="font-size:13px;">9.8 of 16 GB used</strong>
              <span class="pop-ring-sub">Swap 0 B · Normal pressure</span>
            </div>
          </div>`
        : `<div class="pop-bar-track"><div class="pop-bar-fill" style="width:61%;"></div></div>`;
      return `
        <div ${attrs} aria-label="Memory details">
          <div class="pop-head">
            <span class="pop-title">Memory</span>
            <div style="display:flex;align-items:center;gap:6px;">
              <span class="pop-badge">9.8 / 16 GB</span>
              <button type="button" class="pop-close" data-close-pop aria-label="Close panel">${ICONS.close(12)}</button>
            </div>
          </div>
          ${hero}
          <div class="pop-row"><span class="pop-muted">Apps</span><span>5.9 GB</span></div>
          <div class="pop-row"><span class="pop-muted">Wired</span><span>2.1 GB</span></div>
          <div class="pop-row"><span class="pop-muted">Compressed</span><span>1.8 GB</span></div>
          <div class="pop-row"><span class="pop-muted">Pressure</span><span class="pop-ok">Normal · 61%</span></div>
        </div>`;
    }

    if (kind === "battery") {
      return `
        <div ${attrs} aria-label="Battery details">
          <div class="pop-head">
            <span class="pop-title">Battery</span>
            <div style="display:flex;align-items:center;gap:6px;">
              <span class="pop-badge">84% · Charging</span>
              <button type="button" class="pop-close" data-close-pop aria-label="Close panel">${ICONS.close(12)}</button>
            </div>
          </div>
          <div class="pop-bar-track"><div class="pop-bar-fill" style="width:84%;"></div></div>
          <div class="pop-row"><span class="pop-muted">Time to full</span><span>24 min</span></div>
          <div class="pop-row"><span class="pop-muted">Max capacity</span><span>97% (142 cycles)</span></div>
          <div class="pop-row"><span class="pop-muted">Condition</span><span>Normal · 31 °C</span></div>
        </div>`;
    }

    if (kind === "volume") {
      const hero = isRingPanel
        ? `
          <div class="pop-ring-hero">
            <div class="pop-ring-wrap">
              ${ICONS.ring(currentVolume, "var(--p-accent)", ringSize, ringStroke, 'data-vol-ring')}
              <span class="pop-ring-center" data-vol-val>${currentVolume}%</span>
            </div>
            <div class="pop-ring-meta">
              <strong style="font-size:13px;">Studio Display</strong>
              <span class="pop-ring-sub">Built-in 6-speaker array</span>
            </div>
          </div>`
        : "";
      return `
        <div ${attrs} aria-label="Sound output">
          <div class="pop-head">
            <span class="pop-title">Sound</span>
            <div style="display:flex;align-items:center;gap:6px;">
              <span class="pop-badge" data-vol-val>${currentVolume}%</span>
              <button type="button" class="pop-close" data-close-pop aria-label="Close panel">${ICONS.close(12)}</button>
            </div>
          </div>
          ${hero}
          <input class="pop-slider" type="range" min="0" max="100" value="${currentVolume}" style="--slider-pct:${currentVolume}%;" data-vol-slider aria-label="Volume level" />
          <div class="pop-row"><span class="pop-muted">Output</span><span>Studio Display</span></div>
          <div class="pop-row"><span class="pop-muted">Also available</span><span>AirPods Pro</span></div>
        </div>`;
    }

    if (kind === "ai") {
      return `
        <div ${attrs} aria-label="AI usage details">
          <div class="pop-head">
            <span class="pop-title">AI Usage · Claude</span>
            <div style="display:flex;align-items:center;gap:6px;">
              <span class="pop-badge">42% used</span>
              <button type="button" class="pop-close" data-close-pop aria-label="Close panel">${ICONS.close(12)}</button>
            </div>
          </div>
          <div class="pop-row"><span class="pop-muted">5-hour session limit</span><span>42%</span></div>
          <div class="pop-bar-track">
            <div class="pop-bar-fill" style="width:42%;"></div>
            <span class="pop-pace-tick" style="left:57%;" title="Even pace marker"></span>
          </div>
          <div class="pop-row"><span class="pop-muted">Resets in</span><span>2 h 10 min</span></div>
          <div class="pop-row"><span class="pop-muted">Pace</span><span class="pop-ok">Under even pace</span></div>
        </div>`;
    }

    // Clock panel: December 2026 (Mon 14 Dec highlighted)
    const days = [
      { n: 30, dim: true }, { n: 1 }, { n: 2 }, { n: 3 }, { n: 4 }, { n: 5 }, { n: 6 },
      { n: 7 }, { n: 8 }, { n: 9 }, { n: 10 }, { n: 11 }, { n: 12 }, { n: 13 },
      { n: 14, today: true }, { n: 15 }, { n: 16 }, { n: 17 }, { n: 18 }, { n: 19 }, { n: 20 },
      { n: 21 }, { n: 22 }, { n: 23 }, { n: 24 }, { n: 25 }, { n: 26 }, { n: 27 }
    ];
    return `
      <div ${attrs} aria-label="Calendar">
        <div class="pop-head">
          <span class="pop-title">December 2026</span>
          <div style="display:flex;align-items:center;gap:6px;">
            <span class="pop-badge">W51</span>
            <button type="button" class="pop-close" data-close-pop aria-label="Close panel">${ICONS.close(12)}</button>
          </div>
        </div>
        <div style="font-size:12px;color:var(--p-ink-m);margin-bottom:4px;">Monday, 14 December · 09:41</div>
        <div class="pop-cal-grid">
          <span class="pop-cal-dow">M</span><span class="pop-cal-dow">T</span><span class="pop-cal-dow">W</span><span class="pop-cal-dow">T</span><span class="pop-cal-dow">F</span><span class="pop-cal-dow">S</span><span class="pop-cal-dow">S</span>
          ${days.map((d) => `<span class="pop-cal-day${d.today ? " is-today" : ""}${d.dim ? " is-dim" : ""}">${d.n}</span>`).join("")}
        </div>
      </div>`;
  }

  // Secondary Nimble variants strip (Live buttons, Dark & Light wallpapers, full Side capsules)
  function renderNimbleVariantsHTML(design, state) {
    const ws = WORKSPACES[state.activeWs - 1];
    return `
      <div class="nimble-variants-grid">
        <div class="nimble-variant-box">
          <div class="nimble-variant-split">
            <div class="nimble-variant-half wp-dark">
              <div class="nbar" data-theme="${design.id}" data-scope="variant-nonotch-dark" style="display:block;padding:0;min-height:0;">
                <div class="nimble-nonotch-stage">${renderNimbleNoNotchTab(design, state.activeWs)}</div>
              </div>
              <span class="nimble-variant-label">No-notch tab · Dark</span>
            </div>
            <div class="nimble-variant-half wp-light">
              <div class="nbar" data-theme="${design.id}" data-scope="variant-nonotch-light" style="display:block;padding:0;min-height:0;">
                <div class="nimble-nonotch-stage">${renderNimbleNoNotchTab(design, state.activeWs)}</div>
              </div>
              <span class="nimble-variant-label">No-notch tab · Light</span>
            </div>
          </div>
        </div>

        <div class="nimble-variant-box">
          <div class="nimble-variant-split">
            <div class="nimble-variant-half wp-dark">
              <div class="nbar" data-theme="${design.id}" data-scope="variant-side-dark" style="display:block;padding:0;min-height:0;">
                <div class="nimble-side-preview">
                  <div class="nimble-side-col">${renderNimbleSideColumn(design, ws)}</div>
                  <div class="nimble-side-tab-slot">${renderNimbleNoNotchTab(design, state.activeWs)}</div>
                </div>
              </div>
              <span class="nimble-variant-label">Side mode · Dark</span>
            </div>
            <div class="nimble-variant-half wp-light">
              <div class="nbar" data-theme="${design.id}" data-scope="variant-side-light" style="display:block;padding:0;min-height:0;">
                <div class="nimble-side-preview">
                  <div class="nimble-side-col">${renderNimbleSideColumn(design, ws)}</div>
                  <div class="nimble-side-tab-slot">${renderNimbleNoNotchTab(design, state.activeWs)}</div>
                </div>
              </div>
              <span class="nimble-variant-label">Side mode · Light</span>
            </div>
          </div>
        </div>
      </div>`;
  }

  // Render desktop tiled windows for the active workspace
  function renderDesktopWindowsHTML(ws, extraClass = "") {
    if (ws.windows.length === 0) {
      return `
        <div class="desktop-windows-layer layout-empty${extraClass}">
          <div class="empty-ws-badge">
            ${ICONS.desktop(18)}
            <span>Workspace 5 · Music — No open windows</span>
          </div>
        </div>`;
    }
    return `
      <div class="desktop-windows-layer ${ws.layout}${extraClass}">
        ${ws.windows.map((w) => `
          <div class="sim-win${w.focused ? " is-focused" : ""}">
            <div class="sim-win-head">
              <div class="sim-dots" aria-hidden="true"><span></span><span></span><span></span></div>
              <span class="sim-win-title">${w.title}</span>
            </div>
            <div class="sim-win-body">${w.lines.map((l) => `<div>${l || "&nbsp;"}</div>`).join("")}</div>
          </div>`).join("")}
      </div>`;
  }

  // Render desktop bar (supports Nimble's Notched / No-notch / Side live modes)
  function renderDesktopBarHTML(design, state) {
    if (design.layoutKey === "nimble" && state.nimbleMode === "nonotch") {
      return renderBarHTML(design, state, "desktop", "nonotch");
    }
    if (design.layoutKey === "nimble" && state.nimbleMode === "side") {
      const ws = WORKSPACES[state.activeWs - 1];
      return `
        <div class="nbar nimble-desktop-side-shell" data-theme="${design.id}" data-scope="desktop">
          <div class="nimble-desktop-side-top">
            ${renderNimbleNoNotchTab(design, state.activeWs)}
          </div>
          <div class="nimble-desktop-side-rail">
            <div style="display:flex;flex-direction:column;gap:8px;">
              ${renderNimbleSideColumn(design, ws)}
            </div>
          </div>
        </div>`;
    }
    return renderBarHTML(design, state, "desktop", "notched");
  }

  // Render full design card
  function renderDesignCard(design) {
    const el = document.getElementById(design.id);
    if (!el) return;
    if (activePopoverEntry && activePopoverEntry.design.id === design.id) {
      activePopoverEntry = null;
    }
    const state = getState(design.id);
    const ws = WORKSPACES[state.activeWs - 1];
    const isRail = design.layoutKey === "rail";
    const isPill = design.layoutKey === "pill";
    const isStrip = design.layoutKey === "strip";
    const isNimble = design.layoutKey === "nimble";
    const isWide = !isPill && !isRail;
    const isEdgeFrame = isStrip || isRail;
    const reserve = isNimble && state.nimbleMode === "side" ? "left-nimble-side" : design.reserve;
    const showNotch = isNimble && state.nimbleMode === "notched";
    const baseW = showNotch ? 1512 : 1440;
    const baseH = showNotch ? 982 : 900;

    const notchOverlay = isNimble
      ? `<div class="closeup-notch-hardware" aria-hidden="true"><span class="macbook-camera-lens"></span></div>`
      : "";

    const closeupHTML = isRail
      ? `
        <div class="rail-closeup-grid">
          <div class="rail-closeup-card is-edge-frame" data-popover-host="rail-dark">
            <div class="rail-closeup-clip wp-dark">
              ${renderBarHTML(design, state, "closeup-dark")}
              <div class="rail-cropped-window">
                <div class="rail-win-bar">${appIconFor(ws, 12)} <span>${ws.frontApp} — ${ws.frontWin}</span></div>
                <div class="rail-win-body">
                  <div><span class="code-acc">~/nimble</span> <span class="code-ok">main</span></div>
                  <div><span class="code-dim">❯</span> cargo test</div>
                  <div class="code-ok">ok. 84 passed</div>
                  <div style="margin-top:8px;" class="code-dim">Rail: 1:1 scale</div>
                  <div class="code-dim">Dark wallpaper</div>
                </div>
              </div>
              <span class="closeup-tag">Dark · 1:1</span>
            </div>
          </div>
          <div class="rail-closeup-card is-edge-frame" data-popover-host="rail-light">
            <div class="rail-closeup-clip wp-light">
              ${renderBarHTML(design, state, "closeup-light")}
              <div class="rail-cropped-window">
                <div class="rail-win-bar">${appIconFor(ws, 12)} <span>${ws.frontApp} — ${ws.frontWin}</span></div>
                <div class="rail-win-body">
                  <div><span class="code-acc">~/nimble</span> <span class="code-ok">main</span></div>
                  <div><span class="code-dim">❯</span> cargo test</div>
                  <div class="code-ok">ok. 84 passed</div>
                  <div style="margin-top:8px;" class="code-dim">Rail: 1:1 scale</div>
                  <div class="code-dim">Light wallpaper</div>
                </div>
              </div>
              <span class="closeup-tag">Light · 1:1</span>
            </div>
          </div>
        </div>`
      : `
        <div class="closeup-pair">
          <div class="closeup-frame${isEdgeFrame ? " is-edge-frame" : ""}">
            <div class="closeup-bg wp-dark" data-popover-host="closeup-dark">
              <div class="closeup-scroll${isWide ? " is-scrollable" : ""}" data-center-scroll="${isNimble ? "true" : "false"}">
                <div class="closeup-stage${isPill ? " is-centered" : ""}${design.layoutKey === "card" ? " is-card-stage" : ""}">
                  ${notchOverlay}
                  ${renderBarHTML(design, state, "closeup-dark", "notched")}
                </div>
              </div>
              <span class="closeup-tag">Dark wallpaper · 1:1</span>
            </div>
          </div>
          <div class="closeup-frame${isEdgeFrame ? " is-edge-frame" : ""}">
            <div class="closeup-bg wp-light" data-popover-host="closeup-light">
              <div class="closeup-scroll${isWide ? " is-scrollable" : ""}" data-center-scroll="${isNimble ? "true" : "false"}">
                <div class="closeup-stage${isPill ? " is-centered" : ""}${design.layoutKey === "card" ? " is-card-stage" : ""}">
                  ${notchOverlay}
                  ${renderBarHTML(design, state, "closeup-light", "notched")}
                </div>
              </div>
              <span class="closeup-tag">Light wallpaper · 1:1</span>
            </div>
          </div>
        </div>
        ${isNimble ? renderNimbleVariantsHTML(design, state) : ""}`;

    el.innerHTML = `
      <header class="design-header">
        <div class="design-title-block">
          <div class="design-badges">
            <span class="badge badge-layout">${design.layout}</span>
            <span class="badge ${design.tier === "Minimal" ? "badge-minimal" : "badge-riced"}">${design.tier}</span>
            <span class="badge badge-id">#${design.id}</span>
          </div>
          <h3 class="design-name">${design.name}</h3>
          <p class="design-pitch">${design.pitch}</p>
          <p class="design-for"><strong>For:</strong> ${design.audience}</p>
        </div>

        <div class="design-controls">
          ${isNimble ? `
            <div class="pill-toggle" role="group" aria-label="Nimble display variant">
              <button type="button" data-nimble-mode="notched" aria-pressed="${state.nimbleMode === "notched"}">Notch</button>
              <button type="button" data-nimble-mode="nonotch" aria-pressed="${state.nimbleMode === "nonotch"}">No-notch</button>
              <button type="button" data-nimble-mode="side" aria-pressed="${state.nimbleMode === "side"}">Side</button>
            </div>` : ""}
          <div class="pill-toggle" role="group" aria-label="Desktop scene wallpaper">
            <button type="button" data-scene-wp="dark" aria-pressed="${state.sceneWp === "dark"}">Dark</button>
            <button type="button" data-scene-wp="light" aria-pressed="${state.sceneWp === "light"}">Light</button>
          </div>
        </div>
      </header>

      <div class="design-closeup-block">
        <div class="sub-label-row">
          <span class="sub-label">01 · Close-up at 1:1 real size (Dark &amp; Light)</span>
          <span class="sub-hint">Tap workspaces or readings${isWide ? '<span class="mobile-scroll-note"> · Swipe bar horizontally</span>' : ""}</span>
        </div>
        ${closeupHTML}
      </div>

      <div class="design-scene-block">
        <div class="sub-label-row">
          <span class="sub-label">02 · Desktop scene (${showNotch ? "1512 × 982 MacBook with notch" : "1440 × 900 display"})</span>
          <span class="sub-hint">Workspace ${ws.id} · ${ws.name} (${ws.frontApp})</span>
        </div>
        <div class="desktop-viewport" data-base-w="${baseW}" data-base-h="${baseH}">
          <div class="desktop-scaler">
            <div class="desktop-display${showNotch ? " is-macbook" : ""} wp-${state.sceneWp}" data-reserve="${reserve}" data-popover-host="desktop" style="--ws-dur:${design.wsDur}ms;--ws-slide:${design.wsSlide}px;">
              ${showNotch ? `<div class="macbook-camera-hardware" aria-hidden="true"><span class="macbook-camera-lens"></span></div>` : ""}
              <div class="desktop-windows-host" style="position:absolute;inset:0;">
                ${renderDesktopWindowsHTML(ws)}
              </div>
              <div style="position:absolute;${isRail || (isNimble && state.nimbleMode === "side") ? "top:0;bottom:0;left:0;right:0;pointer-events:none;" : "top:0;left:0;right:0;"}z-index:25;">
                ${isRail ? `<div style="height:100%;pointer-events:auto;display:inline-flex;">${renderDesktopBarHTML(design, state)}</div>` : renderDesktopBarHTML(design, state)}
              </div>
            </div>
          </div>
        </div>
      </div>

      <div class="design-spec-block">
        <div class="sub-label-row">
          <span class="sub-label">03 · Nimble preset specification</span>
        </div>
        <div class="spec-grid">
          <div class="spec-cell"><span class="spec-k">Thickness &amp; Margin</span><span class="spec-v">${design.spec.geometry}</span></div>
          <div class="spec-cell"><span class="spec-k">Corner Radius</span><span class="spec-v">${design.spec.radius}</span></div>
          <div class="spec-cell"><span class="spec-k">Material &amp; Backdrop</span><span class="spec-v">${design.spec.material}</span></div>
          <div class="spec-cell"><span class="spec-k">Palette (Dark / Light)</span><span class="spec-v">${design.spec.palette}</span></div>
          <div class="spec-cell"><span class="spec-k">Typography</span><span class="spec-v">${design.spec.type}</span></div>
          <div class="spec-cell"><span class="spec-k">Workspace Markers</span><span class="spec-v">${design.spec.markers}</span></div>
          <div class="spec-cell is-full"><span class="spec-k">Motion Profile</span><span class="spec-v">${design.spec.motion}</span></div>
          <div class="spec-cell is-full">
            <span class="spec-k">New preset.ts fields needed</span>
            <span class="spec-v">${design.spec.newFields.map((f) => `<code class="spec-code">${f}</code>`).join("")}</span>
          </div>
        </div>
      </div>
    `;

    positionIndicatorsInCard(el, true);
    snapPillWidths(el);
    scaleDesktopViewport(el);
    centerNimbleScrolls(el, { force: true });
    animateRingsIn(el);
  }

  // Track user-initiated horizontal scroll so resizes never yank the reader back
  const autoScrollingSet = new WeakSet();
  let lastViewportWidth = document.documentElement.clientWidth;

  // Snap fit-to-content Aperture pill width up to an even whole pixel so contents sit on .00 px
  function snapPillWidths(root = document) {
    root.querySelectorAll(".pm-pill").forEach((pill) => {
      pill.style.width = "";
      const w = pill.getBoundingClientRect().width;
      if (w > 0) {
        const evenW = Math.ceil(w / 2) * 2;
        pill.style.width = `${evenW}px`;
      }
    });
  }

  // Center Nimble notch buttons (1..5) in horizontally scrollable close-ups without overriding user scroll
  function centerNimbleScrolls(root = document, { force = false } = {}) {
    root.querySelectorAll('.closeup-scroll[data-center-scroll="true"]').forEach((sc) => {
      if (!force && sc.dataset.userScrolled === "true") return;
      if (sc.scrollWidth <= sc.clientWidth + 4) return;
      const b1 = sc.querySelector('.nm-sleeve .nbar-ws-btn[data-ws="1"]');
      const b5 = sc.querySelector('.nm-sleeve .nbar-ws-btn[data-ws="5"]');
      let targetLeft;
      if (b1 && b5) {
        const scRect = sc.getBoundingClientRect();
        const r1 = b1.getBoundingClientRect();
        const r5 = b5.getBoundingClientRect();
        const spanCenter = ((r1.left - scRect.left) + sc.scrollLeft + (r5.right - scRect.left) + sc.scrollLeft) / 2;
        targetLeft = Math.round(Math.max(0, spanCenter - sc.clientWidth / 2));
      } else {
        targetLeft = Math.round((sc.scrollWidth - sc.clientWidth) / 2);
      }
      autoScrollingSet.add(sc);
      sc.scrollLeft = targetLeft;
      requestAnimationFrame(() => autoScrollingSet.delete(sc));
    });
  }

  // Animate circular SVG ring arcs in from 0 on first paint (300ms)
  function animateRingsIn(root) {
    if (window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const arcs = root.querySelectorAll(".ring-arc[data-ring-circ]");
    if (!arcs.length) return;
    arcs.forEach((circle) => {
      const circ = circle.getAttribute("data-ring-circ");
      circle.style.transition = "none";
      circle.setAttribute("stroke-dashoffset", circ);
    });
    requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        arcs.forEach((circle) => {
          circle.style.transition = "";
          circle.setAttribute("stroke-dashoffset", circle.getAttribute("data-ring-target"));
        });
      });
    });
  }

  // Precisely align sliding workspace indicators on whole pixels with 0px layout shift
  function positionIndicatorsInCard(cardEl, instant = false) {
    const tracks = cardEl.querySelectorAll(".nbar-ws-track[data-indicator]");
    tracks.forEach((track) => {
      const mode = track.getAttribute("data-indicator");
      const indicator = track.querySelector(".nbar-ws-indicator");
      const activeBtn = track.querySelector('.nbar-ws-btn[aria-current="true"]');
      if (!indicator || !activeBtn) return;

      if (instant) {
        indicator.style.transition = "none";
      } else {
        indicator.style.transition = "";
      }

      if (mode === "x") {
        indicator.style.width = `${activeBtn.offsetWidth}px`;
        indicator.style.transform = `translateX(${activeBtn.offsetLeft}px)`;
      } else if (mode === "x-inset") {
        // 2px narrower than slot, centred (+1px each side)
        indicator.style.width = `${activeBtn.offsetWidth - 2}px`;
        indicator.style.transform = `translateX(${activeBtn.offsetLeft + 1}px)`;
      } else if (mode === "x-inset-2") {
        // 4px narrower than slot, centred (+2px each side, e.g., 22px disc inside 26px slot)
        indicator.style.width = `${activeBtn.offsetWidth - 4}px`;
        indicator.style.transform = `translateX(${activeBtn.offsetLeft + 2}px)`;
      } else if (mode === "x-bar") {
        const w = 14;
        const left = Math.round(activeBtn.offsetLeft + (activeBtn.offsetWidth - w) / 2);
        indicator.style.width = `${w}px`;
        indicator.style.transform = `translateX(${left}px)`;
      } else if (mode === "x-bar-12") {
        const w = 12;
        const left = Math.round(activeBtn.offsetLeft + (activeBtn.offsetWidth - w) / 2);
        indicator.style.width = `${w}px`;
        indicator.style.transform = `translateX(${left}px)`;
      } else if (mode === "y-full") {
        indicator.style.height = `${activeBtn.offsetHeight}px`;
        indicator.style.transform = `translateY(${activeBtn.offsetTop}px)`;
      } else if (mode === "y-tile") {
        const top = Math.round(activeBtn.offsetTop + (activeBtn.offsetHeight - 24) / 2);
        indicator.style.transform = `translateY(${top}px)`;
      }

      if (instant) {
        void indicator.offsetWidth;
        indicator.style.transition = "";
      }
    });
  }

  // Non-destructive trigger-anchored popover management (preserves keyboard focus + closing motion)
  function closeActivePopover({ restoreFocus = false, instant = false } = {}) {
    if (!activePopoverEntry) return;
    const entry = activePopoverEntry;
    activePopoverEntry = null;

    if (entry.triggerBtn) {
      entry.triggerBtn.setAttribute("aria-expanded", "false");
      entry.triggerBtn.removeAttribute("aria-controls");
    }
    if (restoreFocus && entry.triggerBtn && document.contains(entry.triggerBtn)) {
      entry.triggerBtn.focus({ preventScroll: true });
    }

    const finalize = () => {
      if (entry.popoverEl.parentNode) entry.popoverEl.remove();
      if (entry.frameEl && !entry.frameEl.querySelector(".bar-popover")) {
        entry.frameEl.classList.remove("has-open-popover");
      }
    };

    const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (instant || reduced) {
      finalize();
      return;
    }

    entry.popoverEl.removeAttribute("id");
    entry.popoverEl.classList.add("is-closing");
    entry.popoverEl.addEventListener("animationend", finalize, { once: true });
    setTimeout(finalize, 180);
  }

  function positionPopover(design, hostEl, nbarEl, triggerBtn, popoverEl, isRail) {
    const isDesktop = hostEl.getAttribute("data-popover-host") === "desktop";
    let scale = 1;
    if (isDesktop) {
      const vp = hostEl.closest(".desktop-viewport");
      const baseW = Number(vp?.getAttribute("data-base-w")) || 1440;
      if (vp && vp.clientWidth) scale = vp.clientWidth / baseW;
    }

    const hostRect = hostEl.getBoundingClientRect();
    const trigRect = triggerBtn.getBoundingClientRect();
    const barRect = nbarEl.getBoundingClientRect();
    const hostW = hostRect.width / scale;
    const hostH = hostRect.height / scale;

    const isPill = design.layoutKey === "pill";
    if (isPill) {
      const pillEl = nbarEl.querySelector(".pm-pill, .pr-pill") || nbarEl;
      const pillRect = pillEl.getBoundingClientRect();
      const pillW = Math.round(pillRect.width / scale);
      const panelW = Math.min(pillW, Math.round(hostW - 16));
      popoverEl.style.width = `${panelW}px`;
      const pillCenterX = ((pillRect.left - hostRect.left) + pillRect.width / 2) / scale;
      const left = Math.round(Math.max(8, Math.min(hostW - panelW - 8, pillCenterX - panelW / 2)));
      const top = Math.round(((pillRect.bottom - hostRect.top) / scale) + design.panelGap);
      popoverEl.style.left = `${left}px`;
      popoverEl.style.top = `${top}px`;
      popoverEl.style.transformOrigin = "top center";
      return;
    }

    if (isRail) {
      const railW = Math.round(barRect.width / scale);
      const gap = design.panelGap;
      const maxAvailW = Math.max(180, Math.round(hostW - railW - gap - 8));
      const desiredW = Math.min(260, maxAvailW);
      popoverEl.style.width = `${desiredW}px`;
      const panelH = popoverEl.offsetHeight;
      const trigCenterY = ((trigRect.top - hostRect.top) + trigRect.height / 2) / scale;
      const rawTop = trigCenterY - panelH / 2;
      const clampedTop = Math.round(Math.max(8, Math.min(hostH - panelH - 8, rawTop)));
      const left = Math.round(((barRect.right - hostRect.left) / scale) + gap);
      popoverEl.style.left = `${left}px`;
      popoverEl.style.top = `${clampedTop}px`;
      const originY = Math.round(Math.max(12, Math.min(panelH - 12, trigCenterY - clampedTop)));
      popoverEl.style.transformOrigin = `0px ${originY}px`;
      return;
    }

    // Horizontal bar (Nimble, Strip, Card, Islands) — anchored directly under tapped capsule
    const panelW = Math.min(popoverEl.offsetWidth || 268, Math.round(hostW - 16));
    popoverEl.style.width = `${panelW}px`;
    const trigCenterX = ((trigRect.left - hostRect.left) + trigRect.width / 2) / scale;
    const rawLeft = trigCenterX - panelW / 2;
    const clampedLeft = Math.round(Math.max(8, Math.min(hostW - panelW - 8, rawLeft)));
    const anchorEl = triggerBtn.closest(".nm-cap, .cm-surface, .ck-surface, .im-island, .ir-island") || nbarEl;
    const anchorRect = anchorEl.getBoundingClientRect();
    const top = Math.round(((anchorRect.bottom - hostRect.top) / scale) + design.panelGap);
    popoverEl.style.left = `${clampedLeft}px`;
    popoverEl.style.top = `${top}px`;
    const originX = Math.round(Math.max(16, Math.min(panelW - 16, trigCenterX - clampedLeft)));
    popoverEl.style.transformOrigin = `${originX}px 0px`;
  }

  function getPopoverFocusables(popoverEl) {
    return Array.from(
      popoverEl.querySelectorAll('input:not([disabled]), button:not([disabled]), [tabindex]:not([tabindex="-1"])')
    );
  }

  function togglePopover(design, cardEl, triggerBtn, kind, { fromKeyboard = false } = {}) {
    const nbarEl = triggerBtn.closest(".nbar");
    if (!nbarEl) return;
    const scope = nbarEl.getAttribute("data-scope") || "closeup-dark";

    const same = activePopoverEntry
      && activePopoverEntry.design.id === design.id
      && activePopoverEntry.scope === scope
      && activePopoverEntry.kind === kind;

    if (same) {
      closeActivePopover({ restoreFocus: true });
      return;
    }

    // Close any open panel instantly before opening the next
    if (activePopoverEntry) {
      closeActivePopover({ restoreFocus: false, instant: true });
    }

    const hostEl = triggerBtn.closest("[data-popover-host]") || triggerBtn.closest(".nimble-variant-half");
    if (!hostEl) return;

    const isSideVariant = Boolean(triggerBtn.closest(".nimble-side-col, .nimble-desktop-side-rail"));
    const isRail = design.layoutKey === "rail" || isSideVariant;
    const frameEl = hostEl.closest(".closeup-frame, .rail-closeup-card, .nimble-variant-box");
    const state = getState(design.id);
    const ws = WORKSPACES[state.activeWs - 1];

    const wrapper = document.createElement("div");
    wrapper.innerHTML = renderPopoverHTML(design, kind, isRail, ws).trim();
    const popoverEl = wrapper.firstElementChild;
    if (!popoverEl) return;

    const popId = `popover-${design.id}-${scope}-${kind}`;
    popoverEl.id = popId;

    // Ensure light/dark class applies inside rail-closeup-card (clip holds wp-*, card needs it too for popover styling)
    if (hostEl.classList.contains("rail-closeup-card")) {
      const clip = hostEl.querySelector(".rail-closeup-clip");
      const isLight = clip && clip.classList.contains("wp-light");
      hostEl.classList.toggle("wp-light", Boolean(isLight));
      hostEl.classList.toggle("wp-dark", !isLight);
    }

    if (frameEl) frameEl.classList.add("has-open-popover");
    hostEl.appendChild(popoverEl);
    triggerBtn.setAttribute("aria-expanded", "true");
    triggerBtn.setAttribute("aria-controls", popId);

    const anchorBar = isSideVariant ? triggerBtn.closest(".nm-side-cap") || nbarEl : nbarEl;
    positionPopover(design, hostEl, anchorBar, triggerBtn, popoverEl, isRail);
    animateRingsIn(popoverEl);

    activePopoverEntry = {
      design,
      cardEl,
      hostEl,
      anchorBar,
      popoverEl,
      triggerBtn,
      scope,
      kind,
      isRail,
      frameEl
    };

    if (fromKeyboard) {
      const focusables = getPopoverFocusables(popoverEl);
      if (focusables[0]) focusables[0].focus({ preventScroll: true });
    }
  }

  // Smooth workspace switch with directional window crossfade/slide & zero DOM teardown on indicators
  function switchWorkspace(design, nextWsId) {
    const state = getState(design.id);
    if (state.activeWs === nextWsId) return;
    const prevWsId = state.activeWs;
    const dir = nextWsId > prevWsId ? 1 : -1;
    state.activeWs = nextWsId;

    const cardEl = document.getElementById(design.id);
    if (!cardEl) return;
    const ws = WORKSPACES[nextWsId - 1];

    // Update all workspace buttons across close-ups, variants, and desktop scene
    cardEl.querySelectorAll(".nbar-ws-btn[data-ws]").forEach((btn) => {
      const n = Number(btn.getAttribute("data-ws"));
      btn.setAttribute("aria-current", n === nextWsId ? "true" : "false");
    });

    // Update front app labels & icons
    cardEl.querySelectorAll(".nbar-front").forEach((el) => {
      const appEl = el.querySelector(".nbar-front-app");
      const winEl = el.querySelector(".nbar-front-win");
      const svgEl = el.querySelector("svg");
      if (appEl) appEl.textContent = ws.frontApp;
      if (winEl) winEl.textContent = ws.frontWin;
      if (svgEl) {
        const w = Number(svgEl.getAttribute("width") || 13);
        svgEl.outerHTML = appIconFor(ws, w);
      }
    });

    // Update Periwinkle Horizon's separate .nm-app-chip icon on every switch
    cardEl.querySelectorAll(".nm-app-chip").forEach((el) => {
      el.innerHTML = appIconFor(ws, 14);
    });

    // Update Nimble side-mode app icons
    cardEl.querySelectorAll("[data-side-app-icon]").forEach((el) => {
      el.innerHTML = appIconFor(ws, 16);
      const btn = el.closest("button");
      if (btn) {
        btn.setAttribute("title", `${ws.frontApp} — ${ws.frontWin}`);
        btn.setAttribute("aria-label", `Front app: ${ws.frontApp}`);
      }
    });

    // Update fixed-width active workspace name slots (0px layout shift)
    cardEl.querySelectorAll("[data-ws-name]").forEach((el) => {
      el.textContent = design.id === "gemini-nimble-riced" ? `${ws.id} ${ws.name}` : ws.name;
    });

    // Update rail app tile icon, label & hover tooltip
    cardEl.querySelectorAll(".rm-app-btn, .rr-app-tile").forEach((btn) => {
      btn.setAttribute("title", `${ws.frontApp} — ${ws.frontWin}`);
      btn.setAttribute("aria-label", `Front app: ${ws.frontApp}`);
      const ico = btn.querySelector("[data-rail-app-icon]");
      if (ico) ico.innerHTML = appIconFor(ws, 16);
      const nameEl = btn.querySelector("[data-rail-app-name]");
      if (nameEl) nameEl.textContent = ws.frontApp;
      const tipEl = btn.querySelector("[data-rail-app-tooltip]");
      if (tipEl) tipEl.innerHTML = `<strong>${ws.frontApp}</strong><span>${ws.frontWin}</span>`;
    });

    // Update rail cropped window title
    cardEl.querySelectorAll(".rail-win-bar").forEach((bar) => {
      bar.innerHTML = `${appIconFor(ws, 12)} <span>${ws.frontApp} — ${ws.frontWin}</span>`;
    });

    // Update open "app" panel if showing
    if (activePopoverEntry && activePopoverEntry.design.id === design.id && activePopoverEntry.kind === "app") {
      const parent = activePopoverEntry.popoverEl.parentNode;
      if (parent) {
        const tmp = document.createElement("div");
        tmp.innerHTML = renderPopoverHTML(design, "app", activePopoverEntry.isRail, ws).trim();
        const nextPop = tmp.firstElementChild;
        nextPop.style.left = activePopoverEntry.popoverEl.style.left;
        nextPop.style.top = activePopoverEntry.popoverEl.style.top;
        nextPop.style.width = activePopoverEntry.popoverEl.style.width;
        nextPop.style.animation = "none";
        activePopoverEntry.popoverEl.replaceWith(nextPop);
        activePopoverEntry.popoverEl = nextPop;
      }
    }

    // Update desktop scene caption and crossfade/slide windows in the direction of the switch
    const sceneHint = cardEl.querySelector(".design-scene-block .sub-hint");
    if (sceneHint) sceneHint.textContent = `Workspace ${ws.id} · ${ws.name} (${ws.frontApp})`;
    const winHost = cardEl.querySelector(".desktop-windows-host");
    if (winHost) {
      const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
      const prevLayer = winHost.querySelector(".desktop-windows-layer:not(.is-exiting)");
      if (reduced || !prevLayer) {
        winHost.innerHTML = renderDesktopWindowsHTML(ws);
      } else {
        winHost.style.setProperty("--switch-dir", String(dir));
        prevLayer.classList.add("is-exiting");
        const tmp = document.createElement("div");
        tmp.innerHTML = renderDesktopWindowsHTML(ws, " is-entering").trim();
        const nextLayer = tmp.firstElementChild;
        winHost.appendChild(nextLayer);
        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            nextLayer.classList.remove("is-entering");
          });
        });
        const cleanup = () => {
          if (prevLayer.parentNode) prevLayer.remove();
        };
        prevLayer.addEventListener("transitionend", cleanup, { once: true });
        setTimeout(cleanup, design.wsDur + 80);
      }
    }

    // Trigger periwinkle notch light-sweep on Periwinkle Horizon
    if (design.id === "gemini-nimble-riced") {
      cardEl.querySelectorAll(".nm-sweep-beam").forEach((beam) => {
        beam.classList.remove("is-sweeping");
        void beam.offsetWidth;
        beam.classList.add("is-sweeping");
      });
    }

    // Animate all sliding workspace indicators in sync
    positionIndicatorsInCard(cardEl, false);
  }

  // Scale exact 1440x900 / 1512x982 desktop displays to fit card width cleanly
  function scaleDesktopViewport(root = document) {
    root.querySelectorAll(".desktop-viewport").forEach((vp) => {
      const baseW = Number(vp.getAttribute("data-base-w")) || 1440;
      const baseH = Number(vp.getAttribute("data-base-h")) || 900;
      const width = vp.clientWidth;
      if (!width) return;
      const scale = width / baseW;
      const scaler = vp.querySelector(".desktop-scaler");
      if (scaler) {
        scaler.style.width = `${baseW}px`;
        scaler.style.height = `${baseH}px`;
        scaler.style.transform = `scale(${scale})`;
      }
      vp.style.height = `${Math.round(baseH * scale)}px`;
    });
  }

  // Non-destructive scene wallpaper update (preserves close-up scroll positions and focus)
  function updateSceneWallpaper(design, nextWp) {
    const state = getState(design.id);
    state.sceneWp = nextWp;
    const cardEl = document.getElementById(design.id);
    if (!cardEl) return;
    if (activePopoverEntry && activePopoverEntry.design.id === design.id && activePopoverEntry.scope === "desktop") {
      closeActivePopover({ instant: true });
    }
    cardEl.querySelectorAll("[data-scene-wp]").forEach((btn) => {
      btn.setAttribute("aria-pressed", String(btn.getAttribute("data-scene-wp") === nextWp));
    });
    const display = cardEl.querySelector(".desktop-display");
    if (display) {
      display.classList.toggle("wp-dark", nextWp === "dark");
      display.classList.toggle("wp-light", nextWp === "light");
    }
  }

  // Non-destructive Nimble mode switch (re-renders only the desktop scene block, keeping close-ups & scroll intact)
  function updateNimbleMode(design, nextMode) {
    const state = getState(design.id);
    if (state.nimbleMode === nextMode) return;
    state.nimbleMode = nextMode;
    const cardEl = document.getElementById(design.id);
    if (!cardEl) return;
    if (activePopoverEntry && activePopoverEntry.design.id === design.id && activePopoverEntry.scope === "desktop") {
      closeActivePopover({ instant: true });
    }
    cardEl.querySelectorAll("[data-nimble-mode]").forEach((btn) => {
      btn.setAttribute("aria-pressed", String(btn.getAttribute("data-nimble-mode") === nextMode));
    });
    const sceneBlock = cardEl.querySelector(".design-scene-block");
    if (!sceneBlock) return;
    const ws = WORKSPACES[state.activeWs - 1];
    const showNotch = nextMode === "notched";
    const baseW = showNotch ? 1512 : 1440;
    const baseH = showNotch ? 982 : 900;
    const reserve = nextMode === "side" ? "left-nimble-side" : design.reserve;

    sceneBlock.innerHTML = `
      <div class="sub-label-row">
        <span class="sub-label">02 · Desktop scene (${showNotch ? "1512 × 982 MacBook with notch" : "1440 × 900 display"})</span>
        <span class="sub-hint">Workspace ${ws.id} · ${ws.name} (${ws.frontApp})</span>
      </div>
      <div class="desktop-viewport" data-base-w="${baseW}" data-base-h="${baseH}">
        <div class="desktop-scaler">
          <div class="desktop-display${showNotch ? " is-macbook" : ""} wp-${state.sceneWp}" data-reserve="${reserve}" data-popover-host="desktop" style="--ws-dur:${design.wsDur}ms;--ws-slide:${design.wsSlide}px;">
            ${showNotch ? `<div class="macbook-camera-hardware" aria-hidden="true"><span class="macbook-camera-lens"></span></div>` : ""}
            <div class="desktop-windows-host" style="position:absolute;inset:0;">
              ${renderDesktopWindowsHTML(ws)}
            </div>
            <div style="position:absolute;${nextMode === "side" ? "top:0;bottom:0;left:0;right:0;pointer-events:none;" : "top:0;left:0;right:0;"}z-index:25;">
              ${renderDesktopBarHTML(design, state)}
            </div>
          </div>
        </div>
      </div>`;

    positionIndicatorsInCard(sceneBlock, true);
    scaleDesktopViewport(sceneBlock);
    animateRingsIn(sceneBlock);
  }

  // Event delegation across all 12 design cards
  function bindEvents() {
    document.addEventListener("click", (ev) => {
      const target = ev.target;
      if (!(target instanceof Element)) return;

      // Global dark/light wallpaper buttons (non-destructive: keeps scroll positions intact)
      if (target.closest("#global-wp-dark") || target.closest("#global-wp-light")) {
        const nextWp = target.closest("#global-wp-light") ? "light" : "dark";
        globalWp = nextWp;
        document.getElementById("global-wp-dark")?.setAttribute("aria-pressed", String(nextWp === "dark"));
        document.getElementById("global-wp-light")?.setAttribute("aria-pressed", String(nextWp === "light"));
        DESIGNS.forEach((d) => updateSceneWallpaper(d, nextWp));
        return;
      }

      // Close popover button
      if (target.closest("[data-close-pop]")) {
        closeActivePopover({ restoreFocus: true });
        return;
      }

      // Click inside open popover does not dismiss it
      if (target.closest(".bar-popover")) {
        return;
      }

      const card = target.closest(".design-card");
      if (!card) {
        closeActivePopover({ restoreFocus: false });
        return;
      }

      const design = DESIGNS.find((d) => d.id === card.getAttribute("data-design-id"));
      if (!design) return;

      // Per-design Dark/Light scene toggle (non-destructive)
      const wpBtn = target.closest("[data-scene-wp]");
      if (wpBtn) {
        updateSceneWallpaper(design, wpBtn.getAttribute("data-scene-wp"));
        return;
      }

      // Nimble variant toggle (Notched / No-notch / Side) — non-destructive
      const nmBtn = target.closest("[data-nimble-mode]");
      if (nmBtn) {
        updateNimbleMode(design, nmBtn.getAttribute("data-nimble-mode"));
        return;
      }

      // Workspace switch button
      const wsBtn = target.closest(".nbar-ws-btn[data-ws]");
      if (wsBtn) {
        const nextId = Number(wsBtn.getAttribute("data-ws"));
        switchWorkspace(design, nextId);
        return;
      }

      // Reading / app popover toggle (non-destructive; keyboard activation moves focus into panel)
      const readingBtn = target.closest("[data-panel]");
      if (readingBtn) {
        const kind = readingBtn.getAttribute("data-panel");
        togglePopover(design, card, readingBtn, kind, { fromKeyboard: ev.detail === 0 });
        return;
      }

      // Click anywhere else inside card closes any open popover
      if (activePopoverEntry) {
        closeActivePopover({ restoreFocus: false });
      }
    });

    // Live interactive volume slider: updates text, slider fill, AND every SVG volume ring arc!
    document.addEventListener("input", (ev) => {
      const slider = ev.target;
      if (!(slider instanceof HTMLInputElement) || !slider.hasAttribute("data-vol-slider")) return;
      currentVolume = Number(slider.value);
      slider.style.setProperty("--slider-pct", `${currentVolume}%`);
      document.querySelectorAll("[data-vol-val]").forEach((el) => {
        el.textContent = `${currentVolume}%`;
      });
      document.querySelectorAll("[data-vol-plain]").forEach((el) => {
        el.textContent = `${currentVolume}`;
      });
      document.querySelectorAll("[data-vol-ring]").forEach((circle) => {
        const circ = Number(circle.getAttribute("data-ring-circ"));
        if (!circ) return;
        const nextOffset = (circ * (1 - currentVolume / 100)).toFixed(2);
        circle.setAttribute("data-ring-target", nextOffset);
        circle.setAttribute("stroke-dashoffset", nextOffset);
      });
    });

    // Escape closes popover; Tab from open trigger enters panel seamlessly
    document.addEventListener("keydown", (ev) => {
      if (!activePopoverEntry) return;
      if (ev.key === "Escape") {
        ev.preventDefault();
        closeActivePopover({ restoreFocus: true });
        return;
      }
      if (ev.key === "Tab") {
        const { triggerBtn, popoverEl } = activePopoverEntry;
        const focusables = getPopoverFocusables(popoverEl);
        if (!focusables.length) return;
        const active = document.activeElement;
        if (!ev.shiftKey && active === triggerBtn) {
          ev.preventDefault();
          focusables[0].focus({ preventScroll: true });
        } else if (ev.shiftKey && active === focusables[0]) {
          ev.preventDefault();
          if (triggerBtn && document.contains(triggerBtn)) {
            triggerBtn.focus({ preventScroll: true });
          }
        } else if (!ev.shiftKey && active === focusables[focusables.length - 1]) {
          ev.preventDefault();
          closeActivePopover({ restoreFocus: true });
        }
      }
    });

    // Track user scrolls inside horizontal close-ups & re-anchor open popover
    document.addEventListener("scroll", (ev) => {
      if (ev.target instanceof Element && ev.target.classList.contains("closeup-scroll")) {
        if (!autoScrollingSet.has(ev.target)) {
          ev.target.dataset.userScrolled = "true";
        }
        if (activePopoverEntry) {
          const e = activePopoverEntry;
          positionPopover(e.design, e.hostEl, e.anchorBar, e.triggerBtn, e.popoverEl, e.isRail);
        }
      }
    }, true);

    // ResizeObserver: scale scenes, align indicators, re-center Nimble scrolls ONLY on width change
    const ro = new ResizeObserver(() => {
      const nextWidth = document.documentElement.clientWidth;
      const widthChanged = nextWidth !== lastViewportWidth;
      lastViewportWidth = nextWidth;
      scaleDesktopViewport(document);
      snapPillWidths(document);
      document.querySelectorAll(".design-card").forEach((c) => positionIndicatorsInCard(c, true));
      if (widthChanged) {
        centerNimbleScrolls(document, { force: false });
      }
      if (activePopoverEntry) {
        const e = activePopoverEntry;
        positionPopover(e.design, e.hostEl, e.anchorBar, e.triggerBtn, e.popoverEl, e.isRail);
      }
    });
    ro.observe(document.documentElement);

    // Sticky nav active section observer
    const navLinks = Array.from(document.querySelectorAll(".nav-link"));
    const sections = Array.from(document.querySelectorAll(".layout-group"));
    if ("IntersectionObserver" in window && sections.length) {
      const io = new IntersectionObserver((entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) {
            const href = `#${entry.target.id}`;
            navLinks.forEach((a) => a.classList.toggle("is-active", a.getAttribute("href") === href));
          }
        });
      }, { rootMargin: "-20% 0px -65% 0px" });
      sections.forEach((s) => io.observe(s));
    }
  }

  // Initial mount
  DESIGNS.forEach(renderDesignCard);
  bindEvents();

  // Re-measure indicators & snap pill widths once web fonts settle
  if (document.fonts && document.fonts.ready) {
    document.fonts.ready.then(() => {
      snapPillWidths(document);
      document.querySelectorAll(".design-card").forEach((c) => positionIndicatorsInCard(c, true));
      scaleDesktopViewport(document);
      centerNimbleScrolls(document, { force: false });
    });
  }
})();
