import { useLang } from '@/lib/i18n';
import { botText, withWait } from './code';

interface Props {
  /** Bot message, without the duration. */
  message: string;
  /** Delay announced by the bot (s). */
  first: number;
  /** Time remaining (s). */
  left: number;
}

/** Message for a wait imposed by the bot. On screen, the delay counts down along with the
 *  button's; screen readers read the initial delay once, with no announcement every second. */
export default function WaitText({ message, first, left }: Props) {
  const { lang } = useLang();
  return (
    <>
      <span aria-hidden="true">{botText(lang, withWait(lang, message, left))}</span>
      <span className="visually-hidden">{botText(lang, withWait(lang, message, first))}</span>
    </>
  );
}
