import { useEffect, useState, useSyncExternalStore } from "react";
import Dialog from "../app/Dialog";
import Disclosure from "../app/Disclosure";
import Dropdown from "../app/Dropdown";
import FileText from "../app/FileText";
import { Segmented, Switch } from "../app/controls";
import { runtime } from "../runtime/api";
import { saveSetting, setting, subscribeSettings } from "../runtime/settingStore";
import {
  aiUsage, aiUsageProfile, aiUsageReconnected, aiUsageSignIn, aiUsageSignInCancel,
  type AiAccount, type AiConnected, type AiDisplay,
} from "./ai-usage/api";
import { AI_DISPLAYS, AI_INTERVALS, AI_PROVIDERS, accountName, aiUsageSettings, distinctName, newId, providerOf, type AiUsageSettings } from "./aiAccounts";

function connection(account: AiAccount): string {
  if (account.provider !== "codex" || !account.profile) return `Uses your ${providerOf(account.provider).login} sign-in.`;
  return "Signed in through Nimble, apart from your Codex CLI.";
}

type Dialogue = { kind: "add" } | { kind: "codex"; reconnect?: AiAccount } | { kind: "account"; id: string };

function CodexSetup({ accounts, reconnect, onConnected, onClose }: {
  accounts: AiAccount[];
  reconnect?: AiAccount;
  onConnected: (account: AiAccount) => void;
  onClose: () => void;
}) {
  const [waiting, setWaiting] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const others = accounts.filter(({ id }) => id !== reconnect?.id);
  const finish = (id: string, connected: AiConnected) => {
    const twin = others.find((account) => account.profile === connected.profile
      || (connected.identity !== null && account.identity === connected.identity));
    if (twin) {
      setProblem(`This subscription is already tracked as ${accountName(twin)}.`);
      return;
    }
    onConnected({
      ...reconnect,
      id,
      provider: "codex",
      name: reconnect?.name ?? distinctName(connected.name ?? "Codex", others),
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
      footer={<button type="button" className="btn" onClick={cancel}>Cancel</button>}>
      <div className="dlg-body">
        <p>{waiting ? "Finish signing in in your browser. Nimble keeps this sign-in apart from your Codex CLI." : "Sign in with ChatGPT in your browser. Nimble keeps this sign-in apart from your Codex CLI."}</p>
        <div className="row-actions ai-account-actions">
          <button type="button" className="btn ink" disabled={waiting !== null} onClick={signIn} data-autofocus>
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
            <input id="ai-account-name" className="ai-account-name" value={nickname} placeholder={fallback} onChange={(event) => setNickname(event.currentTarget.value)} onBlur={saveName} />
          </div>
          <div className="set-row">
            <div><b>Check usage</b><p>Pause to stop checking this account without removing it.</p></div>
            <Switch label={`Check usage for ${accountName(account)}`} checked={!account.paused}
              onChange={(checked) => onChange({ ...account, nickname: nickname.trim() || undefined, paused: !checked || undefined })} />
          </div>
          {attention && (
            <div className="set-row">
              <div><b>Sign-in expired</b><p>Sign in again to keep checking this account.</p></div>
              {account.provider === "codex" && <button type="button" className="btn sm ink" onClick={onReconnect}>Reconnect</button>}
            </div>
          )}
        </section>
        <Disclosure className="ai-account-connection" title="Connection details">
          <p>{connection(account)}</p>
          {account.profile && <p>Profile: <code>{account.profile}</code></p>}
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
  const [removed, setRemoved] = useState<{ account: AiAccount; at: number } | null>(null);
  const [attention, reconnected] = useAttention();
  const save = (change: Partial<AiUsageSettings>) => {
    setProblem(null);
    return saveSetting("aiUsage", { ...stored, ...change }).then(() => true, (error: unknown) => {
      setProblem(String(error));
      return false;
    });
  };
  const replace = (account: AiAccount) => {
    const at = accounts.findIndex(({ id }) => id === account.id);
    return save({ accounts: at < 0 ? [...accounts, account] : accounts.map((item, index) => index === at ? account : item) });
  };
  const remove = (account: AiAccount) => {
    setDialogue(null);
    setRemoved({ account, at: accounts.findIndex(({ id }) => id === account.id) });
    save({ accounts: accounts.filter(({ id }) => id !== account.id) });
  };
  const undo = () => {
    if (!removed) return;
    setRemoved(null);
    if (accounts.some(({ id }) => id === removed.account.id)) return;
    const next = [...accounts];
    next.splice(Math.max(0, Math.min(removed.at, next.length)), 0, removed.account);
    save({ accounts: next });
  };
  const addable = AI_PROVIDERS.filter(({ id }) => id === "codex" || !accounts.some((account) => account.provider === id));
  const open = dialogue?.kind === "account" ? accounts.find(({ id }) => id === dialogue.id) : undefined;
  return (
    <section className="set-group" aria-label="AI usage">
      <div className="set-row">
        <div>
          <b>AI usage display</b>
          <p>{display === "byProvider" ? "Each account's mark and its lowest remaining balance." : "One ring with the lowest balance across your accounts."}</p>
        </div>
        <Segmented<AiDisplay> label="AI usage display" size="sm" options={AI_DISPLAYS} value={display} onChange={(next) => save({ display: next })} />
      </div>
      <div className="set-row">
        <div>
          <b><label htmlFor="ai-usage-interval">Check interval</label></b>
          <p>Nimble checks the accounts you add while the AI usage widget is visible.</p>
        </div>
        <Dropdown id="ai-usage-interval" className="fit" value={String(intervalMinutes)} onChange={(minutes) => save({ intervalMinutes: Number(minutes) })}
          options={AI_INTERVALS.map((minutes) => ({ value: String(minutes), label: `${minutes} ${minutes === 1 ? "minute" : "minutes"}` }))} />
      </div>
      <ul className="ai-accounts" aria-label="Tracked accounts">
        {accounts.map((account) => {
          const name = accountName(account);
          const state = attention.has(account.id) ? "Needs sign-in" : account.paused ? "Paused" : providerOf(account.provider).name;
          return (
            <li className="set-row" key={account.id} data-paused={account.paused || undefined}>
              <div><b>{name}</b><p>{state}</p></div>
              <button type="button" className="btn sm" aria-label={`Configure ${name}`} onClick={() => setDialogue({ kind: "account", id: account.id })}>Configure</button>
            </li>
          );
        })}
      </ul>
      {removed && (
        <div className="set-row" role="status">
          <div><p>Stopped tracking {accountName(removed.account)}. Its sign-in and profile folder are kept.</p></div>
          <button type="button" className="btn sm" onClick={undo}>Undo</button>
        </div>
      )}
      <div className="set-row">
        <div><p>{accounts.length === 0 ? "Add the accounts you want Nimble to check." : "Add another subscription, including more than one Codex account."}</p></div>
        <button type="button" className="btn sm" onClick={() => setDialogue({ kind: "add" })}>Add account</button>
      </div>
      {problem && <p className="msg bad" role="alert"><FileText text={problem} /></p>}
      {dialogue?.kind === "add" && (
        <Dialog top title="Add account" onClose={() => setDialogue(null)}>
          <div className="dlg-body">
            <ul className="ai-account-kinds" aria-label="Integrations">
              {addable.map(({ id, name, login }) => (
                <li key={id}>
                  <button type="button" className="btn" onClick={() => {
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
            // Check a reconnected account once, after its new profile is saved.
            void replace(account).then((saved) => saved && again ? aiUsageReconnected(account.id) : undefined).catch(() => {});
          }} />
      )}
      {open && (
        <AccountDialog key={open.id} account={open} attention={attention.has(open.id)} onChange={replace}
          onRemove={() => remove(open)} onReconnect={() => setDialogue({ kind: "codex", reconnect: open })}
          onClose={() => setDialogue(null)} />
      )}
    </section>
  );
}
