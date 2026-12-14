import { useState, type ReactNode } from "react";
import { Switch } from "../app/controls";
import { Icon } from "../app/icons";
import { hasMenuBar, useHost } from "../app/platform";
import { useToast } from "../app/toast";
import type { BarDisplayStatus, BarPosition, BarPreview, BarSettingsRequest, CapsuleId, PresetSummary } from "../bar/api";
import { DEFAULT_LAYOUT_NOTICE } from "../bar/notice/layoutNotice";
import LayoutChanges from "./bar-page/LayoutChanges";
import PresetCard from "./bar-page/PresetCard";
import WallpaperCard from "./bar-page/WallpaperCard";
import { themeOf } from "../bar/themes/themes";
import { widgetsOf, type Placed } from "./bar-page/arrangement";
import WhatShowsCard from "./bar-page/WhatShowsCard";
import { KIND, mapLabel, positionFor, positionPhrase, presetName } from "./bar-page/words";
import { DisplayHead, PageHead } from "./PageParts";
import type { BarSettings } from "./useBarSettings";
import "./bar-page/bar-page.css";

export interface BarMapOptions {
  onSelect: (id: string) => void;
  labels: Record<string, { text: string; tag?: string }>;
  off: boolean;
  preview?: { display: string; bars: BarPreview[] };
}

function restoring(display: BarDisplayStatus): BarSettingsRequest {
  const own = display.own;
  if (display.using.arrangement) return { display: { id: display.id, layout: display.using.arrangement } };
  return { display: own ? { id: display.id, preset: own.preset, ...(own.position && { position: own.position }) } : { id: display.id, preset: "" } };
}

function displayTags(display: BarDisplayStatus, many: boolean): { label: string }[] {
  return [
    many && display.main && "Main",
    display.builtIn ? "Built-in" : "External",
    display.notched && "Notch",
    display.kind === "ultrawide" && "Ultrawide",
  ].filter((label): label is string => !!label).map((label) => ({ label }));
}

