import { useId, useState } from "react";
import Dropdown from "../app/Dropdown";
import type { AppRule } from "../workspace/api";
import type { Platform } from "../runtime/types";
import { MANUAL_KINDS, guessField, manualRule, type ManualField } from "./ruleModel";

export default function ManualId({ platform, label, onAdd, action }: {
  platform: Platform;
  label: string;
  action: string;
  onAdd: (rule: AppRule) => void | Promise<boolean>;
}) {
  const ids = useId();
  const [text, setText] = useState("");
  const [field, setField] = useState<ManualField | null>(null);
  const kinds = MANUAL_KINDS[platform];
  const chosen = field ?? guessField(text, platform);
  const submit = async () => {
    const rule = manualRule(text, chosen);
    if (!rule) return;
    if ((await onAdd(rule)) === false) return;
    setText("");
    setField(null);
  };
  return (
    <div className="ar-manual">
      <label className="ws-field">
        <span>{label}</span>
        <input id={`${ids}-text`} className="mono" value={text} autoComplete="off" spellCheck={false}
          placeholder={kinds.find((kind) => kind.field === chosen)?.hint}
          onChange={(event) => setText(event.currentTarget.value)}
          onKeyDown={(event) => { if (event.key === "Enter") { event.preventDefault(); void submit(); } }} />
      </label>
      <div className="ws-field">
        <span>Saved as</span>
        <Dropdown label="Saved as" value={chosen} onChange={(value) => setField(kinds.find((kind) => kind.field === value)?.field ?? null)}
          options={kinds.map((kind) => ({ value: kind.field, label: kind.name }))} />
      </div>
      <button type="button" className="btn" disabled={!text.trim()} onClick={() => void submit()}>{action}</button>
    </div>
  );
}

