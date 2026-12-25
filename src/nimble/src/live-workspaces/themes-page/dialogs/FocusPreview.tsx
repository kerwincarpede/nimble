import { useLayoutEffect, useRef, useState, type RefObject } from "react";
import { Icon } from "../../../app/icons";
import { PREVIEW_SIZE, placed, previewRects, radius, swapFocus, type HighlightRect, type Look, type ThemeAccent } from "../../../focus/highlight";
import Mark from "../../../focus/Mark";

interface Size {
  width: number;
  height: number;
}

function useSize(ref: RefObject<HTMLElement | null>): Size | null {
  const [size, setSize] = useState<Size | null>(null);
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element || typeof ResizeObserver === "undefined") return;
    const measure = () => {
      const { clientWidth: width, clientHeight: height } = element;
      if (width && height) setSize((current) => (current?.width === width && current.height === height ? current : { width, height }));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [ref]);
  return size;
}

function Window({ rect, round, testId }: { rect: HighlightRect; round?: number; testId?: string }) {
  return (
    <div className={testId ? "focus-window" : "focus-window other"} style={{ ...placed(rect), borderRadius: round }} data-testid={testId}>
      <span className="focus-window-bar" />
      <span className="focus-window-text" />
    </div>
  );
}

export default function FocusPreview({ look, accent, platform, autoRadius }: { look: Look; accent: ThemeAccent; platform: string; autoRadius?: number }) {
  const box = useRef<HTMLDivElement>(null);
  const size = useSize(box);
  const [moved, setMoved] = useState(false);
  const [motion, setMotion] = useState(look.motion);
  const { focused, other } = swapFocus(previewRects(size?.width ?? PREVIEW_SIZE.width, size?.height ?? PREVIEW_SIZE.height), moved);
  const ready = size !== null || typeof ResizeObserver === "undefined";
  const move = () => setMoved((current) => !current);
  if (motion !== look.motion) {
    setMotion(look.motion);
    if (look.motion !== "jump") move();
  }
  return (
    <div className="fd-preview">
      <div ref={box} className="focus-preview" data-testid="focus-preview">
        {ready && (
          <>
            <Window rect={other} />
            <Window rect={focused} round={radius(look, platform, autoRadius)} testId="focus-window" />
            <Mark look={look} accent={accent} rect={focused} platform={platform} autoRadius={autoRadius} />
          </>
        )}
      </div>
      <button type="button" className="btn sm fd-move" onClick={move} title="Move focus to the other window to see the motion">
        <Icon name="play" />
        Move focus
      </button>
    </div>
  );
}
