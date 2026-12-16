import { useState, type MouseEvent, type ReactNode } from "react";
import { barOpenPage } from "../api";
import { PanelHeader, RefreshGlyph } from "../panels/PanelHeader";
import { githubRefresh, openGithub, type GithubCard, type GithubCheck, type GithubPullRequest } from "./api";
import { CheckIcon } from "./GithubIcon";
import { useGithubReading, useNow } from "./useGithubReading";
import {
  brokenText, cardSummary, checkName, checkedText, headCheck, health, list, needsYou, saved, span, unavailable, waiting,
} from "./words";
import "./github-panel.css";

function Link({ href, className, label, children }: { href: string; className?: string; label?: string; children: ReactNode }) {
  const [failure, setFailure] = useState<string | null>(null);
  const open = (event: MouseEvent<HTMLAnchorElement>) => {
    event.preventDefault();
    setFailure(null);
    openGithub(href).catch((error: unknown) => setFailure(String(error)));
  };
  return (
    <a href={href} className={className} aria-label={label} title={failure ?? label} onClick={open}>{children}</a>
  );
}

function Status({ check }: { check: GithubCheck | null }) {
  return <span className="bar-github-status" data-check={check ?? "none"} role="img" aria-label={checkName(check)}><CheckIcon check={check ?? "none"} /></span>;
}

function Group({ card, title, items, filter }: { card: GithubCard; title: string; items: GithubPullRequest[]; filter: string }) {
  if (!items.length) return null;
  return (
    <div className="bar-github-group">
      <Link href={list(card, "pulls", filter)}>{title} <b>{card.partial ? `${items.length}+` : items.length}</b></Link>
      {items.map((pr) => (
        <Link key={pr.number} href={pr.url} className="bar-github-ticket" label={`#${pr.number} · ${checkName(pr.check)}`}>
          <Status check={pr.check} />#{pr.number}
        </Link>
      ))}
    </div>
  );
}

function Card({ card, now }: { card: GithubCard; now: number }) {
  const [owner, slug] = card.name.split("/");
  const head = headCheck(card);
  const slots = Array.from({ length: 10 - card.commits.length }, (_, index) => <span key={`empty-${index}`} className="bar-github-pip" data-check="empty"><i /></span>);
  const branch = card.branch ?? "main";
  return (
    <article className="bar-github-card">
      <Link href={card.url} className="bar-github-repo">
        <span>{owner} / <b>{slug}</b></span>
        {card.pushedAt !== null && <small>Pushed {span(now - card.pushedAt)} ago</small>}
      </Link>
      <div className="bar-github-build">
        <Link href={`${card.url}/commits/${branch}`} className="bar-github-branch">{branch}</Link>
        <div className="bar-github-history">
          {slots}
          {card.commits.map((commit) => (
            <Link key={commit.oid} href={commit.url} className="bar-github-pip" label={`${commit.oid.slice(0, 7)} · ${checkName(commit.check)}`}>
              <i data-check={commit.check ?? "none"} />
            </Link>
          ))}
        </div>
        <Link href={`${card.url}/actions`} className="bar-github-result">
          <Status check={head} />{head === "failed" ? brokenText(card, now) : checkName(head)}
        </Link>
      </div>
      {head === "failed" && (
        <Link href={card.failing?.url ?? `${card.url}/actions`} className="bar-github-workflow">{card.failing?.name ?? "Build failed"} ↗</Link>
      )}
      <div className="bar-github-stats">
        <Link href={list(card, "pulls")}>Pull requests <b>{card.pullRequests}</b></Link>
        <Link href={list(card, "issues")}>Issues <b>{card.issues}</b></Link>
        <Link href={list(card, "pulls", "+draft%3Atrue")}>Drafts <b>{card.drafts}</b></Link>
        <Link href={list(card, "issues", "+assignee%3A%40me")}>Assigned to you <b>{card.assigned ?? "—"}</b></Link>
      </div>
      <Group card={card} title="Review requested" items={card.reviews} filter="+review-requested%3A%40me" />
      <Group card={card} title="Yours" items={card.yours} filter="+author%3A%40me" />
    </article>
  );
}

function Setup({ icon, title, children }: { icon: string; title: string; children: ReactNode }) {
  return <div className="bar-github-setup" data-icon={icon}><strong>{title}</strong>{children}</div>;
}

