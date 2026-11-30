// Decorative effects turn on with "full" animations (the default level for everyone). Only the
// dashboard setting counts: the system "reduce motion" preference lowers nothing on its own.
// False on first render (same as on the server), then evaluated after mount.

import { useEffect, useState } from 'react';

import { useBot } from '@/lib/bot';

/** Full animations allowed (dashboard setting, "full" by default). */
export function useFullMotion(): boolean {
  const { motion } = useBot();
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  return mounted && motion === 'full';
}

