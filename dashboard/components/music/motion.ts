// Animation level of the Musique page: only the setting chosen in the dashboard (header button
// or Réglages › Animations), "full" by default for everyone.
import { stepsEase } from '@/components/fx/PageTransition';
import { useBot, type MotionLevel } from '@/lib/bot';

export interface MotionPrefs {
  level: MotionLevel;
  /** Full animations: entrances, decorative loops, spinning turntable. */
  rich: boolean;
  /** No animation ("off" setting): everything changes at once, the turntable is drawn flat. */
  still: boolean;
}

export function useMotionPrefs(): MotionPrefs {
  const { motion } = useBot();
  return { level: motion, rich: motion === 'full', still: motion === 'off' };
}

/** Shared staircase easing curves (framer-motion). */
export const STEPS_3 = stepsEase(3);
export const STEPS_4 = stepsEase(4);
