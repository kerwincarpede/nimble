import { useEffect, useRef, useState, useSyncExternalStore, type MouseEvent } from "react";
import Dialog from "../app/Dialog";
import Disclosure from "../app/Disclosure";
import Dropdown from "../app/Dropdown";
import FileText from "../app/FileText";
import { Segmented, Switch } from "../app/controls";
import { useToast } from "../app/toast";
import { RowSplit } from "../live-workspaces/PageParts";
import { Icon } from "../app/icons";
import { runtime } from "../runtime/api";
import { saveSetting, setting, subscribeSettings } from "../runtime/settingStore";
import {
  aiUsage, aiUsageProfile, aiUsageReconnected, aiUsageSignIn, aiUsageSignInCancel,
  type AiAccount, type AiConnected, type AiDisplay,
} from "./ai-usage/api";
import { ProviderMark } from "./ai-usage/ProviderMark";
import { AI_DISPLAYS, AI_INTERVALS, AI_PROVIDERS, accountName, aiUsageSettings, distinctName, newId, providerOf, type AiUsageSettings } from "./aiAccounts";

function ownProfile(profile: string): string | null {
  return /^(?:.*[\\/]ai-usage[\\/]codex[\\/])?([\w-]+)$/.exec(profile)?.[1] ?? null;
}

function sameProfile(one: string | undefined, other: string): boolean {
  return one !== undefined && (one === other || (ownProfile(one) !== null && ownProfile(one) === ownProfile(other)));
}

function connection(account: AiAccount): string {
  if (account.provider !== "codex" || !account.profile) return `Uses your ${providerOf(account.provider).login} sign-in.`;
  return ownProfile(account.profile)
    ? "Signed in through Nimble, apart from your Codex CLI."
    : "Uses the Codex profile folder you chose.";
}

const savedAccounts = () => aiUsageSettings(setting("aiUsage")).accounts;

type Dialogue = { kind: "add" } | { kind: "codex"; reconnect?: AiAccount } | { kind: "account"; id: string };

function CodexSetup({ accounts, reconnect, onConnected, onClose }: {
  accounts: AiAccount[];
  reconnect?: AiAccount;
  onConnected: (account: AiAccount) => void;
  onClose: () => void;
}) {
  const [waiting, setWaiting] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const open = useRef(false);
  useEffect(() => {
    open.current = true;
    return () => { open.current = false; };
  }, []);
  const finish = (id: string, connected: AiConnected) => {
    if (!open.current) return;
    const current = savedAccounts();
    const others = current.filter((account) => account.id !== reconnect?.id);
    const kept = current.find((account) => account.id === reconnect?.id) ?? reconnect;
    const twin = others.find((account) => sameProfile(account.profile, connected.profile)
      || (connected.identity !== null && account.identity === connected.identity));
    if (twin) {
      setProblem(`This subscription is already tracked as ${accountName(twin)}.`);
      return;
    }
    onConnected({
      ...kept,
      id,
      provider: "codex",
      name: kept?.name ?? distinctName(connected.name ?? "Codex", others),
      profile: connected.profile,
      identity: connected.identity ?? undefined,
    });
  };
  const signIn = () => {
    const id = reconnect?.id ?? newId("codex", accounts);
    setProblem(null);
    setWaiting(id);
    aiUsageSignIn(id).then((connected) => finish(id, connected), (error: unknown) => setProblem(String(error)))
      .finally(() => setWaiting(null));
  };
  const useProfile = () => {
    setProblem(null);
    runtime({ kind: "pickFolder" })
      .then((folder) => folder ? aiUsageProfile(folder).then((connected) => finish(reconnect?.id ?? newId("codex", accounts), connected)) : undefined)
      .catch((error: unknown) => setProblem(String(error)));
  };
  const cancel = () => {
    if (waiting) void aiUsageSignInCancel(waiting).catch(() => {});
    onClose();
  };
  return (
    <Dialog top title={reconnect ? `Reconnect ${accountName(reconnect)}` : "Add a Codex account"} onClose={cancel}
      footer={<button type="button" className="btn ghost" onClick={cancel}>Cancel</button>}>
      <div className="dlg-body">
        <p>{waiting ? "Finish signing in in your browser. Nimble keeps this sign-in apart from your Codex CLI." : "Sign in with ChatGPT in your browser. Nimble keeps this sign-in apart from your Codex CLI."}</p>
        <div className="row-actions ai-account-actions">
          <button type="button" className="btn ink" aria-disabled={waiting !== null || undefined}
            onClick={waiting === null ? signIn : undefined} data-autofocus>
            {waiting ? "Waiting for browser…" : "Sign in with browser"}
          </button>
          <button type="button" className="btn" disabled={waiting !== null} onClick={useProfile}>Use an existing profile</button>
        </div>
        {problem && <p className="msg bad" role="alert"><FileText text={problem} /></p>}
      </div>
    </Dialog>
  );
}

