import type { ConfigureId } from "./dialogs/WidgetsDialog";
import { useState, type ReactNode } from "react";
import { Switch } from "../../app/controls";
import { Icon } from "../../app/icons";
import { hasMenuBar, showsBar, useHost } from "../../app/platform";
import type { BarPreview, BarSettingsRequest, FocusStyle } from "../../bar/api";
import { DEFAULT_LAYOUT_NOTICE } from "../../bar/notice/layoutNotice";
import { paletteOf } from "../../bar/themes/paletteChoices";
import { themeOf } from "../../bar/themes/themes";
import { canDraw, effectiveFocus, type ThemeAccent } from "../../focus/highlight";
import { useHighlight } from "../../focus/useHighlight";
import { useHighlightSupport } from "../../focus/useHighlightSupport";
import LayoutChanges from "../bar-page/LayoutChanges";
import { placeText, presetName } from "../bar-page/words";
import type { NotConnected } from "../map/remembered";
import { focusOn, TITLE_ID } from "../page";
import { PageHead } from "../PageParts";
import type { BarSettings } from "../useBarSettings";
import BarPicture from "./BarPicture";
import ColourShelf from "./ColourShelf";
import DisplaySection from "./DisplaySection";
import FocusRow from "./FocusRow";
import PercentagesRow from "./PercentagesRow";
import Said from "./Said";
import { SectionHead } from "./SectionHead";
import SettingRow from "./SettingRow";
import ThemeShelf from "./ThemeShelf";
import { useChanges } from "./useChanges";
import "./themes-page.css";

export interface ThemeMapOptions {
  onSelect?: (id: string) => void;
  labels: Record<string, { text: string; tag?: string }>;
  off: boolean;
  bars?: Record<string, BarPreview[]>;
  focus: { look: FocusStyle; accent: ThemeAccent } | null;
}

