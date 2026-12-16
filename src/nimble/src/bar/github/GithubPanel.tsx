import { useState, type MouseEvent, type ReactNode } from "react";
import { barOpenPage } from "../api";
import { PanelHeader } from "../panels/PanelHeader";
import { githubRefresh, openGithub, type GithubCard, type GithubCheck, type GithubPullRequest, type GithubReading } from "./api";
import { Octicon, type OcticonName } from "./Octicon";
import { useGithubReading, useNow } from "./useGithubReading";
import {
  brokenText, cardSummary, checkName, checkedText, failingYours, headCheck, health, list, needsYou, saved, span, unavailable, waiting,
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

const STATUS_ICON: Record<GithubCheck | "none", OcticonName> = {
  passed: "check-circle-fill", failed: "x-circle-fill", running: "clock", none: "dash",
};

const KEY: Record<GithubCheck | "none", string> = { passed: "p", failed: "f", running: "r", none: "u" };

function Status({ check }: { check: GithubCheck | null }) {
  return (
    <span className={`bar-github-signal ${KEY[check ?? "none"]}`} role="img" aria-label={checkName(check)}>
      <Octicon name={STATUS_ICON[check ?? "none"]} size={14} />
    </span>
  );
}

function Group({ card, title, items, filter }: { card: GithubCard; title: string; items: GithubPullRequest[]; filter: string }) {
  if (!items.length) return null;
  return (
    <div className="bar-github-group">
      <Link href={list(card, "pulls", filter)}>{title} <b>{card.partial ? `${items.length}+` : items.length}</b></Link>
      {items.map((pr) => (
        <Link key={pr.number} href={pr.url} className="bar-github-ticket" label={`#${pr.number} · ${checkName(pr.check)}`}>
          <Status check={pr.check} /> #{pr.number}
        </Link>
      ))}
    </div>
  );
}

function Card({ card, now }: { card: GithubCard; now: number }) {
  const [owner, slug] = card.name.split("/");
  const head = headCheck(card);
  const branch = card.branch ?? "main";
  const slots = Array.from({ length: Math.max(0, 10 - card.commits.length) }, (_, index) => (
    <span key={`empty-${index}`} className="bar-github-pip e" aria-hidden="true"><i /></span>
  ));
  return (
    <article className="bar-github-card">
      <Link href={card.url} className="bar-github-repo">
        <Octicon name="repo" /><span>{owner} / <b>{slug}</b></span>
        {card.pushedAt !== null && <small>Pushed {span(now - card.pushedAt)} ago</small>}
      </Link>
      <div className="bar-github-build">
        <Link href={`${card.url}/commits/${branch}`} className="bar-github-branch"><Octicon name="git-branch" size={13} />{branch}</Link>
        <div className="bar-github-history">
          {slots}
          {card.commits.map((commit) => (
            <Link key={commit.oid} href={commit.url} className={`bar-github-pip ${KEY[commit.check ?? "none"]}`} label={`${commit.oid.slice(0, 7)} · ${checkName(commit.check)}`}>
              <i />
            </Link>
          ))}
        </div>
        <Link href={`${card.url}/actions`} className={`bar-github-result ${KEY[head ?? "none"]}`}>
          <Status check={head} />{head === "failed" ? brokenText(card, now) : checkName(head)}
        </Link>
      </div>
      {head === "failed" && (
        <Link href={card.failing?.url ?? `${card.url}/actions`} className="bar-github-workflow f">
          {card.failing?.name ?? "Build failed"} <Octicon name="arrow-up-right" size={13} />
        </Link>
      )}
      <div className="bar-github-stats">
        <Link href={list(card, "pulls")}><Octicon name="git-pull-request" size={15} />Pull requests <b>{card.pullRequests}</b></Link>
        <Link href={list(card, "issues")}><Octicon name="issue-opened" size={15} />Issues <b>{card.issues}</b></Link>
        <Link href={list(card, "pulls", "+draft%3Atrue")}>Drafts <b>{card.drafts}</b></Link>
        <Link href={list(card, "issues", "+assignee%3A%40me")}>Assigned to you <b>{card.assigned ?? "—"}</b></Link>
      </div>
      <Group card={card} title="Review requested" items={card.reviews} filter="+review-requested%3A%40me" />
      <Group card={card} title="Yours" items={card.yours} filter="+author%3A%40me" />
    </article>
  );
}

function Setup({ icon, title, children }: { icon: OcticonName; title: string; children: ReactNode }) {
  return <div className="bar-github-setup"><Octicon name={icon} size={28} /><strong>{title}</strong>{children}</div>;
}

function needsYouLink(reading: GithubReading | null): string {
  const cardsOf = (reading?.repositories ?? []).flatMap(({ card }) => card ? [card] : []);
  const reviews = cardsOf.filter((card) => card.reviews.length);
  const mine = cardsOf.filter((card) => failingYours(card).length);
  const scope = (cards: GithubCard[]) => cards.map(({ name }) => `+repo%3A${name}`).join("");
  return reviews.length
    ? `https://github.com/pulls?q=is%3Aopen+is%3Apr+review-requested%3A%40me${scope(reviews)}`
    : `https://github.com/pulls?q=is%3Aopen+is%3Apr+author%3A%40me+status%3Afailure${scope(mine)}`;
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
      <PanelHeader title="GitHub" hidden />
      <strong>GitHub <span>{rows ? count ? `${kept ? "Last count" : "Needs you"} · ${count}` : "Nothing needs you" : ""}</span></strong>
      {rows && (reading?.repositories ?? []).map(({ name, card }) => (
        <div key={name}>
          {card ? <Status check={headCheck(card)} /> : <span className="bar-github-signal alert" role="img" aria-label="Unavailable"><Octicon name="alert" size={14} /></span>}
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
  const checking = reading?.checking === true;
  const refresh = () => {
    setNote(null);
    githubRefresh().catch(() => setNote("Still unavailable"));
  };
  const openConfigure = onConfigure ?? (() => void barOpenPage("github").catch((error: unknown) => setNote(String(error))));
  const configure = <button type="button" className="bar-github-btn" onClick={openConfigure}><Octicon name="gear" size={14} /> Configure…</button>;
  const subtitle = first ? undefined : <span aria-live="polite">{note ?? (checking ? "Checking…" : checkedText(reading?.checkedAt, now))}</span>;
  const title = first || count === 0 ? "GitHub" : `GitHub, ${kept ? "last count" : "needs you"} ${count}`;
  const shown = (reading?.repositories ?? []).length > 0;
  return (
    <div className="bar-github-panel" data-tone={health(reading) ?? undefined}>
      <PanelHeader title={title} hidden />
      <div className="bar-github-heading">
        <div>
          <h2>GitHub{!first && count > 0 && (
            <Link href={needsYouLink(reading)} className="bar-github-count">{kept ? "Last count" : "Needs you"} · {partial ? `${count}+` : count}</Link>
          )}</h2>
          {subtitle && <small>{subtitle}</small>}
        </div>
        {status !== "empty" && (
          <button type="button" className="bar-github-btn" disabled={paused || checking} onClick={refresh}><Octicon name="sync" size={14} /> Refresh</button>
        )}
      </div>
      {status === "empty" && <Setup icon="repo" title="No repositories yet"><p>Add a repository to see its builds, pull requests and issues.</p>{configure}</Setup>}
      {status === "missing" && <Setup icon="terminal" title="Install GitHub CLI">
        <p>Install GitHub CLI, then run <code>gh auth login</code>.</p>
        <Link href="https://cli.github.com/" className="bar-github-btn">Get GitHub CLI <Octicon name="link-external" size={13} /></Link>
      </Setup>}
      {status === "signedOut" && <Setup icon="terminal" title="Sign in to GitHub"><p>Run <code>gh auth login</code> to sign in to GitHub.</p></Setup>}
      {!first && paused && <p className="bar-github-notice"><Octicon name="clock" /> GitHub paused checks. Trying again in {span((reading?.retryAt ?? now) - now)}.{shown ? " Showing saved results." : ""}</p>}
      {!first && !paused && kept && <p className="bar-github-notice"><Octicon name="clock" /> Couldn’t reach GitHub.{shown ? " Showing saved results." : ""}</p>}
      {!first && partial && <p className="bar-github-notice"><Octicon name="alert" /> Some pull requests are missing</p>}
      {!first && unavailable(reading).map(({ name }) => (
        <article key={name} className="bar-github-card bar-github-problem">
          <strong><Octicon name="alert" /> {name}</strong>
          <p>We couldn’t find this repository. It may be private or you may have lost access.</p>
          {configure}
        </article>
      ))}
      {!first && (reading?.repositories ?? []).map(({ name, card }) => card && <Card key={name} card={card} now={now} />)}
    </div>
  );
}