function AccountDialog({ account, attention, onChange, onRemove, onReconnect, onClose }: {
  account: AiAccount;
  attention: boolean;
  onChange: (account: AiAccount) => void;
  onRemove: () => void;
  onReconnect: () => void;
  onClose: () => void;
}) {
  const [nickname, setNickname] = useState(account.nickname ?? "");
  const fallback = account.name ?? providerOf(account.provider).name;
  const saveName = () => {
    const next = nickname.trim();
    if (next !== (account.nickname ?? "")) onChange({ ...account, nickname: next || undefined });
  };
  return (
    <Dialog top title={accountName(account)} eyebrow={providerOf(account.provider).name} onClose={() => { saveName(); onClose(); }}
      footer={<>
        <button type="button" className="btn danger" onClick={onRemove}>Remove</button>
        <button type="button" className="btn ink" onClick={() => { saveName(); onClose(); }}>Done</button>
      </>}>
      <div className="dlg-body">
        <section className="set-group">
          <div className="set-row">
            <div><b><label htmlFor="ai-account-name">Name</label></b><p>Shown in the bar and usage details.</p></div>
            <input id="ai-account-name" className="ai-account-name" data-autofocus value={nickname} placeholder={fallback} onChange={(event) => setNickname(event.currentTarget.value)} onBlur={saveName} />
          </div>
          <div className="set-row">
            <div><b>Check usage</b><p>Pause to stop checking this account without removing it.</p></div>
            <Switch label={`Check usage for ${accountName(account)}`} checked={!account.paused}
              onChange={(checked) => onChange({ ...account, nickname: nickname.trim() || undefined, paused: !checked || undefined })} />
          </div>
          {attention && (
            <div className="set-row">
              <div><b>Sign-in expired</b><p>{account.provider === "codex" ? "Sign in again" : `Sign in to ${providerOf(account.provider).login} again`} to keep checking this account.</p></div>
              {account.provider === "codex" && <button type="button" className="btn sm ink" onClick={onReconnect}>Reconnect</button>}
            </div>
          )}
        </section>
        <Disclosure className="ai-account-connection" title="Connection details">
          <p>{connection(account)}</p>
          {account.profile && !ownProfile(account.profile) && <p>Profile: <code>{account.profile}</code></p>}
          {account.provider === "codex" && account.profile && !attention && (
            <button type="button" className="btn sm" onClick={onReconnect}>Reconnect</button>
          )}
        </Disclosure>
      </div>
    </Dialog>
  );
}

function useAttention(): [Set<string>, (id: string) => void] {
  const [ids, setIds] = useState<Set<string>>(new Set());
  useEffect(() => {
    let live = true;
    aiUsage().then((usage) => {
      if (live) setIds(new Set((usage.providers ?? []).filter((provider) => provider.signIn).map(({ id }) => id)));
    }, () => {});
    return () => { live = false; };
  }, []);
  const clear = (id: string) => setIds((current) => {
    const next = new Set(current);
    next.delete(id);
    return next;
  });
  return [ids, clear];
}

