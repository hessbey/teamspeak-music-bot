// Texts of the settings page (components/settings/*). Extend these objects as the page is
// translated; the English object defines the keys.

import type { Catalog } from '@/lib/i18n';

const en = {
  language: {
    label: 'Bot language',
    hint: 'Language of the bot replies in TeamSpeak. Also the dashboard language for visitors who have not picked one with the EN/FR switch.',
  },
};

export type SettingsMessages = typeof en;

const fr: SettingsMessages = {
  language: {
    label: 'Langue du bot',
    hint: 'Langue des réponses du bot dans TeamSpeak. C’est aussi la langue du tableau de bord pour les visiteurs qui n’en ont pas choisi une avec le sélecteur EN/FR.',
  },
};

export const messages: Catalog<SettingsMessages> = { en, fr };
