// Reasons shown on disabled controls (lib/perm.ts). Pure module: Node tests load it directly, so
// it only imports types.

import type { Catalog } from './i18n/core.ts';

/** Note under the import field, and the button tooltip when every pasted link is locked. */
interface LockedNote {
  note: string;
  title: string;
}

const en = {
  blindTestRunning: 'Blind test in progress.',
  adminOnly: 'Reserved for bot administrators.',
  passwordOnly: 'Reserved for the administrator password login.',
  /** Settings denied when the admin list is empty (everyone is an admin for chat commands). */
  settingsOpenList: 'Empty administrator list: reserved for the administrator password login.',
  botOffline: 'The bot is not connected to TeamSpeak.',
  tsAbsent: 'TeamSpeak no longer sees you on the server.',
  ownChannelOnly: 'You can only bring the bot into your own channel.',
  notSeekable: 'Cannot seek in a live stream or in a track of unknown length.',
  /** `channel`: name of the bot's channel, or null when unknown. */
  joinChannel: (channel: string | null) =>
    channel ? `Join the bot's channel "${channel}" to interact.` : "Join the bot's channel to interact.",
  adderOnly: (name: string) => `Reserved for bot administrators and ${name}, who added this playlist.`,
  locked: {
    /** Playlists without a known author: admins only. `n` links, n > 1. */
    noAuthorMany: (n: number): LockedNote => ({
      note: `${n} links are already in the library: they will not be updated (only bot administrators can update them).`,
      title: 'These playlists are already in the library: only bot administrators can update them.',
    }),
    noAuthorOne: {
      note: 'One link is already in the library: it will not be updated (only bot administrators can update it).',
      title: 'This playlist is already in the library: only bot administrators can update it.',
    } satisfies LockedNote,
    /** Every playlist has a known author (someone else). */
    othersMany: (n: number): LockedNote => ({
      note: `${n} links are already in the library, added by someone else: they will not be updated (reserved for administrators and the person who added them).`,
      title: 'These playlists are already in the library, added by other people.',
    }),
    othersOne: {
      note: 'One link is already in the library, added by someone else: it will not be updated (reserved for administrators and the person who added it).',
      title: 'This playlist is already in the library, added by someone else.',
    } satisfies LockedNote,
    /** Some have a known author, others do not. */
    mixed: (n: number): LockedNote => ({
      note: `${n} links are already in the library: they will not be updated (reserved for administrators and, when known, the person who added the playlist).`,
      title: 'These playlists are already in the library: only bot administrators and the people who added them can update them.',
    }),
  },
};

export type PermMessages = typeof en;

const fr: PermMessages = {
  blindTestRunning: 'Blind test en cours.',
  adminOnly: 'Réservé aux administrateurs du bot.',
  passwordOnly: 'Réservé à la connexion par mot de passe administrateur.',
  settingsOpenList: 'Liste des administrateurs vide : réservé à la connexion par mot de passe administrateur.',
  botOffline: "Le bot n'est pas connecté à TeamSpeak.",
  tsAbsent: 'TeamSpeak ne te voit plus sur le serveur.',
  ownChannelOnly: 'Tu ne peux faire venir le bot que dans ton propre canal.',
  notSeekable: 'Impossible de se déplacer dans un direct ou un titre dont la durée est inconnue.',
  joinChannel: (channel) => (channel ? `Rejoins le canal « ${channel} » du bot pour interagir.` : 'Rejoins le canal du bot pour interagir.'),
  adderOnly: (name) => `Réservé aux administrateurs du bot et à ${name}, qui a ajouté cette playlist.`,
  locked: {
    noAuthorMany: (n) => ({
      note: `${n} liens sont déjà dans la bibliothèque : ils ne seront pas mis à jour (seuls les administrateurs du bot peuvent les mettre à jour).`,
      title: 'Ces playlists sont déjà dans la bibliothèque : seuls les administrateurs du bot peuvent les mettre à jour.',
    }),
    noAuthorOne: {
      note: 'Un lien est déjà dans la bibliothèque : il ne sera pas mis à jour (seuls les administrateurs du bot peuvent la mettre à jour).',
      title: 'Cette playlist est déjà dans la bibliothèque : seuls les administrateurs du bot peuvent la mettre à jour.',
    },
    othersMany: (n) => ({
      note: `${n} liens sont déjà dans la bibliothèque, ajoutés par quelqu’un d’autre : ils ne seront pas mis à jour (réservé aux administrateurs et à la personne qui les a ajoutés).`,
      title: 'Ces playlists sont déjà dans la bibliothèque, ajoutées par d’autres personnes.',
    }),
    othersOne: {
      note: 'Un lien est déjà dans la bibliothèque, ajouté par quelqu’un d’autre : il ne sera pas mis à jour (réservé aux administrateurs et à la personne qui l’a ajouté).',
      title: 'Cette playlist est déjà dans la bibliothèque, ajoutée par quelqu’un d’autre.',
    },
    mixed: (n) => ({
      note: `${n} liens sont déjà dans la bibliothèque : ils ne seront pas mis à jour (réservé aux administrateurs et, quand elle est connue, à la personne qui a ajouté la playlist).`,
      title: 'Ces playlists sont déjà dans la bibliothèque : seuls les administrateurs du bot et les personnes qui les ont ajoutées peuvent les mettre à jour.',
    }),
  },
};

export const messages: Catalog<PermMessages> = { en, fr };
