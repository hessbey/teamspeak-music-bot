import Link from 'next/link';

export default function NotFound() {
  return (
    <div className="card" style={{ maxWidth: 520, margin: '3rem auto', textAlign: 'center' }}>
      <h1 className="page-title">Égaré dans le donjon</h1>
      <p className="muted">Cette page n&apos;existe pas.</p>
      <Link href="/" className="btn">Retour à la musique</Link>
    </div>
  );
}
