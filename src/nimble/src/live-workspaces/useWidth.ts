import { useCallback, useEffect, useState } from "react";

/**
 * An element's width in CSS pixels, kept current by a ResizeObserver, so drawings sized from it
 * follow every window resize, including when Nimble re-tiles its own window. Pass the returned
 * callback as the element's ref.
 */
export function useWidth<T extends HTMLElement>(): [(element: T | null) => void, number, T | null] {
  const [element, setElement] = useState<T | null>(null);
  const [width, setWidth] = useState(0);
  const ref = useCallback((next: T | null) => setElement(next), []);
  useEffect(() => {
    if (!element) return;
    // The observer reports the first size as soon as it starts observing.
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => setWidth(element.getBoundingClientRect().width));
    observer.observe(element);
    return () => observer.disconnect();
  }, [element]);
  return [ref, width, element];
}
