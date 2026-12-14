import { memo, useContext, type MouseEventHandler, type ReactNode } from "react";
import type { AiBalance, AiProvider, AiUsage, AiWarning } from "./api";
import { balanceText, closestLimit, runsOutText, shortLimitName, shortResetText, summaryText, type Closest } from "./format";
import { AiDisplayContext, AiSummaryContext, AiUsagePanelContext, useAiUsage } from "./useAiUsage";
import { ProviderMark } from "./ProviderMark";
import "./ai-usage.css";

const RADIUS = 6;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

export function AiUsageReadings({ enabled = true, value, children }: { enabled?: boolean; value?: AiUsage; children: ReactNode }) {
  const live = useAiUsage(enabled && !value);
  const usage = value ?? live;
  return (
    <AiDisplayContext value={usage?.display ?? "byProvider"}>
      <AiSummaryContext value={usage?.summary ?? null}>
        <AiUsagePanelContext value={usage}>{children}</AiUsagePanelContext>
      </AiSummaryContext>
    </AiDisplayContext>
  );
}

function behindText(warning: AiWarning | null): string {
  if (!warning) return "";
  return `, ${warning.behind}% behind pace${warning.runsOutAt === null ? "" : `, runs out ${runsOutText(warning.runsOutAt)}`}`;
}

function Hint({ closest }: { closest: Closest }) {
  const reset = shortResetText(closest.limit.resetsInMinutes);
  return reset === null ? null : (
    <small className="bar-ai-hint" aria-hidden="true"><span>{shortLimitName(closest.limit.name)} · </span>{reset}</small>
  );
}

const Behind = () => <b className="bar-ai-behind" aria-hidden="true">↘</b>;

function ProviderBalances({ balances, providers, expanded, onClick }: {
  balances: AiBalance[];
  providers: AiProvider[];
  expanded: boolean;
  onClick: MouseEventHandler<HTMLButtonElement>;
}) {
  const byId = new Map(providers.map((provider) => [provider.id, provider]));
  const closest = closestLimit(providers);
  const description = `AI usage: ${balances.map((balance) => balanceText(balance) + behindText(byId.get(balance.id)?.warning ?? null)).join("; ")}`;
  return (
    <button type="button" className="bar-slot bar-ai-reading bar-ai-providers" aria-label={description}
      aria-haspopup="dialog" aria-expanded={expanded} data-panel-trigger onClick={onClick}>
      {balances.map((balance) => {
        const state = balance.percent === null ? "none" : balance.stale ? "stale" : "live";
        const behind = Boolean(byId.get(balance.id)?.warning);
        return (
          <span key={balance.id} className="bar-ai-provider-balance" data-provider={balance.provider ?? balance.id} data-account={balance.id}
            data-state={state} data-tone={behind ? "warn" : balance.tone} data-behind={behind || undefined}>
            <ProviderMark id={balance.provider ?? balance.id} name={balance.name} />
            <span className="bar-ai-value" aria-hidden="true">{behind && <Behind />}{balance.percent === null ? "—" : `${balance.percent}%`}</span>
            {closest?.provider.id === balance.id && <Hint closest={closest} />}
          </span>
        );
      })}
    </button>
  );
}

export const AiUsageWidget = memo(function AiUsageWidget({ expanded, onClick }: {
  expanded: boolean;
  onClick: MouseEventHandler<HTMLButtonElement>;
}) {
  const summary = useContext(AiSummaryContext);
  const display = useContext(AiDisplayContext);
  const providers = useContext(AiUsagePanelContext)?.providers ?? [];
  if (display === "byProvider" && summary && summary.balances.length > 0) {
    return <ProviderBalances balances={summary.balances} providers={providers} expanded={expanded} onClick={onClick} />;
  }
  const percent = summary?.percent ?? null;
  const closest = percent === null ? null : closestLimit(providers);
  const warning = closest?.provider.warning ?? null;
  const description = summary ? summaryText(summary) + behindText(warning) : "AI usage: no reading";
  const state = percent === null ? "none" : summary?.stale ? "stale" : "live";
  return (
    <button type="button" className="bar-slot bar-ai-reading" aria-label={description}
      aria-haspopup="dialog" aria-expanded={expanded} data-panel-trigger
      data-state={state} data-tone={warning ? "warn" : summary?.tone ?? "ok"} data-behind={warning ? true : undefined} onClick={onClick}>
      <svg className="bar-ai-ring" viewBox="0 0 16 16" aria-hidden="true">
        <circle className="bar-ai-track" cx="8" cy="8" r={RADIUS} />
        {percent !== null && (
          <circle className="bar-ai-arc" cx="8" cy="8" r={RADIUS}
            strokeDasharray={`${(percent / 100) * CIRCUMFERENCE} ${CIRCUMFERENCE}`} />
        )}
      </svg>
      {closest && <span className="bar-ai-name" aria-hidden="true">{closest.provider.name}</span>}
      <span className="bar-ai-value" aria-hidden="true">{warning && <Behind />}{percent === null ? "AI —" : `${percent}%`}</span>
      {closest && <Hint closest={closest} />}
    </button>
  );
});
