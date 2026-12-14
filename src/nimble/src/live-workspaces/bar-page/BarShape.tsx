import { memo, useMemo } from "react";
import type { BarPreview } from "../../bar/api";
import { barShapes, SHAPE_VIEW } from "./shapeGeometry";

export const BarShape = memo(function BarShape({ size, bars }: { size: [number, number]; bars: BarPreview[] }) {
  const parts = useMemo(() => barShapes(size, bars), [size, bars]);
  return (
    <svg className="bp-shape" viewBox={`0 0 ${SHAPE_VIEW[0]} ${SHAPE_VIEW[1]}`} aria-hidden="true" preserveAspectRatio="none">
      {parts.map((part, index) => <rect key={index} className={`bp-shape-${part.kind}`} x={part.x} y={part.kind === "notch" ? part.y - part.radius : part.y}
        width={part.width} height={part.kind === "notch" ? part.height + part.radius : part.height} rx={part.radius} />)}
    </svg>
  );
});
