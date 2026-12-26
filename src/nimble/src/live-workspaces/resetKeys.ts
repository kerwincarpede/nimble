import type { MenuItem } from "../leader/types";
import { labelOf } from "../leader/keymap";
import { stable } from "../leader/useLeaders";
import { chordId, directKeys, reservedBy, workspaceActionChords, workspaceLayer } from "./keyBindings";
import { applyStyle, currentStyle, DEFAULT_STYLE, defaultModifier, placeId, planStyle, type StyleChoice, type StyleContext, type StylePlan } from "./keyStyles";
import type { ShortcutValue, TilingSettings, WorkspaceLayer } from "./tiling";

export interface MovedAction {
  label: string;
  from: string;
  to: string | null;
}

export interface KeyReset {
  current: StyleChoice | null;
  choice: StyleChoice;
  plan: StylePlan;
  moved: MovedAction[];
  settings: TilingSettings;
}

const LAYER_MODIFIER = "Alt";
const SPARE_KEYS = [..."abcdefghijklmnopqrstuvwxyz0123456789"];

function itemChord(modifier: string, key: string): string {
  return `${modifier}+${/^[a-z]$/.test(key) ? key.toUpperCase() : key}`;
}

function moveItems({ items, modifier }: WorkspaceLayer, plan: StylePlan, { platform, layout, leaderKeys }: StyleContext): { items: MenuItem[]; moved: MovedAction[] } {
  const chordOf = (key: string) => itemChord(LAYER_MODIFIER, key);
  const taken = new Set([
    ...plan.bound.filter(({ group }) => group !== "Service mode").map(({ chord }) => placeId(chord, layout)),
    ...leaderKeys.map(({ key }) => placeId(key, layout)),
  ]);
  const free = (key: string) => !taken.has(placeId(chordOf(key), layout)) && !reservedBy(chordOf(key), platform);
  const staying = new Set(items.filter(({ key }) => free(key)));
  for (const { key } of staying) taken.add(placeId(chordOf(key), layout));
  const moved: MovedAction[] = [];
  const next = items.flatMap((item) => {
    if (staying.has(item)) {
      if (modifier !== LAYER_MODIFIER) moved.push({ label: labelOf(item), from: itemChord(modifier, item.key), to: chordOf(item.key) });
      return [item];
    }
    const key = SPARE_KEYS.find(free);
    moved.push({ label: labelOf(item), from: itemChord(modifier, item.key), to: key ? chordOf(key) : null });
    if (!key) return [];
    taken.add(placeId(chordOf(key), layout));
    return [{ ...item, key }];
  });
  return { items: next, moved };
}

export function resetKeys(settings: TilingSettings | null, context: StyleContext): KeyReset {
  const { platform, layout } = context;
  const current = currentStyle(settings, context);
  const choice = current ?? { style: settings?.layout === "scrolling" ? "scrolling" : DEFAULT_STYLE, modifier: defaultModifier(platform, layout) };
  const layer = workspaceLayer(settings);
  const commands = Object.fromEntries(Object.entries(directKeys(settings, platform)).filter(([, value]) => typeof value !== "string"));
  const bare: TilingSettings = {
    ...settings,
    shortcuts: { ...settings?.shortcuts, direct: commands, service: {}, workspaceLayer: { ...layer, modifier: LAYER_MODIFIER, enabled: true, items: [] } },
  };
  const wanted = planStyle(choice, context, bare);
  const actions = new Set(layer.items.map(({ key }) => placeId(itemChord(LAYER_MODIFIER, key), layout)));
  const plan = planStyle(choice, context, bare, null, new Set(wanted.clashes.map(({ id }) => id)), actions);
  const styled = applyStyle(bare, plan, context);
  const { items, moved } = moveItems(layer, plan, context);
  return {
    current, choice, plan,
    moved: [...plan.clashes.map(({ own, chord, movedTo }) => ({ label: own, from: chord, to: movedTo ?? null })), ...moved],
    settings: { ...styled, shortcuts: { ...styled.shortcuts, workspaceLayer: { ...workspaceLayer(styled), items } } },
  };
}

export interface ShortcutChange {
  before: TilingSettings | null;
  after: TilingSettings | null;
}

const equal = (a: unknown, b: unknown) => stable(a) === stable(b);

function undoKeys<T extends ShortcutValue>(now: Record<string, T> = {}, before: Record<string, T> = {}, after: Record<string, T> = {}): { kept: Record<string, T>; restored: Record<string, T> } {
  const byId = (keys: Record<string, T>) => new Map(Object.entries(keys).map(([chord, value]) => [chordId(chord), value]));
  const [was, became, current] = [before, after, now].map(byId);
  const untouched = (id: string) => equal(current.get(id) ?? null, became.get(id) ?? null);
  const only = (keys: Record<string, T>, wanted: (id: string) => boolean) => Object.fromEntries(Object.entries(keys).filter(([chord]) => wanted(chordId(chord))));
  return { kept: only(now, (id) => !untouched(id) || (!was.has(id) && !became.has(id))), restored: only(before, untouched) };
}

function without<T extends ShortcutValue>(keys: Record<string, T>, taken: Set<string>): Record<string, T> {
  return Object.fromEntries(Object.entries(keys).filter(([chord]) => !taken.has(chordId(chord))));
}

export function undoShortcuts(settings: TilingSettings, { before, after }: ShortcutChange): TilingSettings {
  const direct = undoKeys(settings.shortcuts?.direct, before?.shortcuts?.direct, after?.shortcuts?.direct);
  const service = undoKeys(settings.shortcuts?.service, before?.shortcuts?.service, after?.shortcuts?.service);
  const actionsBefore = workspaceActionChords(before);
  const putBack = equal(workspaceLayer(settings), workspaceLayer(after)) && !Object.keys(direct.kept).some((chord) => actionsBefore.has(chordId(chord)));
  const shortcuts = { ...settings.shortcuts, workspaceLayer: putBack ? before?.shortcuts?.workspaceLayer : settings.shortcuts?.workspaceLayer };
  return {
    ...settings,
    shortcuts: {
      ...shortcuts,
      direct: { ...without(direct.restored, workspaceActionChords({ shortcuts })), ...direct.kept },
      service: { ...service.restored, ...service.kept },
    },
  };
}
