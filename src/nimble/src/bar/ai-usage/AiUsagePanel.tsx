import { useContext, useState, type CSSProperties } from "react";
import { useHost } from "../../app/platform";
import { barOpenPage } from "../api";
import { PanelHeader, RefreshGlyph } from "../panels/PanelHeader";
import { aiUsageRefresh, type AiLimit, type AiProvider, type AiRefresh } from "./api";
import { checkedText, clockText, closestLimit, limitName, nextCheckText, paceNote, providerRank, resetsInText, shortLimitName, signInPlace } from "./format";
import { AiUsagePanelContext } from "./useAiUsage";
import { ProviderMark } from "./ProviderMark";
import "./ai-usage-panel.css";

function LimitRow({ limit, index }: { limit: AiLimit; index: number }) {
  const reset = resetsInText(limit.resetsInMinutes);
  const name = limit.group ? `${limit.group} · ${limit.name}` : limit.name;
  const { main, window } = limitName(limit.name, limit.group);
  const label = `${name}: ${limit.remaining}% left${limit.behind ? `, ${limit.behind}% behind pace` : ""}`;
  return (
    <li className="bar-ai-limit" data-tone={limit.tone} data-behind={limit.behind ? true : undefined}>
      <span className="bar-ai-limit-name" title={name}>{main}{window && <em>{window}</em>}</span>
      <div className="bar-ai-meter" role="img" aria-label={label}>
        <span className="bar-ai-fill" style={{ inlineSize: `${limit.remaining}%`, "--i": index } as CSSProperties} />
        {limit.pace !== null && <span className="bar-ai-pace" data-testid="pace" style={{ insetInlineStart: `${limit.pace}%` }} />}
      </div>
      <strong>{limit.remaining}%</strong>
      <span className="bar-ai-reset">{reset}</span>
    </li>
  );
}

function PaceNote({ provider }: { provider: AiProvider }) {
  const warning = provider.warning;
  if (!warning) return null;
  const limit = provider.limits.find((each) => each.behind === warning.behind) ?? null;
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

function Provider({ provider, first, onOpenPage }: { provider: AiProvider; first: number; onOpenPage: () => void }) {
  const stale = provider.status === "stale";
  const resets = provider.resets;
  const behindAt = provider.warning ? provider.limits.findIndex((limit) => limit.behind === provider.warning?.behind) : -1;
  const noteAt = behindAt < 0 ? provider.limits.length - 1 : behindAt;
  return (
    <section className="bar-ai-provider" aria-label={provider.name} data-provider={provider.provider ?? provider.id} data-status={provider.status}>
      <header className="bar-ai-provider-head">
        <span className="bar-ai-tile"><ProviderMark id={provider.provider ?? provider.id} name={provider.name} /></span>
        <h3>{provider.name}</h3>
        {provider.detail && <span className="bar-ai-plan">{provider.detail}</span>}
        {stale && <span className="bar-ai-stale" title={checkedText(provider.ageMinutes)}>Stale</span>}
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
          {provider.signIn && <button type="button" className="bar-btn bar-ai-sign-in" onClick={onOpenPage}>Open Workspace bar page ↗</button>}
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
              return index === noteAt ? [...rows, <PaceNote key="pace" provider={provider} />] : rows;
            })}
          </ul>
          {provider.message && <p className="bar-ai-note">{provider.message}{provider.retryAt ? ` ${nextCheckText(provider.retryAt)}` : ""}</p>}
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
  if (!usage) return null;
  const { configured, running }: AiRefresh = usage.refresh;
  const providers = [...(usage.providers ?? [])].sort((a, b) => providerRank(a.provider ?? a.id) - providerRank(b.provider ?? b.id));
  const ages = providers.flatMap((provider) => provider.ageMinutes === null ? [] : [provider.ageMinutes]);
  const shown = providers.some((provider) => provider.limits.length > 0);
  const firsts = providers.map((_, at) => providers.slice(0, at).reduce((count, other) => count + other.limits.length, 0));
  const closest = closestLimit(providers);
  return (
    <>
      <PanelHeader title="AI usage" subtitle={ages.length > 0 ? checkedText(Math.min(...ages)) : undefined}>
        {configured && (
          <button type="button" className="bar-btn" aria-disabled={running || undefined} onClick={running ? undefined : refresh}>
            <RefreshGlyph />{running ? "Checking…" : "Refresh"}
          </button>
        )}
      </PanelHeader>
      {closest && (
        <p className="bar-ai-closest">
          Closest · {closest.provider.name} {shortLimitName(closest.limit.name)} · {closest.limit.remaining}% left
          {closest.limit.resetsAt !== null ? ` · resets ${clockText(closest.limit.resetsAt)}` : ""}
        </p>
      )}
      {shown && (
        <div className="bar-ai-columns bar-panel-caps" aria-hidden="true">
          <span>Limit</span><span className="bar-ai-columns-pace">Even pace</span><span>Left</span><span>Resets in</span>
        </div>
      )}
      <div className="bar-ai-providers-list">
        {providers.map((provider, at) => <Provider key={provider.id} provider={provider} first={firsts[at]} onOpenPage={openPage} />)}
      </div>
      {!configured && (
        <p className="bar-ai-note">Add accounts to check on the{" "}
          <button type="button" className="bar-ai-link" onClick={openPage}>Workspace bar page</button>.{signInPlace(platform)}</p>
      )}
      {failure && <p className="bar-ai-error" role="alert">{failure}</p>}
    </>
  );
}
