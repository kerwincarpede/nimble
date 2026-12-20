import { useEffect, useRef, useState, type ReactNode } from "react";
import Dialog from "../../app/Dialog";
import { Icon } from "../../app/icons";
import { AiUsageChoices } from "../../bar/AiUsageAccounts";
import type { CapsuleId } from "../../bar/api";
import { GithubChoices } from "../../bar/GithubChoices";
import { Octicon } from "../../bar/github/Octicon";
import { themeOf } from "../../bar/themes/themes";
import { widgetById } from "../../bar/widgets";
import { widgetsOf } from "../bar-page/arrangement";
import { presetName } from "../bar-page/words";
import { focusOn, TITLE_ID, type WidgetSetup } from "../page";
import { PageHead } from "../PageParts";
import Said from "../themes-page/Said";
import { SectionHead } from "../themes-page/SectionHead";
import type { ThemeMapOptions } from "../themes-page/ThemesPage";
import { useChanges } from "../themes-page/useChanges";
import type { BarSettings } from "../useBarSettings";
import PercentagesRow from "./PercentagesRow";
import { shownOn } from "./setup";
import WidgetsPanel, { PANEL_ID } from "./WidgetsPanel";
import "../themes-page/themes-page.css";

const SHARED_ID = "ws-widgets-shared";
const WIDGET_NAME: Record<WidgetSetup, string> = { aiUsage: "AI usage", github: "GitHub" };

/** Where focus goes after a dialog the bar opened: the widget's own Configure button, or the page title. */
function returnFocus(widget: WidgetSetup) {
  const configure = document.querySelector<HTMLElement>(`#${PANEL_ID} [aria-label="Configure ${WIDGET_NAME[widget]}"]`);
  if (configure) configure.focus();
  else focusOn(TITLE_ID);
}

function SetupDialog({ widget, onClose }: { widget: WidgetSetup; onClose: () => void }) {
  return (
    <Dialog title={widget === "aiUsage" ? "AI usage" : <span className="github-title"><Octicon name="mark-github" size={19} /> GitHub</span>}
      className="ws-dialogue wg-setup-dialog" onClose={onClose} footer={<button type="button" className="btn ink" onClick={onClose}>Done</button>}>
      <div className="dlg-body">{widget === "aiUsage" ? <AiUsageChoices /> : <GithubChoices />}</div>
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
  const [setting, setSetting] = useState<WidgetSetup | null>(open ?? null);
  // A dialog the bar opened has no button behind it, so focus goes to that widget on the board.
  const returnTo = useRef<WidgetSetup | null>(open ?? null);
  useEffect(() => {
    if (setting || !returnTo.current) return;
    returnFocus(returnTo.current);
    returnTo.current = null;
  }, [setting]);
  // A request for a widget this system doesn't draw opens nothing, so forget where its close would send focus.
  const refused = !!status && !!setting && !status.capsules.includes(setting === "aiUsage" ? "ai" : "github");
  useEffect(() => {
    if (refused) returnTo.current = null;
  }, [refused]);
  const { make, undoOf, said } = useChanges(save);

  if (!status) return <div className="wp-page tp-page"><PageHead title="Widgets" saveStatus={saveStatus} sub="Loading…" /></div>;

  const { displays, enabled: on } = status;
  const drawsAi = status.capsules.includes("ai");
  const drawsGithub = status.capsules.includes("github");
  const selected = displays.find((entry) => entry.id === chosen) ?? displays.find((entry) => entry.main) ?? displays[0];
  const many = displays.length > 1;
  const themeName = presetName(status.presets, status.theme);
  const themeBar = selected?.previews[status.theme]?.[0];
  const choices = displays.map(({ id, name }) => ({ id, name }));
  const labels = Object.fromEntries(connected.map(({ id }) => {
    const entry = displays.find((display) => display.id === id);
    return [id, { text: !entry ? "" : on ? `${shownOn(status, id)} shown` : "No bar", tag: on && entry?.whatShowsDiffers ? "Changed" : undefined }];
  }));
  const sub = many ? "Select a display to arrange its widgets. Configure… on a widget sets it up for every display."
    : "Arrange the widgets in the bar. Configure… on a widget sets it up.";

  const panel = selected && (() => {
    const { id, name, whatShows, whatShowsDiffers } = selected;
    const bars = selected.bars.length ? selected.bars : selected.previews[status.theme] ?? [];
    const part = `display ${id}`;
    const back = whatShowsDiffers || whatShows.some((row) => row.saved) ? { widgets: widgetsOf(whatShows) } : { resetWidgets: true };
    const showOn = (capsule: CapsuleId, target: string | null) => {
      const onlyOn = whatShows.find((row) => row.id === capsule)?.onlyOn;
      const before = onlyOn ? onlyOn.id ?? onlyOn.value : null;
      const label = widgetById(capsule).label;
      const where = target && (choices.find((choice) => choice.id === target)?.name ?? target);
      void make({
        part, request: { display: { id, widgetDisplay: { widget: capsule, display: target } } }, undo: { display: { id, widgetDisplay: { widget: capsule, display: before } } },
        text: where ? `${label} shows only on ${where}.` : `${label} shows on every display.`,
      });
    };
    return <WidgetsPanel key={id} display={{ ...selected, bars }} themeName={themeName} capsules={status.capsules} displays={choices} undo={undoOf(part, `change on ${name}`)}
      onArrange={(widgets) => void make({ part, request: { display: { id, widgets } }, undo: { display: { id, ...back } }, text: `${name}’s widgets changed.` })}
      onShowOn={showOn} onConfigure={setSetting}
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
      {map(selected?.id ?? null, { onSelect: setChosen, labels, off: !on, focus: null })}
      {panel}
      <section id={SHARED_ID} tabIndex={-1} className="tp-section" aria-labelledby={`${SHARED_ID}-title`}>
        <SectionHead id={SHARED_ID} title="In the bar" scope="Every display" />
        <div className="tp-rows">
          <PercentagesRow shown={status.showPercentages} theme={themeOf(themeBar?.display.preset?.skin ?? status.theme)} bar={themeBar} undo={undoOf("percentages", "percentages change")}
            onChange={(showPercentages) => void make({
              part: "percentages", request: { showPercentages }, undo: { showPercentages: !showPercentages },
              text: showPercentages ? "The bar shows percentages." : "The bar shows icons without percentages.",
            })} />
        </div>
      </section>
      {setting && (setting === "aiUsage" ? drawsAi : drawsGithub) && <SetupDialog widget={setting} onClose={() => setSetting(null)} />}
    </div>
  );
}
