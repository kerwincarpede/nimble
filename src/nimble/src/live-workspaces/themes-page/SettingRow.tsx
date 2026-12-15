import { useId, type ReactNode } from "react";

export default function SettingRow({ title, tag, changed = false, line, picture, children, below }: {
  title: string;
  tag?: string;
  changed?: boolean;
  line?: ReactNode;
  picture?: ReactNode;
  children?: ReactNode;
  below?: ReactNode;
}) {
  const id = useId();
  return (
    <div className="tp-row" role="group" aria-labelledby={id} data-pictured={picture ? true : undefined}>
      {picture}
      <div className="tp-row-text">
        <p className="tp-row-title"><b id={id}>{title}</b>{tag && <span className="tp-tag" data-changed={changed || undefined}>{tag}</span>}</p>
        {line && <p>{line}</p>}
      </div>
      <div className="tp-row-tools">{children}</div>
      {below}
    </div>
  );
}
