import type { ReactNode } from "react";
import { Icon } from "./icons";
import "./disclosure.css";

export default function Disclosure({ title, summary, open, className = "", children }: {
  title: ReactNode;
  summary?: ReactNode;
  open?: boolean;
  className?: string;
  children: ReactNode;
}) {
  return (
    <details className={`disclosure ${className}`.trim()} open={open || undefined}>
      <summary><Icon name="chev" /><span>{title}</span>{summary !== undefined && <small>{summary}</small>}</summary>
      <div className="disclosure-body">{children}</div>
    </details>
  );
}
