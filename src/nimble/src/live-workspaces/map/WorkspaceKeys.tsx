import { useEffect, useId, useRef, useState, type ComponentProps } from "react";
import { Icon } from "../../app/icons";
import KeysStrip from "./KeysStrip";

type Props = ComponentProps<typeof KeysStrip>;

export default function WorkspaceKeys({ rows, tiling, onSelect, onCreate }: Props) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    panel.current?.focus();
    const dismissOutside = (event: Event) => {
      if (event.target instanceof Node && !anchor.current?.contains(event.target)) setOpen(false);
    };
    document.addEventListener("pointerdown", dismissOutside);
    document.addEventListener("focusin", dismissOutside);
    return () => {
      document.removeEventListener("pointerdown", dismissOutside);
      document.removeEventListener("focusin", dismissOutside);
    };
  }, [open]);

  const close = () => {
    setOpen(false);
    trigger.current?.focus();
  };
  const select: Props["onSelect"] = (selection) => {
    close();
    onSelect(selection);
  };
  const create = onCreate && ((prefill: { digit: string }) => {
    close();
    onCreate(prefill);
  });

  return (
    <div ref={anchor} onKeyDown={(event) => {
      if (!open || event.key !== "Escape") return;
      event.stopPropagation();
      close();
    }}>
      <button ref={trigger} type="button" className="btn ghost sm" aria-haspopup="dialog" aria-expanded={open} aria-controls={id}
        onClick={() => open ? close() : setOpen(true)}><Icon name="key" /> Workspace keys</button>
      <div ref={panel} id={id} hidden={!open} tabIndex={-1} className="map-keys-popover" role="dialog" aria-label="Workspace keys">
        <KeysStrip rows={rows} tiling={tiling} onSelect={select} onCreate={create} />
        <button type="button" className="btn ghost sm" onClick={() => select({ kind: "setup", page: "keys" })}>Edit shortcuts</button>
      </div>
    </div>
  );
}