export default function ThemesPage({ bar, connected, saveStatus, display: start, configure, map, away = [] }: {
  bar: BarSettings;
  connected: { id: string }[];
  away?: NotConnected[];
  saveStatus: ReactNode;
  display?: string;
  configure?: ConfigureId;
  map: (selected: string | null, options: ThemeMapOptions) => ReactNode;
}) {
  const host = useHost();
  const barShown = showsBar(host);
  const { status, save } = bar;
  const [highlight] = useHighlight();
  const support = useHighlightSupport();
  const [chosen, setChosen] = useState(start ?? null);
  const [trying, setTrying] = useState<string | null>(null);
  const { make, undoOf, said } = useChanges(save);
  const change = (request: BarSettingsRequest) => void save(request);

  if (!status) return <div className="wp-page tp-page"><PageHead title="Themes" saveStatus={saveStatus} sub="Loading…" /></div>;

  const { presets, displays, enabled: on } = status;
  const preset = presets.find((entry) => entry.id === status.theme);
  const name = presetName(presets, status.theme);
  const theme = preset?.source === "shipped" ? themeOf(preset.id) : null;
  const focus = status.focus[status.theme];
  const gone = displays.some((entry) => entry.id === chosen) ? undefined : away.find((entry) => entry.id === chosen);
  const selected = gone ? undefined : displays.find((entry) => entry.id === chosen) ?? displays.find((entry) => entry.main) ?? displays[0];
  const many = displays.length > 1;
  const split = barShown && !!(selected ?? gone);
  const tried = trying !== null && trying !== status.theme ? presets.find((entry) => entry.id === trying) : undefined;
  const drawnFocus = status.focus[tried?.id ?? status.theme];
  const themeBar = selected?.previews[status.theme]?.[0];
  const folder = () => change({ revealPresetsFolder: true });

  const labels = Object.fromEntries(connected.map(({ id }) => {
    const entry = displays.find((display) => display.id === id);
    return [id, {
      text: tried ? `Trying ${tried.name}` : !barShown || !entry ? "" : on ? placeText(entry, many) : "No bar",
      tag: barShown && on && entry?.fallback ? (status.topOnly ? "Shown at the top" : "Shown differently") : undefined,
    }];
  }));
  const sub = !barShown ? "One theme for every display. It sets the colours and how the focused window is marked."
    : many ? "One theme for every display. Select a display to choose what it shows." : "Choose how the bar and the focused window look.";

  const colours = theme && preset && <ColourShelf key={theme.id} theme={theme} preset={preset} palette={status.palettes[theme.id]} undo={undoOf(`colours ${theme.id}`, "colour change")} onChoose={(next) => {
    const before = paletteOf(theme, status.palettes[theme.id]).name;
    if (next !== before) void make({
      part: `colours ${theme.id}`, request: { palette: { theme: theme.id, name: next } }, undo: { palette: { theme: theme.id, name: before } },
      text: `${name} uses ${paletteOf(theme, next).title}.`,
    });
  }} />;

  return (
    <div className="wp-page tp-page">
      <PageHead title="Themes" saveStatus={saveStatus} sub={sub} />
      <Said {...said} />
      {hasMenuBar(host) && !status.menuBarAutoHide && <p className="notice info">
        <Icon name="info" />
        <span>To make room for the Workspace bar, set <b>Automatically hide and show the menu bar</b> to <b>Always</b> in System Settings.</span>
        <button type="button" className="btn sm" onClick={() => change({ openMenuBarSettings: true })}>Open System Settings</button>
      </p>}
      {status.presetProblems.map((problem) => <p key={problem.file} className="notice warn" role="status">
        <Icon name="warn" />
        <span>Nimble skipped <code>presets/{problem.file}</code>: {problem.message}</span>
        <button type="button" className="btn sm" onClick={folder}>Open presets folder</button>
      </p>)}
      {barShown && !on && <p className="notice info">
        <Icon name="info" />
        <span><b>The Workspace bar is off.</b> Windows use the full height of each display. Your theme and what each display shows are kept.</span>
        <button type="button" className="btn sm ink" onClick={() => {
          focusOn(TITLE_ID);
          change({ enabled: true });
        }}>Turn on</button>
      </p>}
      {map(barShown ? gone?.id ?? selected?.id ?? null : null, {
        onSelect: barShown ? setChosen : undefined, labels, off: !on,
        bars: tried && on ? Object.fromEntries(displays.map((entry) => [entry.id, entry.previews[tried.id] ?? entry.bars])) : undefined,
        focus: highlight.enabled && canDraw(support) && drawnFocus ? { look: effectiveFocus(drawnFocus), accent: drawnFocus.accent } : null,
      })}
      <div className="tp-split" data-split={split || undefined}>
        <div className="tp-main">
          <ThemeShelf status={status} undo={undoOf("theme", "theme change")} onPreview={setTrying} onFolder={folder} onChoose={(next) => {
            if (next.id !== status.theme) void make({ part: "theme", request: { theme: next.id }, undo: { theme: status.theme }, text: `Every display uses ${next.name}.` });
          }} />
          {!split && colours}
          <section id="ws-theme-customise" tabIndex={-1} className="tp-section" aria-labelledby="ws-theme-customise-title">
            <SectionHead id="ws-theme-customise" title={`Customise ${name}`} scope="Every display" />
            <div className="tp-rows">
              {preset && focus && <FocusRow key={preset.id} theme={preset} focus={focus} undo={undoOf(`focus ${preset.id}`, "window focus change")} onChange={(overrides, text, visit) => void make({
                part: `focus ${preset.id}`, request: { focus: { theme: preset.id, overrides } }, undo: { focus: { theme: preset.id, overrides: focus.overrides } }, text, visit,
              })} />}
              {barShown && <SettingRow title="Workspace bar" line={on ? "On every display" : "Off"} picture={<BarPicture on={on} bar={themeBar} />}>
                <Switch label="Show the Workspace bar" checked={on} onChange={(enabled) => change({ enabled })} />
              </SettingRow>}
              {barShown && <PercentagesRow shown={status.showPercentages} theme={themeOf(themeBar?.display.preset?.skin ?? status.theme)} bar={themeBar} undo={undoOf("percentages", "percentages change")}
                onChange={(showPercentages) => void make({
                  part: "percentages", request: { showPercentages }, undo: { showPercentages: !showPercentages },
                  text: showPercentages ? "The bar shows percentages." : "The bar shows icons without percentages.",
                })} />}
              {barShown && <LayoutChanges value={status.layoutNotice ?? DEFAULT_LAYOUT_NOTICE} onChange={(layoutNotice) => change({ layoutNotice })} />}
            </div>
          </section>
        </div>
        {split && <div className="tp-side">
          <DisplaySection status={status} display={selected} gone={gone} away={away} theme={preset}
            configure={configure}
            undo={selected && undoOf(`display ${selected.id}`, `change on ${selected.name}`)} onSelect={setChosen} onForget={(forget) => change({ forget })}
            onChange={(request, undo, text, visit) => selected && void make({
              part: `display ${selected.id}`, request: { display: { id: selected.id, ...request } }, undo: { display: { id: selected.id, ...undo } }, text, visit,
            })} />
          {colours}
        </div>}
      </div>
    </div>
  );
}
