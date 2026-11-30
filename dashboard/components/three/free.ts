// What is in front of the scene at a point on the screen: free sky, an opaque block (card,
// header, sign: the scene is hidden, harmlessly), or text laid directly on the scenery (page
// title, subtitle, label). Notes and fireworks avoid that last case: an object moving behind
// letters makes them unreadable.
//
// The scene does not capture the mouse (pointer-events: none): elementFromPoint returns what is in front.

export type Cover = 'ciel' | 'cache' | 'texte';

/** Elements that display something by themselves, even without text (images, fields, buttons…). */
const CONTENT = new Set(['IMG', 'SVG', 'CANVAS', 'VIDEO', 'INPUT', 'TEXTAREA', 'SELECT', 'BUTTON', 'A', 'LABEL', 'IFRAME']);

function opaque(el: Element): boolean {
  const cs = getComputedStyle(el);
  if (cs.backgroundImage && cs.backgroundImage !== 'none') return true;
  const m = cs.backgroundColor.match(/rgba?\(([^)]+)\)/);
  if (!m) return false;
  const parts = m[1].split(/[\s,/]+/).filter(Boolean);
  const alpha = parts.length >= 4 ? parseFloat(parts[3]) : 1;
  return alpha >= 0.99;
}

/** Margin around text lines (CSS px): an object brushing past the letters also hinders reading. */
const TEXT_PAD = 6;

/**
 * Nothing is drawn by the element at this point: not an image or a control, and the point falls
 * outside its text lines (a block heading or paragraph spans the full width, its letters do not).
 */
function bare(el: Element, x: number, y: number): boolean {
  if (CONTENT.has(el.tagName.toUpperCase())) return false;
  if (el instanceof SVGElement) return false;
  for (const n of Array.from(el.childNodes)) {
    if (n.nodeType !== Node.TEXT_NODE || !n.textContent || !n.textContent.trim()) continue;
    const range = document.createRange();
    range.selectNodeContents(n);
    for (const r of Array.from(range.getClientRects())) {
      if (x >= r.left - TEXT_PAD && x <= r.right + TEXT_PAD && y >= r.top - TEXT_PAD && y <= r.bottom + TEXT_PAD) {
        return false;
      }
    }
  }
  return true;
}

/** What covers the scene at point (x, y), in window CSS pixels. Off screen: "cache". */
export function coverAt(x: number, y: number): Cover {
  if (typeof document === 'undefined') return 'cache';
  if (x < 0 || y < 0 || x >= window.innerWidth || y >= window.innerHeight) return 'cache';
  const hit = document.elementFromPoint(x, y);
  if (!hit || hit.closest('[data-scene]')) return 'ciel';
  const stop = [document.body, document.documentElement];
  for (let e: Element | null = hit; e && !stop.includes(e as HTMLElement); e = e.parentElement) {
    if (opaque(e)) return 'cache';
  }
  return bare(hit, x, y) ? 'ciel' : 'texte';
}

/** Rectangle on screen (CSS pixels). */
export interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

export function overlaps(a: Box, b: Box): boolean {
  return a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1;
}

export type Probe = (x: number, y: number) => Cover;

/** Probe with a quota (see cachedProbe): null when the answer is not in memory and the quota is used up. */
export type MaybeProbe = (x: number, y: number) => Cover | null;

/**
 * Recent answers, on a 4 px grid: notes keep passing over the same spots, no need to ask the
 * browser again. Everything is forgotten as soon as the page scrolls or is resized (everything moves).
 *
 * The rest of the time, the page can change in place (new page, data loaded). An answer older
 * than MEMO_MS is therefore asked again when it is read. Those that a kept verdict is based on
 * (star mask, note paths, flock height) are not read again as long as the verdict holds: they
 * are "watched" (watchUntil) and refreshProbes(), called on every frame, re-checks them in the
 * background, a few per frame, so that the generation changes if the page has changed. The
 * others (one-off lookups) are simply forgotten once stale, without asking again: idle work only
 * depends on what is watched, not on everything that was ever probed.
 */
interface Answer {
  cover: Cover;
  /** Probed point (CSS px) and time of the answer. */
  x: number;
  y: number;
  at: number;
  /** Watched (re-checked in the background) until this instant (performance.now(), ms). */
  until: number;
}

