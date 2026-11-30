import Head from 'next/head';

import PlaylistsView from '@/components/playlists/PlaylistsView';
import { useBotName } from '@/lib/brand';

export default function PlaylistsPage() {
  const botName = useBotName();
  return (
    <>
      <Head>
        <title>{`Playlists · ${botName}`}</title>
      </Head>
      <PlaylistsView />
    </>
  );
}
