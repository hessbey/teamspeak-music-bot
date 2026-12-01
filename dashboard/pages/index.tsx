// Music page: now playing, adding tracks, queue and server channels.
import Head from 'next/head';
import { useRef } from 'react';

import AddTrack from '@/components/music/AddTrack';
import { audienceText } from '@/components/music/audience';
import Channels from '@/components/music/Channels';
import { Icon } from '@/components/music/icons';
import { messages } from '@/components/music/messages';
import { useMotionPrefs } from '@/components/music/motion';
import styles from '@/components/music/Music.module.css';
import NowPlaying from '@/components/music/NowPlaying';
import Queue from '@/components/music/Queue';
import { useBot } from '@/lib/bot';
import { DEFAULT_BOT_NAME } from '@/lib/brand';
import { useLang } from '@/lib/i18n';

export default function MusicPage() {
  const { state } = useBot();
  const { rich } = useMotionPrefs();
  const { lang } = useLang();
  const t = messages[lang].page;
  // Cards stagger in only once, the first time the page is shown.
  const intro = useRef<boolean | null>(null);
  if (state && intro.current === null) intro.current = rich;

  if (!state) {
    return (
      <div className={styles.loading} aria-busy="true">
        <Icon name="note" size="l" className={styles.loadingNote} />
        {t.loading}
      </div>
    );
  }

  const channel = state.channels.find((c) => c.id === state.channel_id);
  const others = channel ? channel.users.filter((u) => u !== state.bot_name) : [];
  const where = channel ? (
    <>
      {t.inChannel}
      <strong>{channel.name}</strong>
      {audienceText(lang, others, state.listening ?? others)}
    </>
  ) : state.connected ? (
    t.connected
  ) : (
    t.offline
  );

  return (
    <>
      <Head>
        <title>{state.current ? t.tabPlaying(state.current.title) : t.tabIdle(state.bot_name || DEFAULT_BOT_NAME)}</title>
      </Head>
      <div className={`${styles.root} ${intro.current ? styles.intro : ''}`}>
        <div className="page-head">
          <div className={styles.headText}>
            <h1 className="page-title">{t.title}</h1>
            <p className="page-sub">{where}</p>
          </div>
        </div>

        <div className={styles.layout}>
          <div className={`${styles.now} ${styles.step}`}>
            <NowPlaying state={state} />
          </div>
          <div className={styles.colMain}>
            <div className={`${styles.add} ${styles.step}`}>
              <AddTrack />
            </div>
            <div className={`${styles.queue} ${styles.step}`}>
              <Queue state={state} />
            </div>
          </div>
          <div className={styles.colSide}>
            <div className={`${styles.channels} ${styles.step}`}>
              <Channels state={state} />
            </div>
          </div>
        </div>
      </div>
    </>
  );
}
