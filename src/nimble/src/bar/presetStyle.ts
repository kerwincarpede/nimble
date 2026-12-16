import { DEFAULT_PRESET, presetValues, type PresetValues, type StoredPreset } from "./preset";
import { themeOf, themeTokenOverrides, themeTokensWith } from "./themes/themes";

const FONTS = {
  geist: '"Geist Variable", system-ui, sans-serif',
  inter: '"Inter Variable", "Inter", system-ui, sans-serif',
  sf: 'system-ui, -apple-system, sans-serif',
} as const;

export interface PresetStyle {
  style: Record<`--${string}`, string>;
  data: Record<`data-${string}`, string | undefined>;
}

const pt = (value: number) => `${value}px`;

function presetData(p: PresetValues, skin: string | undefined): Record<`data-${string}`, string | undefined> {
  return {
    "data-bar-theme": p.theme,
    "data-group": p.group,
    "data-sleeve": p.sleeve,
    "data-ink": p.ink,
    "data-marker": p.cur,
    "data-marker-fill": p.curFill === "accent" ? "accent" : undefined,
    "data-ws-place": p.wsPlace,
    "data-cap-align": p.capAlign,
    "data-rail-align": p.railAlign,
    "data-dividers": p.dividers ? "" : undefined,
    "data-ext-cam": p.extCam ? "" : undefined,
    "data-open": p.open,
    "data-sweep": p.sweep ? "" : undefined,
    "data-intro": p.intro ? "" : undefined,
    "data-effects": p.effects === "nimble" ? undefined : p.effects,
    "data-skin": skin,
  };
}

export function barPresetStyle(stored: StoredPreset | undefined, p: PresetValues = presetValues(stored)): PresetStyle {
  const theme = themeOf(stored?.skin);
  const style: Record<`--${string}`, string> = theme
    ? { ...themeTokenOverrides(theme.id, { dark: stored?.dark, light: stored?.light, panelBlur: stored?.panelBlur }) }
    : {};
  const d = DEFAULT_PRESET;
  if (p.capH !== d.capH) style["--cap-h"] = pt(p.capH);
  if (p.capR !== d.capR) style["--cap-r"] = pt(p.capR);
  if (p.gap !== d.gap) style["--cap-gap"] = pt(p.gap);
  if (p.capPad !== d.capPad) style["--cap-pad"] = pt(p.capPad);
  if (p.itemGap !== d.itemGap) style["--cap-item-gap"] = pt(p.itemGap);
  if (p.inset !== d.inset) style["--cap-inset"] = pt(p.inset);
  if (p.edge !== d.edge) style["--cap-edge"] = pt(p.edge);
  if (p.panelR !== d.panelR) style["--panel-r"] = pt(p.panelR);
  if (p.flare !== d.flare) style["--sleeve-flare"] = pt(p.flare);
  if (p.sleeveR !== d.sleeveR) style["--sleeve-r"] = pt(p.sleeveR);
  if (p.sleevePad !== d.sleevePad) style["--sleeve-pad"] = pt(p.sleevePad);
  if (p.camPad !== d.camPad) style["--cam-pad"] = pt(p.camPad);
  if (p.extH !== d.extH) style["--ext-h"] = pt(p.extH);
  if (p.slot !== d.slot) style["--slot-w"] = pt(p.slot);
  if (p.slotH !== d.slotH) style["--slot-h"] = pt(p.slotH);
  if (p.slotR !== d.slotR) style["--slot-r"] = pt(p.slotR);
  if (p.tint !== d.tint) style["--glass-tint"] = String(p.tint);
  if (p.rim !== d.rim) style["--glass-rim"] = String(p.rim);
  if (p.edgeA !== d.edgeA) style["--glass-edge"] = String(p.edgeA);
  if (p.shadow !== d.shadow) style["--glass-shadow"] = String(p.shadow);
  if (p.spec !== d.spec) style["--glass-spec"] = String(p.spec);
  if (p.ptint !== d.ptint) style["--panel-tint"] = String(p.ptint);
  if (theme) style["--bar-ui"] = theme.font;
  else if (p.font !== d.font) style["--bar-ui"] = FONTS[p.font];
  if (p.size !== d.size) style["--bar-size"] = pt(p.size);
  if (p.weight !== d.weight) style["--bar-weight"] = String(p.weight);
  if (p.tracking !== d.tracking) style["--bar-tracking"] = `${p.tracking}em`;
  if (p.nums !== d.nums) style["--bar-nums"] = p.nums === "tabular" ? "tabular-nums" : "proportional-nums";
  if (p.speed !== d.speed) style["--motion-speed"] = String(p.speed);
  if (p.bounce !== d.bounce) {
    style["--motion-bounce"] = String(p.bounce);
    style["--motion-spring"] = `cubic-bezier(.34, ${(1 + 0.56 * p.bounce).toFixed(2)}, .64, 1)`;
  }
  if (p.stagger !== d.stagger) style["--motion-stagger"] = `${p.stagger}ms`;
  return { style, data: presetData(p, theme?.id) };
}

export function presetStyle(stored: StoredPreset | undefined, p: PresetValues = presetValues(stored)): PresetStyle {
  const theme = themeOf(stored?.skin);
  return {
    style: {
      ...(theme ? themeTokensWith(theme.id, { dark: stored?.dark, light: stored?.light, panelBlur: stored?.panelBlur }) : {}),
      "--cap-h": pt(p.capH),
      "--cap-r": pt(p.capR),
      "--cap-gap": pt(p.gap),
      "--cap-pad": pt(p.capPad),
      "--cap-item-gap": pt(p.itemGap),
      "--cap-inset": pt(p.inset),
      "--cap-edge": pt(p.edge),
      "--panel-r": pt(p.panelR),
      "--sleeve-flare": pt(p.flare),
      "--sleeve-r": pt(p.sleeveR),
      "--sleeve-pad": pt(p.sleevePad),
      "--cam-pad": pt(p.camPad),
      "--ext-h": pt(p.extH),
      "--slot-w": pt(p.slot),
      "--slot-h": pt(p.slotH),
      "--slot-r": pt(p.slotR),
      "--glass-tint": String(p.tint),
      "--glass-rim": String(p.rim),
      "--glass-edge": String(p.edgeA),
      "--glass-shadow": String(p.shadow),
      "--glass-spec": String(p.spec),
      "--panel-tint": String(p.ptint),
      "--bar-ui": theme ? theme.font : FONTS[p.font],
      "--bar-size": pt(p.size),
      "--bar-weight": String(p.weight),
      "--bar-tracking": `${p.tracking}em`,
      "--bar-nums": p.nums === "tabular" ? "tabular-nums" : "proportional-nums",
      "--motion-speed": String(p.speed),
      "--motion-bounce": String(p.bounce),
      "--motion-stagger": `${p.stagger}ms`,
      "--motion-spring": `cubic-bezier(.34, ${(1 + 0.56 * p.bounce).toFixed(2)}, .64, 1)`,
    },
    data: presetData(p, theme?.id),
  };
}