export function GithubSummary({ now: given }: { now?: number }) {
  const now = useNow(given);
  const reading = useGithubReading();
  const status = reading?.status ?? "empty";
  const { count } = needsYou(reading);
  const kept = saved(reading, now);
  const rows = status === "ready";
  return (
    <div className="bar-github-summary" role="tooltip">
      <strong>GitHub <span>{rows ? count ? `${kept ? "Last count" : "Needs you"} · ${count}` : "Nothing needs you" : ""}</span></strong>
      {rows && (reading?.repositories ?? []).map(({ name, card }) => (
        <div key={name}>
          {card ? <Status check={headCheck(card)} /> : <span className="bar-github-status" data-check="failed" role="img" aria-label="Unavailable"><CheckIcon check="none" /></span>}
          <b>{name}</b>
          <span>{card ? cardSummary(card, now) : "Unavailable"}</span>
        </div>
      ))}
      {status === "empty" && <p>Add a repository to see its builds, pull requests and issues.</p>}
      {status === "missing" && <p>Install GitHub CLI, then run gh auth login.</p>}
      {status === "signedOut" && <p>Run gh auth login to sign in to GitHub.</p>}
      {rows && waiting(reading, now) && <p>GitHub paused checks. Trying again in {span((reading?.retryAt ?? now) - now)}. Showing saved results.</p>}
      {rows && !waiting(reading, now) && kept && <p>Couldn’t reach GitHub. Showing saved results.</p>}
    </div>
  );
}

export function GithubPanel({ now: given, onConfigure }: { now?: number; onConfigure?: () => void }) {
  const now = useNow(given);
  const reading = useGithubReading();
  const [note, setNote] = useState<string | null>(null);
  const status = reading?.status ?? "empty";
  const first = status !== "ready";
  const { count, partial } = needsYou(reading);
  const kept = saved(reading, now);
  const paused = waiting(reading, now);
  const refresh = () => {
    setNote(null);
    githubRefresh().catch(() => setNote("Still unavailable"));
  };
  const openConfigure = onConfigure ?? (() => void barOpenPage("github").catch((error: unknown) => setNote(String(error))));
  const configure = <button type="button" className="bar-btn" onClick={openConfigure}>Configure…</button>;
  const subtitle = first ? undefined : <span aria-live="polite">{note ?? (reading?.checking ? "Checking…" : checkedText(reading?.checkedAt, now))}</span>;
  return (
    <div className="bar-github-panel" data-tone={health(reading) ?? undefined}>
      <PanelHeader title="GitHub" subtitle={subtitle}>
        {!first && count > 0 && <span className="bar-github-chip">{kept ? "Last count" : "Needs you"} · {partial ? `${count}+` : count}</span>}
        {status !== "empty" && (
          <button type="button" className="bar-btn bar-github-refresh" disabled={paused || reading?.checking} onClick={refresh}><RefreshGlyph />Refresh</button>
        )}
      </PanelHeader>
      {status === "empty" && <Setup icon="repo" title="No repositories yet"><p>Add a repository to see its builds, pull requests and issues.</p>{configure}</Setup>}
      {status === "missing" && <Setup icon="terminal" title="Install GitHub CLI">
        <p>Install GitHub CLI, then run <code>gh auth login</code>.</p>
        <Link href="https://cli.github.com/" className="bar-btn">Get GitHub CLI ↗</Link>
      </Setup>}
      {status === "signedOut" && <Setup icon="terminal" title="Sign in to GitHub"><p>Run <code>gh auth login</code> to sign in to GitHub.</p></Setup>}
      {!first && paused && <p className="bar-github-notice">GitHub paused checks. Trying again in {span((reading?.retryAt ?? now) - now)}. Showing saved results.</p>}
      {!first && !paused && kept && <p className="bar-github-notice">Couldn’t reach GitHub. Showing saved results.</p>}
      {!first && partial && <p className="bar-github-notice">Some pull requests are missing</p>}
      {!first && unavailable(reading).map(({ name }) => (
        <article key={name} className="bar-github-card bar-github-problem">
          <strong>{name}</strong>
          <p>We couldn’t find this repository. It may be private or you may have lost access.</p>
          {configure}
        </article>
      ))}
      {!first && (reading?.repositories ?? []).map(({ name, card }) => card && <Card key={name} card={card} now={now} />)}
    </div>
  );
}
