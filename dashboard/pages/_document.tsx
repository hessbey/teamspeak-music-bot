import { Head, Html, Main, NextScript } from 'next/document';

/** Favicon: the brand's pixel-art shield (16 × 18 pixels, crisp edges). */
const ICON =
  "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 18' shape-rendering='crispEdges'%3E%3Cpath fill='%232b1a10' d='M0 0h16v1h-16zM0 1h1v1h-1zM15 1h1v1h-1zM0 2h1v1h-1zM15 2h1v1h-1zM0 3h1v1h-1zM15 3h1v1h-1zM0 4h1v1h-1zM15 4h1v1h-1zM0 5h1v1h-1zM15 5h1v1h-1zM0 6h1v1h-1zM15 6h1v1h-1zM0 7h1v1h-1zM15 7h1v1h-1zM0 8h1v1h-1zM15 8h1v1h-1zM0 9h1v1h-1zM15 9h1v1h-1zM0 10h1v1h-1zM15 10h1v1h-1zM1 11h1v1h-1zM14 11h1v1h-1zM1 12h1v1h-1zM14 12h1v1h-1zM2 13h1v1h-1zM13 13h1v1h-1zM3 14h1v1h-1zM12 14h1v1h-1zM4 15h1v1h-1zM11 15h1v1h-1zM5 16h1v1h-1zM10 16h1v1h-1zM6 17h4v1h-4z'/%3E%3Cpath fill='%23f2b84b' d='M1 1h14v1h-14zM1 2h1v1h-1zM14 2h1v1h-1zM1 3h1v1h-1zM14 3h1v1h-1zM1 4h1v1h-1zM14 4h1v1h-1zM1 5h1v1h-1zM14 5h1v1h-1zM1 6h1v1h-1zM14 6h1v1h-1zM1 7h1v1h-1zM14 7h1v1h-1zM1 8h1v1h-1zM14 8h1v1h-1zM1 9h1v1h-1zM14 9h1v1h-1zM1 10h1v1h-1zM14 10h1v1h-1zM2 11h1v1h-1zM13 11h1v1h-1zM2 12h1v1h-1zM13 12h1v1h-1zM3 13h1v1h-1zM12 13h1v1h-1zM4 14h1v1h-1zM11 14h1v1h-1zM5 15h1v1h-1zM10 15h1v1h-1zM6 16h4v1h-4z'/%3E%3Cpath fill='%23b8402f' d='M5 2h9v1h-9zM3 3h5v1h-5zM12 3h2v1h-2zM3 4h5v1h-5zM13 4h1v1h-1zM2 5h6v1h-6zM9 5h2v1h-2zM13 5h1v1h-1zM2 6h6v1h-6zM9 6h3v1h-3zM13 6h1v1h-1zM2 7h6v1h-6zM9 7h5v1h-5zM2 8h6v1h-6zM9 8h5v1h-5zM2 9h3v1h-3zM9 9h5v1h-5zM2 10h2v1h-2zM9 10h5v1h-5zM3 11h1v1h-1zM8 11h5v1h-5zM3 12h2v1h-2zM7 12h6v1h-6zM4 13h8v1h-8zM5 14h6v1h-6zM6 15h4v1h-4z'/%3E%3Cpath fill='%23e0634a' d='M2 2h3v1h-3zM2 3h1v1h-1zM2 4h1v1h-1z'/%3E%3Cpath fill='%23f7dc8a' d='M8 3h4v1h-4zM8 4h5v1h-5zM8 5h1v1h-1zM11 5h2v1h-2zM8 6h1v1h-1zM12 6h1v1h-1zM8 7h1v1h-1zM8 8h1v1h-1zM5 9h4v1h-4zM4 10h5v1h-5zM4 11h4v1h-4zM5 12h2v1h-2z'/%3E%3C/svg%3E";

export default function Document() {
  return (
    // Static HTML in English; the language provider (lib/i18n) sets the viewer's language on load.
    <Html lang="en">
      <Head>
        <meta name="robots" content="noindex, nofollow" />
        <meta name="color-scheme" content="dark light" />
        <link rel="icon" href={ICON} />
      </Head>
      <body>
        <Main />
        <NextScript />
      </body>
    </Html>
  );
}
