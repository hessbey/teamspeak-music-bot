// Texts of the "page not found" page (pages/404.tsx).

import type { Catalog } from '@/lib/i18n';

const en = {
  title: 'Lost in the dungeon',
  text: 'This page does not exist.',
  back: 'Back to the music',
};

export type NotFoundMessages = typeof en;

const fr: NotFoundMessages = {
  title: 'Égaré dans le donjon',
  text: "Cette page n'existe pas.",
  back: 'Retour à la musique',
};

export const messages: Catalog<NotFoundMessages> = { en, fr };
