// Texts of the signed-in person's identity card (components/Identity.tsx).

import type { Catalog } from '@/lib/i18n';

const en = {
  role: 'Role',
  uid: 'Your TeamSpeak identifier',
  /** What the Copy button copies (accessible name, failure message). */
  uidWhat: 'your identifier',
  copy: 'Copy',
  copied: 'Copied',
  copiedStatus: 'Copied to the clipboard.',
  copyFailed: (what: string) => `Could not copy: select ${what} to copy it.`,
  copyRefused: 'Copy blocked by the browser: select the text.',
};

export type IdentityMessages = typeof en;

const fr: IdentityMessages = {
  role: 'Rôle',
  uid: 'Ton identifiant TeamSpeak',
  uidWhat: 'ton identifiant',
  copy: 'Copier',
  copied: 'Copié',
  copiedStatus: 'Copié dans le presse-papiers.',
  copyFailed: (what) => `Copie impossible : sélectionne ${what} pour le copier.`,
  copyRefused: 'Copie refusée par le navigateur : sélectionne le texte.',
};

export const messages: Catalog<IdentityMessages> = { en, fr };
