// Title of the settings page (pages/settings.tsx).

import type { Catalog } from '@/lib/i18n';

const en = { title: (bot: string) => `Settings · ${bot}` };
export type SettingsPageMessages = typeof en;
const fr: SettingsPageMessages = { title: (bot) => `Réglages · ${bot}` };

export const messages: Catalog<SettingsPageMessages> = { en, fr };