/** Answers, from oldest to most recent (an answer asked again moves to the end). */
const memo = new Map<number, Answer>();
let generation = 0;
let listening = false;
const MEMO_MS = 3000;
/** Watched answers re-checked per frame at most (if many are due, the others wait a little). */
const REFRESH_PER_FRAME = 16;

function forget() {
  memo.clear();
  generation++;
}

/** Updates the answer (it moves to the end); a different answer changes the generation. */
function renew(key: number, old: Answer, now: number): Cover {
  const cover = coverAt(old.x, old.y);
  memo.delete(key);
  memo.set(key, { ...old, cover, at: now });
  if (cover !== old.cover) generation++;
  return cover;
}

/** Changes whenever an answer in memory changes: verdicts drawn from the answers are then stale. */
export function memoGeneration(): number {
  return generation;
}

export interface ProbeOptions {
  /**
     * Instant (performance.now(), ms) until which the verdict drawn from these answers is kept
     * without reading them again (Infinity: as long as the generation does not change). They stay
     * watched until then. Without this option: one-off lookup, answers not watched.
     */
  watchUntil?: number;
  /** At most `limit` queries to the browser for this probe; beyond that, the answer is null. */
  limit?: number;
}

/** Probe with shared memory (to use for a series of questions, within one frame). */
export function cachedProbe(opts?: { watchUntil?: number }): Probe;
export function cachedProbe(opts: ProbeOptions & { limit: number }): MaybeProbe;
export function cachedProbe({ watchUntil = -Infinity, limit = Infinity }: ProbeOptions = {}): MaybeProbe {
  if (typeof window !== 'undefined' && !listening) {
    listening = true;
    window.addEventListener('scroll', forget, { passive: true });
    window.addEventListener('resize', forget, { passive: true });
  }
  const now = performance.now();
  let left = limit;
  return (x, y) => {
    const key = Math.round(x / 4) * 100000 + Math.round(y / 4);
    const known = memo.get(key);
    if (known) {
      if (watchUntil > known.until) known.until = watchUntil;
      if (now - known.at < MEMO_MS) return known.cover;
    }
    if (left <= 0) return null;
    left--;
    if (known) return renew(key, known, now);
    const cover = coverAt(x, y);
    memo.set(key, { cover, x, y, at: now, until: watchUntil });
    return cover;
  };
}

/**
 * Memory upkeep, once per frame (scene director), on stale answers: watched ones are
 * re-checked (at most REFRESH_PER_FRAME), the others forgotten.
 */
export function refreshProbes(): void {
  if (!memo.size) return;
  const now = performance.now();
  const due: [number, Answer][] = [];
  for (const [key, a] of memo) {
    if (now - a.at < MEMO_MS) break;
    if (a.until <= now) {
      memo.delete(key);
      continue;
    }
    if (due.length >= REFRESH_PER_FRAME) break;
    due.push([key, a]);
  }
  for (const [key, a] of due) renew(key, a, now);
}

/**
 * Can the rectangle hold a moving object? No text underneath, and with `needSky`: its centre in
 * free sky (otherwise the object would be hidden, no point putting it there). The tested points
 * are those of a fixed screen grid (every `step` px, tight enough not to miss a line of text),
 * plus the edges of the rectangle: from one attempt to the next, the same points come back (memory).
 * With a quota probe: null if the quota runs out before the answer (to resume later, the answers
 * already obtained stay in memory).
 */
export function clearBox(b: Box, needSky?: boolean, probe?: Probe, step?: number): boolean;
export function clearBox(b: Box, needSky: boolean, probe: MaybeProbe, step?: number): boolean | null;
export function clearBox(b: Box, needSky = false, probe: MaybeProbe = coverAt, step = 12): boolean | null {
  if (needSky) {
    const center = probe((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2);
    if (center !== 'ciel') return center === null ? null : false;
  }
  const xs = [b.x0, b.x1];
  for (let x = Math.ceil(b.x0 / step) * step; x < b.x1; x += step) xs.push(x);
  const ys = [b.y0, b.y1];
  for (let y = Math.ceil(b.y0 / step) * step; y < b.y1; y += step) ys.push(y);
  for (const y of ys) {
    for (const x of xs) {
      const c = probe(x, y);
      if (c === null) return null;
      if (c === 'texte') return false;
    }
  }
  return true;
}
