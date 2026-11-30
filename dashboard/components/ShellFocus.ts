// Keyboard focus is never hidden under a sticky bar (site header, tab strip, settings save
// bar).
//
// The browser scrolls the page to the element that receives focus, but it ignores sticky
// elements laid on top: a field can therefore receive focus under the header or under the save
// bar, outline included. A scroll-padding on html does not work: the links and buttons of these
// bars themselves would end up inside the reserved area, and every focus on them would make the
// page jump.
//
// Bars declare themselves with data-sticky-overlay="top" (they cover the top of the screen) or
// "bottom" (the bottom). A bar stuck against its edge hides everything between it and that edge:
// the narrow strip separating them, and whatever passes under another bar stacked with it (the
// header above the tab strip). A bar still in its place in the page only hides its own area.
// After the browser has scrolled, the page scrolls just enough to bring the focused element out
// of every bar that overlaps it horizontally.

import { useEffect } from 'react';

/** Gap kept between the element and the bar: focus outline (3 px, offset up to 5 px) and shadows. */
const GAP = 16;

type Side = 'top' | 'bottom';

/** True if the bar is stuck against its window edge (sticky or fixed position reached). */
function pinned(bar: Element, b: DOMRect, side: Side): boolean {
  const cs = getComputedStyle(bar);
  if (cs.position !== 'sticky' && cs.position !== 'fixed') return false;
  const inset = Number.parseFloat(side === 'top' ? cs.top : cs.bottom);
  if (Number.isNaN(inset)) return false;
  const offset = side === 'top' ? b.top : document.documentElement.clientHeight - b.bottom;
  return Math.abs(offset - inset) < 1;
}

/** Box where the focus outline is drawn. A checkbox or switch shrunk to 1 px (its outline is
 *  drawn on the neighbouring visible part) is replaced by its label, which contains it. */
function focusBox(el: Element): DOMRect {
  const r = el.getBoundingClientRect();
  if (r.width >= 2 && r.height >= 2) return r;
  const host = el.closest('label') ?? (el instanceof HTMLInputElement ? el.labels?.[0] : null);
  return host ? host.getBoundingClientRect() : r;
}

function clearance(el: Element): number {
  const r = focusBox(el);
  if (!r.height) return 0;
  // Edges of the free area: bottom of the lowest top bar and top of the highest bottom bar,
  // among those overlapping the element.
  let topEdge = Number.NEGATIVE_INFINITY;
  let bottomEdge = Number.POSITIVE_INFINITY;
  for (const bar of document.querySelectorAll<HTMLElement>('[data-sticky-overlay]')) {
    if (bar.contains(el)) return 0;
    const b = bar.getBoundingClientRect();
    if (!b.height || b.right <= r.left || b.left >= r.right) continue;
    const side: Side = bar.dataset.stickyOverlay === 'top' ? 'top' : 'bottom';
    const stuck = pinned(bar, b, side);
    if (side === 'top') {
      if (r.top < b.bottom + GAP && (stuck || r.bottom > b.top)) topEdge = Math.max(topEdge, b.bottom);
    } else if (r.bottom > b.top - GAP && (stuck || r.top < b.bottom)) {
      bottomEdge = Math.min(bottomEdge, b.top);
    }
  }
  // Element taller than the free space: show its start.
  const up = topEdge + GAP - r.top;
  if (up > 0) return -up;
  const down = r.bottom - (bottomEdge - GAP);
  return down > 0 ? down : 0;
}

export function useFocusClearOfBars(enabled: boolean) {
  useEffect(() => {
    if (!enabled) return;
    let raf = 0;
    const onFocusIn = (e: FocusEvent) => {
      const el = e.target;
      // HTML and SVG elements (focusable charts), keyboard only (a click does not scroll the page),
      // outside modal dialogs.
      if (!(el instanceof Element) || !el.matches(':focus-visible') || el.closest('dialog')) return;
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() => {
        if (document.activeElement !== el) return;
        const dy = clearance(el);
        if (dy) window.scrollBy({ top: dy, behavior: 'auto' });
      });
    };
    document.addEventListener('focusin', onFocusIn);
    return () => {
      document.removeEventListener('focusin', onFocusIn);
      cancelAnimationFrame(raf);
    };
  }, [enabled]);
}
