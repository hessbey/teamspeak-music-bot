// Permission texts shown in the frame and the pages (banners, signed-in person's badge, queue
// set aside, playlists used by the game). Pure functions, tested by access.test.ts; the
// permissions themselves come from lib/perm.ts.

import type { BlindBrief, Me } from '../lib/types';

/** Lyrics refused by the bot during a game (anti-cheat). */
export const LYRICS_IN_GAME = 'Pas de paroles pendant un blind test.';
/** Playlist drawn by the current game: its tracks cannot be viewed. */
export const PLAYLIST_IN_GAME = 'Playlist utilisée par le blind test en cours.';
/** The queue from before the game is set aside: it cannot be saved. */
export const QUEUE_SET_ASIDE = 'La file est mise de côté pendant le blind test.';
/** Where the bot's administrator list is found. */
export const ADMIN_LIST_PLACE = 'Réglages › Chat et commandes › Administrateurs';
/** Sentence for a member: how to become an administrator. */
export const BECOME_ADMIN = `Pour devenir administrateur, ton identifiant doit figurer dans ${ADMIN_LIST_PLACE}.`;
/** Password section of Settings for an administrator signed in through TeamSpeak. */
export const PASSWORD_CHANGE_RESERVED =
  'Le mot de passe du tableau de bord ne peut être changé que depuis une connexion par mot de passe administrateur.';
/** Administrators field: an administrator signed in through TeamSpeak must stay in it. */
export const KEEP_SELF =
  "Ton identifiant doit rester dans la liste : sans lui, tu perdrais l'accès aux réglages. Seule la connexion par mot de passe administrateur peut le retirer.";

/** Role name, as displayed. */
export function roleLabel(me: Me): string {
  if (me.role === 'owner') return 'Mot de passe administrateur';
  if (me.role === 'admin') return 'Administrateur du bot';
  return 'Membre';
}

export interface RoleSummary {
  /** Role name (`roleLabel`). */
  role: string;
  /** What the role allows. */
  rights: string;
  /** How to get more, or null. */
  hint: string | null;
}

/** Role and permissions of the signed-in person (header badge, Settings page). */
export function roleSummary(me: Me): RoleSummary {
  const role = roleLabel(me);
  if (me.role === 'owner') {
    return { role, rights: 'Accès complet : musique, commandes réservées, playlists, réglages et mot de passe du tableau de bord.', hint: null };
  }
  if (me.role === 'member') {
    return {
      role,
      rights:
        'Musique depuis le canal du bot : lecture, ajouts, file d’attente et blind test. Playlists : en ajouter à la bibliothèque depuis n’importe où, et modifier celles que tu as ajoutées.',
      hint: BECOME_ADMIN,
    };
  }
  if (me.admins_open) {
    return {
      role,
      rights:
        'La liste des administrateurs est vide : tout le monde a les commandes réservées et les playlists. Les réglages restent réservés à la connexion par mot de passe administrateur.',
      hint: `Pour ouvrir les réglages par TeamSpeak, ton identifiant doit figurer dans ${ADMIN_LIST_PLACE} (à ajouter depuis une connexion par mot de passe administrateur).`,
    };
  }
  return {
    role,
    rights:
      'Musique et commandes réservées depuis le canal du bot, playlists, réglages et remises à zéro. Seul le mot de passe du tableau de bord reste réservé à la connexion par mot de passe administrateur.',
    hint: null,
  };
}

/** Notice on the Settings page when settings are denied, or null when they are allowed. */
export function settingsNotice(me: Me): { text: string; detail: string } | null {
  if (me.can.settings) return null;
  if (me.kind === 'teamspeak' && me.admins_open) {
    return {
      text: 'La liste des administrateurs est vide : tout le monde peut utiliser les commandes réservées, mais les réglages restent réservés à la connexion par mot de passe administrateur.',
      detail: `Pour y accéder par TeamSpeak, connecte-toi une fois par mot de passe administrateur et ajoute ton identifiant (ci-dessous) dans ${ADMIN_LIST_PLACE}.`,
    };
  }
  return {
    text: 'Les réglages du bot sont réservés aux administrateurs du bot.',
    detail: `${BECOME_ADMIN} Donne-le (ci-dessous) à un administrateur pour qu’il l’y ajoute.`,
  };
}

export interface AccessNotice {
  /** Main sentence of the banner. */
  text: string;
  /** Optional detail (channel the person is in). */
  detail: string | null;
  /** The session may close: announced right away to screen readers. */
  urgent: boolean;
}

/**
 * Access banner for a TeamSpeak session, or null (password, or nothing to report).
 * `channelPage`: a page that acts on the music (Musique, Playlists, Blind test), the only kind
 * where the person is reminded to join the bot's channel.
 */
export function accessNotice(me: Me, botChannel: string | null, channelPage: boolean): AccessNotice | null {
  if (me.kind !== 'teamspeak') return null;
  if (me.presence === 'absent') {
    return { text: 'TeamSpeak ne te voit plus sur le serveur : ta session va se fermer.', detail: null, urgent: true };
  }
  if (me.presence === 'unknown') {
    return {
      text: "Le bot n'est pas connecté à TeamSpeak : affichage en lecture seule. Sans retour du bot dans une minute, ta session se fermera.",
      detail: null,
      urgent: true,
    };
  }
  if (me.in_channel || !channelPage) return null;
  const where = botChannel ? `le canal « ${botChannel} »` : 'le canal du bot';
  return {
    text: `Rejoins ${where} dans TeamSpeak pour interagir avec la musique.`,
    detail: me.channel_name ? `Tu es dans « ${me.channel_name} ».` : null,
    urgent: false,
  };
}

/** Banner for the current game (pages other than Blind test), or null without a game. */
export function gameNotice(b: BlindBrief | null): string | null {
  if (!b) return null;
  if (b.phase === 'lobby' || b.round === 0) return 'Blind test : la partie va commencer.';
  return `Blind test en cours : manche ${b.round}/${b.rounds}.`;
}

/** In place of the queue during a game: only the number of tracks set aside. */
export function hiddenQueueText(count: number): string {
  if (count <= 0) return 'La file reprendra après le blind test.';
  const n = count.toLocaleString('fr-FR');
  return count === 1 ? '1 titre reprendra après le blind test.' : `${n} titres reprendront après le blind test.`;
}

/** The playlist is drawn by the current game (locked by the bot). */
export function playlistInGame(b: BlindBrief | null, id: string): boolean {
  return !!b && b.playlists.includes(id);
}

/** Role chip of the header badge (short version of `roleLabel`). */
export function roleBadge(me: Me): { label: string; tone: 'accent' | 'muted' } {
  if (me.role === 'owner') return { label: 'Mot de passe', tone: 'muted' };
  if (me.role === 'admin') return { label: 'Admin', tone: 'accent' };
  return { label: 'Membre', tone: 'muted' };
}

/** Full description of the badge (tooltip and screen readers). */
export function meLabel(me: Me): string {
  if (me.role === 'owner') return 'Connecté par mot de passe administrateur';
  return `Connecté en tant que ${me.name} (${roleLabel(me).toLowerCase()})`;
}

/** Administrator list as entered (one identifier per line, surrounding spaces ignored):
 *  the identifier of an administrator signed in through TeamSpeak must stay in it. */
export function keepSelfError(adminsText: string, me: Me): string | null {
  if (me.kind !== 'teamspeak' || !me.uid || !me.can.settings) return null;
  const uid = me.uid.trim();
  const list = adminsText.split(/\r?\n/).map((l) => l.trim());
  return list.includes(uid) ? null : KEEP_SELF;
}
