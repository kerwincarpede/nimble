import { useEffect, useRef, useState, useSyncExternalStore, type FormEvent } from "react";
import Dialog from "../app/Dialog";
import Dropdown from "../app/Dropdown";
import { Segmented } from "../app/controls";
import FileText from "../app/FileText";
import { useToast } from "../app/toast";
import { Icon } from "../app/icons";
import { RowSplit } from "../live-workspaces/PageParts";
import { saveSetting, setting, subscribeSettings } from "../runtime/settingStore";
import { Octicon } from "./github/Octicon";
import "./github-choices.css";
import { githubAccount, githubCheckRepository, type GithubAccount, type GithubBuildAnimation, type GithubCount } from "./github/api";
import { GITHUB_BUILD_ANIMATIONS, GITHUB_COUNTS, GITHUB_INTERVALS, PROBLEM_TEXT, githubSettings, type GithubSettings } from "./githubSettings";

function AddRepository({ taken, onAdd, onClose }: { taken: string[]; onAdd: (name: string) => Promise<string | null>; onClose: () => void }) {
  const [text, setText] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const [checking, setChecking] = useState(false);
  const asked = useRef<symbol | null>(null);
  useEffect(() => () => { asked.current = null; }, []);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const request = Symbol();
    const current = () => asked.current === request;
    asked.current = request;
    setChecking(true);
    githubCheckRepository(text).then(async ({ name, problem: found }) => {
      if (!current()) return;
      if (found) setProblem(PROBLEM_TEXT[found]);
      else if (taken.some((each) => each.toLowerCase() === name.toLowerCase())) setProblem(PROBLEM_TEXT.duplicate);
      else {
        const refused = await onAdd(name);
        if (current()) setProblem(refused);
      }
    }, () => { if (current()) setProblem(PROBLEM_TEXT.unavailable); }).finally(() => { if (current()) setChecking(false); });
  };
  const edit = (next: string) => {
    asked.current = null;
    setChecking(false);
    setText(next);
    setProblem(null);
  };
  return (
    <Dialog top title="Add repository" className="github-add-dialog" onClose={onClose}
      footer={<>
        <button type="button" className="btn ghost" onClick={onClose}>Cancel</button>
        <button type="submit" form="github-add" className="btn ink" disabled={checking || !text.trim()}>Add repository</button>
      </>}>
      <form id="github-add" className="dlg-body" onSubmit={submit}>
        <label htmlFor="github-repository"><b>Repository</b></label>
        <input id="github-repository" className="github-repository" data-autofocus autoComplete="off" spellCheck={false} placeholder="owner/name" value={text}
          aria-invalid={problem !== null} aria-describedby="github-repository-note"
          onChange={(event) => edit(event.currentTarget.value)} />
        {problem
          ? <p id="github-repository-note" className="msg bad" role="alert"><FileText text={problem} /></p>
          : <p id="github-repository-note">Enter owner/name or paste a github.com URL. Nimble checks the repository once when you add it.</p>}
      </form>
    </Dialog>
  );
}

function useAccount(): GithubAccount | null {
  const [account, setAccount] = useState<GithubAccount | null>(null);
  useEffect(() => {
    let live = true;
    githubAccount().then((found) => { if (live) setAccount(found); }, () => {});
    return () => { live = false; };
  }, []);
  return account;
}

function SignIn({ account }: { account: GithubAccount | null }) {
  if (!account) return null;
  if (account.status === "missing") {
    return <p className="github-sign-in">Install GitHub CLI, then run <code>gh auth login</code> in a terminal. Nimble doesn’t save your token.</p>;
  }
  if (account.status === "signedOut") return <p className="github-sign-in">Run <code>gh auth login</code> to sign in to GitHub.</p>;
  return <p className="github-sign-in" data-ready><Octicon name="check-circle-fill" /><span>Using the GitHub CLI sign-in{account.login ? ` for @${account.login}` : ""}</span></p>;
}

