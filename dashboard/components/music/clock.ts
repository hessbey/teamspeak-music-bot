// Clock of the current track, shared by the progress bar and the karaoke lyrics.
// The position received from the bot (polled every second) is extrapolated locally with the
// elapsed time, and frozen while paused. Hard resync when the track, the pause state or a
// notable gap (more than 1.6 s) requires it; otherwise gentle drift correction, to avoid jerks.
// While paused, a new position (seek within the track) is taken as is.
import { useEffect, useState } from 'react';

export class PlayClock {
  id: number | null = null;
  base = 0;
  at = 0;
  paused = true;
  duration: number | null = null;
  /** Last received position: a state identical to the previous one resyncs nothing. */
  private last = NaN;

  /** Takes a new state received from the bot into account. */
  sync(trackId: number | null, position: number, paused: boolean) {
    if (trackId === this.id && paused === this.paused && position === this.last) return;
    this.last = position;
    const now = performance.now();
    const predicted = this.paused ? this.base : this.base + (now - this.at) / 1000;
    if (trackId !== this.id || paused !== this.paused || Math.abs(predicted - position) > 1.6) {
      this.base = position;
      this.at = now;
    } else if (!paused) {
      // Gentle drift correction (the bot's position lags by half a second on average).
      this.base = predicted + (position + 0.5 - predicted) * 0.15;
      this.at = now;
    } else {
      // While paused, the position only moves through a seek within the track: taken as is.
      this.base = position;
      this.at = now;
    }
    this.id = trackId;
    this.paused = paused;
  }

  /** Position estimated now, in seconds (capped at the track duration if known). */
  read(): number {
    let pos = this.paused ? this.base : this.base + (performance.now() - this.at) / 1000;
    if (this.duration) pos = Math.min(pos, this.duration);
    return Math.max(0, pos);
  }
}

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
