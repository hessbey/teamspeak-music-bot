// Words shared by the whole dashboard (switch, generic errors). Feature texts live next to their
// components, in their own `messages.ts`.

import type { Catalog } from './core.ts';

const en = {
  /** Label of the EN/FR switch. */
  language: 'Language',
  /** Generic error, when nothing more precise is known. */
  error: 'Error',
};

export type CommonMessages = typeof en;

const fr: CommonMessages = {
  language: 'Langue',
  error: 'Erreur',
};

export const messages: Catalog<CommonMessages> = { en, fr };
