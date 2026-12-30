import { useLayoutEffect, useRef } from 'react';

export const MASONRY_GRID = 'grid auto-rows-[1px] grid-flow-row-dense gap-x-3.5';
const GAP = 14;

export function useMasonrySpan<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const fit = () => {
      const inner = el.firstElementChild as HTMLElement | null;
      const height = (inner ?? el).getBoundingClientRect().height;
      el.style.gridRowEnd = `span ${Math.max(1, Math.ceil(height + GAP))}`;
    };
    fit();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(fit);
    observer.observe(el.firstElementChild ?? el);
    return () => observer.disconnect();
  }, []);
  return ref;
}
