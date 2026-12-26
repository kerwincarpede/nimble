import { useEffect, useRef, useState, type ReactNode } from "react";
import Dialog from "../../app/Dialog";
import { Icon } from "../../app/icons";
import { AiUsageChoices } from "../../bar/AiUsageAccounts";
import type { CapsuleId } from "../../bar/api";
import { GithubChoices } from "../../bar/GithubChoices";
import { Octicon } from "../../bar/github/Octicon";
import { themeOf, type Theme } from "../../bar/themes/themes";
import { hasDialog, widgetById } from "../../bar/widgets";
import { widgetsOf } from "../bar-page/arrangement";
import { presetName } from "../bar-page/words";
import MenuBarNotice from "../MenuBarNotice";
import { focusOn, TITLE_ID, type WidgetSetup } from "../page";
import { PageHead } from "../PageParts";
import Said from "../themes-page/Said";
import type { ThemeMapOptions } from "../themes-page/ThemesPage";
import { newVisit, useChanges, type Undo } from "../themes-page/useChanges";
import type { BarSettings } from "../useBarSettings";
import PercentagesRow from "./PercentagesRow";
import { shownOn } from "./setup";
import WidgetsPanel, { PANEL_ID } from "./WidgetsPanel";
import "../themes-page/themes-page.css";

const SETUP_WIDGET: Record<WidgetSetup, CapsuleId> = { aiUsage: "ai", github: "github" };

/** Where focus goes after a dialog the bar opened: the widget's own Configure button, or the page title. */
function returnFocus(widget: CapsuleId) {
  const configure = document.querySelector<HTMLElement>(`#${PANEL_ID} [aria-label="Configure ${widgetById(widget).label}"]`);
  if (configure) configure.focus();
  else focusOn(TITLE_ID);
}

interface Percentages {
  shown: boolean;
  theme: Theme | null;
  undo?: Undo;
  onChange: (shown: boolean) => void;
}

/** One widget's dialog: its set-up, such as AI usage's accounts, and its Percentages switch. */
function WidgetDialog({ widget, percentages, onClose }: { widget: CapsuleId; percentages?: Percentages; onClose: () => void }) {
  const { label } = widgetById(widget);
  const title = widget === "github" ? <span className="github-title"><Octicon name="mark-github" size={19} /> GitHub</span> : label;
  return (
    <Dialog title={title} className="ws-dialogue wg-setup-dialog" onClose={onClose}
      footer={<button type="button" className="btn ink" onClick={onClose}>Done</button>}>
      <div className="dlg-body">
        {widget === "ai" && <AiUsageChoices />}
        {widget === "github" && <GithubChoices />}
        {percentages && <div className="tp-rows wg-dialog-rows"><PercentagesRow widget={widget} {...percentages} /></div>}
      </div>
    </Dialog>
  );
}