export function GithubChoices() {
  const stored = githubSettings(useSyncExternalStore(subscribeSettings, () => setting("github")));
  const { repositories, intervalMinutes, count, buildAnimation } = stored;
  const account = useAccount();
  const toast = useToast();
  const [adding, setAdding] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const addButton = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const save = (change: Partial<GithubSettings>) => {
    setProblem(null);
    return saveSetting("github", { ...githubSettings(setting("github")), ...change }).then(() => true, (error: unknown) => {
      setProblem(String(error));
      return false;
    });
  };
  const move = (at: number, step: -1 | 1) => {
    const next = [...repositories];
    const [name] = next.splice(at, 1);
    next.splice(at + step, 0, name);
    void save({ repositories: next });
    requestAnimationFrame(() => {
      const [up, down] = list.current?.children[at + step]?.querySelectorAll("button") ?? [];
      (step < 0 ? [up, down] : [down, up]).find((button) => button && !button.disabled)?.focus();
    });
  };
  const remove = (at: number) => {
    const name = repositories[at];
    addButton.current?.focus();
    void save({ repositories: repositories.filter((_, index) => index !== at) }).then((saved) => {
      if (saved) toast(`Removed ${name}.`, "ok", { label: "Undo", run: () => {
        const current = githubSettings(setting("github"));
        if (current.repositories.includes(name)) return;
        const next = [...current.repositories];
        next.splice(Math.min(at, next.length), 0, name);
        void save({ repositories: next });
      } });
    });
  };
  return (
    <div className="github-choices">
      <SignIn account={account} />
      <RowSplit title="Number" hint={count === "needsYou" ? "Reviews you’re asked for and your pull requests with failed checks." : "Every open pull request in your repositories, drafts included."}>
        <Segmented<GithubCount> label="Number" size="sm" options={GITHUB_COUNTS} value={count} onChange={(next) => save({ count: next })} />
      </RowSplit>
      <RowSplit title="Build animation" hint="How the mark moves while a workflow runs on a default branch.">
        <Dropdown label="Build animation" className="fit" value={buildAnimation} onChange={(next) => save({ buildAnimation: next as GithubBuildAnimation })}
          options={GITHUB_BUILD_ANIMATIONS} />
      </RowSplit>
      <RowSplit title="Check every" hint="Only while a bar shows GitHub.">
        <Dropdown label="Check every" className="fit" value={String(intervalMinutes)} onChange={(minutes) => save({ intervalMinutes: Number(minutes) })}
          options={GITHUB_INTERVALS.map((minutes) => ({ value: String(minutes), label: `${minutes} ${minutes === 1 ? "minute" : "minutes"}` }))} />
      </RowSplit>
      <h3>Repositories</h3>
      {repositories.length > 0 ? <ul ref={list} className="github-repositories" aria-label="Repositories">
        {repositories.map((name, at) => (
          <RowSplit key={name} as="li" title={<span className="github-repo-name"><Octicon name="repo" />{name}</span>}>
            <span className="ws-actions">
              <button type="button" className="icon-btn" aria-label={`Move ${name} up`} disabled={at === 0} onClick={() => move(at, -1)}><Octicon name="arrow-up" size={14} /></button>
              <button type="button" className="icon-btn" aria-label={`Move ${name} down`} disabled={at === repositories.length - 1} onClick={() => move(at, 1)}><Octicon name="arrow-down" size={14} /></button>
              <button type="button" className="btn sm danger" aria-label={`Remove ${name}`} onClick={() => remove(at)}>Remove</button>
            </span>
          </RowSplit>
        ))}
      </ul> : <p className="ws-muted">No repositories yet</p>}
      <div className="github-add">
        <button ref={addButton} type="button" className="btn sm" onClick={() => setAdding(true)}><Octicon name="plus" size={14} /> Add repository</button>
      </div>
      <p className="ai-usage-privacy"><Icon name="check" /><span>Nimble checks only the repositories you add, and only while a bar shows GitHub. It uses the GitHub CLI sign-in and doesn’t save your token.</span></p>
      {problem && <p className="msg bad" role="alert"><FileText text={problem} /></p>}
      {adding && <AddRepository taken={repositories} onClose={() => setAdding(false)}
        onAdd={(name) => {
          const { repositories: current, ...rest } = githubSettings(setting("github"));
          setProblem(null);
          return saveSetting("github", { ...rest, repositories: [...current, name] }).then(() => {
            setAdding(false);
            return null;
          }, String);
        }} />}
    </div>
  );
}
