import Head from 'next/head';

import { messages } from '@/components/settings/page.messages';
import SettingsPage from '@/components/settings/SettingsPage';
import { useBotName } from '@/lib/brand';
import { useT } from '@/lib/i18n';

export default function Settings() {
  const botName = useBotName();
  const t = useT(messages);
  return (
    <>
      <Head>
        <title>{t.title(botName)}</title>
      </Head>
      <SettingsPage />
    </>
  );
}
