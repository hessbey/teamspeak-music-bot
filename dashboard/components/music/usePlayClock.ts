import { useEffect, useState } from 'react';

import { PlayClock } from './clock';

/** Clock that stays stable for the component's whole lifetime, resynced on each received state. */
export function usePlayClock(trackId: number | null, position: number, paused: boolean, duration: number | null) {
  const [clock] = useState(() => {
    const c = new PlayClock();
    c.sync(trackId, position, paused);
    c.duration = duration;
    return c;
  });
  useEffect(() => {
    clock.sync(trackId, position, paused);
  }, [clock, trackId, position, paused]);
  useEffect(() => {
    clock.duration = duration;
  }, [clock, duration]);
  return clock;
}
