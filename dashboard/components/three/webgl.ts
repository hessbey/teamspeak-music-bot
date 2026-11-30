// WebGL availability, tested only once per loaded page: a test context is created then released
// right away (WEBGL_lose_context), so as not to take up one of the browser's limited slots.
// Lightweight module (no Three.js): components choosing between 3D and a static drawing can
// import it without downloading the 3D.

import { useEffect, useState } from 'react';

let cached: boolean | null = null;

/** Is WebGL available in this browser? (result kept for the whole session) */
export function webglAvailable(): boolean {
  if (cached === null) {
    try {
      const c = document.createElement('canvas');
      const gl = (c.getContext('webgl2') ?? c.getContext('webgl')) as WebGLRenderingContext | null;
      cached = !!gl;
      gl?.getExtension('WEBGL_lose_context')?.loseContext();
    } catch {
      cached = false;
    }
  }
  return cached;
}

/**
 * WebGL availability for a component: null while unknown (server render and first browser render
 * identical), then the test result. `wanted` false (3D turned off by the animation level): no
 * test is run and the value stays null.
 */
export function useWebgl(wanted = true): boolean | null {
  const [ok, setOk] = useState<boolean | null>(null);
  useEffect(() => {
    if (wanted) setOk(webglAvailable());
  }, [wanted]);
  return wanted ? ok : null;
}
