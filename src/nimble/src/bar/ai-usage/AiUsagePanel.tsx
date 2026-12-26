import { useContext, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { useHost } from "../../app/platform";
import { barOpenPage } from "../api";
import { PanelHeader, RefreshGlyph } from "../panels/PanelHeader";
import { aiUsageRefresh, type AiLimit, type AiProvider, type AiRefresh } from "./api";
import { ageText, checkedText, closestLimit, limitName, limitPace, nextCheckText, paceNote, providerRank, qualifiedName, resetAtText, resetsInText, runsOutText, shortLimitName, signInPlace } from "./format";
import { AiUsagePanelContext } from "../readings";
import { themeOf } from "../themes/themes";
import { ProviderMark } from "./ProviderMark";
import "./ai-usage-panel.css";

const UNLIMITED = / · Unlimited$/;

function LimitRow({ limit, index }: { limit: AiLimit; index: number }) {
  const reset = resetsInText(limit.resetsInMinutes);
  const name = limit.group ? `${limit.group} · ${limit.name}` : limit.name;
  if (UNLIMITED.test(limit.name)) {
    return (
      <li className="bar-ai-limit" data-unlimited>
        <span className="bar-ai-limit-name" title={name.replace(UNLIMITED, "")}>{limit.name.replace(UNLIMITED, "")}<em className="bar-ai-limit-unlimited">Unlimited</em></span>
        <div className="bar-ai-meter" role="img" aria-label={`${name.replace(UNLIMITED, "")}: unlimited`}><span className="bar-ai-unlimited">Unlimited</span></div>
        <strong>—</strong>
        <span className="bar-ai-reset" />
      </li>
    );
  }
  const { main, window } = limitName(limit.name, limit.group);
  const label = `${name}: ${limit.remaining}% left${limit.behind ? `, ${limit.behind}% behind pace` : ""}`;
  return (
    <li className="bar-ai-limit" data-tone={limit.tone} data-behind={limit.behind ? true : undefined}>
      <span className="bar-ai-limit-name" title={name}>{main}{window && <em>{window}</em>}</span>
      <div className="bar-ai-meter" role="img" aria-label={label}>
        <span className="bar-ai-fill" style={{ inlineSize: `${limit.remaining}%`, "--i": index, "--v": limit.remaining } as CSSProperties} />
        {limit.pace !== null && <span className="bar-ai-pace" data-testid="pace" style={{ insetInlineStart: `${limit.pace}%` }} />}
      </div>
      <strong>{limit.remaining}%</strong>
      <span className="bar-ai-reset">{reset}</span>
    </li>
  );
}

function behindLimit({ limits, warning }: AiProvider): AiLimit | null {
  if (!warning) return null;
  return limits.find((limit) => qualifiedName(limit) === warning.limit) ?? limits.find((limit) => limit.behind === warning.behind) ?? null;
}

function PaceNote({ provider }: { provider: AiProvider }) {
  const warning = provider.warning;
  if (!warning) return null;
  const limit = behindLimit(provider);
  const { head, detail } = paceNote(warning, limit?.resetsAt ?? null);
  return (
    <li className="bar-ai-pace-note" role="note">
      <ClockGlyph />
      <span><strong>{head}</strong>{detail && <><br />{detail}</>}</span>
    </li>
  );
}

function ClockGlyph() {
  return (
    <svg className="bar-ai-pace-glyph" viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="8" cy="8" r="6.25" fill="none" stroke="currentColor" strokeWidth="1.5" />
      <path d="M8 4.5V8l2.5 1.5" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
    </svg>
  );
}

function Provider({ provider, first, onOpenPage, inList = true }: { provider: AiProvider; first: number; onOpenPage: () => void; inList?: boolean }) {
  const stale = provider.status === "stale";
  const waiting = Boolean(provider.retryAt);
  const resets = provider.resets;
  const behind = behindLimit(provider);
  const behindAt = behind ? provider.limits.indexOf(behind) : -1;
  const noteAt = behindAt < 0 ? provider.limits.length - 1 : behindAt;
  return (
    <section className="bar-ai-provider" aria-label={provider.name} data-provider={provider.provider ?? provider.id} data-status={provider.status}>
      <header className="bar-ai-provider-head">
        <span className="bar-ai-tile"><ProviderMark id={provider.provider ?? provider.id} name={provider.name} /></span>
        <h3 title={provider.name}>{provider.name}</h3>
        {provider.detail && <span className="bar-ai-plan">{provider.detail}</span>}
        {waiting && <span className="bar-ai-stale" data-tone="warn">Waiting · 429</span>}
        {stale && !waiting && (
          <span className="bar-ai-stale" title={checkedText(provider.ageMinutes)}>
            Stale{provider.ageMinutes !== null && provider.ageMinutes >= 1 ? ` · ${ageText(provider.ageMinutes)} ago` : ""}
          </span>
        )}
        {provider.signIn && <span className="bar-ai-stale" data-tone="warn">Needs sign-in</span>}
        {resets != null && (
          <span className="bar-ai-resets" data-available={resets > 0 || undefined} title="Limit resets you can use now">
            <RefreshGlyph />{resets > 0 ? `${resets} ${resets === 1 ? "reset" : "resets"} available` : "No resets"}
          </span>
        )}
      </header>
      {provider.status === "none" ? (
        <>
          <p className="bar-ai-empty">No reading{provider.message ? `. ${provider.message}` : ""}</p>
          {provider.signIn && <button type="button" className="bar-btn bar-ai-sign-in" onClick={onOpenPage}>Open AI usage settings ↗</button>}
        </>
      ) : (
        <>
          <ul className="bar-ai-limits">
            {provider.limits.flatMap((limit, index) => {
              const row = <LimitRow key={`${limit.name}:${index}`} limit={limit} index={first + index} />;
              const group = limit.group;
              const rows = group && group !== provider.limits[index - 1]?.group
                ? [<li key={`group:${group}:${index}`} className="bar-ai-group">{group}</li>, row]
                : [row];
              return inList && index === noteAt ? [...rows, <PaceNote key="pace" provider={provider} />] : rows;
            })}
          </ul>
          {provider.message && (waiting
            ? <p className="bar-ai-alert" role="alert">{provider.message} {nextCheckText(provider.retryAt!)}</p>
            : <p className="bar-ai-note">{provider.message}</p>)}
        </>
      )}
    </section>
  );
}

function useRefresh() {
  const [failure, setFailure] = useState<string | null>(null);
  return {
    failure,
    refresh: () => {
      setFailure(null);
      void aiUsageRefresh().catch((error: unknown) => setFailure(String(error)));
    },
    openPage: () => {
      setFailure(null);
      void barOpenPage().catch((error: unknown) => setFailure(String(error)));
    },
  };
}

export function AiUsagePanel() {
  const usage = useContext(AiUsagePanelContext);
  const { platform } = useHost();
  const { failure, refresh, openPage } = useRefresh();
  const root = useRef<HTMLDivElement>(null);
  const [skin, setSkin] = useState<string | null>(null);
  const loaded = usage !== null;
  useLayoutEffect(() => {
    // The theme is fixed while a panel is open, so it is read once.
    setSkin(root.current?.closest<HTMLElement>("[data-skin]")?.dataset.skin ?? null);
  }, [loaded]);
  if (!usage) return null;
  const { configured, running }: AiRefresh = usage.refresh;
  const providers = [...(usage.providers ?? [])].sort((a, b) => providerRank(a.provider ?? a.id) - providerRank(b.provider ?? b.id));
  const ages = providers.flatMap((provider) => provider.ageMinutes === null ? [] : [provider.ageMinutes]);
  const shown = providers.some((provider) => provider.limits.length > 0);
  const firsts = providers.map((_, at) => providers.slice(0, at).reduce((count, other) => count + other.limits.length, 0));
  const closest = closestLimit(providers);
  const pace = closest ? limitPace(closest.provider, closest.limit) : null;
  const staleNote = closest?.provider.status === "stale" ? " · Stale" : "";
  // A theme's banner or hero already says how far the closest limit
  // is behind and when it runs out; every other behind limit keeps its note.
  const usageStyle = themeOf(skin)?.bar.usage;
  const told = skin !== null && closest && pace?.behind && closest.provider.warning?.limit === qualifiedName(closest.limit) ? closest.provider : null;
  return (
    <div ref={root} className="bar-ai-panel" data-skin={skin ?? undefined}>
      <PanelHeader title="AI usage" subtitle={running ? "Checking accounts…" : ages.length > 0 ? checkedText(Math.min(...ages)) : undefined}>
        {configured && (
          <button type="button" className="bar-btn" aria-disabled={running || undefined} onClick={running ? undefined : refresh}>
            <RefreshGlyph />{running ? "Checking…" : "Refresh"}
          </button>
        )}
      </PanelHeader>
      {closest && usageStyle === "hero" && (
        <section className="bar-ai-hero" aria-label="Closest to its limit" data-status={closest.provider.status} data-tone={closest.limit.tone} data-behind={pace?.behind ? true : undefined}>
          <span className="bar-panel-caps">Closest to its limit</span>
          <span className="bar-ai-hero-name">
            <span className="bar-ai-tile"><ProviderMark id={closest.provider.provider ?? closest.provider.id} name={closest.provider.name} /></span>
            {closest.provider.name} · {shortLimitName(closest.limit.name)}
          </span>
          <strong className="bar-ai-hero-value">{closest.limit.remaining}%<small> left</small></strong>
          <span className="bar-ai-meter" aria-hidden="true">
            <span className="bar-ai-fill" style={{ inlineSize: `${closest.limit.remaining}%`, "--v": closest.limit.remaining } as CSSProperties} />
            {closest.limit.pace !== null && <span className="bar-ai-pace" style={{ insetInlineStart: `${closest.limit.pace}%` }} />}
          </span>
          {pace?.behind
            ? <span className="bar-ai-hero-note">{pace.behind}% behind pace{pace.runsOutAt !== null ? ` · runs out ${runsOutText(pace.runsOutAt)}` : ""}{staleNote}</span>
            : closest.limit.resetsAt !== null && <span className="bar-ai-hero-note">Resets {resetAtText(closest.limit.resetsAt)}{staleNote}</span>}
        </section>
      )}
      {closest && usageStyle === "banner" && pace?.behind && (
        <p className="bar-ai-banner" role="note">
          <span>{pace.behind}% behind pace{pace.runsOutAt !== null ? ` · runs out ${runsOutText(pace.runsOutAt)}` : ""}</span>
          <span className="bar-ai-banner-key"><i aria-hidden="true" />even pace</span>
        </p>
      )}
      {closest && skin === null && (
        <p className="bar-ai-closest">
          Closest · {closest.provider.name} {shortLimitName(closest.limit.name)} · {closest.limit.remaining}% left
          {closest.limit.resetsAt !== null ? ` · resets ${resetAtText(closest.limit.resetsAt)}` : ""}
        </p>
      )}
      {shown && (
        <div className="bar-ai-columns bar-panel-caps" aria-hidden="true">
          <span>Limit</span><span className="bar-ai-columns-pace">Even pace</span><span>Left</span><span>Resets in</span>
        </div>
      )}
      <div className="bar-ai-providers-list">
        {providers.map((provider, at) => <Provider key={provider.id} provider={provider} first={firsts[at]} onOpenPage={openPage} inList={provider !== told} />)}
      </div>
      {!configured && (
        <p className="bar-ai-note">Add accounts to check in{" "}
          <button type="button" className="bar-ai-link" onClick={openPage}>AI usage settings</button>.{signInPlace(platform)}</p>
      )}
      {shown && usageStyle === "hero" && (
        <p className="bar-ai-key">
          <span><i className="bar-ai-key-pace" aria-hidden="true" />Pace: what would be left now with even use until the reset</span>
          <span data-key="behind"><i className="bar-ai-key-behind" aria-hidden="true" />Behind pace</span>
          {providers.some((provider) => provider.status === "stale" && provider.limits.length > 0) && (
            <span data-key="stale"><i className="bar-ai-key-stale" aria-hidden="true" />Stale: from an earlier check</span>
          )}
        </p>
      )}
      {failure && <p className="bar-ai-error" role="alert">{failure}</p>}
    </div>
  );
}
