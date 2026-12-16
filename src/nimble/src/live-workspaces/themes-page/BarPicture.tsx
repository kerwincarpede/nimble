import type { CSSProperties } from "react";
import type { BarPreview } from "../../bar/api";
import { presetStyle } from "../../bar/presetStyle";

export default function BarPicture({ on, bar }: { on: boolean; bar?: BarPreview }) {
  const { style, data } = presetStyle(bar?.display.preset);
  return (
    <span className="tp-pic tp-bar-pic" aria-hidden="true" style={style as CSSProperties} data-themed={data["data-skin"] ? true : undefined}>
      {on && <i><b /></i>}
    </span>
  );
}
