// Texts of the permission helpers (components/access.ts). Pure module: Node tests load it
// directly, so it only imports types.

import type { Catalog } from '../lib/i18n/core.ts';

const en = {
  lyricsInGame: 'No lyrics during a blind test.',
  playlistInGame: 'Playlist used by the current blind test.',
  queueSetAside: 'The queue is set aside during the blind test.',
  /** Where the bot's administrator list is found (Settings page, section and field names). */
  adminListPlace: 'Settings › Chat and commands › Administrators',
  becomeAdmin: (place: string) => `To become an administrator, your identifier must be listed in ${place}.`,
  passwordChangeReserved: 'The dashboard password can only be changed from an administrator password login.',
  keepSelf:
    'Your identifier must stay in the list: without it, you would lose access to the settings. Only the administrator password login can remove it.',
  /** Displayed name of the password session (stored as "Administrateur" by the bot). */
  ownerName: 'Administrator',
  role: { owner: 'Administrator password', admin: 'Bot administrator', member: 'Member' },
  badge: { owner: 'Password', admin: 'Admin', member: 'Member' },
  rights: {
    owner: 'Full access: music, restricted commands, playlists, settings and the dashboard password.',
    member:
      "Music from the bot's channel: playback, adding tracks, queue and blind test. Playlists: add them to the library from anywhere, and edit the ones you added.",
    open: 'The administrator list is empty: everyone has the restricted commands and playlists. Settings stay reserved for the administrator password login.',
    openHint: (place: string) =>
      `To open the settings through TeamSpeak, your identifier must be listed in ${place} (added from an administrator password login).`,
    admin:
      "Music and restricted commands from the bot's channel, playlists, settings and resets. Only the dashboard password stays reserved for the administrator password login.",
  },
  settings: {
    openText:
      'The administrator list is empty: everyone can use the restricted commands, but the settings stay reserved for the administrator password login.',
    openDetail: (place: string) =>
      `To reach them through TeamSpeak, log in once with the administrator password and add your identifier (below) to ${place}.`,
    memberText: "The bot's settings are reserved for bot administrators.",
    memberDetail: (becomeAdmin: string) => `${becomeAdmin} Give it (below) to an administrator so they can add it.`,
  },
  presence: {
    absent: 'TeamSpeak no longer sees you on the server: your session will close.',
    unknown:
      'The bot is not connected to TeamSpeak: read-only view. If the bot does not come back within a minute, your session will close.',
    /** `channel`: name of the bot's channel, or null when unknown. */
    join: (channel: string | null) =>
      channel
        ? `Join the channel "${channel}" in TeamSpeak to interact with the music.`
        : "Join the bot's channel in TeamSpeak to interact with the music.",
    youAreIn: (channel: string) => `You are in "${channel}".`,
  },
  game: {
    starting: 'Blind test: the game is about to start.',
    round: (round: number, rounds: number) => `Blind test in progress: round ${round}/${rounds}.`,
  },
  hiddenQueue: {
    none: 'The queue will resume after the blind test.',
    /** `n`: the number, already formatted. */
    one: (n: string) => `${n} track will resume after the blind test.`,
    many: (n: string) => `${n} tracks will resume after the blind test.`,
  },
  me: {
    owner: 'Logged in with the administrator password',
    /** `role`: role name, lowercase. */
    as: (name: string, role: string) => `Logged in as ${name} (${role})`,
  },
};

export type AccessMessages = typeof en;

const fr: AccessMessages = {
  lyricsInGame: 'Pas de paroles pendant un blind test.',
  playlistInGame: 'Playlist utilisée par le blind test en cours.',
  queueSetAside: 'La file est mise de côté pendant le blind test.',
  adminListPlace: 'Réglages › Chat et commandes › Administrateurs',
  becomeAdmin: (place) => `Pour devenir administrateur, ton identifiant doit figurer dans ${place}.`,
  passwordChangeReserved:
    'Le mot de passe du tableau de bord ne peut être changé que depuis une connexion par mot de passe administrateur.',
  keepSelf:
    "Ton identifiant doit rester dans la liste : sans lui, tu perdrais l'accès aux réglages. Seule la connexion par mot de passe administrateur peut le retirer.",
  ownerName: 'Administrateur',
  role: { owner: 'Mot de passe administrateur', admin: 'Administrateur du bot', member: 'Membre' },
  badge: { owner: 'Mot de passe', admin: 'Admin', member: 'Membre' },
  rights: {
    owner: 'Accès complet : musique, commandes réservées, playlists, réglages et mot de passe du tableau de bord.',
    member:
      'Musique depuis le canal du bot : lecture, ajouts, file d’attente et blind test. Playlists : en ajouter à la bibliothèque depuis n’importe où, et modifier celles que tu as ajoutées.',
    open: 'La liste des administrateurs est vide : tout le monde a les commandes réservées et les playlists. Les réglages restent réservés à la connexion par mot de passe administrateur.',
    openHint: (place) =>
      `Pour ouvrir les réglages par TeamSpeak, ton identifiant doit figurer dans ${place} (à ajouter depuis une connexion par mot de passe administrateur).`,
    admin:
      'Musique et commandes réservées depuis le canal du bot, playlists, réglages et remises à zéro. Seul le mot de passe du tableau de bord reste réservé à la connexion par mot de passe administrateur.',
  },
  settings: {
    openText:
      'La liste des administrateurs est vide : tout le monde peut utiliser les commandes réservées, mais les réglages restent réservés à la connexion par mot de passe administrateur.',
    openDetail: (place) =>
      `Pour y accéder par TeamSpeak, connecte-toi une fois par mot de passe administrateur et ajoute ton identifiant (ci-dessous) dans ${place}.`,
    memberText: 'Les réglages du bot sont réservés aux administrateurs du bot.',
    memberDetail: (becomeAdmin) => `${becomeAdmin} Donne-le (ci-dessous) à un administrateur pour qu’il l’y ajoute.`,
  },
  presence: {
    absent: 'TeamSpeak ne te voit plus sur le serveur : ta session va se fermer.',
    unknown:
      "Le bot n'est pas connecté à TeamSpeak : affichage en lecture seule. Sans retour du bot dans une minute, ta session se fermera.",
    join: (channel) =>
      `Rejoins ${channel ? `le canal « ${channel} »` : 'le canal du bot'} dans TeamSpeak pour interagir avec la musique.`,
    youAreIn: (channel) => `Tu es dans « ${channel} ».`,
  },
  game: {
    starting: 'Blind test : la partie va commencer.',
    round: (round, rounds) => `Blind test en cours : manche ${round}/${rounds}.`,
  },
  hiddenQueue: {
    none: 'La file reprendra après le blind test.',
    one: (n) => `${n} titre reprendra après le blind test.`,
    many: (n) => `${n} titres reprendront après le blind test.`,
  },
  me: {
    owner: 'Connecté par mot de passe administrateur',
    as: (name, role) => `Connecté en tant que ${name} (${role})`,
  },
};

export const messages: Catalog<AccessMessages> = { en, fr };