export default function BarPage({ bar, saveStatus, display: start, map }: {
  bar: BarSettings;
  saveStatus: ReactNode;
  display?: string;
  map: (selected: string | null, options: BarMapOptions) => ReactNode;
}) {
  const menuBar = hasMenuBar(useHost());
  const toast = useToast();
  const { status, save } = bar;
  const [chosen, setChosen] = useState(start ?? null);
  const [trying, setTrying] = useState<{ display: string; preset: string } | null>(null);
  const on = status?.enabled ?? false;
  const displays = status?.displays ?? [];
  const many = displays.length > 1;
  const selected = displays.find((display) => display.id === chosen) ?? displays.find((display) => display.main) ?? displays[0];
  const presets = status?.presets ?? [];
  // A user preset drawn in Monolith or Ember offers that theme's wallpapers too.
  const theme = selected ? themeOf(presets.find((preset) => preset.id === selected.using.preset)?.skin ?? selected.using.preset) : null;

  const change = (request: BarSettingsRequest, said?: string, undo?: BarSettingsRequest[]) => {
    void save(request).then((next) => {
      if (!next || !said) return;
      toast(said, "ok", undo && { label: "Undo", run: () => void undo.reduce((done, step) => done.then(() => save(step)), Promise.resolve<unknown>(null)) });
    });
  };

  const choose = (display: BarDisplayStatus, preset: PresetSummary) => {
    if (display.using.explicit && display.using.preset === preset.id) return;
    const position = positionFor(preset, display.using.position);
    const moved = position !== display.using.position && !preset.fixedPosition;
    change(
      { display: { id: display.id, preset: preset.id, ...(position !== preset.defaultPosition && { position }) } },
      `${display.name} uses ${preset.name}${moved ? `, ${positionPhrase(position)}` : ""}.`,
      [restoring(display)],
    );
  };
  const followDefault = (display: BarDisplayStatus) => {
    if (!display.using.explicit) return;
    change({ display: { id: display.id, preset: "" } }, `${display.name} uses the default again.`, [restoring(display)]);
  };
  const place = (display: BarDisplayStatus, position: BarPosition) => {
    if (position === display.using.position) return;
    change({ display: { id: display.id, position } },
      `${display.name} has ${presetName(presets, display.using.preset)} ${positionPhrase(position)}.`, [restoring(display)]);
  };
  const everyDisplay = (display: BarDisplayStatus) => {
    const before = display.defaultChoice;
    change({ setDefault: display.id },
      `${presetName(presets, display.using.preset)} is now the default for ${KIND[display.kind].many}.`,
      [{ display: { id: display.id, preset: before.preset, position: before.position } }, { setDefault: display.id }, restoring(display)]);
  };
  const show = (display: BarDisplayStatus, id: CapsuleId, enabled: boolean) => {
    change({ display: { id: display.id, widgets: widgetsOf(display.whatShows.map((row) => row.id === id ? { ...row, enabled } : row)) } });
  };
  const arrange = (display: BarDisplayStatus, list: Placed[]) => {
    change({ display: { id: display.id, widgets: widgetsOf(list) } });
  };
  const reset = (display: BarDisplayStatus) => {
    change({ display: { id: display.id, resetWidgets: true } },
      `${display.name} shows ${presetName(presets, display.using.preset)}’s capsules again.`,
      [{ display: { id: display.id, widgets: widgetsOf(display.whatShows) } }]);
  };
  const folder = () => change({ revealPresetsFolder: true });

  const tried = on && selected && trying?.display === selected.id && trying.preset !== selected.using.preset ? trying.preset : null;
  const preview = tried && selected ? { display: selected.id, bars: selected.previews[tried] ?? [] } : undefined;
  const labels = Object.fromEntries(displays.map((display) => [display.id, {
    text: !on ? "No bar" : preview?.display === display.id ? `Trying ${presetName(presets, tried ?? "")}` : mapLabel(display, presets),
    tag: on && display.fallback ? (status?.topOnly ? "Shown at the top" : "Shown differently") : undefined,
  }]));
  const sub = !status ? "Loading…" : !on ? "Off. Windows use the full height of each display."
    : many ? "Choose a theme for each display. Tiled windows leave room for the bar." : "Choose how the bar looks. Tiled windows leave room for it.";

  return (
    <div className="wp-page bp-page">
      <PageHead title="Workspace bar" saveStatus={saveStatus} sub={sub}
        tools={<label className="ws-toggle wp-head-switch">
          <span aria-hidden="true">{on ? "On" : "Off"}</span>
          <Switch label="Show the Workspace bar" checked={on} disabled={!status} onChange={(enabled) => change({ enabled })} />
        </label>} />
      {menuBar && status && !status.menuBarAutoHide && <p className="notice info">
        <Icon name="info" />
        <span>To make room for the Workspace bar, set <b>Automatically hide and show the menu bar</b> to <b>Always</b> in System Settings.</span>
        <button type="button" className="btn sm" onClick={() => change({ openMenuBarSettings: true })}>Open System Settings</button>
      </p>}
      {status?.presetProblems.map((problem) => <p key={problem.file} className="notice warn" role="status">
        <Icon name="warn" />
        <span>Nimble skipped <code>presets/{problem.file}</code>: {problem.message}</span>
        <button type="button" className="btn sm" onClick={folder}>Open presets folder</button>
      </p>)}
      {status && !on && <p className="notice info bp-off">
        <Icon name="info" />
        <span><b>The Workspace bar is off.</b> Turn it on to show Workspaces, the front app and readings on each display. Your themes and what each display shows are kept.</span>
        <button type="button" className="btn sm ink" onClick={() => change({ enabled: true })}>Turn on</button>
      </p>}
      {status && map(selected?.id ?? null, { onSelect: setChosen, labels, off: !on, preview })}
      {selected && <section className="wp-sel" aria-labelledby="ws-bar-display">
        <DisplayHead id="ws-bar-display" name={selected.name} size={`${selected.size[0]} × ${selected.size[1]}`} tags={displayTags(selected, many)} />
        <div className="bp-stack" key={selected.id}>
          <PresetCard display={selected} presets={presets} problems={status?.presetProblems ?? []} many={many}
            onChoose={(preset) => choose(selected, preset)} onDefault={() => followDefault(selected)} onPosition={(position) => place(selected, position)}
            onEveryDisplay={() => everyDisplay(selected)} onFolder={folder}
            onPreview={(preset) => setTrying(preset ? { display: selected.id, preset } : null)} />
          {theme && <WallpaperCard theme={theme} size={selected.size} />}
          <WhatShowsCard display={selected} capsules={status?.capsules ?? []} presetName={presetName(presets, selected.using.preset)}
            onChange={(id, enabled) => show(selected, id, enabled)} onArrange={(list) => arrange(selected, list)} onReset={() => reset(selected)} />
          {status && <LayoutChanges value={status.layoutNotice ?? DEFAULT_LAYOUT_NOTICE} onChange={(layoutNotice) => change({ layoutNotice })} />}
        </div>
      </section>}
      {status && !selected && <LayoutChanges value={status.layoutNotice ?? DEFAULT_LAYOUT_NOTICE} onChange={(layoutNotice) => change({ layoutNotice })} />}
    </div>
  );
}
