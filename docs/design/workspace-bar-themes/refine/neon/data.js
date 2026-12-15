/* ==========================================================================
   Nimble Workspace Bar Themes — Refined Data, Palettes, Icons & Wallpapers
   Gemini 4 Neon · Monolith & Ember
   ========================================================================== */

window.NEON_DATA = (() => {
  const DISPLAYS = {
    macbook: {
      id: "macbook",
      label: 'MacBook 14"',
      short: "MacBook",
      meta: "1512 × 982 · 185 × 32 pt notch",
      width: 1512,
      height: 982,
      hasHardwareNotch: true,
      notchWidth: 185,
      notchHeight: 32,
      displayName: "Built-in Retina Display",
    },
    external: {
      id: "external",
      label: "External 4K",
      short: "HISENSE 4K",
      meta: "1920 × 1080 logical · notchless",
      width: 1920,
      height: 1080,
      hasHardwareNotch: false,
      notchWidth: 185,
      notchHeight: 32,
      displayName: "HISENSE 4K",
    },
  };

  /* Complete palettes — preserving palettes.json variants and adding
     dedicated calm `focus`, `focusOpacity`, `focusWidth`, `notchBg` tokens. */
  const PALETTES = {
    monolith: {
      obsidian: {
        id: "obsidian",
        name: "Obsidian",
        appearance: "dark",
        surface: "rgb(18 20 26 / 84%)",
        surfaceSolid: "#12141a",
        segment: "#000000",
        segmentHigh: "#08090d",
        notchBg: "#000000",
        ink: "#eff1f5",
        inkMuted: "rgb(239 241 245 / 62%)",
        inkDim: "rgb(239 241 245 / 36%)",
        accent: "#eff1f5",
        onAccent: "#0b0c10",
        focus: "#c8d0dc",
        focusOpacity: 52,
        focusWidth: 1.5,
        ok: "#5cd6a0",
        warn: "#f0b470",
        bad: "#ef7b82",
        signal: "#f2b857",
        panel: "rgb(18 20 26 / 95%)",
        line: "rgb(255 255 255 / 12%)",
        lineStrong: "rgb(255 255 255 / 20%)",
        track: "rgb(255 255 255 / 11%)",
        fill: "rgb(255 255 255 / 6.5%)",
        fillHover: "rgb(255 255 255 / 11%)",
        chart: "#eff1f5",
        meter: "#eff1f5",
        pace: "#ffffff",
        winBg: "#111318",
        winChrome: "#171a21",
        winBorder: "rgb(255 255 255 / 10%)",
        winText: "#e2e5ec",
        winMuted: "#848b99",
        swatch: ["#0e1015", "#eff1f5", "#c8d0dc"],
        wallpaperName: "Obsidian Monolith",
        wallpaperDesc: "Raking silver-slate architectural planes with quiet cast depth.",
      },
      limestone: {
        id: "limestone",
        name: "Limestone",
        appearance: "light",
        surface: "rgb(250 250 252 / 86%)",
        surfaceSolid: "#fafafc",
        segment: "#090a0e",
        segmentHigh: "#14161c",
        notchBg: "#000000",
        ink: "#101218",
        inkMuted: "rgb(16 18 24 / 62%)",
        inkDim: "rgb(16 18 24 / 36%)",
        accent: "#101218",
        onAccent: "#ffffff",
        focus: "#2d3442",
        focusOpacity: 38,
        focusWidth: 1.5,
        ok: "#15804f",
        warn: "#a3560e",
        bad: "#be293f",
        signal: "#b0650b",
        panel: "rgb(252 252 254 / 97%)",
        line: "rgb(16 18 24 / 12%)",
        lineStrong: "rgb(16 18 24 / 22%)",
        track: "rgb(16 18 24 / 10%)",
        fill: "rgb(16 18 24 / 5%)",
        fillHover: "rgb(16 18 24 / 9%)",
        chart: "#101218",
        meter: "#101218",
        pace: "#101218",
        winBg: "#ffffff",
        winChrome: "#f3f4f7",
        winBorder: "rgb(16 18 24 / 10%)",
        winText: "#171a21",
        winMuted: "#687080",
        swatch: ["#eceef2", "#101218", "#2d3442"],
        wallpaperName: "Limestone Gallery",
        wallpaperDesc: "Sculpted matte limestone planes with soft architectural gallery shadows.",
      },
      lagoon: {
        id: "lagoon",
        name: "Lagoon",
        appearance: "dark",
        surface: "rgb(12 25 36 / 86%)",
        surfaceSolid: "#0c1924",
        segment: "#142e38",
        segmentHigh: "#1d4147",
        notchBg: "#050b11",
        ink: "#e5f7fd",
        inkMuted: "rgb(229 247 253 / 64%)",
        inkDim: "rgb(229 247 253 / 36%)",
        accent: "#65e3cb",
        onAccent: "#07171c",
        focus: "#6ec4b4",
        focusOpacity: 46,
        focusWidth: 1.5,
        ok: "#5cd6a0",
        warn: "#f0b470",
        bad: "#ef7b82",
        signal: "#f2b857",
        panel: "rgb(14 29 41 / 96%)",
        line: "rgb(198 244 252 / 13%)",
        lineStrong: "rgb(101 227 203 / 34%)",
        track: "rgb(198 244 252 / 11%)",
        fill: "rgb(198 244 252 / 6.5%)",
        fillHover: "rgb(101 227 203 / 12%)",
        chart: "#65e3cb",
        meter: "#65e3cb",
        pace: "#e5f7fd",
        winBg: "#0d1b26",
        winChrome: "#132433",
        winBorder: "rgb(198 244 252 / 10%)",
        winText: "#e1f4fa",
        winMuted: "#7fa0ae",
        swatch: ["#0c1924", "#65e3cb", "#6ec4b4"],
        wallpaperName: "Abyssal Lagoon",
        wallpaperDesc: "Deep oceanic slate contours with faint sea-glass refraction.",
      },
      iris: {
        id: "iris",
        name: "Iris",
        appearance: "dark",
        surface: "rgb(22 19 41 / 86%)",
        surfaceSolid: "#161329",
        segment: "#282244",
        segmentHigh: "#352e56",
        notchBg: "#090713",
        ink: "#f2ecff",
        inkMuted: "rgb(242 236 255 / 64%)",
        inkDim: "rgb(242 236 255 / 36%)",
        accent: "#bba3ff",
        onAccent: "#120e21",
        focus: "#a898dc",
        focusOpacity: 48,
        focusWidth: 1.5,
        ok: "#67dba8",
        warn: "#f0b470",
        bad: "#f0808c",
        signal: "#f2b857",
        panel: "rgb(28 23 49 / 96%)",
        line: "rgb(230 218 255 / 13%)",
        lineStrong: "rgb(187 163 255 / 34%)",
        track: "rgb(230 218 255 / 11%)",
        fill: "rgb(230 218 255 / 6.5%)",
        fillHover: "rgb(187 163 255 / 12%)",
        chart: "#bba3ff",
        meter: "#bba3ff",
        pace: "#f2ecff",
        winBg: "#151226",
        winChrome: "#1e1a35",
        winBorder: "rgb(230 218 255 / 10%)",
        winText: "#ece6fa",
        winMuted: "#958db0",
        swatch: ["#161329", "#bba3ff", "#a898dc"],
        wallpaperName: "Twilight Iris",
        wallpaperDesc: "Velvet indigo architectural steps under muted violet twilight.",
      },
      glacier: {
        id: "glacier",
        name: "Glacier",
        appearance: "dark",
        surface: "rgb(16 25 41 / 86%)",
        surfaceSolid: "#101929",
        segment: "#1d2d44",
        segmentHigh: "#273b57",
        notchBg: "#060b14",
        ink: "#ebf4ff",
        inkMuted: "rgb(235 244 255 / 64%)",
        inkDim: "rgb(235 244 255 / 36%)",
        accent: "#86c7ff",
        onAccent: "#0a1524",
        focus: "#7eaed9",
        focusOpacity: 48,
        focusWidth: 1.5,
        ok: "#5cd6a0",
        warn: "#f0b470",
        bad: "#ef7b82",
        signal: "#f2b857",
        panel: "rgb(19 31 50 / 96%)",
        line: "rgb(214 233 255 / 13%)",
        lineStrong: "rgb(134 199 255 / 34%)",
        track: "rgb(214 233 255 / 11%)",
        fill: "rgb(214 233 255 / 6.5%)",
        fillHover: "rgb(134 199 255 / 12%)",
        chart: "#86c7ff",
        meter: "#86c7ff",
        pace: "#ebf4ff",
        winBg: "#0f1828",
        winChrome: "#162238",
        winBorder: "rgb(214 233 255 / 10%)",
        winText: "#e5f0ff",
        winMuted: "#8498b4",
        swatch: ["#101929", "#86c7ff", "#7eaed9"],
        wallpaperName: "Polar Glacier",
        wallpaperDesc: "Crisp arctic ice strata with steel-blue oblique light.",
      },
    },
    ember: {
      carbon: {
        id: "carbon",
        name: "Carbon",
        appearance: "dark",
        surface: "#08090b",
        surfaceSolid: "#08090b",
        segment: "#191b1f",
        segmentHigh: "#24272d",
        notchBg: "#000000",
        ink: "#faf7f4",
        inkMuted: "#a9abb5",
        inkDim: "#686b75",
        accent: "#ffad60",
        onAccent: "#0b0907",
        focus: "#d69b62",
        focusOpacity: 45,
        focusWidth: 1.5,
        ok: "#76d7aa",
        warn: "#ffc270",
        bad: "#ff817a",
        signal: "#ffc270",
        panel: "#111316",
        line: "rgb(255 255 255 / 10%)",
        lineStrong: "rgb(255 173 96 / 34%)",
        track: "#262930",
        fill: "#1a1d22",
        fillHover: "#22262d",
        chart: "#ffad60",
        meter: "#ffad60",
        pace: "#fff0da",
        winBg: "#0e1013",
        winChrome: "#14171c",
        winBorder: "rgb(255 255 255 / 8%)",
        winText: "#ebe7e2",
        winMuted: "#7f838f",
        swatch: ["#08090b", "#ffad60", "#d69b62"],
        wallpaperName: "Carbon Forge",
        wallpaperDesc: "Matte graphite strata cut on Ember's −12° slant with a low coal ember horizon.",
      },
      dusk: {
        id: "dusk",
        name: "Dusk",
        appearance: "dark",
        surface: "#15100d",
        surfaceSolid: "#15100d",
        segment: "#2f231b",
        segmentHigh: "#3d2d23",
        notchBg: "#0c0806",
        ink: "#f3e6d8",
        inkMuted: "#b69f8c",
        inkDim: "#7c6858",
        accent: "#f4a259",
        onAccent: "#15100d",
        focus: "#d4955e",
        focusOpacity: 48,
        focusWidth: 1.5,
        ok: "#8ab17d",
        warn: "#f4a259",
        bad: "#e76f51",
        signal: "#f4a259",
        panel: "#1c1511",
        line: "rgb(244 162 89 / 13%)",
        lineStrong: "rgb(244 162 89 / 36%)",
        track: "rgb(244 162 89 / 12%)",
        fill: "rgb(244 162 89 / 7.5%)",
        fillHover: "rgb(244 162 89 / 13%)",
        chart: "#f4a259",
        meter: "#f4a259",
        pace: "#ffe1bf",
        winBg: "#18120f",
        winChrome: "#211914",
        winBorder: "rgb(244 162 89 / 11%)",
        winText: "#eedfd0",
        winMuted: "#9d8674",
        swatch: ["#15100d", "#f4a259", "#d4955e"],
        wallpaperName: "Dunes at Dusk",
        wallpaperDesc: "Layered desert ridges cut on Ember's slant under a terracotta twilight.",
      },
      noon: {
        id: "noon",
        name: "Noon",
        appearance: "light",
        surface: "#f3e9da",
        surfaceSolid: "#f3e9da",
        segment: "#e5d2b8",
        segmentHigh: "#dac2a2",
        notchBg: "#241912",
        ink: "#2a1d14",
        inkMuted: "#6c5645",
        inkDim: "#9a826f",
        accent: "#d9822b",
        onAccent: "#1e140e",
        focus: "#b56d2c",
        focusOpacity: 42,
        focusWidth: 1.5,
        ok: "#46733b",
        warn: "#a8590f",
        bad: "#c44d2b",
        signal: "#a8590f",
        panel: "#f9f1e5",
        line: "rgb(168 96 28 / 16%)",
        lineStrong: "rgb(181 109 44 / 42%)",
        track: "rgb(168 96 28 / 13%)",
        fill: "rgb(168 96 28 / 7%)",
        fillHover: "rgb(168 96 28 / 13%)",
        chart: "#c4692a",
        meter: "#d9822b",
        pace: "#2b1e16",
        winBg: "#fffaf3",
        winChrome: "#f5ebdc",
        winBorder: "rgb(120 70 20 / 12%)",
        winText: "#2a1d14",
        winMuted: "#7d6857",
        swatch: ["#f3e9da", "#d9822b", "#b56d2c"],
        wallpaperName: "Sandstone Noon",
        wallpaperDesc: "Warm sunlit sandstone dunes with a charred-espresso camera cap.",
      },
      copper: {
        id: "copper",
        name: "Copper",
        appearance: "dark",
        surface: "#1c120f",
        surfaceSolid: "#1c120f",
        segment: "#3a241c",
        segmentHigh: "#4b2f24",
        notchBg: "#0d0806",
        ink: "#ffece3",
        inkMuted: "#c2a89d",
        inkDim: "#856c62",
        accent: "#ff9b70",
        onAccent: "#1b0e0a",
        focus: "#d18464",
        focusOpacity: 46,
        focusWidth: 1.5,
        ok: "#8ab17d",
        warn: "#ffad60",
        bad: "#ff7a6b",
        signal: "#ffad60",
        panel: "#261814",
        line: "rgb(255 155 112 / 14%)",
        lineStrong: "rgb(255 155 112 / 36%)",
        track: "rgb(255 155 112 / 12%)",
        fill: "rgb(255 155 112 / 7.5%)",
        fillHover: "rgb(255 155 112 / 13%)",
        chart: "#ff9b70",
        meter: "#ff9b70",
        pace: "#ffece3",
        winBg: "#1a110e",
        winChrome: "#251814",
        winBorder: "rgb(255 155 112 / 11%)",
        winText: "#fae7df",
        winMuted: "#a48a7f",
        swatch: ["#1c120f", "#ff9b70", "#d18464"],
        wallpaperName: "Burnished Copper",
        wallpaperDesc: "Oxidised canyon copper ridges with warm forge highlights.",
      },
      juniper: {
        id: "juniper",
        name: "Juniper",
        appearance: "dark",
        surface: "#0d1b19",
        surfaceSolid: "#0d1b19",
        segment: "#19362f",
        segmentHigh: "#22483e",
        notchBg: "#060e0d",
        ink: "#e6fff5",
        inkMuted: "#9ebcb2",
        inkDim: "#658278",
        accent: "#61dfb6",
        onAccent: "#071814",
        focus: "#5cb899",
        focusOpacity: 45,
        focusWidth: 1.5,
        ok: "#61dfb6",
        warn: "#f0be6e",
        bad: "#f08078",
        signal: "#f0be6e",
        panel: "#132724",
        line: "rgb(97 223 182 / 14%)",
        lineStrong: "rgb(97 223 182 / 36%)",
        track: "rgb(97 223 182 / 12%)",
        fill: "rgb(97 223 182 / 7.5%)",
        fillHover: "rgb(97 223 182 / 13%)",
        chart: "#61dfb6",
        meter: "#61dfb6",
        pace: "#e6fff5",
        winBg: "#0d1b19",
        winChrome: "#132623",
        winBorder: "rgb(97 223 182 / 11%)",
        winText: "#e2faf0",
        winMuted: "#7fa094",
        swatch: ["#0d1b19", "#61dfb6", "#5cb899"],
        wallpaperName: "Pine & Juniper",
        wallpaperDesc: "Deep spruce silhouettes cut at −12° with cool emerald mist.",
      },
    },
  };

  /* Real Nimble SVG paths from ProviderMark.tsx, DeviceWidget.tsx, DisplayAwake.tsx */
  const PATHS = {
    claude:
      "M4.709 15.955l4.72-2.647.08-.23-.08-.128H9.2l-.79-.048-2.698-.073-2.339-.097-2.266-.122-.571-.121L0 11.784l.055-.352.48-.321.686.06 1.52.103 2.278.158 1.652.097 2.449.255h.389l.055-.157-.134-.098-.103-.097-2.358-1.596-2.552-1.688-1.336-.972-.724-.491-.364-.462-.158-1.008.656-.722.881.06.225.061.893.686 1.908 1.476 2.491 1.833.365.304.145-.103.019-.073-.164-.274-1.355-2.446-1.446-2.49-.644-1.032-.17-.619a2.97 2.97 0 01-.104-.729L6.283.134 6.696 0l.996.134.42.364.62 1.414 1.002 2.229 1.555 3.03.456.898.243.832.091.255h.158V9.01l.128-1.706.237-2.095.23-2.695.08-.76.376-.91.747-.492.584.28.48.685-.067.444-.286 1.851-.559 2.903-.364 1.942h.212l.243-.242.985-1.306 1.652-2.064.73-.82.85-.904.547-.431h1.033l.76 1.129-.34 1.166-1.064 1.347-.881 1.142-1.264 1.7-.79 1.36.073.11.188-.02 2.856-.606 1.543-.28 1.841-.315.833.388.091.395-.328.807-1.969.486-2.309.462-3.439.813-.042.03.049.061 1.549.146.662.036h1.622l3.02.225.79.522.474.638-.079.485-1.215.62-1.64-.389-3.829-.91-1.312-.329h-.182v.11l1.093 1.068 2.006 1.81 2.509 2.33.127.578-.322.455-.34-.049-2.205-1.657-.851-.747-1.926-1.62h-.128v.17l.444.649 2.345 3.521.122 1.08-.17.353-.608.213-.668-.122-1.374-1.925-1.415-2.167-1.143-1.943-.14.08-.674 7.254-.316.37-.729.28-.607-.461-.322-.747.322-1.476.389-1.924.315-1.53.286-1.9.17-.632-.012-.042-.14.018-1.434 1.967-2.18 2.945-1.726 1.845-.414.164-.717-.37.067-.662.401-.589 2.388-3.036 1.44-1.882.93-1.086-.006-.158h-.055L4.132 18.56l-1.13.146-.487-.456.061-.746.231-.243 1.908-1.312-.006.006z",
    codex:
      "M8.086.457a6.105 6.105 0 013.046-.415c1.333.153 2.521.72 3.564 1.7a.117.117 0 00.107.029c1.408-.346 2.762-.224 4.061.366l.063.03.154.076c1.357.703 2.33 1.77 2.918 3.198.278.679.418 1.388.421 2.126a5.655 5.655 0 01-.18 1.631.167.167 0 00.04.155 5.982 5.982 0 011.578 2.891c.385 1.901-.01 3.615-1.183 5.14l-.182.22a6.063 6.063 0 01-2.934 1.851.162.162 0 00-.108.102c-.255.736-.511 1.364-.987 1.992-1.199 1.582-2.962 2.462-4.948 2.451-1.583-.008-2.986-.587-4.21-1.736a.145.145 0 00-.14-.032c-.518.167-1.04.191-1.604.185a5.924 5.924 0 01-2.595-.622 6.058 6.058 0 01-2.146-1.781c-.203-.269-.404-.522-.551-.821a7.74 7.74 0 01-.495-1.283 6.11 6.11 0 01-.017-3.064.166.166 0 00.008-.074.115.115 0 00-.037-.064 5.958 5.958 0 01-1.38-2.202 5.196 5.196 0 01-.333-1.589 6.915 6.915 0 01.188-2.132c.45-1.484 1.309-2.648 2.577-3.493.282-.188.55-.334.802-.438.286-.12.573-.22.861-.304a.129.129 0 00.087-.087A6.016 6.016 0 015.635 2.31C6.315 1.464 7.132.846 8.086.457zm-.804 7.85a.848.848 0 00-1.473.842l1.694 2.965-1.688 2.848a.849.849 0 001.46.864l1.94-3.272a.849.849 0 00.007-.854l-1.94-3.393zm5.446 6.24a.849.849 0 000 1.695h4.848a.849.849 0 000-1.696h-4.848z",
    copilot:
      "M19.245 5.364c1.322 1.36 1.877 3.216 2.11 5.817.622 0 1.2.135 1.592.654l.73.964c.21.278.323.61.323.955v2.62c0 .339-.173.669-.453.868C20.239 19.602 16.157 21.5 12 21.5c-4.6 0-9.205-2.583-11.547-4.258-.28-.2-.452-.53-.453-.868v-2.62c0-.345.113-.679.321-.956l.73-.963c.392-.517.974-.654 1.593-.654l.029-.297c.25-2.446.81-4.213 2.082-5.52 2.461-2.54 5.71-2.851 7.146-2.864h.198c1.436.013 4.685.323 7.146 2.864zm-7.244 4.328c-.284 0-.613.016-.962.05-.123.447-.305.85-.57 1.108-1.05 1.023-2.316 1.18-2.994 1.18-.638 0-1.306-.13-1.851-.464-.516.165-1.012.403-1.044.996a65.882 65.882 0 00-.063 2.884l-.002.48c-.002.563-.005 1.126-.013 1.69.002.326.204.63.51.765 2.482 1.102 4.83 1.657 6.99 1.657 2.156 0 4.504-.555 6.985-1.657a.854.854 0 00.51-.766c.03-1.682.006-3.372-.076-5.053-.031-.596-.528-.83-1.046-.996-.546.333-1.212.464-1.85.464-.677 0-1.942-.157-2.993-1.18-.266-.258-.447-.661-.57-1.108-.32-.032-.64-.049-.96-.05zm-2.525 4.013c.539 0 .976.426.976.95v1.753c0 .525-.437.95-.976.95a.964.964 0 01-.976-.95v-1.752c0-.525.437-.951.976-.951zm5 0c.539 0 .976.426.976.95v1.753c0 .525-.437.95-.976.95a.964.964 0 01-.976-.95v-1.752c0-.525.437-.951.976-.951zM7.635 5.087c-1.05.102-1.935.438-2.385.906-.975 1.037-.765 3.668-.21 4.224.405.394 1.17.657 1.995.657h.09c.649-.013 1.785-.176 2.73-1.11.435-.41.705-1.433.675-2.47-.03-.834-.27-1.52-.63-1.813-.39-.336-1.275-.482-2.265-.394zm6.465.394c-.36.292-.6.98-.63 1.813-.03 1.037.24 2.06.675 2.47.968.957 2.136 1.104 2.776 1.11h.044c.825 0 1.59-.263 1.995-.657.555-.556.765-3.187-.21-4.224-.45-.468-1.335-.804-2.385-.906-.99-.088-1.875.058-2.265.394zM12 7.615c-.24 0-.525.015-.84.044.03.16.045.336.06.526l-.001.159a2.94 2.94 0 01-.014.25c.225-.022.425-.027.612-.028h.366c.187 0 .387.006.612.028-.015-.146-.015-.277-.015-.409.015-.19.03-.365.06-.526a9.29 9.29 0 00-.84-.044z",
    antigravity:
      "M21.751 22.607c1.34 1.005 3.35.335 1.508-1.508C17.73 15.74 18.904 1 12.037 1 5.17 1 6.342 15.74.815 21.1c-2.01 2.009.167 2.511 1.507 1.506 5.192-3.517 4.857-9.714 9.715-9.714 4.857 0 4.522 6.197 9.714 9.715z",
  };

  let svgUid = 0;
  function providerMarkSvg(id, name = "") {
    svgUid += 1;
    if (id === "claude") {
      return `<svg class="ai-mark" viewBox="0 0 24 24" aria-hidden="true"><path d="${PATHS.claude}" fill="#D97757"/></svg>`;
    }
    if (id === "codex") {
      const g = `cdx-${svgUid}`;
      return `<svg class="ai-mark" viewBox="0 0 24 24" aria-hidden="true"><defs><linearGradient id="${g}" x1="12" x2="12" y1="0" y2="24" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#B1A7FF"/><stop offset=".5" stop-color="#7A9DFF"/><stop offset="1" stop-color="#4A5BFF"/></linearGradient></defs><path d="${PATHS.codex}" fill="url(#${g})" fill-rule="evenodd" clip-rule="evenodd"/></svg>`;
    }
    if (id === "copilot") {
      return `<svg class="ai-mark" viewBox="0 0 24 24" aria-hidden="true"><path d="${PATHS.copilot}" fill="currentColor" fill-rule="evenodd"/></svg>`;
    }
    if (id === "antigravity") {
      const g = `ag-${svgUid}`;
      return `<svg class="ai-mark" viewBox="0 0 24 24" aria-hidden="true"><defs><linearGradient id="${g}" x1="0" x2="24" y1="22" y2="2" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#3186FF"/><stop offset=".35" stop-color="#00B95C"/><stop offset=".65" stop-color="#FFE432"/><stop offset="1" stop-color="#FC413D"/></linearGradient></defs><path d="${PATHS.antigravity}" fill="url(#${g})" fill-rule="evenodd"/></svg>`;
    }
    const letter = (name || id || "?").trim().charAt(0).toUpperCase();
    return `<span class="ai-mark ai-monogram" aria-hidden="true">${letter}</span>`;
  }

  /* Unified 14pt optical icons with 1.5px strokes */
  const ICONS = {
    nimbleMark: (size = 20) => `
      <svg width="${size}" height="${size}" viewBox="0 0 120 120" fill="none" aria-hidden="true">
        <rect x="14" y="16" width="42" height="88" rx="11" fill="currentColor"/>
        <rect x="64" y="64" width="42" height="40" rx="11" fill="currentColor" opacity="0.34"/>
        <rect x="64" y="16" width="42" height="40" rx="11" fill="#8297ff" transform="translate(6 -7) rotate(-13 85 36)"/>
      </svg>`,
    ghostty: `
      <svg class="cap-app-glyph" viewBox="0 0 16 16" aria-hidden="true">
        <rect x="1" y="1" width="14" height="14" rx="3.8" fill="#182132" stroke="rgb(134 199 255 / 45%)" stroke-width="1"/>
        <path d="M4.6 5.6 7.4 8l-2.8 2.4M8.4 10.4h3" fill="none" stroke="#86c7ff" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
      </svg>`,
    zed: `
      <svg class="cap-app-glyph" viewBox="0 0 16 16" aria-hidden="true">
        <rect x="1" y="1" width="14" height="14" rx="3.8" fill="#231c15" stroke="rgb(255 173 96 / 45%)" stroke-width="1"/>
        <path d="M4.5 5h7l-7 6h7" fill="none" stroke="#ffad60" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
      </svg>`,
    browser: `
      <svg class="cap-app-glyph" viewBox="0 0 16 16" aria-hidden="true">
        <rect x="1" y="1" width="14" height="14" rx="3.8" fill="#1a2433" stroke="rgb(118 215 170 / 45%)" stroke-width="1"/>
        <circle cx="8" cy="8" r="3.4" fill="none" stroke="#76d7aa" stroke-width="1.4"/>
        <circle cx="8" cy="8" r="1.1" fill="#76d7aa"/>
      </svg>`,
    genericApp: `
      <svg class="cap-app-glyph cap-app-fallback" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
        <rect x="2.2" y="2.6" width="11.6" height="10.8" rx="2.4"/>
        <path d="M2.2 5.8h11.6"/>
      </svg>`,
    cpu: `
      <svg class="cap-ico" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <rect x="4" y="4" width="8" height="8" rx="1.6"/>
        <rect x="6.5" y="6.5" width="3" height="3" rx="0.5" fill="currentColor" stroke="none"/>
        <path d="M6 1.8v2M10 1.8v2M6 12.2v2M10 12.2v2M1.8 6h2M1.8 10h2M12.2 6h2M12.2 10h2"/>
      </svg>`,
    memory: `
      <svg class="cap-ico" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <rect x="2" y="4.2" width="12" height="7.6" rx="1.5"/>
        <path d="M5 7v2M8 7v2M11 7v2M4.5 11.8v2M8 11.8v2M11.5 11.8v2"/>
      </svg>`,
    battery: (pct, state = "battery") => {
      const w = Math.max(1.2, Math.min(12.2, (12.2 * Math.max(pct, 6)) / 100));
      const charging = state === "charging";
      return `
      <svg class="cap-ico cap-ico-bat" viewBox="0 0 21 14" fill="none" aria-hidden="true">
        <rect x="1" y="2" width="16.2" height="10" rx="2.4" stroke="currentColor" stroke-width="1.4"/>
        <path d="M19.3 5.2v3.6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>
        <rect class="bat-fill" x="3" y="4" width="${w.toFixed(1)}" height="6" rx="1" fill="currentColor" opacity="${charging ? "0.42" : "1"}"/>
        ${charging ? `<path class="bat-bolt" d="M10.1 2.5 6.9 7.3h2.3l-.9 4.2 3.2-4.8H9.2z" fill="currentColor"/>` : ""}
      </svg>`;
    },
    speaker: (muted = false, level = 64) => `
      <svg class="cap-ico" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M2.2 5.8h2.4l3.3-2.9v10.2l-3.3-2.9H2.2z"/>
        ${
          muted
            ? `<path d="m10.8 5.8 3.6 4.4m0-4.4-3.6 4.4"/>`
            : level > 45
              ? `<path d="M10.5 5.8a3.1 3.1 0 0 1 0 4.4M12.6 3.8a5.8 5.8 0 0 1 0 8.4"/>`
              : `<path d="M10.5 5.8a3.1 3.1 0 0 1 0 4.4"/>`
        }
      </svg>`,
    cup: `
      <svg class="cap-ico" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M2.5 6.2h8.6v2.9a4.3 4.3 0 0 1-8.6 0V6.2Zm8.6 1h1.3a1.6 1.6 0 0 1 0 3.2h-1.4M2.2 14h9.4M5.4 2.2v1.8M8.3 1.7v2.3"/>
      </svg>`,
    warn: `
      <svg class="cap-ico" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M7.15 2.7a1 1 0 0 1 1.7 0l5.4 9.2A1 1 0 0 1 13.4 13.4H2.6a1 1 0 0 1-.85-1.5z"/>
        <path d="M8 6.2v3.1M8 11.4h.01"/>
      </svg>`,
    tilesOff: `
      <svg class="cap-ico" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <rect x="2.2" y="2.5" width="4.8" height="11" rx="1.2" opacity="0.5"/>
        <rect x="9" y="2.5" width="4.8" height="4.8" rx="1.2" opacity="0.5"/>
        <rect x="9" y="9" width="4.8" height="4.5" rx="1.2" opacity="0.5"/>
        <path d="m2 14 12-12"/>
      </svg>`,
    refresh: `
      <svg class="pnl-glyph" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M13.2 8a5.2 5.2 0 1 1-1.4-3.5M13.2 2.8v2.6h-2.6"/>
      </svg>`,
    pin: (filled = false) => `
      <svg class="pnl-glyph" viewBox="0 0 16 16" fill="${filled ? "currentColor" : "none"}" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M9.8 2.4 13.6 6.2l-1.4 1.4-1.2-.5-2.6 2.6.5 1.7-1.1 1.1-2.5-2.5-2.8 2.8-.6-.6 2.8-2.8-2.5-2.5 1.1-1.1 1.7.5 2.6-2.6-.5-1.2z"/>
      </svg>`,
    clockMini: `
      <svg class="pnl-glyph" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true">
        <circle cx="8" cy="8" r="6"/>
        <path d="M8 4.6V8l2.4 1.4"/>
      </svg>`,
    headphones: `
      <svg class="pnl-glyph" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M3 9.2V8a5 5 0 0 1 10 0v1.2M3 9a1.8 1.8 0 0 0-1.5 1.8v.9A1.8 1.8 0 0 0 3.3 13.5h.7V9H3Zm10 0h-1v4.5h.7a1.8 1.8 0 0 0 1.8-1.8v-.9A1.8 1.8 0 0 0 13 9Z"/>
      </svg>`,
    displayOut: `
      <svg class="pnl-glyph" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <rect x="2" y="2.8" width="12" height="8" rx="1.4"/>
        <path d="M5.8 13.4h4.4M8 10.8v2.6"/>
      </svg>`,
    laptopOut: `
      <svg class="pnl-glyph" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <rect x="3" y="3.4" width="10" height="6.8" rx="1.2"/>
        <path d="M1.6 12.4h12.8"/>
      </svg>`,
    check: `
      <svg class="pnl-glyph" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="m3.4 8.4 3.1 3 6.1-6.5"/>
      </svg>`,
    chevLeft: `
      <svg class="pnl-glyph" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M10 3.6 5.6 8l4.4 4.4"/>
      </svg>`,
    chevRight: `
      <svg class="pnl-glyph" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M6 3.6 10.4 8 6 12.4"/>
      </svg>`,
  };

  /* Procedural crisp vector wallpapers matched to each palette */
  function wallpaperSvg(themeId, paletteId) {
    const id = `wp-${themeId}-${paletteId}-${++svgUid}`;
    if (themeId === "monolith") {
      if (paletteId === "limestone") {
        return `<svg class="dt-wp" viewBox="0 0 1600 1000" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
          <defs>
            <linearGradient id="${id}-bg" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stop-color="#f2f3f6"/><stop offset="55%" stop-color="#e5e8ee"/><stop offset="100%" stop-color="#d8dde7"/>
            </linearGradient>
            <linearGradient id="${id}-p1" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stop-color="#ffffff" stop-opacity="0.92"/><stop offset="100%" stop-color="#dfe3ec" stop-opacity="0.45"/>
            </linearGradient>
            <linearGradient id="${id}-p2" x1="0" y1="0" x2="0.8" y2="1">
              <stop offset="0%" stop-color="#eef0f5" stop-opacity="0.95"/><stop offset="100%" stop-color="#cfd6e3" stop-opacity="0.65"/>
            </linearGradient>
            <filter id="${id}-sh"><feDropShadow dx="0" dy="18" stdDeviation="28" flood-color="#182032" flood-opacity="0.11"/></filter>
          </defs>
          <rect width="1600" height="1000" fill="url(#${id}-bg)"/>
          <polygon points="0,0 740,0 520,1000 0,1000" fill="url(#${id}-p1)" filter="url(#${id}-sh)"/>
          <polygon points="560,0 1240,0 980,1000 390,1000" fill="url(#${id}-p2)" filter="url(#${id}-sh)"/>
          <polygon points="1080,0 1600,0 1600,1000 840,1000" fill="#e9ecf2" opacity="0.72"/>
          <line x1="740" y1="0" x2="520" y2="1000" stroke="#ffffff" stroke-opacity="0.75" stroke-width="1.5"/>
          <line x1="1240" y1="0" x2="980" y2="1000" stroke="#ffffff" stroke-opacity="0.55" stroke-width="1.2"/>
        </svg>`;
      }
      const schemes = {
        obsidian: ["#090b10", "#131722", "#1c2231", "#8ea0bf"],
        lagoon: ["#060e16", "#0d1f2d", "#153644", "#65e3cb"],
        iris: ["#0b0918", "#171330", "#261f4a", "#bba3ff"],
        glacier: ["#08101c", "#111e33", "#1a2f4d", "#86c7ff"],
      };
      const [c0, c1, c2, glow] = schemes[paletteId] || schemes.obsidian;
      return `<svg class="dt-wp" viewBox="0 0 1600 1000" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
        <defs>
          <linearGradient id="${id}-bg" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="${c0}"/><stop offset="55%" stop-color="${c1}"/><stop offset="100%" stop-color="${c0}"/>
          </linearGradient>
          <linearGradient id="${id}-slab1" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="${c2}" stop-opacity="0.75"/><stop offset="100%" stop-color="${c0}" stop-opacity="0.15"/>
          </linearGradient>
          <radialGradient id="${id}-rad" cx="72%" cy="24%" r="58%">
            <stop offset="0%" stop-color="${glow}" stop-opacity="0.17"/><stop offset="100%" stop-color="${glow}" stop-opacity="0"/>
          </radialGradient>
        </defs>
        <rect width="1600" height="1000" fill="url(#${id}-bg)"/>
        <rect width="1600" height="1000" fill="url(#${id}-rad)"/>
        <polygon points="0,0 660,0 440,1000 0,1000" fill="url(#${id}-slab1)"/>
        <polygon points="740,0 1320,0 1060,1000 500,1000" fill="${c2}" opacity="0.42"/>
        <polygon points="1180,0 1600,0 1600,1000 940,1000" fill="${c1}" opacity="0.65"/>
        <line x1="660" y1="0" x2="440" y2="1000" stroke="${glow}" stroke-opacity="0.22" stroke-width="1.5"/>
        <line x1="1320" y1="0" x2="1060" y2="1000" stroke="${glow}" stroke-opacity="0.14" stroke-width="1"/>
      </svg>`;
    }

    /* Ember: signature slanted ridge planes matching −12° segment geometry */
    if (paletteId === "noon") {
      return `<svg class="dt-wp" viewBox="0 0 1600 1000" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
        <defs>
          <linearGradient id="${id}-sky" x1="0" y1="0" x2="0.4" y2="1">
            <stop offset="0%" stop-color="#f7efe1"/><stop offset="60%" stop-color="#eedbc0"/><stop offset="100%" stop-color="#dfb88d"/>
          </linearGradient>
          <linearGradient id="${id}-d1" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#e4be92"/><stop offset="100%" stop-color="#cf9966"/>
          </linearGradient>
          <linearGradient id="${id}-d2" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#d2965c"/><stop offset="100%" stop-color="#b4703c"/>
          </linearGradient>
        </defs>
        <rect width="1600" height="1000" fill="url(#${id}-sky)"/>
        <circle cx="1180" cy="240" r="190" fill="#fff7e8" opacity="0.52"/>
        <polygon points="0,470 1600,190 1600,1000 0,1000" fill="url(#${id}-d1)" opacity="0.62"/>
        <polygon points="0,680 1600,410 1600,1000 0,1000" fill="url(#${id}-d2)" opacity="0.72"/>
        <polygon points="0,850 1600,620 1600,1000 0,1000" fill="#a25c2c" opacity="0.55"/>
        <line x1="0" y1="470" x2="1600" y2="190" stroke="#fff7eb" stroke-opacity="0.45" stroke-width="1.5"/>
        <line x1="0" y1="680" x2="1600" y2="410" stroke="#fff7eb" stroke-opacity="0.3" stroke-width="1.2"/>
      </svg>`;
    }

    const emberSchemes = {
      carbon: ["#08090c", "#111318", "#1a1d24", "#242225", "#ffad60"],
      dusk: ["#120c09", "#241610", "#3a2217", "#532f1e", "#f4a259"],
      copper: ["#160d0a", "#2b1712", "#44221a", "#5c2e22", "#ff9b70"],
      juniper: ["#081311", "#102420", "#193831", "#224a40", "#61dfb6"],
    };
    const [e0, e1, e2, e3, hi] = emberSchemes[paletteId] || emberSchemes.carbon;
    return `<svg class="dt-wp" viewBox="0 0 1600 1000" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
      <defs>
        <linearGradient id="${id}-bg" x1="0" y1="0" x2="0.3" y2="1">
          <stop offset="0%" stop-color="${e0}"/><stop offset="100%" stop-color="${e1}"/>
        </linearGradient>
        <radialGradient id="${id}-glow" cx="76%" cy="32%" r="54%">
          <stop offset="0%" stop-color="${hi}" stop-opacity="0.16"/><stop offset="100%" stop-color="${hi}" stop-opacity="0"/>
        </radialGradient>
      </defs>
      <rect width="1600" height="1000" fill="url(#${id}-bg)"/>
      <rect width="1600" height="1000" fill="url(#${id}-glow)"/>
      <polygon points="0,460 1600,190 1600,1000 0,1000" fill="${e2}" opacity="0.72"/>
      <polygon points="0,680 1600,420 1600,1000 0,1000" fill="${e3}" opacity="0.65"/>
      <polygon points="0,860 1600,640 1600,1000 0,1000" fill="${e0}" opacity="0.78"/>
      <line x1="0" y1="460" x2="1600" y2="190" stroke="${hi}" stroke-opacity="0.22" stroke-width="1.5"/>
      <line x1="0" y1="680" x2="1600" y2="420" stroke="${hi}" stroke-opacity="0.14" stroke-width="1"/>
    </svg>`;
  }

  /* Sample data faithful to BRIEF.md & PANELS.md */
  const WORKSPACES = [
    { id: "1", name: "1", label: "Code", windows: 3, occupied: true, current: true, showingElsewhere: false, shortcut: "⌥1", frontApp: { name: "Ghostty", icon: "ghostty" } },
    { id: "2", name: "2", label: "Web", windows: 2, occupied: true, current: false, showingElsewhere: false, shortcut: "⌥2", frontApp: { name: "Safari", icon: "browser" } },
    { id: "3", name: "3", label: "Review", windows: 1, occupied: true, current: false, showingElsewhere: true, shortcut: "⌥3", frontApp: { name: "Zed", icon: "zed" } },
    { id: "4", name: "4", label: "Docs", windows: 0, occupied: false, current: false, showingElsewhere: false, shortcut: "⌥4", frontApp: { name: "Zed", icon: "zed" } },
    { id: "5", name: "5", label: "Chat", windows: 2, occupied: true, current: false, showingElsewhere: false, shortcut: "⌥5", frontApp: { name: "Ghostty", icon: "ghostty" } },
    { id: "6", name: "6", label: "Media", windows: 0, occupied: false, current: false, showingElsewhere: false, shortcut: "⌥6", frontApp: { name: "Safari", icon: "browser" } },
  ];

  const AI_ACCOUNTS_DEFAULT = [
    {
      id: "claude",
      provider: "claude",
      name: "Claude · Personal",
      shortName: "Claude",
      plan: "Max 5x",
      status: "live",
      ageMinutes: 2,
      resetsAvailable: null,
      behind: 12,
      runsOutAt: "11:20",
      resetsAtClock: "11:51",
      earlyBy: "31 min",
      capsulePct: 58,
      capsulePace: 70,
      capsuleTone: "ok",
      capsuleReset: "5h · 2h10m",
      limits: [
        { name: "Session", window: "5 h", remaining: 58, pace: 70, behind: 12, tone: "warn", resetsIn: "2 h 10 min" },
        { name: "Weekly", window: null, remaining: 72, pace: 56, behind: 0, tone: "ok", resetsIn: "3 d 4 h" },
        { name: "Weekly · Sonnet", window: null, remaining: 90, pace: 56, behind: 0, tone: "ok", resetsIn: "3 d 4 h" },
      ],
    },
    {
      id: "codex",
      provider: "codex",
      name: "Codex · Work",
      shortName: "Codex",
      plan: "Plus",
      status: "live",
      ageMinutes: 2,
      resetsAvailable: 2,
      behind: 0,
      capsulePct: 100,
      capsulePace: 80,
      capsuleTone: "ok",
      capsuleReset: "5h · 4h48m",
      limits: [
        { name: "Session", window: "5 h", remaining: 100, pace: 80, behind: 0, tone: "ok", resetsIn: "4 h 48 min" },
        { name: "Weekly", window: null, remaining: 81, pace: 71, behind: 0, tone: "ok", resetsIn: "5 d 2 h" },
      ],
    },
    {
      id: "copilot",
      provider: "copilot",
      name: "Copilot · Personal",
      shortName: "Copilot",
      plan: "Individual Pro",
      status: "live",
      ageMinutes: 2,
      resetsAvailable: null,
      behind: 0,
      capsulePct: 94,
      capsulePace: 55,
      capsuleTone: "ok",
      capsuleReset: "17d",
      limits: [
        { name: "Premium interactions", window: null, remaining: 94, pace: 55, behind: 0, tone: "ok", resetsIn: "17 d" },
        { name: "Completions", window: null, unlimited: true, remaining: null, pace: null, behind: 0, tone: "ok", resetsIn: "—" },
      ],
    },
    {
      id: "antigravity",
      provider: "antigravity",
      name: "Antigravity · Personal",
      shortName: "Antigravity",
      plan: "Pro",
      status: "stale",
      ageMinutes: 22,
      resetsAvailable: null,
      behind: 0,
      capsulePct: 76,
      capsulePace: 68,
      capsuleTone: "ok",
      capsuleReset: "3h12m",
      limits: [
        { group: "Gemini models", name: "Gemini 3 Pro", window: null, remaining: 90, pace: 68, behind: 0, tone: "ok", resetsIn: "3 h 12 min" },
        { group: "Claude models", name: "Claude Sonnet", window: null, remaining: 76, pace: 68, behind: 0, tone: "ok", resetsIn: "3 h 12 min" },
      ],
    },
  ];

  const AI_ACCOUNTS_ALERTS = [
    {
      id: "claude",
      provider: "claude",
      name: "Claude · Personal",
      shortName: "Claude",
      plan: "Max 5x",
      status: "waiting",
      ageMinutes: 14,
      retryAt: "10:52",
      message: "Claude is limiting usage checks, so Nimble is waiting.",
      limits: [
        { name: "Session", window: "5 h", remaining: 8, pace: 48, behind: 40, tone: "bad", resetsIn: "42 min" },
        { name: "Weekly · OAuth apps", window: null, remaining: 24, pace: 56, behind: 32, tone: "warn", resetsIn: "now" },
      ],
    },
    {
      id: "codex-work",
      provider: "codex",
      name: "Codex · Work",
      shortName: "Codex",
      plan: "Plus",
      status: "signin",
      signIn: true,
      resetsAvailable: 0,
      message: "Reconnect Work on the Workspace bar page to check limits.",
      limits: [],
    },
    {
      id: "kilo",
      provider: "custom",
      name: "Kilo · Studio",
      shortName: "Kilo",
      plan: "Team",
      status: "error",
      message: "Kilo returned HTTP 500.",
      limits: [],
    },
  ];

  const BATTERY_STATES = {
    charging: {
      id: "charging",
      label: "Charging",
      subtitle: "Power adapter",
      chip: "Charging",
      power: "charging",
      percent: 84,
      statusLine: "Charging · about 1 h 20 min until full",
      health: { maxCapacity: 96, cycles: 118, condition: "Normal", temp: "31 °C" },
      awake: { duration: "1\u00a0h 30\u00a0min", shortcut: "⌥⇧C" },
      history: [
        { p: 52, s: "battery" }, { p: 49, s: "battery" }, { p: 46, s: "battery" }, { p: 43, s: "battery" },
        { p: 39, s: "battery" }, { p: 35, s: "battery" }, { p: 31, s: "battery" }, { p: 28, s: "battery" },
        { p: 24, s: "battery" }, { p: 19, s: "low" }, { p: 16, s: "low" }, { p: 18, s: "low" },
        { p: 26, s: "charging" }, { p: 35, s: "charging" }, { p: 43, s: "charging" }, { p: 51, s: "charging" },
        { p: 58, s: "charging" }, { p: 64, s: "charging" }, { p: 69, s: "charging" }, { p: 73, s: "charging" },
        { p: 77, s: "charging" }, { p: 80, s: "charging" }, { p: 82, s: "charging" }, { p: 84, s: "charging" },
      ],
    },
    battery: {
      id: "battery",
      label: "On battery",
      subtitle: "Battery",
      chip: "On battery",
      power: "battery",
      percent: 62,
      statusLine: "On battery · about 5 h 20 min left",
      health: { maxCapacity: 96, cycles: 118, condition: "Normal", temp: "29 °C" },
      awake: { duration: "1\u00a0h 30\u00a0min", shortcut: "⌥⇧C" },
      history: [
        { p: 100, s: "charging" }, { p: 100, s: "charging" }, { p: 98, s: "battery" }, { p: 95, s: "battery" },
        { p: 92, s: "battery" }, { p: 90, s: "battery" }, { p: 88, s: "battery" }, { p: 86, s: "battery" },
        { p: 83, s: "battery" }, { p: 81, s: "battery" }, { p: 79, s: "battery" }, { p: 77, s: "battery" },
        { p: 75, s: "battery" }, { p: 74, s: "battery" }, { p: 72, s: "battery" }, { p: 71, s: "battery" },
        { p: 69, s: "battery" }, { p: 68, s: "battery" }, { p: 67, s: "battery" }, { p: 66, s: "battery" },
        { p: 65, s: "battery" }, { p: 64, s: "battery" }, { p: 63, s: "battery" }, { p: 62, s: "battery" },
      ],
    },
    low: {
      id: "low",
      label: "Low (16%)",
      subtitle: "Battery",
      chip: "Low battery",
      power: "low",
      percent: 16,
      statusLine: "On battery · about 54 min left",
      health: { maxCapacity: 79, cycles: 642, condition: "Service recommended", temp: "34 °C" },
      awake: null,
      history: [
        { p: 0, s: "none" }, { p: 0, s: "none" }, { p: 68, s: "battery" }, { p: 64, s: "battery" },
        { p: 60, s: "battery" }, { p: 56, s: "battery" }, { p: 52, s: "battery" }, { p: 49, s: "battery" },
        { p: 45, s: "battery" }, { p: 42, s: "battery" }, { p: 39, s: "battery" }, { p: 36, s: "battery" },
        { p: 33, s: "battery" }, { p: 30, s: "battery" }, { p: 28, s: "battery" }, { p: 26, s: "battery" },
        { p: 24, s: "battery" }, { p: 22, s: "battery" }, { p: 20, s: "low" }, { p: 19, s: "low" },
        { p: 18, s: "low" }, { p: 18, s: "low" }, { p: 17, s: "low" }, { p: 16, s: "low" },
      ],
    },
    none: {
      id: "none",
      label: "No battery",
      subtitle: "Power adapter",
      chip: "On power",
      power: "full",
      percent: null,
      statusLine: "No battery",
      health: null,
      awake: null,
      history: [],
    },
  };

  const SOUND_OUTPUTS = [
    { id: 1, name: "AirPods Pro", kind: "headphones" },
    { id: 2, name: "HISENSE 4K", kind: "display" },
    { id: 3, name: "MacBook Pro Speakers", kind: "laptop" },
  ];

  const CPU_SAMPLES = [18, 22, 20, 26, 34, 41, 38, 29, 25, 22, 19, 21, 24, 31, 46, 54, 48, 36, 28, 24, 21, 23, 27, 30, 26, 22, 20, 23, 25, 24];
  const CPU_CORES_P = [42, 38, 68, 29, 22, 19, 15, 27, 31, 18];
  const CPU_CORES_E = [14, 11, 16, 12];
  const CPU_APPS = [
    { initials: "Z", name: "Zed", pct: "11.4%", rel: 100 },
    { initials: "G", name: "Ghostty", pct: "5.2%", rel: 46 },
    { initials: "N", name: "Nimble", pct: "2.8%", rel: 25 },
    { initials: "S", name: "Safari", pct: "2.1%", rel: 18 },
  ];

  const MEM_APPS = [
    { initials: "Z", name: "Zed", gb: "4.6 GB", rel: 100 },
    { initials: "S", name: "Safari", gb: "3.9 GB", rel: 85 },
    { initials: "G", name: "Ghostty", gb: "1.8 GB", rel: 39 },
    { initials: "N", name: "Nimble", gb: "0.4 GB", rel: 9 },
  ];

  const KEY_ORDER = [
    { key: "a", code: "KeyA", badge: "⌥A", panel: "aiUsage", label: "AI usage" },
    { key: "w", code: "KeyW", badge: "⌥W", panel: "overview", label: "Workspaces" },
    { key: "p", code: "KeyP", badge: "⌥P", panel: "cpu", label: "CPU" },
    { key: "m", code: "KeyM", badge: "⌥M", panel: "memory", label: "Memory" },
    { key: "b", code: "KeyB", badge: "⌥B", panel: "battery", label: "Battery" },
    { key: "s", code: "KeyS", badge: "⌥S", panel: "volume", label: "Sound" },
    { key: "d", code: "KeyD", badge: "⌥D", panel: "clock", label: "Clock" },
  ];

  const WHAT_CHANGED = [
    {
      num: "01",
      title: "Unified capsule family & refined AI rings",
      summary: "Every icon shares a 14 pt optical grid and 1.5 px stroke; tabular numerals drop CPU's dead 3ch gap; 12 pt internal dividers separate grouped readings.",
      detail: "Keeps the shipped circular AI progress rings and refines them per theme (20 px rounded-cap on Monolith, 18 px butt-cap on Ember) with 30% / 10% thresholds, even-pace pips on the ring, and distinct stale/429 states; muted Volume dims its digits; Ember rest underlines calm to 28%.",
    },
    {
      num: "02",
      title: "Flush 32 pt notch & Auto / On / Off",
      summary: "Locks the MacBook bar and sleeve to the exact 32 pt camera height (eliminating the shipped 30/34/38 pt stair-step) with symmetric 10 pt camera gaps.",
      detail: "Adds per-display Notch: Auto, On (theme-matched obsidian sleeve on Monolith or chamfered cap on Ember for external monitors), and Off (unsplit Workspaces sitting clear beside the camera, never behind it).",
    },
    {
      num: "03",
      title: "Calm focus colour & opacity token",
      summary: "Decouples the active window focus ring from bright bar accent. Each theme and palette defines its own desaturated focus colour and default opacity.",
      detail: "Ember Carbon shifts from 100% neon #ffad60 to calm brass-amber #d69b62 at 45% (1.5 px); Monolith Obsidian uses brushed silver #c8d0dc at 52%. Live slider updates the desktop preview in real time.",
    },
    {
      num: "04",
      title: "Hover peeks, pinning & Option shortcuts",
      summary: "140 ms hover peek, 60 ms lateral glide across capsules without closing, 280 ms leave grace, and click-to-pin chrome distinction.",
      detail: "Pinned panels step up border contrast, elevation shadow, and a filled pin toggle. Direct Option chords (⌥A AI, ⌥B Battery, ⌥P CPU, ⌥M Memory, ⌥S Sound, ⌥D Clock, ⌥W Workspaces) toggle panels; ← / → cycle neighbours; Esc closes.",
    },
    {
      num: "05",
      title: "Zero-loss AI & Battery hover peeks",
      summary: "Tightened 400 px AI usage and 340 px Battery panels keep every PANELS.md field without clipping at 390 px phone width or 400 px real width.",
      detail: "Completions renders a clean dashed Unlimited chip, Antigravity prints Stale · 22 min ago inline, Claude surfaces the behind-pace runout callout, and Battery stacks its 4-row Health list cleanly.",
    },
  ];

  const SPECS = {
    monolith: {
      summary: "Smoked-glass floating capsules with a flush 32 pt obsidian notch sleeve, crisp 12 pt internal hairlines, and cool desaturated focus rings.",
      geometry: [
        { ctx: "MacBook · Top · Notch Auto / On", height: "32 pt (flush to camera)", margin: "0 pt sleeve · 2 pt cap top", radius: "9 pt cap · 12 pt sleeve", camera: "185 × 32 pt + 10 pt gap/side" },
        { ctx: "MacBook · Top · Notch Off", height: "32 pt row (28 pt caps)", margin: "2 pt top · 12 pt cam clear", radius: "9 pt cap · 9 pt ws", camera: "185 pt unmasked clear zone" },
        { ctx: "External · Top · Notch On", height: "32 pt (drawn sleeve)", margin: "0 pt sleeve · 2 pt cap top", radius: "9 pt cap · 12 pt sleeve", camera: "185 × 32 pt obsidian keystone" },
        { ctx: "External · Top · Notch Auto / Off", height: "30 pt cap (+ 6 pt margin)", margin: "6 pt outer · 6 pt cap gap", radius: "9 pt cap · 11 pt tab bottom", camera: "None (centred 34 pt tab)" },
        { ctx: "Bottom edge (any display)", height: "30 pt cap (+ 6 pt margin)", margin: "6 pt bottom · 6 pt cap gap", radius: "9 pt cap · 11 pt tab top", camera: "Inverted bottom tab / sleeve" },
      ],
      capsules: [
        { token: "Bar font", value: '"Geist Variable", system-ui, sans-serif · 13 pt / 500 · tabular-nums' },
        { token: "Mono / keycaps", value: '"Geist Mono Variable", ui-monospace · 10.5 pt / 600' },
        { token: "Material", value: "backdrop-filter: blur(28px) saturate(1.4); top 1 px specular rim + 1 px edge" },
        { token: "Capsule padding & gap", value: "padding-inline: 5 pt · item padding: 0 7 pt · hit height: 24–26 pt · group gap: 6 pt" },
        { token: "Intra-capsule divider", value: "1 × 12 pt vertical hairline · color-mix(in oklab, ink 14%, transparent)" },
        { token: "Workspace slot", value: "26 × 22 pt · radius 6.5 pt · 2 pt gap · 6 × 1.5 pt occupied dash" },
        { token: "AI usage rings", value: "By provider: 20 px ring (r=9.6, 2.15 stroke, round cap) around 10.5 px mark + amber even-pace pip; Lowest: 16 px ring; 30% warn / 10% bad thresholds; stale dashes track & mutes arc; 429 dots warn track" },
        { token: "Motion (Drop & Glide)", value: "Hover open 140 ms · lateral switch 60 ms · close grace 280 ms · panel 220 ms cubic-bezier(.22,1,.36,1) · ws spring 240 ms" },
      ],
      focusTable: [
        { variant: "Obsidian (Dark)", focus: "#c8d0dc", opacity: "52%", width: "1.5 px", feel: "Brushed silver hairline, calm over dark editors" },
        { variant: "Limestone (Light)", focus: "#2d3442", opacity: "38%", width: "1.5 px", feel: "Graphite pencil frame over pale documents" },
        { variant: "Lagoon (Dark)", focus: "#6ec4b4", opacity: "46%", width: "1.5 px", feel: "Muted sea-glass edge" },
        { variant: "Iris (Dark)", focus: "#a898dc", opacity: "48%", width: "1.5 px", feel: "Hushed lavender border" },
        { variant: "Glacier (Dark)", focus: "#7eaed9", opacity: "48%", width: "1.5 px", feel: "Frosted steel-blue border" },
      ],
      missingFields: [
        { field: "Bar.notch_mode: NotchMode (Auto | On | Off)", where: "src-tauri/src/bar/bar_presets.rs", why: "Per-display drawn notch control; today notch is strictly hardware-detected." },
        { field: "ThemePalette.focus, focusOpacity, focusWidth", where: "src/bar/themes/themes.ts & palettes.json", why: "Decouples calm window highlight from bright bar accent and feeds HighlightSettings." },
        { field: "ThemePalette.notchBg & divider", where: "src/bar/themes/themes.ts", why: "Gives the drawn notch keystone and intra-capsule hairlines explicit tokens." },
        { field: "data-pinned & data-keyboard on .bar-panel", where: "src/bar/BarWindow.tsx", why: "Lets CSS differentiate hover peek vs pinned elevation and keyboard focus chrome." },
        { field: "Option panel shortcuts (⌥A/B/P/M/S/D/W + ←/→)", where: "src/bar/hover.ts & BarWindow.tsx", why: "Direct Option-key toggle for each capsule panel, same-key close, and lateral neighbour cycling." },
        { field: "Notched sleeve height datum (32 pt vs max(notch, 38px))", where: "src/bar/themes/themes.css:305", why: "Locks sleeve and capsules to exact 32 pt camera height with zero stair-step." },
      ],
    },
    ember: {
      summary: "Opaque matte terminal strip with −12° slanted segments, calm 28% rest underlines that ignite on hover/pin, chamfered notch cap, and warm 45% brass-amber focus rings.",
      geometry: [
        { ctx: "MacBook · Top · Notch Auto / On", height: "32 pt strip (flush to camera)", margin: "0 pt strip · 5 pt seg inset", radius: "0 pt strip · 3 pt segment", camera: "185 × 32 pt + 10 pt gap/side" },
        { ctx: "MacBook · Top · Notch Off", height: "32 pt strip (22 pt segments)", margin: "0 pt strip · 12 pt cam clear", radius: "0 pt strip · 3 pt segment", camera: "185 pt flat matte span" },
        { ctx: "External · Top · Notch On", height: "32 pt strip (drawn cap)", margin: "0 pt strip · 5 pt seg inset", radius: "0 pt strip · 3 pt segment", camera: "185 × 32 pt chamfered ±12° cap" },
        { ctx: "External · Top · Notch Auto / Off", height: "28 pt strip (20 pt segments)", margin: "0 pt strip · 4 pt seg inset", radius: "0 pt strip · 3 pt segment", camera: "None (centred slanted WS seg)" },
        { ctx: "Bottom edge (any display)", height: "28 pt strip (32 pt if Notch On)", margin: "0 pt flush · 1 px top edge", radius: "0 pt strip · 3 pt segment", camera: "Inverted bottom chamfered cap" },
      ],
      capsules: [
        { token: "Bar font", value: '"Geist Mono Variable", ui-monospace, monospace · 12 pt / 500 · tabular-nums' },
        { token: "Segment slant", value: "skewX(-12deg) on segment backing & internal 1 × 11 pt dividers (un-skewed text)" },
        { token: "Rest vs Active accent", value: "1.5 pt foot line at 28% opacity at rest → 100% + soft glow on hover / pinned" },
        { token: "Segment padding & gap", value: "padding-inline: 11 pt (optical slant compensation) · item gap: 6 pt · seg gap: 5 pt" },
        { token: "Workspace slot", value: "26 × 20 pt slanted block · active hot accent + dark ink · 4 × 2 pt amber occupied bar" },
        { token: "AI usage rings", value: "By provider: 18 px ring (r=9.6, 2.4 stroke, butt cap) around 9.5 px mark + amber even-pace pip; Lowest: 15 px ring; 30% warn / 10% bad thresholds; stale dashes track & mutes arc; 429 dots warn track" },
        { token: "Panel material", value: "Opaque panel surface (blur: 0) · 6 pt radius · 1 px accent hairline · −12° amber title tab" },
        { token: "Motion (Crisp Snap)", value: "Hover open 140 ms · lateral switch 60 ms · close grace 280 ms · panel 160 ms cubic-bezier(.2,.9,.15,1) · zero bounce" },
      ],
      focusTable: [
        { variant: "Carbon (Dark · Default)", focus: "#d69b62", opacity: "45%", width: "1.5 px", feel: "Desaturated warm brass-amber — calm all-day contrast over #08090b" },
        { variant: "Dusk (Dark)", focus: "#d4955e", opacity: "48%", width: "1.5 px", feel: "Soft toasted amber over espresso dark" },
        { variant: "Noon (Light)", focus: "#b56d2c", opacity: "42%", width: "1.5 px", feel: "Muted burnt sienna over warm sandstone" },
        { variant: "Copper (Dark)", focus: "#d18464", opacity: "46%", width: "1.5 px", feel: "Hushed terracotta copper ring" },
        { variant: "Juniper (Dark)", focus: "#5cb899", opacity: "45%", width: "1.5 px", feel: "Calm sage-emerald ring over pine" },
      ],
      missingFields: [
        { field: "Bar.notch_mode: NotchMode (Auto | On | Off)", where: "src-tauri/src/bar/bar_presets.rs", why: "Enables Ember's chamfered drawn notch cap on external displays or removes it on MacBook." },
        { field: "ThemePalette.focus, focusOpacity, focusWidth", where: "src/bar/themes/themes.ts & palettes.json", why: "Replaces full-strength #ffad60 highlight with calm #d69b62 @ 45% on Carbon." },
        { field: "ThemePalette.notchBg", where: "src/bar/themes/themes.ts", why: "Draws #241912 espresso camera cap on Ember Noon (light) instead of harsh raw black." },
        { field: "Ember slant token (--ember-skew: -12deg)", where: "src/bar/themes/themes.css:156", why: "Refines -14deg to -12deg for cleaner mono optical alignment and slanted dividers." },
        { field: "data-pinned & data-keyboard on .bar-panel", where: "src/bar/BarWindow.tsx", why: "Shows pinned amber top rim + filled pin button and keyboard shortcut footer strip." },
        { field: "Option panel shortcuts (⌥A/B/P/M/S/D/W + ←/→)", where: "src/bar/hover.ts & BarWindow.tsx", why: "Keyboard-first toggle for every segment panel without touching the pointer, plus ←/→ neighbour cycling." },
      ],
    },
  };

  return {
    DISPLAYS,
    PALETTES,
    ICONS,
    providerMarkSvg,
    wallpaperSvg,
    WORKSPACES,
    AI_ACCOUNTS_DEFAULT,
    AI_ACCOUNTS_ALERTS,
    BATTERY_STATES,
    SOUND_OUTPUTS,
    CPU_SAMPLES,
    CPU_CORES_P,
    CPU_CORES_E,
    CPU_APPS,
    MEM_APPS,
    KEY_ORDER,
    WHAT_CHANGED,
    SPECS,
  };
})();
