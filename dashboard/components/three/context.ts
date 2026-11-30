// Context shared by the landscape elements: theme (day / night), animation level, scene clock,
// music state, placement depending on the screen format, and shared material.

import { createContext, useContext, useEffect, useMemo, type DependencyList } from 'react';
import type * as THREE from 'three';

import type { Layout } from './layout';
import type { Theme } from './palette';

/** Animation level of the 3D scene ("off" shows no 3D at all). */
export type Pace = 'full' | 'reduced';

/** Values updated on every frame by the director, read by all elements. */
export interface Sim {
  /** Scene time in seconds (advances more slowly with reduced animations). */
  t: number;
  /** Frame time step, already multiplied by the speed. */
  dt: number;
  /** Animation speed: 1 when full, less when reduced. */
  speed: number;
  /** A track is playing (not paused). */
  playing: boolean;
  /** Seconds since the last new track (village celebration), Infinity if there has been none. */
  party: number;
  /** Number of the last new track (changes with each celebration). */
  partyId: number;
}

export interface WorldCtx {
  theme: Theme;
  pace: Pace;
  layout: Layout;
  sim: Sim;
  /** Material of the painted volumes (vertex colours, no lighting). */
  solid: THREE.MeshBasicMaterial;
}

export const WorldContext = createContext<WorldCtx | null>(null);

export function useWorld(): WorldCtx {
  const c = useContext(WorldContext);
  if (!c) throw new Error('useWorld must be used inside the scene');
  return c;
}

/** three.js resource created once (per deps) and released on unmount or change. */
export function useOwned<T extends { dispose(): void }>(make: () => T, deps: DependencyList): T {
  // The caller passes the dependency list, like useMemo itself.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const value = useMemo(make, deps);
  useEffect(() => () => value.dispose(), [value]);
  return value;
}

/** Groups several resources under a single dispose(). */
export function bundle<T extends Record<string, { dispose(): void }>>(items: T): T & { dispose(): void } {
  return Object.assign({}, items, {
    dispose() {
      for (const v of Object.values(items)) v.dispose();
    },
  });
}

/** Maximum time step per frame (avoids a jump when coming back to the tab). */
export const MAX_DT = 0.1;