export function AiUsageChoices() {
  const stored = aiUsageSettings(useSyncExternalStore(subscribeSettings, () => setting("aiUsage")));
  const { accounts, intervalMinutes, display } = stored;
  const [problem, setProblem] = useState<string | null>(null);
  const [dialogue, setDialogue] = useState<Dialogue | null>(null);
  const opener = useRef<HTMLElement | null>(null);
  const addButton = useRef<HTMLButtonElement>(null);
  const openFrom = (event: MouseEvent<HTMLElement>, next: Dialogue) => {
    opener.current = event.currentTarget;
    setDialogue(next);
  };
  useEffect(() => {
    if (dialogue || !opener.current) return;
    if (opener.current.isConnected) opener.current.focus();
    opener.current = null;
  }, [dialogue]);
  const toast = useToast();
  const [attention, reconnected] = useAttention();
  const save = (change: Partial<AiUsageSettings>) => {
    setProblem(null);
    return saveSetting("aiUsage", { ...aiUsageSettings(setting("aiUsage")), ...change }).then(() => true, (error: unknown) => {
      setProblem(String(error));
      return false;
    });
  };
  const replace = (account: AiAccount) => {
    const accounts = savedAccounts();
    const at = accounts.findIndex(({ id }) => id === account.id);
    return save({ accounts: at < 0 ? [...accounts, account] : accounts.map((item, index) => index === at ? account : item) });
  };
  const remove = (account: AiAccount) => {
    const at = accounts.findIndex(({ id }) => id === account.id);
    opener.current = addButton.current;
    setDialogue(null);
    void save({ accounts: savedAccounts().filter(({ id }) => id !== account.id) }).then((saved) => {
      const kept = account.profile ? "Its sign-in and profile folder are kept." : `Its sign-in in ${providerOf(account.provider).login} is untouched.`;
      if (saved) toast(`Stopped tracking ${accountName(account)}. ${kept}`, "ok", { label: "Undo", run: () => undo(account, at) });
    });
  };
  const undo = (account: AiAccount, at: number) => {
    const current = aiUsageSettings(setting("aiUsage"));
    if (current.accounts.some(({ id }) => id === account.id)) return;
    const next = [...current.accounts];
    next.splice(Math.min(at, next.length), 0, account);
    saveSetting("aiUsage", { ...current, accounts: next }).catch((error: unknown) => setProblem(String(error)));
  };
  const addable = AI_PROVIDERS.filter(({ id }) => id === "codex" || !accounts.some((account) => account.provider === id));
  const open = dialogue?.kind === "account" ? accounts.find(({ id }) => id === dialogue.id) : undefined;
  return (
    <div className="ai-usage-choices">
      <RowSplit title="Show" hint={display !== "lowest" ? "The percentage left on each account’s active limit." : "One ring with the lowest balance across your accounts."}>
        <Segmented<AiDisplay> label="Show" size="sm" options={AI_DISPLAYS} value={display} onChange={(next) => save({ display: next })} />
      </RowSplit>
      <RowSplit title="Check every" hint="Only while a bar shows AI usage. Claude is checked at most every 10 minutes.">
        <Dropdown label="Check every" className="fit" value={String(intervalMinutes)} onChange={(minutes) => save({ intervalMinutes: Number(minutes) })}
          options={AI_INTERVALS.map((minutes) => ({ value: String(minutes), label: `${minutes} ${minutes === 1 ? "minute" : "minutes"}` }))} />
      </RowSplit>
      <h3>Accounts</h3>
      {accounts.length > 0 && <ul className="ai-accounts" aria-label="Tracked accounts">
        {accounts.map((account) => {
          const name = accountName(account);
          const expired = !account.paused && attention.has(account.id);
          const state = expired ? <span className="ws-warn">Needs sign-in</span> : account.paused ? "Paused" : providerOf(account.provider).name;
          return (
            <RowSplit key={account.id} as="li" title={<><ProviderMark id={account.provider} name={providerOf(account.provider).name} />{name}</>} hint={state}>
              <span className="ws-actions">
                {expired && account.provider === "codex" && <button type="button" className="btn sm ink" aria-label={`Reconnect ${name}`} onClick={(event) => openFrom(event, { kind: "codex", reconnect: account })}>Reconnect</button>}
                <button type="button" className="btn sm" aria-label={`Configure ${name}`} onClick={(event) => openFrom(event, { kind: "account", id: account.id })}>Configure</button>
              </span>
            </RowSplit>
          );
        })}
      </ul>}
      <div className="wp-row-split">
        <span className="ws-muted">{accounts.length === 0 ? "Add the accounts you want Nimble to check." : "Add another subscription, including more than one Codex account."}</span>
        <button ref={addButton} type="button" className="btn sm" onClick={(event) => openFrom(event, { kind: "add" })}>Add account</button>
      </div>
      <p className="ai-usage-privacy"><Icon name="check" /><span>Nimble checks only the accounts you add, and only while a bar shows AI usage. These settings apply on every display.</span></p>
      {problem && <p className="msg bad" role="alert"><FileText text={problem} /></p>}
      {dialogue?.kind === "add" && (
        <Dialog top title="Add account" onClose={() => setDialogue(null)}>
          <div className="dlg-body">
            <ul className="ai-account-kinds" aria-label="Integrations">
              {addable.map(({ id, name, login }, index) => (
                <li key={id}>
                  <button type="button" className="btn" data-autofocus={index === 0 || undefined} onClick={() => {
                    if (id === "codex") setDialogue({ kind: "codex" });
                    else {
                      setDialogue(null);
                      replace({ id: newId(id, accounts), provider: id });
                    }
                  }}>{name}</button>
                  <span>{id === "codex" ? "Sign in with your browser." : `Uses your ${login} sign-in.`}</span>
                </li>
              ))}
            </ul>
          </div>
        </Dialog>
      )}
      {dialogue?.kind === "codex" && (
        <CodexSetup accounts={accounts} reconnect={dialogue.reconnect} onClose={() => setDialogue(null)}
          onConnected={(account) => {
            const again = dialogue.reconnect !== undefined;
            setDialogue(null);
            reconnected(account.id);
            void replace(account).then((saved) => saved && again ? aiUsageReconnected(account.id) : undefined).catch(() => {});
          }} />
      )}
      {open && (
        <AccountDialog key={open.id} account={open} attention={!open.paused && attention.has(open.id)} onChange={replace}
          onRemove={() => remove(open)} onReconnect={() => setDialogue({ kind: "codex", reconnect: open })}
          onClose={() => setDialogue(null)} />
      )}
    </div>
  );
}
