import { Fragment, useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Icon, type IconName } from "./icons";
import { focusQuietly } from "./lastPress";

interface MenuItem {
  label: string;
  detail?: string;
  icon?: IconName;
  disabled?: boolean;
  danger?: boolean;
  separatorBefore?: boolean;
  onSelect: () => void;
}

interface Props {
  label: string;
  children?: ReactNode;
  className?: string;
  align?: "start" | "end";
  disabled?: boolean;
  floating?: boolean;
  popClassName?: string;
  tabIndex?: number;
  items: MenuItem[];
}

export default function Menu({ label, children = label, className = "btn", align = "start", disabled, floating, popClassName = "", tabIndex, items }: Props) {
  const [open, setOpen] = useState(false);
  const [position, setPosition] = useState<CSSProperties>();
  const menuId = useId();
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const initialFocus = useRef<"first" | "last">("first");

  const enabledItems = () => [...(popup.current?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]:enabled') ?? [])];
  const close = () => {
    focusQuietly(trigger.current);
    setOpen(false);
  };

  useLayoutEffect(() => {
    if (!open || !floating || !trigger.current || !popup.current) return;
    const edge = 8;
    const gap = 4;
    const box = trigger.current.getBoundingClientRect();
    const width = popup.current.offsetWidth;
    const height = popup.current.scrollHeight + 2;
    const below = window.innerHeight - box.bottom - edge;
    const above = box.top - edge;
    const up = below < height + gap && above > below;
    const left = align === "end" ? box.right - width : box.left;
    setPosition({
      position: "fixed",
      left: Math.max(edge, Math.min(left, window.innerWidth - width - edge)),
      top: up ? undefined : box.bottom + gap,
      bottom: up ? window.innerHeight - box.top + gap : undefined,
      maxHeight: Math.max(0, (up ? above : below) - gap),
      overflowY: "auto",
      transformOrigin: `${up ? "bottom" : "top"} ${align === "end" ? "right" : "left"}`,
    });
  }, [align, floating, open]);

  useEffect(() => {
    if (!open) return;
    const choices = enabledItems();
    const first = initialFocus.current === "first" ? choices[0] : choices[choices.length - 1];
    focusQuietly(first ?? popup.current);

    const outside = (event: PointerEvent) => {
      if (event.target instanceof Node && !root.current?.contains(event.target) && !popup.current?.contains(event.target)) setOpen(false);
    };
    const repositioned = (event: Event) => {
      if (event.target instanceof Node && popup.current?.contains(event.target)) return;
      if (popup.current?.contains(document.activeElement)) focusQuietly(trigger.current);
      setOpen(false);
    };
    document.addEventListener("pointerdown", outside);
    if (floating) {
      document.addEventListener("scroll", repositioned, true);
      window.addEventListener("resize", repositioned);
    }
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("scroll", repositioned, true);
      window.removeEventListener("resize", repositioned);
    };
  }, [floating, open]);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape" && open) {
      event.preventDefault();
      event.stopPropagation();
      close();
      return;
    }
    if (event.key === "Tab" && open) {
      close();
      return;
    }
    if (!["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
    if (!open) {
      if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
      event.preventDefault();
      initialFocus.current = event.key === "ArrowUp" ? "last" : "first";
      setOpen(true);
      return;
    }
    event.preventDefault();
    const choices = enabledItems();
    if (!choices.length) return;
    const index = choices.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "Home") choices[0].focus();
    else if (event.key === "End") choices[choices.length - 1]?.focus();
    else if (event.key === "ArrowUp") choices[index <= 0 ? choices.length - 1 : index - 1].focus();
    else choices[(index + 1) % choices.length].focus();
  };

  const choices = open && (
    <div ref={popup} className={`pop menu-${align} ${popClassName}`.trim()} id={menuId} role="menu" style={floating ? position ?? { position: "fixed" } : undefined} aria-label={label} tabIndex={-1}>
      {items.map((item) => (
        <Fragment key={item.label}>
          {item.separatorBefore && <hr role="separator" />}
          <button type="button" role="menuitem" tabIndex={-1} disabled={disabled || item.disabled}
            className={item.danger ? "danger" : undefined} onClick={() => {
              close();
              item.onSelect();
            }}>
            {item.icon && <Icon name={item.icon} />}
            {item.label}{item.detail && <> <small>{item.detail}</small></>}
          </button>
        </Fragment>
      ))}
    </div>
  );

  return (
    <div ref={root} className="menu" onKeyDown={onKeyDown} onBlur={(event) => {
      if (event.relatedTarget && !event.currentTarget.contains(event.relatedTarget) && !popup.current?.contains(event.relatedTarget)) setOpen(false);
    }}>
      <button ref={trigger} type="button" tabIndex={tabIndex} className={className} disabled={disabled} aria-label={label}
        aria-haspopup="menu" aria-expanded={open} aria-controls={open ? menuId : undefined}
        onClick={() => {
          initialFocus.current = "first";
          setOpen(!open);
        }}>{children}</button>
      {floating && choices ? createPortal(choices, document.body) : choices}
    </div>
  );
}
