import { createContext, memo, useContext, type MouseEventHandler, type ReactNode } from "react";
import type { AiBalance, AiDisplay, AiLimit, AiProvider, AiSummary, AiUsage } from "./api";
import { accountState, balanceText, runsOutText, shortAccountName, shortLimitName, shortResetText, shownPace, summaryText, type AccountState } from "./format";
import { AI_USAGE_SOURCE, AiUsagePanelContext } from "../readings";
import { useBarReading } from "../useBarReading";
import { ProviderMark } from "./ProviderMark";
import { RingGlyph } from "../glyphs/Glyphs";
import { ringLook } from "../glyphs/glyphState";
import { SegmentMeter } from "../system/SegmentMeter";
import "./ai-usage.css";

const AiSummaryContext = createContext<AiSummary | null>(null);
const AiDisplayContext = createContext<AiDisplay>("byProvider");

const RADIUS = 6;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

function ProvidedAiUsageReadings({ usage, children }: { usage: AiUsage | null; children: ReactNode }) {
  return (
    <AiDisplayContext value={usage?.display ?? "byProvider"}>
      <AiSummaryContext value={usage?.summary ?? null}>
        <AiUsagePanelContext value={usage}>{children}</AiUsagePanelContext>
      </AiSummaryContext>
    </AiDisplayContext>
  );
}

function LiveAiUsageReadings({ enabled, children }: { enabled: boolean; children: ReactNode }) {
  return <ProvidedAiUsageReadings usage={useBarReading(AI_USAGE_SOURCE, enabled)}>{children}</ProvidedAiUsageReadings>;
}

export function AiUsageReadings({ enabled = true, value, children }: { enabled?: boolean; value?: AiUsage; children: ReactNode }) {
  if (value !== undefined) return <ProvidedAiUsageReadings usage={value}>{children}</ProvidedAiUsageReadings>;
  return <LiveAiUsageReadings enabled={enabled}>{children}</LiveAiUsageReadings>;
}

type Pace = NonNullable<ReturnType<typeof shownPace>>;

function behindText(pace: Pace | null): string {
  if (!pace?.behind) return "";
  return `, ${pace.behind}% behind pace${pace.runsOutAt === null ? "" : `, runs out ${runsOutText(pace.runsOutAt)}`}`;
}

function Hint({ limit }: { limit: AiLimit }) {
  const reset = shortResetText(limit.resetsInMinutes);
  return reset === null ? null : (
    <small className="bar-ai-hint" aria-hidden="true"><span>{shortLimitName(limit.name)} · </span>{reset}</small>
  );
}

const Behind = () => <b className="bar-ai-behind" aria-hidden="true">↘</b>;

const STATE_WORDS: Partial<Record<AccountState, string>> = {
  waiting: ", waiting to check again",
  signin: ", needs sign-in",
  error: ", last check failed",
};

function stateWords(state: AccountState, checking: boolean) {
  return (STATE_WORDS[state] ?? "") + (checking && (state === "live" || state === "stale") ? ", checking" : "");
}

/** The lowest balance across accounts, as the backend's summary picked it. */
function lowestAccount(balances: AiBalance[]): AiBalance | null {
  return balances.reduce<AiBalance | null>((low, balance) => balance.percent !== null && (low === null || balance.percent < (low.percent ?? 101)) ? balance : low, null);
}

function ProviderBalances({ balances, providers, expanded, most, glyph, segments, checking, onClick }: {
  balances: AiBalance[];
  providers: AiProvider[];
  expanded: boolean;
  most: number;
  glyph: boolean;
  segments: boolean;
  checking: boolean;
  onClick: MouseEventHandler<HTMLButtonElement>;
}) {
  const byId = new Map(providers.map((provider) => [provider.id, provider]));
  const rings = useContext(AiDisplayContext) === "byProvider";
  const paces = new Map(balances.map((balance) => {
    const provider = byId.get(balance.id);
    return [balance.id, provider ? shownPace(provider) : null] as const;
  }));
  const states = new Map(balances.map((balance) => [balance.id, accountState(byId.get(balance.id), balance.percent, balance.stale)] as const));
  const description = `AI usage: ${balances.map((balance) => balanceText(balance) + behindText(paces.get(balance.id) ?? null) + stateWords(states.get(balance.id)!, glyph && checking)).join("; ")}`;
  // When space is short, the bar shows the first accounts and a +N cue;
  // the label, tooltip and panel keep every account.
  const shown = balances.length > most ? balances.slice(0, Math.max(1, most)) : balances;
  const more = balances.length - shown.length;
  return (
    <button type="button" className="bar-slot bar-ai-reading bar-ai-providers" aria-label={description}
      title={more > 0 || glyph ? description.replace(/^AI usage: /, "").split("; ").join("\n") : undefined}
      data-glyph={(glyph && !segments) || undefined} aria-haspopup="dialog" aria-expanded={expanded} data-panel-trigger onClick={onClick}>
      {shown.map((balance) => {
        if (glyph && !segments) {
          const look = ringLook(balance.percent, states.get(balance.id)!, checking, paces.get(balance.id)?.limit.pace ?? null);
          return (
            <span key={balance.id} className="bar-ai-provider-balance" data-provider={balance.provider ?? balance.id} data-account={balance.id}
              data-glyph-state={look.state} data-stale={look.stale || undefined}>
              <RingGlyph look={look} provider={balance.provider ?? balance.id} name={balance.name} />
            </span>
          );
        }
        const pace = paces.get(balance.id) ?? null;
        const behind = Boolean(pace?.behind);
        return (
          <span key={balance.id} className="bar-ai-provider-balance" data-provider={balance.provider ?? balance.id} data-account={balance.id}
            data-state={states.get(balance.id)} data-tone={balance.tone} data-behind={behind || undefined}>
            <span className="bar-ai-emblem">
              {rings && !segments && balance.percent !== null && (
                <svg className="bar-ai-ring" viewBox="0 0 24 24" aria-hidden="true">
                  <circle className="bar-ai-track" cx="12" cy="12" r="10.5" />
                  <circle className="bar-ai-arc" cx="12" cy="12" r="10.5" pathLength="100"
                    strokeDasharray={`${balance.percent} 100`} />
                </svg>
              )}
              <ProviderMark id={balance.provider ?? balance.id} name={balance.name} />
            </span>
            {segments && <SegmentMeter percent={balance.percent} level={balance.tone} />}
            {!glyph && <span className="bar-ai-value" aria-hidden="true">{balance.percent === null ? "—" : `${balance.percent}%`}</span>}
          </span>
        );
      })}
      {more > 0 && <span className="bar-ai-more" aria-hidden="true">+{more}</span>}
    </button>
  );
}

