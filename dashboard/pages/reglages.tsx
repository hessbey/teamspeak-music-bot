// Former address of the settings page. The bot answers /reglages with a redirect to /settings;
// this page only covers the development server and a client-side navigation to the old address.

import { useRouter } from 'next/router';
import { useEffect } from 'react';

export default function OldSettingsAddress() {
  const router = useRouter();
  useEffect(() => {
    router.replace(`/settings${window.location.search}${window.location.hash}`);
  }, [router]);
  return null;
}
