// Access banner for a TeamSpeak session: the person is no longer seen on the server, the bot is
// offline, or the person is outside the bot's channel (only on pages that act on the music).
import { useLang } from '@/lib/i18n';
import { botChannelName } from '@/lib/perm';
import type { Snapshot } from '@/lib/types';
import { accessNotice } from './access';

export default function AccessBanner({ state, channelPage }: { state: Snapshot; channelPage: boolean }) {
  const { lang } = useLang();
  const notice = accessNotice(lang, state.me, botChannelName(state), channelPage);
  if (!notice) return null;
  return (
    <div className="banner" role={notice.urgent ? 'alert' : 'status'}>
      <span>{notice.text}</span>
      {notice.detail && <span>{notice.detail}</span>}
    </div>
  );
}
