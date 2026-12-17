// Texts of the dashboard frame (components/Shell.tsx): navigation, header, banners and footer.

import type { Catalog } from '@/lib/i18n';
import type { MotionLevel } from '@/lib/bot';

const en = {
  nav: { music: 'Music', video: 'Video', playlists: 'Playlists', blindtest: 'Blind test', stats: 'Statistics', statsShort: 'Stats', settings: 'Settings' },
  motion: { full: 'Animations: full', reduced: 'Animations: reduced', off: 'Animations: off' } satisfies Record<MotionLevel, string>,
  loading: 'Opening the gates',
  home: 'Dashboard home',
  projectLink: 'View the project on GitHub (new tab)',
  sections: 'Sections',
  botNotConnected: 'Bot not connected to the TeamSpeak server',
  connected: 'Connected',
  disconnected: 'Disconnected',
  logout: 'Leave',
  botNotResponding: (why: string) => `The bot is not responding: ${why}`,
  joinGame: 'Join the game',
  initialPassword: 'You are still using the initial password.',
  changeIt: 'Change it',
  notConfigured: 'The TeamSpeak server is not set up yet.',
  configureIt: 'Set it up',
  youtubeBlocked: "YouTube is currently rejecting the bot's IP address (bot detection).",
  autoPaused: "Paused automatically: nobody is in the bot's channel.",
  myConnection: 'Your connection',
};

export type ShellMessages = typeof en;

const fr: ShellMessages = {
  nav: { music: 'Musique', video: 'Vidéo', playlists: 'Playlists', blindtest: 'Blind test', stats: 'Statistiques', statsShort: 'Stats', settings: 'Réglages' },
  motion: { full: 'Animations : complètes', reduced: 'Animations : réduites', off: 'Animations : désactivées' },
  loading: 'Ouverture des portes',
  home: 'Accueil du tableau de bord',
  projectLink: 'Voir le projet sur GitHub (nouvel onglet)',
  sections: 'Sections',
  botNotConnected: 'Bot non connecté au serveur TeamSpeak',
  connected: 'Connecté',
  disconnected: 'Déconnecté',
  logout: 'Sortir',
  botNotResponding: (why) => `Le bot ne répond pas : ${why}`,
  joinGame: 'Rejoindre la partie',
  initialPassword: 'Tu utilises encore le mot de passe initial.',
  changeIt: 'Le changer',
  notConfigured: "Le serveur TeamSpeak n'est pas encore configuré.",
  configureIt: 'Le configurer',
  youtubeBlocked: "YouTube refuse actuellement l'adresse IP du bot (détection de bot).",
  autoPaused: 'En pause automatique : personne dans le canal du bot.',
  myConnection: 'Ta connexion',
};

export const messages: Catalog<ShellMessages> = { en, fr };
