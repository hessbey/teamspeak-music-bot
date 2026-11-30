// The global stylesheet is imported first: component CSS Modules come after it in the single CSS
// file and can therefore override it.
import '@/styles/globals.css';

import type { AppProps } from 'next/app';
import Head from 'next/head';

import Shell from '@/components/Shell';
import { BotProvider } from '@/lib/bot';
import { DEFAULT_BOT_NAME } from '@/lib/brand';

export default function App({ Component, pageProps }: AppProps) {
  return (
    <BotProvider>
      <Head>
        <title>{DEFAULT_BOT_NAME}</title>
        <meta name="viewport" content="width=device-width, initial-scale=1" />
      </Head>
      <Shell>
        <Component {...pageProps} />
      </Shell>
    </BotProvider>
  );
}
