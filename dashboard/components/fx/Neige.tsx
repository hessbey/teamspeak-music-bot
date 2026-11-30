// Snow for the Christmas theme: pixel-art flakes (crisp squares, three shapes) on a single fixed
// canvas, between the landscape and the pages (behind the cards and texts), never capturing the
// mouse.
//
// - Full animations: snow falls while drifting gently, a flake moves one drawing pixel (2 px)
//   at a time, like the rest of the art style;
// - reduced: few flakes, slow, at a low frame rate (REDUCED_FPS);
// - off: a thin layer of motionless flakes, drawn once.
// The canvas follows the screen density (devicePixelRatio), the number of flakes follows the
// window area (capped), and the animation stops when the tab is hidden.

import { useEffect, useRef } from 'react';

import type { MotionLevel } from '@/lib/bot';
import styles from './Neige.module.css';

/** Frame rate of reduced animations (like REDUCED_FPS in pixel.tsx, which loads three.js). */
const REDUCED_FPS = 20;

/** Drawing pixel, in CSS pixels. */
const U = 2;

/** Flake shapes: "#" white core, "+" bluish edge. */
const SPRITES = [
  ['#'],
  ['.+.', '+#+', '.+.'],
  ['..+..', '+.#.+', '.###.', '+.#.+', '..+..'],
].map((rows) => {
  const cells: [number, number, 'core' | 'edge'][] = [];
  rows.forEach((row, y) => [...row].forEach((ch, x) => ch !== '.' && cells.push([x, y, ch === '#' ? 'core' : 'edge'])));
  return { size: rows.length, cells };
});

interface Flake {
  x: number;
  y: number;
  /** Fall speed, in CSS px per second. */
  vy: number;
  /** Drift: amplitude (px), angular frequency, phase. */
  amp: number;
  w: number;
  ph: number;
  sprite: number;
}

/** Settings per animation level: density (px² per flake), cap, speed. */
const LEVELS = {
  full: { area: 9000, max: 170, speed: 1 },
  reduced: { area: 22000, max: 70, speed: 0.4 },
  off: { area: 16000, max: 90, speed: 0 },
} as const;

function rand(a: number, b: number) {
  return a + Math.random() * (b - a);
}

function makeFlake(w: number, h: number, anywhere: boolean): Flake {
  // Big flakes are rarer and fall faster (closer).
  const r = Math.random();
  const sprite = r < 0.55 ? 0 : r < 0.88 ? 1 : 2;
  const near = sprite / 2;
  return {
    x: rand(0, w),
    y: anywhere ? rand(0, h) : rand(-40, -8),
    vy: rand(18, 30) + near * 22,
    amp: rand(4, 14),
    w: rand(0.4, 1.1),
    ph: rand(0, Math.PI * 2),
    sprite,
  };
}

export default function Neige({ motion }: { motion: MotionLevel }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    const ctx = canvas?.getContext('2d');
    if (!canvas || !ctx) return;
    const level = LEVELS[motion];
    const light = window.matchMedia?.('(prefers-color-scheme: light)');
    let flakes: Flake[] = [];
    let w = 0;
    let h = 0;
    let dpr = 1;
    let raf = 0;
    let last = 0;
    let t = 0;

    const colors = () => {
      // Day: sky-blue edge, visible against the light sky; night: stone edge, softer on the wood.
      const day = !!light?.matches;
      return { core: '#fffaf0', edge: day ? '#7fbfe6' : '#c9c2c4' };
    };

    const resize = () => {
      dpr = Math.min(window.devicePixelRatio || 1, 3);
      // Displayed size of the canvas (without the scrollbar, unlike innerWidth): one canvas pixel
      // lands exactly on one screen pixel, so the flakes stay crisp.
      const box = canvas.getBoundingClientRect();
      w = box.width || window.innerWidth;
      h = box.height || window.innerHeight;
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      const n = Math.min(level.max, Math.round((w * h) / level.area));
      // Existing flakes are kept (no jump on resize); flakes are added or removed as needed.
      flakes = flakes.filter((f) => f.x < w + 20).slice(0, n);
      while (flakes.length < n) flakes.push(makeFlake(w, h, true));
    };

    const draw = () => {
      const { core, edge } = colors();
      // Drawing pixel in screen pixels (integer: crisp edges); positions snapped to its grid.
      const p = Math.max(1, Math.round(U * dpr));
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      for (const f of flakes) {
        const s = SPRITES[f.sprite];
        const fx = f.x + Math.sin(t * f.w + f.ph) * f.amp;
        const gx = Math.round((fx * dpr) / p) * p - Math.floor(s.size / 2) * p;
        const gy = Math.round((f.y * dpr) / p) * p - Math.floor(s.size / 2) * p;
        for (const [cx, cy, k] of s.cells) {
          ctx.fillStyle = k === 'core' ? core : edge;
          ctx.fillRect(gx + cx * p, gy + cy * p, p, p);
        }
      }
    };

    const step = (dt: number) => {
      t += dt;
      for (const f of flakes) {
        f.y += f.vy * level.speed * dt;
        if (f.y > h + 12) Object.assign(f, makeFlake(w, h, false));
      }
    };

    const minGap = motion === 'reduced' ? 1000 / REDUCED_FPS : 0;
    const frame = (now: number) => {
      raf = requestAnimationFrame(frame);
      if (now - last < minGap) return;
      const dt = last ? Math.min((now - last) / 1000, 0.1) : 0;
      last = now;
      step(dt);
      draw();
    };
    const start = () => {
      if (raf || level.speed === 0 || document.hidden) return;
      last = 0;
      raf = requestAnimationFrame(frame);
    };
    const stop = () => {
      cancelAnimationFrame(raf);
      raf = 0;
    };
    const onVisibility = () => (document.hidden ? stop() : start());
    const onResize = () => {
      resize();
      draw();
    };
    const onTheme = () => draw();

    resize();
    draw();
    start();
    window.addEventListener('resize', onResize);
    document.addEventListener('visibilitychange', onVisibility);
    light?.addEventListener('change', onTheme);
    return () => {
      stop();
      window.removeEventListener('resize', onResize);
      document.removeEventListener('visibilitychange', onVisibility);
      light?.removeEventListener('change', onTheme);
    };
  }, [motion]);

  return <canvas ref={ref} className={styles.neige} aria-hidden="true" />;
}
