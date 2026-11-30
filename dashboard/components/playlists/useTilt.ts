// Pixel relief of a card following the pointer (mouse or pen only): the card lifts by 4 px and
// slides by at most 2 px towards the pointer, in 2 px steps (no rotation: the text stays crisp).
// The transform is set directly on the element: no React render.

import { useCallback, useEffect, useRef, type PointerEvent } from 'react';

const LIFT = 4;
const SHIFT = 2;
const snap = (v: number) => Math.round(v / 2) * 2;

export function useTilt<T extends HTMLElement>(enabled: boolean) {
  const target = useRef<T>(null);

  const reset = useCallback(() => {
    const el = target.current;
    if (!el) return;
    el.style.removeProperty('transform');
    delete el.dataset.hover;
  }, []);

  useEffect(() => {
    if (!enabled) reset();
  }, [enabled, reset]);

  const onPointerMove = useCallback(
    (e: PointerEvent<HTMLElement>) => {
      const el = target.current;
      if (!enabled || e.pointerType === 'touch' || !el) return;
      // No movement while pressed: a selection or a click stays under the pointer.
      if (e.buttons) return;
      // The reference frame is the element receiving the event (never moved): no jitter.
      const r = e.currentTarget.getBoundingClientRect();
      if (!r.width || !r.height) return;
      const x = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * 2 - 1;
      const y = Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)) * 2 - 1;
      el.style.transform = `translate(${snap(x * SHIFT)}px, ${snap(y * SHIFT) - LIFT}px)`;
      el.dataset.hover = '1';
    },
    [enabled],
  );

  return { target, onPointerMove, onPointerLeave: reset };
}
