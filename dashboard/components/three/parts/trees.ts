// Landscape trees: round broadleaf trees and fir trees, as faceted volumes.

import type { Builder } from '../build';
import type { Theme } from '../palette';

/** Broadleaf tree: square trunk and faceted crown, base at (x, y, z), height ~2.6 × s. */
export function roundTree(b: Builder, t: Theme, x: number, z: number, s = 1, y = 0): void {
  b.box(0.36 * s, 1.1 * s, 0.36 * s, t.trunk, { x, y, z });
  b.blob(1.0 * s, t.leaves, { x, y: y + 1.75 * s, z, sx: 1, sy: 1.05, sz: 0.9 });
  b.blob(0.62 * s, t.leaves, { x: x + 0.62 * s, y: y + 1.35 * s, z: z + 0.2 * s, ry: 0.6 });
}

/** Fir tree: three tiers of cones, base at (x, y, z), height ~3 × s. */
export function pine(b: Builder, t: Theme, x: number, z: number, s = 1, y = 0): void {
  b.box(0.26 * s, 0.6 * s, 0.26 * s, t.trunk, { x, y, z });
  b.cone(0.95 * s, 1.4 * s, 6, t.pine, { x, y: y + 0.45 * s, z });
  b.cone(0.75 * s, 1.25 * s, 6, t.pine, { x, y: y + 1.15 * s, z, ry: 0.3 });
  b.cone(0.5 * s, 1.1 * s, 6, t.pine, { x, y: y + 1.85 * s, z });
}
