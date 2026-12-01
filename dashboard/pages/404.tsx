import Link from 'next/link';

import { messages } from '@/components/NotFound.messages';
import { useT } from '@/lib/i18n';

export default function NotFound() {
  const t = useT(messages);
  return (
    <div className="card" style={{ maxWidth: 520, margin: '3rem auto', textAlign: 'center' }}>
      <h1 className="page-title">{t.title}</h1>
      <p className="muted">{t.text}</p>
      <Link href="/" className="btn">
        {t.back}
      </Link>
    </div>
  );
}