export default function WidgetsPage({ bar, connected, saveStatus, display: start, open, map }: {
  bar: BarSettings;
  connected: { id: string }[];
  saveStatus: ReactNode;
  display?: string;
  open?: WidgetSetup;
  map: (selected: string | null, options: ThemeMapOptions) => ReactNode;
}) {
  const { status, save } = bar;
  const [chosen, setChosen] = useState(start ?? null);
  const [setting, setSetting] = useState<CapsuleId | null>(open ? SETUP_WIDGET[open] : null);
  // One Undo step for each visit to a widget's dialog.
  const [visit, setVisit] = useState(newVisit);
  // A dialog the bar opened has no button behind it, so focus goes to that widget on the board.
  const returnTo = useRef<CapsuleId | null>(open ? SETUP_WIDGET[open] : null);
  useEffect(() => {
    if (setting || !returnTo.current) return;
    returnFocus(returnTo.current);
    returnTo.current = null;
  }, [setting]);
  // A request for a widget this system doesn't draw opens nothing, so forget where its close would send focus.
  const refused = !!status && !!setting && !status.capsules.includes(setting);
  useEffect(() => {
    if (refused) returnTo.current = null;
  }, [refused]);
  const { make, undoOf, said } = useChanges(save);

  if (!status) return <div className="wp-page tp-page"><PageHead title="Widgets" saveStatus={saveStatus} sub="Loading…" /></div>;

  const { displays, enabled: on } = status;
  const selected = displays.find((entry) => entry.id === chosen) ?? displays.find((entry) => entry.main) ?? displays[0];
  const many = displays.length > 1;
  const themeName = presetName(status.presets, status.theme);
  const themeBar = selected?.previews[status.theme]?.[0];
  const choices = displays.map(({ id, name }) => ({ id, name }));
  const labels = Object.fromEntries(connected.map(({ id }) => {
    const entry = displays.find((display) => display.id === id);
    return [id, { text: !entry ? "" : on ? `${shownOn(status, id)} shown` : "No bar", tag: on && entry?.whatShowsDiffers ? "Changed" : undefined }];
  }));
  const sub = many ? "Select a display to arrange its widgets. The gear on a widget sets it up for every display."
    : "Arrange the widgets in the bar. The gear on a widget sets it up.";

  const configure = (widget: CapsuleId) => {
    setVisit(newVisit());
    setSetting(widget);
  };
  const percentagesOf = (widget: CapsuleId): Percentages | undefined => {
    if (!widgetById(widget).percentages) return undefined;
    const shown = status.widgetPercentages[widget] ?? true;
    const { label } = widgetById(widget);
    const part = `percentages ${widget}`;
    return {
      shown, theme: themeOf(themeBar?.display.preset?.skin ?? status.theme), undo: undoOf(part, "percentages change"),
      onChange: (next) => void make({
        part, visit, request: { widgetPercentages: { widget, shown: next } }, undo: { widgetPercentages: { widget, shown } },
        text: next ? `${label} shows its percentage.` : `${label} no longer shows its percentage.`,
      }),
    };
  };
  const panel = selected && (() => {
    const { id, name, whatShows, whatShowsDiffers } = selected;
    const part = `display ${id}`;
    const back = whatShowsDiffers || whatShows.some((row) => row.saved) ? { widgets: widgetsOf(whatShows) } : { resetWidgets: true };
    const showOn = (capsule: CapsuleId, target: string | null) => {
      const onlyOn = whatShows.find((row) => row.id === capsule)?.onlyOn;
      const before = onlyOn ? onlyOn.id ?? onlyOn.value : null;
      const label = widgetById(capsule).label;
      const where = target && (choices.find((choice) => choice.id === target)?.name ?? target);
      void make({
        part, request: { display: { id, widgetDisplay: { widget: capsule, display: target } } }, undo: { display: { id, widgetDisplay: { widget: capsule, display: before, lists: status.widgetLists } } },
        text: where ? `${label} shows only on ${where}.` : `${label} shows on every display.`,
      });
    };
    const arrange = (widgets: { id: CapsuleId; enabled: boolean }[]) => {
      const freed = whatShows.find((row) => row.onlyOn && widgets.some((next) => next.id === row.id && next.enabled !== row.enabled));
      const keepAgain = freed?.onlyOn && { widgetDisplay: { widget: freed.id, display: freed.onlyOn.id ?? freed.onlyOn.value } };
      void make({ part, request: { display: { id, widgets } }, undo: { display: { id, ...keepAgain, ...back } }, text: `${name}’s widgets changed.` });
    };
    return <WidgetsPanel key={id} display={selected} themeName={themeName} capsules={status.capsules} displays={choices} undo={undoOf(part, `change on ${name}`)}
      onArrange={arrange}
      onShowOn={showOn} onConfigure={configure}
      onReset={() => void make({ part, request: { display: { id, resetWidgets: true } }, undo: { display: { id, ...back } }, text: `${name} shows ${themeName}’s widgets again.` })} />;
  })();

  return (
    <div className="wp-page tp-page">
      <PageHead title="Widgets" saveStatus={saveStatus} sub={sub} />
      <Said {...said} />
      {!on && <p className="notice info">
        <Icon name="info" />
        <span><b>The Workspace bar is off.</b> You can still arrange each display’s widgets for when it’s back.</span>
        <button type="button" className="btn sm ink" onClick={() => {
          focusOn(TITLE_ID);
          void save({ enabled: true });
        }}>Turn on</button>
      </p>}
      <MenuBarNotice status={status} save={save} onChanged={() => focusOn(TITLE_ID)} />
      {map(selected?.id ?? null, { onSelect: setChosen, labels, off: !on, focus: null })}
      {panel}
      {setting && status.capsules.includes(setting) && hasDialog(widgetById(setting)) &&
        <WidgetDialog widget={setting} percentages={percentagesOf(setting)} onClose={() => setSetting(null)} />}
    </div>
  );
}
