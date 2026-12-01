// Polling of GET /api/blindtest: one request at a time, the next one 500 ms after the response
// (5 s when the tab is hidden, never stopping: the bot counts a player as present as long as
// they poll). Each response is also used to measure the clock offset with the bot.
import { useCallback, useEffect, useRef, useState } from 'react';

import { api } from '@/lib/api';
import { commonMessages, useLang } from '@/lib/i18n';
import type { BlindView } from '@/lib/types';
import { OffsetTracker, offsetSample } from './clock';

const VISIBLE_MS = 500;
const HIDDEN_MS = 5000;

export interface BlindPoll {
  view: BlindView | null;
  /** Bot time minus local time (ms), average of the latest polls. */
  offset: number;
  /** Last polling failure (the last received view stays displayed), null after a success. */
  error: string | null;
  /** Polls right away (after an action), or as soon as the current request ends. */
  poke: () => void;
}

export function useBlindPoll(): BlindPoll {
  const [view, setView] = useState<BlindView | null>(null);
  const [offset, setOffset] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const tracker = useRef(new OffsetTracker());
  const inFlight = useRef(false);
  const again = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const alive = useRef(true);
  const runRef = useRef<() => void>(() => {});
  // Fallback error text in the viewer's language (read by the stable polling callback).
  const { lang } = useLang();
  const langRef = useRef(lang);
  useEffect(() => {
    langRef.current = lang;
  }, [lang]);

  const schedule = useCallback((ms: number) => {
    clearTimeout(timer.current);
    timer.current = setTimeout(() => runRef.current(), ms);
  }, []);

  const run = useCallback(async () => {
    if (inFlight.current || !alive.current) return;
    inFlight.current = true;
    again.current = false;
    clearTimeout(timer.current);
    const sent = Date.now();
    try {
      const v = await api.blindtest();
      const received = Date.now();
      if (!alive.current) return;
      setOffset(tracker.current.add(offsetSample(v.server_now, sent, received)));
      setView(v);
      setError(null);
    } catch (e) {
      if (!alive.current) return;
      setError(e instanceof Error ? e.message : commonMessages[langRef.current].error);
    } finally {
      inFlight.current = false;
    }
    if (!alive.current) return;
    if (again.current) schedule(0);
    else schedule(document.hidden ? HIDDEN_MS : VISIBLE_MS);
  }, [schedule]);
  runRef.current = run;

  const poke = useCallback(() => {
    if (inFlight.current) again.current = true;
    else schedule(0);
  }, [schedule]);

  useEffect(() => {
    alive.current = true;
    runRef.current();
    // Back on the tab: no need to wait for the remaining 5 s.
    const onVisible = () => {
      if (!document.hidden) poke();
    };
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      alive.current = false;
      clearTimeout(timer.current);
      document.removeEventListener('visibilitychange', onVisible);
    };
  }, [poke]);

  return { view, offset, error, poke };
}