export const AiUsageWidget = memo(function AiUsageWidget({ expanded, most = Infinity, glyph = false, segments = false, onClick }: {
  expanded: boolean;
  /** How many accounts By provider shows before a +N cue; every one by default. */
  most?: number;
  glyph?: boolean;
  segments?: boolean;
  onClick: MouseEventHandler<HTMLButtonElement>;
}) {
  const summary = useContext(AiSummaryContext);
  const display = useContext(AiDisplayContext);
  const usage = useContext(AiUsagePanelContext);
  const providers = usage?.providers ?? [];
  const checking = usage?.refresh.running === true;
  if (display !== "lowest" && summary && summary.balances.length > 0) {
    return <ProviderBalances balances={summary.balances} providers={providers} expanded={expanded} most={most}
      glyph={glyph} segments={segments} checking={checking} onClick={onClick} />;
  }
  const percent = summary?.percent ?? null;
  const lowest = percent === null ? null : lowestAccount(summary?.balances ?? []);
  const provider = lowest ? providers.find((each) => each.id === lowest.id) : providers.length === 1 ? providers[0] : undefined;
  const pace = provider && percent !== null ? shownPace(provider) : null;
  const state = accountState(provider, percent, Boolean(summary?.stale));
  const name = lowest?.name ?? summary?.provider ?? null;
  const description = summary ? summaryText(summary) + behindText(pace) + stateWords(state, glyph && checking) : "AI usage: no reading";
  if (glyph && !segments) {
    const look = ringLook(percent, state, checking, pace?.limit.pace ?? null);
    return (
      <button type="button" className="bar-slot bar-ai-reading" aria-label={`${description}, lowest balance`} title={description}
        aria-haspopup="dialog" aria-expanded={expanded} data-panel-trigger data-glyph data-glyph-state={look.state} data-stale={look.stale || undefined}
        onClick={onClick}>
        {percent === null
          ? <span className="bar-ai-value" aria-hidden="true">AI —</span>
          : <RingGlyph look={look} provider={provider?.provider ?? provider?.id ?? lowest?.provider ?? lowest?.id ?? ""} name={name ?? "AI"} />}
      </button>
    );
  }
  const angle = pace?.limit.pace == null ? null : (pace.limit.pace / 100) * 2 * Math.PI;
  return (
    <button type="button" className="bar-slot bar-ai-reading" aria-label={description} title={glyph ? description : undefined}
      aria-haspopup="dialog" aria-expanded={expanded} data-panel-trigger
      data-state={state} data-tone={summary?.tone ?? "ok"} data-behind={pace?.behind ? true : undefined} onClick={onClick}>
      {segments ? <SegmentMeter percent={percent} level={summary?.tone} /> : <svg className="bar-ai-ring" viewBox="0 0 16 16" aria-hidden="true">
        <circle className="bar-ai-track" cx="8" cy="8" r={RADIUS} />
        {percent !== null && (
          <circle className="bar-ai-arc" cx="8" cy="8" r={RADIUS}
            strokeDasharray={`${(percent / 100) * CIRCUMFERENCE} ${CIRCUMFERENCE}`} />
        )}
        {angle !== null && pace?.behind && (
          <circle className="bar-ai-pip" cx={8 + RADIUS * Math.cos(angle)} cy={8 + RADIUS * Math.sin(angle)} r="1.6" />
        )}
      </svg>}
      {name && percent !== null && <span className="bar-ai-name" aria-hidden="true">{shortAccountName(name)}</span>}
      {(!glyph || percent === null) && <span className="bar-ai-value" aria-hidden="true">{pace?.behind ? <Behind /> : null}{percent === null ? "AI —" : `${percent}%`}</span>}
      {!glyph && pace && <Hint limit={pace.limit} />}
    </button>
  );
});
