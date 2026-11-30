import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type Dispatch,
  type FocusEvent as ReactFocusEvent,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
  type SetStateAction,
} from 'react';

/** Width of an element, tracked with ResizeObserver. "Callback" ref: the element can be
 *  unmounted and remounted (chart ↔ table toggle) without losing tracking. */
export function useWidth<T extends HTMLElement>(): [(el: T | null) => void, number, RefObject<T | null>] {
  const [width, setWidth] = useState(0);
  const observer = useRef<ResizeObserver | null>(null);
  const node = useRef<T | null>(null);
  const ref = useCallback((el: T | null) => {
    observer.current?.disconnect();
    observer.current = null;
    node.current = el;
    if (!el) return;
    setWidth(Math.round(el.clientWidth));
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver((entries) => {
      const w = Math.round(entries[0].contentRect.width);
      setWidth((old) => (old === w ? old : w));
    });
    ro.observe(el);
    observer.current = ro;
  }, []);
  useEffect(() => () => observer.current?.disconnect(), []);
  return [ref, width, node];
}

/** Closes a tooltip opened by touch as soon as something outside `ref` is touched. */
export function useTapAway(ref: RefObject<HTMLElement | null>, open: boolean, close: () => void): void {
  useEffect(() => {
    if (!open) return;
    const on = (e: PointerEvent) => {
      const el = ref.current;
      if (el && e.target instanceof Node && el.contains(e.target)) return;
      close();
    };
    document.addEventListener('pointerdown', on, true);
    return () => document.removeEventListener('pointerdown', on, true);
  }, [ref, open, close]);
}

/** Mouse hover, finger or pen touch: a first contact opens the mark's tooltip, a second one
 *  closes it. (On touch, Chrome sends "pointerleave" right after "pointerup": so we never close
 *  on a leave that does not come from the mouse.) */
export function markHandlers<T extends string | number>(value: T, set: Dispatch<SetStateAction<T | null>>) {
  return {
    onPointerEnter: (e: ReactPointerEvent) => {
      if (e.pointerType === 'mouse') set(value);
    },
    onPointerMove: (e: ReactPointerEvent) => {
      if (e.pointerType === 'mouse') set(value);
    },
    onPointerDown: (e: ReactPointerEvent) => {
      if (e.pointerType !== 'mouse') set((a) => (a === value ? null : value));
    },
  };
}

/** Leaving the chart: only the mouse closes the tooltip. */
export function leaveHandler<T>(set: Dispatch<SetStateAction<T | null>>) {
  return (e: ReactPointerEvent) => {
    if (e.pointerType === 'mouse') set(null);
  };
}

export function useMediaQuery(query: string): boolean {
  const [match, setMatch] = useState(false);
  useEffect(() => {
    if (typeof window === 'undefined' || !window.matchMedia) return;
    const mq = window.matchMedia(query);
    setMatch(mq.matches);
    const on = (e: MediaQueryListEvent) => setMatch(e.matches);
    mq.addEventListener?.('change', on);
    return () => mq.removeEventListener?.('change', on);
  }, [query]);
  return match;
}

/** Focus loss: only closes if focus moves to another element (Tab on the keyboard).
 *  A touch on a non-focusable area (legend, text) also sends "blur", with no target:
 *  that case is handled by useTapAway, depending on where the touch lands. */
export function blurClose(close: () => void) {
  return (e: ReactFocusEvent) => {
    if (e.relatedTarget) close();
  };
}
