// Texts of the settings page that contain markup (bold, code, links, icons). Plain texts are in
// messages.ts. Values are functions returning React nodes, so each language keeps its own word
// order around the markup.

import type { ReactNode } from 'react';

import { fmtDate, plural, type Catalog } from '@/lib/i18n';
import st from './Settings.module.css';

const en = {
  /** Server section, bot connected: server name, then the channel if known. */
  connected: (server: string, channel: string | undefined): ReactNode => (
    <>
      Connected to <strong>{server}</strong>
      {channel ? (
        <>
          , in the channel <strong>{channel}</strong>
        </>
      ) : null}
      .
    </>
  ),
  publicHint: (
    <>
      <strong>On</strong>: the bot replies in the channel chat and can announce tracks there. <strong>Off</strong>: it never writes in the
      channel or server chat (no announcements) and replies to commands with a private message to whoever typed them.
    </>
  ) as ReactNode,
  prefixHint: (prefix: string): ReactNode => (
    <>
      Example: <code>{prefix}play</code>, <code>{prefix}skip</code>.
    </>
  ),
  adminsHint: (prefix: string): ReactNode => (
    <>
      One TeamSpeak identifier per line (surrounding spaces are ignored). Only they can use the sensitive commands (<code>{prefix}stop</code>,{' '}
      <code>{prefix}clear</code>, <code>{prefix}volume</code>, <code>{prefix}join</code>, <code>{prefix}import</code>) and open these settings
      by logging in through TeamSpeak. Empty = everyone for the commands, but the settings stay reserved for the administrator password. To find
      your identifier, send <code>{prefix}uid</code> to the bot (it is also shown by clicking your name at the top of the dashboard).
    </>
  ),
  cookiesHint: (
    <>
      Name of a <code>.txt</code> file (Netscape format) placed in the bot&apos;s <code>data/</code> folder, ideally from a secondary YouTube
      account. Empty = none.
    </>
  ) as ReactNode,
  /** yt-dlp option just added, waiting for its value. */
  pendingValue: (option: string): ReactNode => (
    <>
      Type the value of <code>{option}</code> on the last line.
    </>
  ),
  ytdlpHint: (
    <>
      One per line; an option that takes a value gets it on the next line (or as <code className={st.nowrap}>--option=value</code>).
    </>
  ) as ReactNode,
  ytdlpSecurity: (
    <>
      For security, options that can run commands or write files are refused; the others are set in{' '}
      <code className={st.inlineCode}>config.toml</code>.
    </>
  ) as ReactNode,
  /** Spotify without credentials; `link`: link to the Spotify developer site. */
  spotifyApp: (link: ReactNode): ReactNode => (
    <>
      An app created on {link} only brings a better match on YouTube Music for tracks and albums, and Spotify limits it to the playlists of
      the person who created it, with a Premium account.
    </>
  ),
  networksHint: (
    <>
      One network per line, in CIDR notation (<code>192.168.1.0/24</code>, <code>fd00::/8</code>). By default, only the local network is
      allowed; for remote access, prefer a VPN (Tailscale: <code>100.64.0.0/10</code>).
    </>
  ) as ReactNode,
  listen: (address: string): ReactNode => (
    <>
      Listen address: <code className={st.inlineCode}>{address}</code> (can be changed in <code className={st.inlineCode}>config.toml</code>).
    </>
  ),
  proxiesHint: (
    <>
      Behind a reverse proxy (nginx, Caddy, Traefik…), enter its address (<code>172.17.0.1/32</code>): the bot then reads the visitor&apos;s
      address from <code>X-Forwarded-For</code>. Without this setting, the allowed networks and the limits (password, TeamSpeak codes) apply to
      the proxy&apos;s address, so to all visitors at once. Leave empty without a proxy.
    </>
  ) as ReactNode,
  passwordLocked: (
    <>
      The password is set by <code>config.toml</code> (<code>dashboard.password</code>) or by the <code>DASHBOARD_PASSWORD</code> environment
      variable: it cannot be changed from here.
    </>
  ) as ReactNode,
  initialPassword: (
    <>
      You are still using the <strong>initial password</strong> generated at first launch. Choose your own.
    </>
  ) as ReactNode,
  /** `icon`: the animations button icon of the header. */
  motionNote: (icon: ReactNode): ReactNode => (
    <>
      You can <strong>reduce</strong> or <strong>turn off</strong> animations here, or with the {icon} button in the header. This choice
      only applies to this browser; your device&apos;s &quot;reduce motion&quot; setting is not taken into account.
    </>
  ),
  backup: (
    <>
      A backup copy (<code className={st.inlineCode}>history.jsonl.bak</code>) stays in the bot&apos;s <code className={st.inlineCode}>data/</code>{' '}
      folder until the next reset.
    </>
  ) as ReactNode,
  /** Recorded plays about to be erased; `first`: Unix time of the first one, if known. */
  erasePlays: (plays: number, first: number | null): string =>
    `${plural('en', plays, 'recorded play', 'recorded plays')}${first ? ` since ${fmtDate('en', first)}` : ''} will be erased.`,
};

export type SettingsRichMessages = typeof en;

