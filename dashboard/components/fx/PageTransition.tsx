/**
 * PageTransition — "stepped" page entrance, 16-bit game style: the new page rises by 16 px and
 * appears in four crisp 4 px steps (0.24 s, CSS animation steps(4)), with no smooth
 * interpolation. The content therefore stays crisp on every frame.
 *
 * Only the INCOMING page is animated, there is no exit phase: in production, Next (Pages Router)
 * disables the old page's stylesheets as soon as navigation starts; an animated outgoing page
 * would therefore briefly show without its layout (CSS Modules). Besides, Next already scrolls
 * back to the top at that moment.
 *
 * On by default (animation level "full"); page changes are instant only if the user chose
 * "reduced" or "off". The system preference does not matter. No animation on first render. At
 * rest, the wrapper has no transform.
 *
 * Wiring in components/Shell.tsx:
 *   <main className="page">
 *     <PageTransition routeKey={router.pathname}>{children}</PageTransition>
 *   </main>
 *
 * - Use router.pathname (not asPath): anchors (#securite) do not replay the transition.
 * - The key changes on every page: the content is remounted (as on any page change).
 * - During the 0.24 s entrance, the wrapper is transformed: a position: fixed element OF THE PAGE
 *   (save bar, floating button…) is then positioned relative to it, then goes back to its place.
 *   To keep it from ever moving, render it in a portal: createPortal(bar, document.body).
 *   Native <dialog> elements (showModal) and what Shell renders outside <main> are not affected.
 * - If page CSS is split per page (Next's default behaviour), a link navigation injects <style>
 *   tags, blocked by the bot's security policy (style-src 'self'): see the note in
 *   next.config.mjs (CSS bundled into a single file loaded through <link>).
 */

import { useRef, useState, type AnimationEvent, type ReactNode } from 'react';

import styles from './PageTransition.module.css';
import { useFullMotion } from './useFullMotion';

/**
 * Stepped easing curve for framer-motion: n equal steps, the last one reached at the end (like
 * steps(n, end)). framer-motion often hands it to the browser, sampled every 10 ms: each step
 * then becomes a very short ramp. For exact steps, prefer a CSS animation with steps(n), like
 * this component.
 */
export function stepsEase(n: number): (t: number) => number {
  return (t) => (t >= 1 ? 1 : Math.floor(t * n) / n);
}

export default function PageTransition({ routeKey, children }: { routeKey: string; children: ReactNode }) {
  const full = useFullMotion();
  // First render: no animation (the page is already there when the site opens). After that, each
  // new page remounts the wrapper (key), which replays the CSS animation.
  // The .enter class stays only for the entrance of the page that just arrived: the entrance is
  // decided at navigation time (from the animation level at that moment), then the class is
  // removed at the end of the animation, or as soon as animations are no longer full. Otherwise, a
  // return to full animations would switch animation-name from none (cut in "off" mode by
  // globals.css) back to entree, and the browser would replay the entrance of a page already shown.
  const lastKey = useRef(routeKey);
  /** Number of the latest navigation, and of the one whose entrance is in progress (0: none). */
  const navs = useRef(0);
  const entering = useRef(0);
  const [ended, setEnded] = useState(0);
  if (lastKey.current !== routeKey) {
    lastKey.current = routeKey;
    navs.current++;
    entering.current = full ? navs.current : 0;
  }
  if (!full) entering.current = 0;
  const enter = entering.current !== 0 && entering.current !== ended;
  const onAnimationEnd = (e: AnimationEvent<HTMLDivElement>) => {
    // Children's animations bubble up to here: only the wrapper's own animation counts.
    if (e.target === e.currentTarget) setEnded(entering.current);
  };
  return (
    <div key={routeKey} className={`${styles.page} ${enter ? styles.enter : ''}`} onAnimationEnd={onAnimationEnd}>
      {children}
    </div>
  );
}
