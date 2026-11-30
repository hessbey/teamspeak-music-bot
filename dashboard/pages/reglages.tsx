import Head from 'next/head';

import SettingsPage from '@/components/settings/SettingsPage';
import { useBotName } from '@/lib/brand';

export default function Reglages() {
  const botName = useBotName();
  return (
    <>
      <Head>
        <title>{`Réglages · ${botName}`}</title>
      </Head>
      <SettingsPage />
    </>
  );
}
