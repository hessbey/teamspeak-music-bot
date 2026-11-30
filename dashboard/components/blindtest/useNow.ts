// Local time for countdowns: read again on every frame (requestAnimationFrame), or every
// 250 ms when animations are off. The component only re-renders every tenth of a second:
// enough for a per-second display and for the exact switch to "À vous !". Stopped (`active`
// false) when nothing is ticking on screen: launch form, podium.
import { useEffect, useState } from 'react';

import type { MotionLevel } from '@/lib/bot';

const STEP_MS = 100;

export function useNow(motion: MotionLevel, active = true): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    setNow(Date.now());
    let last = Math.floor(Date.now() / STEP_MS);
    const tick = () => {
      const t = Date.now();
      const k = Math.floor(t / STEP_MS);
      if (k !== last) {
        last = k;
        setNow(t);
      }
    };
    if (motion === 'off') {
      const id = setInterval(tick, 250);
      return () => clearInterval(id);
    }
    let raf = 0;
    const loop = () => {
      tick();
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  }, [motion, active]);
  return now;
}