const fr: SettingsRichMessages = {
  connected: (server, channel) => (
    <>
      Connecté à <strong>{server}</strong>
      {channel ? (
        <>
          , dans le canal <strong>{channel}</strong>
        </>
      ) : null}
      .
    </>
  ),
  publicHint: (
    <>
      <strong>Activé</strong> : le bot répond dans le chat du canal et peut y annoncer les titres.{' '}
      <strong>Désactivé</strong> : il n’écrit plus jamais dans le chat du canal ni du serveur — aucune annonce — et
      répond aux commandes en message privé à celui qui les a tapées.
    </>
  ),
  prefixHint: (prefix) => (
    <>
      Exemple : <code>{prefix}play</code>, <code>{prefix}skip</code>.
    </>
  ),
  adminsHint: (prefix) => (
    <>
      Un identifiant TeamSpeak par ligne (les espaces autour sont ignorés). Eux seuls peuvent utiliser les commandes
      sensibles (<code>{prefix}stop</code>, <code>{prefix}clear</code>, <code>{prefix}volume</code>,{' '}
      <code>{prefix}join</code>, <code>{prefix}import</code>) et ouvrir ces réglages en se connectant par TeamSpeak. Vide =
      tout le monde pour les commandes, mais les réglages restent réservés au mot de passe administrateur. Pour connaître
      son identifiant, il suffit de taper <code>{prefix}uid</code> au bot (il est aussi affiché en cliquant sur son nom
      en haut du tableau de bord).
    </>
  ),
  cookiesHint: (
    <>
      Nom d’un fichier <code>.txt</code> (format Netscape) placé dans le dossier <code>data/</code> du bot, idéalement
      d’un compte YouTube secondaire. Vide = aucun.
    </>
  ),
  pendingValue: (option) => (
    <>
      Saisis la valeur de <code>{option}</code> sur la dernière ligne.
    </>
  ),
  ytdlpHint: (
    <>
      Une par ligne ; une option qui attend une valeur la reçoit sur la ligne suivante (ou sous la forme{' '}
      <code className={st.nowrap}>--option=valeur</code>).
    </>
  ),
  ytdlpSecurity: (
    <>
      Par sécurité, les options capables de lancer des commandes ou d’écrire des fichiers sont refusées ; les autres se
      règlent dans <code className={st.inlineCode}>config.toml</code>.
    </>
  ),
  spotifyApp: (link) => (
    <>
      Une application créée sur{' '}
      {link}{' '}
      n’apporte qu’une meilleure correspondance sur YouTube Music pour les titres et albums, et Spotify la limite
      aux playlists de la personne qui l’a créée, avec un compte Premium.
    </>
  ),
  networksHint: (
    <>
      Un réseau par ligne, en notation CIDR (<code>192.168.1.0/24</code>, <code>fd00::/8</code>). Par défaut, seul le
      réseau local est autorisé ; pour un accès à distance, préfère un VPN (Tailscale : <code>100.64.0.0/10</code>).
    </>
  ),
  listen: (address) => (
    <>
      Adresse d’écoute : <code className={st.inlineCode}>{address}</code> (modifiable dans{' '}
      <code className={st.inlineCode}>config.toml</code>).
    </>
  ),
  proxiesHint: (
    <>
      Derrière un reverse proxy (nginx, Caddy, Traefik…), indique son adresse (<code>172.17.0.1/32</code>) : le bot lit
      alors l’adresse du visiteur dans <code>X-Forwarded-For</code>. Sans ce réglage, les réseaux autorisés et les
      limites (mot de passe, codes TeamSpeak) visent l’adresse du proxy, donc tous les visiteurs à la fois. Laisse vide
      sans proxy.
    </>
  ),
  passwordLocked: (
    <>
      Le mot de passe est imposé par <code>config.toml</code> (<code>dashboard.password</code>) ou par la variable
      d’environnement <code>DASHBOARD_PASSWORD</code> : il ne peut pas être changé d’ici.
    </>
  ),
  initialPassword: (
    <>
      Tu utilises encore le <strong>mot de passe initial</strong> généré au premier lancement. Choisis le tien.
    </>
  ),
  motionNote: (icon) => (
    <>
      C’est ici, ou avec le bouton{' '}
      {icon}{' '}
      de l’en-tête, que tu peux les <strong>réduire</strong> ou les <strong>couper</strong>. Ce choix est propre à ce
      navigateur ; le réglage « réduire les animations » de ton appareil n’est pas pris en compte.
    </>
  ),
  backup: (
    <>
      Une copie de secours (<code className={st.inlineCode}>history.jsonl.bak</code>) reste dans le dossier{' '}
      <code className={st.inlineCode}>data/</code> du bot jusqu’à la remise à zéro suivante.
    </>
  ),
  erasePlays: (plays, first) =>
    `${plural('fr', plays, 'écoute enregistrée', 'écoutes enregistrées')}${first ? ` depuis le ${fmtDate('fr', first)}` : ''} ${plays > 1 ? 'seront effacées' : 'sera effacée'}.`,
};

export const richMessages: Catalog<SettingsRichMessages> = { en, fr };
