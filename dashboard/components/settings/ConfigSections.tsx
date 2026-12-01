// Sections of the configuration form (saved together by the "Enregistrer" bar).
import { useMemo, useRef, useState, type ReactNode } from 'react';

import { safeHref } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { LANG_NAMES, LANGS, isLang, useT } from '@/lib/i18n';
import type { ConfigView } from '@/lib/types';
import {
  Chip,
  Field,
  Grid,
  LinesField,
  Note,
  NumberField,
  SecretField,
  Slider,
  SubTitle,
  TextField,
  Toggle,
  Toggles,
  type FieldState,
} from './fields';
import { IconCheck, IconPlus, IconTower, IconWarn } from './icons';
import {
  coveringNet,
  fmtSessionHours,
  hostNet,
  LIMITS,
  parseIp,
  YTDLP_FLAGS,
  ytdlpPending,
  ytdlpPresent,
  ytdlpToggle,
  type Draft,
  type FieldKey,
  type SectionKey,
} from './model';
import { messages } from './messages';
import Section from './Section';
import st from './Settings.module.css';

export interface FormApi {
  cfg: ConfigView;
  d: Draft;
  update: <K extends SectionKey>(section: K, patch: Partial<Draft[K]>) => void;
  /** State of a field: modified, error, locked. */
  fs: (key: FieldKey) => FieldState;
  /** Number of modified fields in a section of the draft. */
  count: (section: SectionKey) => number;
}

const pct = (v: number) => `${v} %`;

// ---------- TeamSpeak server ----------

export function ServerSection({ f }: { f: FormApi }) {
  const { state } = useBot();
  const { d, update, fs } = f;
  const channels = useMemo(() => channelPaths(state?.channels ?? []), [state?.channels]);
  const here = state?.channels.find((c) => c.id === state.channel_id)?.name;

  return (
    <Section
      id="serveur"
      changes={f.count('server')}
      intro="Où le bot se connecte et sous quel nom. Modifier cette section le reconnecte aussitôt au serveur."
    >
      {state &&
        (state.connected ? (
          <Note tone="ok" icon={<IconCheck />}>
            <p>
              Connecté à <strong>{state.server_name || f.cfg.server.address}</strong>
              {here ? (
                <>
                  , dans le canal <strong>{here}</strong>
                </>
              ) : null}
              .
            </p>
          </Note>
        ) : (
          <Note tone="warn" icon={<IconTower />}>
            <p>{f.cfg.server.address ? 'Le bot n’est pas connecté au serveur pour le moment.' : 'Aucun serveur configuré : renseigne au moins son adresse.'}</p>
          </Note>
        ))}
      <Grid>
        <TextField
          label="Adresse du serveur"
          value={d.server.address}
          onChange={(v) => update('server', { address: v })}
          state={fs('server.address')}
          placeholder="ex. ts.exemple.fr ou ts.exemple.fr:9987"
          inputMode="url"
          maxLength={255}
          hint="Nom de domaine ou adresse IP, suivi du port s’il n’est pas 9987."
        />
        <TextField
          label="Pseudo du bot"
          value={d.server.nickname}
          onChange={(v) => update('server', { nickname: v })}
          state={fs('server.nickname')}
          counter={30}
          maxLength={40}
          hint="Entre 3 et 30 caractères (limite de TeamSpeak)."
        />
        <TextField
          label="Canal à rejoindre"
          value={d.server.channel}
          onChange={(v) => update('server', { channel: v })}
          state={fs('server.channel')}
          placeholder="ex. Musique ou Taverne/Musique"
          list="tsmb-canaux"
          maxLength={255}
          wide
          hint={"Nom exact, majuscules comprises\u00a0; «\u00a0Parent/Enfant\u00a0» pour un sous-canal. Vide = canal par défaut du serveur."}
        />
        <datalist id="tsmb-canaux">
          {channels.map((c) => (
            <option key={c} value={c} />
          ))}
        </datalist>
      </Grid>
      <SubTitle>Mots de passe</SubTitle>
      <Grid>
        <SecretField
          label="Mot de passe du serveur"
          has={f.cfg.server.has_password}
          value={d.server.password}
          onChange={(v) => update('server', { password: v })}
          state={fs('server.password')}
          what="le mot de passe du serveur"
          hint="Jamais affiché. Laisse vide pour garder l’actuel."
        />
        <SecretField
          label="Mot de passe du canal"
          has={f.cfg.server.has_channel_password}
          value={d.server.channel_password}
          onChange={(v) => update('server', { channel_password: v })}
          state={fs('server.channel_password')}
          what="le mot de passe du canal"
          hint="Seulement si le canal à rejoindre est protégé."
        />
      </Grid>
    </Section>
  );
}

/** "Parent/Child" paths of the channels (flat list with depth). */
function channelPaths(list: { name: string; depth: number }[]): string[] {
  const stack: string[] = [];
  return list.map((c) => {
    stack.length = Math.max(0, c.depth);
    stack[c.depth] = c.name;
    return stack.slice(0, c.depth + 1).join('/');
  });
}

// ---------- Chat and commands ----------

export function ChatSection({ f }: { f: FormApi }) {
  const { d, update, fs } = f;
  const t = useT(messages);
  const prefix = d.bot.command_prefix.trim() || '!';
  return (
    <Section id="chat" changes={f.count('bot')} intro="Comment le bot parle dans TeamSpeak et qui peut le commander.">
      <Toggles>
        <Toggle
          label="Messages publics"
          checked={d.bot.public_messages}
          onChange={(v) => update('bot', { public_messages: v })}
          modified={fs('bot.public_messages').modified}
          hint={
            <>
              <strong>Activé</strong> : le bot répond dans le chat du canal et peut y annoncer les titres.{' '}
              <strong>Désactivé</strong> : il n’écrit plus jamais dans le chat du canal ni du serveur — aucune annonce — et
              répond aux commandes en message privé à celui qui les a tapées.
            </>
          }
        />
        <Toggle
          label="Annoncer les titres"
          checked={d.bot.announce_tracks}
          onChange={(v) => update('bot', { announce_tracks: v })}
          modified={fs('bot.announce_tracks').modified}
          hint="Un message dans le chat du canal à chaque nouveau titre."
          inert={!d.bot.public_messages ? 'Sans effet tant que les messages publics sont désactivés.' : undefined}
        />
        <Toggle
          label="Écouter le chat du serveur"
          checked={d.bot.listen_server_chat}
          onChange={(v) => update('bot', { listen_server_chat: v })}
          modified={fs('bot.listen_server_chat').modified}
          hint="Accepte aussi les commandes tapées dans le chat du serveur, en plus du chat de son canal et des messages privés."
        />
      </Toggles>
      <Grid>
        <Field label={t.language.label} hint={t.language.hint} state={fs('bot.language')}>
          {(a) => (
            <select
              {...a}
              className="select"
              value={d.bot.language}
              onChange={(e) => {
                if (isLang(e.target.value)) update('bot', { language: e.target.value });
              }}
            >
              {LANGS.map((l) => (
                <option key={l} value={l} lang={l}>
                  {LANG_NAMES[l]}
                </option>
              ))}
            </select>
          )}
        </Field>
      </Grid>
      <Grid cols={3}>
        <TextField
          label="Préfixe des commandes"
          value={d.bot.command_prefix}
          onChange={(v) => update('bot', { command_prefix: v })}
          state={fs('bot.command_prefix')}
          counter={5}
          maxLength={8}
          mono
          hint={
            <>
              Exemple : <code>{prefix}play</code>, <code>{prefix}skip</code>.
            </>
          }
        />
        <NumberField
          label="Taille max de la file"
          value={d.bot.max_queue}
          onChange={(v) => update('bot', { max_queue: v })}
          state={fs('bot.max_queue')}
          min={LIMITS.max_queue[0]}
          max={LIMITS.max_queue[1]}
          unit="titres"
          hint="De 1 à 10 000."
        />
        <NumberField
          label="Titres max par playlist"
          value={d.bot.max_playlist}
          onChange={(v) => update('bot', { max_playlist: v })}
          state={fs('bot.max_playlist')}
          min={LIMITS.max_playlist[0]}
          max={LIMITS.max_playlist[1]}
          unit="titres"
          hint="Au-delà, une playlist ou un album est tronqué."
        />
      </Grid>
      <Grid>
        <LinesField
          label="Administrateurs"
          value={d.bot.admins}
          onChange={(v) => update('bot', { admins: v })}
          state={fs('bot.admins')}
          noun={['identifiant', 'identifiants']}
          rows={3}
          placeholder="ex. ohjcC764VPVQpGIeRQiY+h0dQHFkuBYH57h96Fv5RxI="
          hint={
            <>
              Un identifiant TeamSpeak par ligne (les espaces autour sont ignorés). Eux seuls peuvent utiliser les commandes
              sensibles (<code>{prefix}stop</code>, <code>{prefix}clear</code>, <code>{prefix}volume</code>,{' '}
              <code>{prefix}join</code>, <code>{prefix}import</code>) et ouvrir ces réglages en se connectant par TeamSpeak. Vide =
              tout le monde pour les commandes, mais les réglages restent réservés au mot de passe administrateur. Pour connaître
              son identifiant, il suffit de taper <code>{prefix}uid</code> au bot (il est aussi affiché en cliquant sur son nom
              en haut du tableau de bord).
            </>
          }
        />
      </Grid>
    </Section>
  );
}

// ---------- Audio ----------

const BITRATES = [
  { value: 64, label: 'Voix 64' },
  { value: 96, label: 'Standard 96' },
  { value: 128, label: 'Haute 128' },
  { value: 192, label: 'Max 192' },
];

export function AudioSection({ f }: { f: FormApi }) {
  const { state } = useBot();
  const { d, update, fs } = f;
  return (
    <Section id="audio" changes={f.count('audio')} intro="Le son envoyé dans le canal : volume, qualité et régularité.">
      <Grid>
        <Slider
          label="Volume au démarrage"
          value={Math.min(d.audio.volume, d.audio.max_volume)}
          min={0}
          max={d.audio.max_volume}
          onChange={(v) => update('audio', { volume: v })}
          format={pct}
          modified={fs('audio.volume').modified}
          hint={`Appliqué quand le bot démarre.${state ? ` Volume actuel\u00a0: ${state.volume}\u00a0%.` : ''}`}
        />
        <Slider
          label="Volume maximal"
          value={d.audio.max_volume}
          min={0}
          max={100}
          onChange={(v) => update('audio', { max_volume: v, volume: Math.min(d.audio.volume, v) })}
          format={pct}
          modified={fs('audio.max_volume').modified}
          hint={`Plafond de la commande ${(d.bot.command_prefix.trim() || '!') + 'volume'} et du tableau de bord.`}
        />
        <Slider
          label="Débit audio"
          value={d.audio.bitrate_kbps}
          min={32}
          max={192}
          step={8}
          onChange={(v) => update('audio', { bitrate_kbps: v })}
          format={(v) => `${v} kbit/s`}
          modified={fs('audio.bitrate_kbps').modified}
          presets={BITRATES}
          hint="Qualité Opus envoyée au serveur (32 à 192 kbit/s). Plus élevé = meilleur son, plus de bande passante."
        />
        <Slider
          label="Mémoire tampon"
          value={d.audio.buffer_seconds}
          min={2}
          max={60}
          onChange={(v) => update('audio', { buffer_seconds: v })}
          format={(v) => `${v} s`}
          modified={fs('audio.buffer_seconds').modified}
          hint={"Secondes d’audio préparées d’avance pour chaque titre (2\u00a0à\u00a060)\u00a0: plus de marge contre les coupures réseau, un peu plus de mémoire."}
        />
      </Grid>
      <Toggles>
        <Toggle
          label="Égaliser le volume"
          checked={d.audio.normalize}
          onChange={(v) => update('audio', { normalize: v })}
          modified={fs('audio.normalize').modified}
          hint="Uniformise le volume perçu d’un titre à l’autre (filtre loudnorm de ffmpeg). Demande un peu plus de calcul."
        />
      </Toggles>
    </Section>
  );
}

// ---------- Automatic behaviours ----------

function minutes(v: string, on: (m: string) => ReactNode, off: ReactNode): ReactNode {
  const n = Number.parseInt(v, 10);
  if (!/^\s*\d+\s*$/.test(v)) return off;
  if (n === 0) return off;
  const m = n >= 60 && n % 60 === 0 ? `${n / 60} h` : n > 60 ? `${Math.floor(n / 60)} h ${String(n % 60).padStart(2, '0')}` : `${n} min`;
  return on(m);
}

export function IdleSection({ f }: { f: FormApi }) {
  const { d, update, fs } = f;
  const prefix = d.bot.command_prefix.trim() || '!';
  return (
    <Section
      id="automatismes"
      title="Comportements automatiques"
      changes={f.count('idle')}
      intro="Ce que fait le bot quand personne n’écoute ou quand il ne joue plus rien. 0 désactive un délai (24 h au plus)."
    >
      <Toggles>
        <Toggle
          label="Pause quand le canal est vide"
          checked={d.idle.pause_when_alone}
          onChange={(v) => update('idle', { pause_when_alone: v })}
          modified={fs('idle.pause_when_alone').modified}
          hint="Met la musique en pause quand personne n’est dans le canal du bot, et reprend dès que quelqu’un revient."
        />
      </Toggles>
      <Grid cols={3}>
        <NumberField
          label="Arrêt si le canal reste vide"
          value={d.idle.stop_when_alone_minutes}
          onChange={(v) => update('idle', { stop_when_alone_minutes: v })}
          state={fs('idle.stop_when_alone_minutes')}
          min={LIMITS.idle[0]}
          max={LIMITS.idle[1]}
          unit="min"
          hint={minutes(
            d.idle.stop_when_alone_minutes,
            (m) => `Arrête la musique et vide la file après ${m} de canal vide.`,
            'Désactivé : la file est conservée même si tout le monde part.',
          )}
        />
        <NumberField
          label="Retour au canal de départ"
          value={d.idle.return_home_minutes}
          onChange={(v) => update('idle', { return_home_minutes: v })}
          state={fs('idle.return_home_minutes')}
          min={LIMITS.idle[0]}
          max={LIMITS.idle[1]}
          unit="min"
          hint={minutes(
            d.idle.return_home_minutes,
            (m) => `Après ${m} sans musique, s’il a été déplacé (${prefix}join, « Venir ici »).`,
            'Désactivé : il reste dans le canal où on l’a envoyé.',
          )}
        />
        <NumberField
          label="Statut « absent »"
          value={d.idle.away_minutes}
          onChange={(v) => update('idle', { away_minutes: v })}
          state={fs('idle.away_minutes')}
          min={LIMITS.idle[0]}
          max={LIMITS.idle[1]}
          unit="min"
          hint={minutes(
            d.idle.away_minutes,
            (m) => `Après ${m} sans musique ; il se réveille au premier ${prefix}play.`,
            'Désactivé : il ne passe jamais en « absent ».',
          )}
        />
      </Grid>
    </Section>
  );
}

// ---------- YouTube and sources ----------

export function SourcesSection({ f }: { f: FormApi }) {
  const { state } = useBot();
  const { d, update, fs, cfg } = f;
  const area = useRef<HTMLTextAreaElement>(null);
  const [typing, setTyping] = useState(false);
  const present = ytdlpPresent(d.tools.ytdlp_args);
  const pending = ytdlpPending(d.tools.ytdlp_args);
  const argsState = fs('tools.ytdlp_args');
  // Option just added, value being typed: a hint rather than a red error.
  const softPending = typing && !!pending && !!argsState.error?.includes(`« ${pending} » attend une valeur`);

  const toggleOption = (o: string) => {
    const adding = !present.has(o);
    const text = ytdlpToggle(d.tools.ytdlp_args, o);
    update('tools', { ytdlp_args: text });
    if (adding && !YTDLP_FLAGS.has(o)) {
      // Cursor on the empty line reserved for the value.
      requestAnimationFrame(() => {
        const el = area.current;
        if (!el) return;
        el.focus();
        el.setSelectionRange(el.value.length, el.value.length);
        el.scrollTop = el.scrollHeight;
      });
    }
  };
  return (
    <Section
      id="sources"
      title="YouTube et sources"
      changes={f.count('tools')}
      intro="Pour contourner un blocage de YouTube et affiner la récupération des titres (yt-dlp)."
    >
      {state?.youtube_blocked && (
        <Note tone="warn" icon={<IconWarn />}>
          <p>
            YouTube refuse actuellement l’adresse IP du bot. Un proxy passant par une connexion « maison », des cookies ou le
            repli SoundCloud peuvent aider.
          </p>
        </Note>
      )}
      <Grid>
        <TextField
          label="Proxy"
          value={d.tools.proxy}
          onChange={(v) => update('tools', { proxy: v })}
          state={fs('tools.proxy')}
          placeholder="ex. socks5://127.0.0.1:1080"
          inputMode="url"
          mono
          maxLength={300}
          hint="Fait passer YouTube par un autre accès à Internet (http, https, socks4 ou socks5). Vide = connexion directe."
        />
        <TextField
          label="Fichier cookies"
          value={d.tools.cookies_file}
          onChange={(v) => update('tools', { cookies_file: v })}
          state={fs('tools.cookies_file')}
          placeholder="ex. cookies.txt"
          mono
          maxLength={100}
          hint={
            <>
              Nom d’un fichier <code>.txt</code> (format Netscape) placé dans le dossier <code>data/</code> du bot, idéalement
              d’un compte YouTube secondaire. Vide = aucun.
            </>
          }
        />
        <LinesField
          label="Options yt-dlp"
          value={d.tools.ytdlp_args}
          onChange={(v) => update('tools', { ytdlp_args: v })}
          state={softPending ? { ...argsState, error: undefined } : argsState}
          notice={
            softPending ? (
              <>
                Saisis la valeur de <code>{pending}</code> sur la dernière ligne.
              </>
            ) : undefined
          }
          inputRef={area}
          onFocus={() => setTyping(true)}
          onBlur={() => setTyping(false)}
          noun={['ligne', 'lignes']}
          rows={4}
          placeholder={'ex.\n--extractor-args\nyoutube:player_client=web'}
          hint={
            <>
              Une par ligne ; une option qui attend une valeur la reçoit sur la ligne suivante (ou sous la forme{' '}
              <code className={st.nowrap}>--option=valeur</code>).
            </>
          }
        />
      </Grid>
      <div className={st.allowed}>
        <p className={st.allowedTitle} id="ytdlp-autorisees">
          Options autorisées depuis le tableau de bord <span className="muted">— touche pour l’ajouter ou la retirer</span>
        </p>
        <div className={st.chips} role="group" aria-labelledby="ytdlp-autorisees">
          {cfg.allowed_ytdlp_options.map((o) => {
            const on = present.has(o);
            const flag = YTDLP_FLAGS.has(o);
            return (
              <Chip
                key={o}
                onClick={() => toggleOption(o)}
                pressed={on}
                label={flag ? o : `${o} (attend une valeur)`}
                title={on ? (flag ? 'Retirer cette option' : 'Retirer cette option et sa valeur') : flag ? 'Ajouter cette option' : 'Ajouter, puis saisir sa valeur'}
              >
                <span className={st.chipIcon}>{on ? <IconCheck /> : <IconPlus />}</span>
                <code className={st.chipCode}>{o}</code>
                {!flag && <span className={st.chipValue}>valeur</span>}
              </Chip>
            );
          })}
        </div>
        <p className="small muted">
          Par sécurité, les options capables de lancer des commandes ou d’écrire des fichiers sont refusées ; les autres se
          règlent dans <code className={st.inlineCode}>config.toml</code>.
        </p>
      </div>
      <Toggles>
        <Toggle
          label="YouTube Music d’abord"
          checked={d.tools.youtube_music}
          onChange={(v) => update('tools', { youtube_music: v })}
          modified={fs('tools.youtube_music').modified}
          hint="Pour les titres Spotify, Apple Music et les recherches, joue la version officielle de l’album (sans clip ni reprise) trouvée sur YouTube Music, sinon la meilleure vidéo YouTube."
        />
        <Toggle
          label="Repli SoundCloud"
          checked={d.tools.soundcloud_fallback}
          onChange={(v) => update('tools', { soundcloud_fallback: v })}
          modified={fs('tools.soundcloud_fallback').modified}
          hint="Si YouTube refuse le serveur, les titres sont cherchés et joués sur SoundCloud à la place."
        />
      </Toggles>
    </Section>
  );
}

// ---------- Spotify ----------

export function SpotifySection({ f }: { f: FormApi }) {
  const { d, update, fs, cfg } = f;
  const configured = !!cfg.spotify.client_id && cfg.spotify.has_client_secret;
  return (
    <Section
      id="spotify"
      changes={f.count('spotify')}
      intro="Facultatif et rarement utile : sans rien régler ici, le bot lit les playlists et albums Spotify en entier, comme le site de Spotify pour un visiteur non connecté."
    >
      <Note tone={configured ? 'ok' : 'info'} icon={configured ? <IconCheck /> : undefined}>
        <p>
          {configured ? (
            'Identifiants renseignés. Ils servent d’abord pour les titres, albums et artistes (meilleure correspondance sur YouTube Music), et en dernier recours pour une playlist. Spotify ne les accepte qu’avec un compte Premium et ne laisse lire que les playlists de la personne qui a créé l’application : sans cela, le bot se passe d’eux.'
          ) : (
            <>
              Une application créée sur{' '}
              <a href={safeHref('https://developer.spotify.com/dashboard')} target="_blank" rel="noopener noreferrer">
                developer.spotify.com
              </a>{' '}
              n’apporte qu’une meilleure correspondance sur YouTube Music pour les titres et albums, et Spotify la limite
              aux playlists de la personne qui l’a créée, avec un compte Premium.
            </>
          )}
        </p>
      </Note>
      <Grid>
        <TextField
          label="Client ID"
          value={d.spotify.client_id}
          onChange={(v) => update('spotify', { client_id: v })}
          state={fs('spotify.client_id')}
          placeholder="ex. 32 caractères hexadécimaux"
          mono
          maxLength={100}
        />
        <SecretField
          label="Client secret"
          has={cfg.spotify.has_client_secret}
          value={d.spotify.client_secret}
          onChange={(v) => update('spotify', { client_secret: v })}
          state={fs('spotify.client_secret')}
          what="le client secret Spotify"
          hint="Jamais affiché. Laisse vide pour garder l’actuel."
        />
      </Grid>
    </Section>
  );
}

// ---------- Dashboard access ----------

const SESSION_PRESETS = [
  { h: 24, label: '1 jour' },
  { h: 168, label: '7 jours' },
  { h: 720, label: '30 jours' },
  { h: 2160, label: '90 jours' },
];

export function AccessSection({ f }: { f: FormApi }) {
  const { d, update, fs, cfg } = f;
  const known = !!parseIp(cfg.your_ip);
  const covering = coveringNet(d.dashboard.allowed_networks, cfg.your_ip);
  const mine = hostNet(cfg.your_ip);
  const hours = Number.parseInt(d.dashboard.session_hours, 10);
  return (
    <Section
      id="acces"
      title="Accès au tableau de bord"
      changes={f.count('dashboard')}
      intro="Depuis quels réseaux on peut ouvrir ce tableau de bord, et combien de temps une connexion reste valable."
    >
      <Note tone="warn" icon={<IconWarn />}>
        <p>
          Ouvrir le tableau de bord à Internet rend visibles les pseudos connectés sur la page de connexion (la connexion par
          TeamSpeak les propose dès les premières lettres tapées).
        </p>
      </Note>
      <div className={`${st.ipCard} ${covering ? st.ipOk : known ? st.ipBad : ''}`}>
        <div className={st.ipText}>
          <span className={st.ipLabel}>Ton adresse actuelle</span>
          <code className={st.ip}>{cfg.your_ip}</code>
        </div>
        <p className={st.ipStatus} aria-live="polite">
          {!known ? (
            <span className="muted">Adresse non reconnue : vérifie que les réseaux ci-dessous l’incluent.</span>
          ) : covering ? (
            <>
              <IconCheck />
              <span>
                Autorisée par <code className={st.inlineCode}>{covering}</code>
              </span>
            </>
          ) : (
            <>
              <IconWarn />
              <span>Hors des réseaux ci-dessous : ajoute-la, sinon tu perdrais l’accès au tableau de bord.</span>
            </>
          )}
        </p>
        {known && !covering && (
          <button
            type="button"
            className={`btn btn--small ${st.ipAdd}`}
            onClick={() => update('dashboard', { allowed_networks: `${d.dashboard.allowed_networks.replace(/\s+$/, '')}\n${mine}`.replace(/^\n/, '') })}
          >
            <IconPlus /> Ajouter <code className={st.inlineCode}>{mine}</code>
          </button>
        )}
      </div>
      <Grid>
        <LinesField
          label="Réseaux autorisés"
          value={d.dashboard.allowed_networks}
          onChange={(v) => update('dashboard', { allowed_networks: v })}
          state={fs('dashboard.allowed_networks')}
          noun={['réseau', 'réseaux']}
          rows={6}
          wide={false}
          placeholder="ex. 192.168.1.0/24"
          hint={
            <>
              Un réseau par ligne, en notation CIDR (<code>192.168.1.0/24</code>, <code>fd00::/8</code>). Par défaut, seul le
              réseau local est autorisé ; pour un accès à distance, préfère un VPN (Tailscale : <code>100.64.0.0/10</code>).
            </>
          }
        />
        <div className={st.sessionBlock}>
          <NumberField
            label="Durée d’une session"
            value={d.dashboard.session_hours}
            onChange={(v) => update('dashboard', { session_hours: v })}
            state={fs('dashboard.session_hours')}
            min={LIMITS.session_hours[0]}
            max={LIMITS.session_hours[1]}
            unit="heures"
            hint={
              Number.isFinite(hours) && hours > 0
                ? `Le mot de passe est redemandé après ${fmtSessionHours(hours)} (90 jours au plus).`
                : 'De 1 heure à 90 jours.'
            }
          />
          <div className={st.chips} role="group" aria-label="Durées suggérées">
            {SESSION_PRESETS.map((p) => (
              <Chip key={p.h} onClick={() => update('dashboard', { session_hours: String(p.h) })} pressed={hours === p.h}>
                {p.label}
              </Chip>
            ))}
          </div>
          <p className="small muted">
            Adresse d’écoute : <code className={st.inlineCode}>{cfg.dashboard.listen}</code> (modifiable dans{' '}
            <code className={st.inlineCode}>config.toml</code>).
          </p>
        </div>
        <LinesField
          label="Proxys de confiance (CIDR)"
          value={d.dashboard.trusted_proxies}
          onChange={(v) => update('dashboard', { trusted_proxies: v })}
          state={fs('dashboard.trusted_proxies')}
          noun={['proxy', 'proxys']}
          rows={3}
          wide={false}
          placeholder="ex. 172.17.0.1/32"
          hint={
            <>
              Derrière un reverse proxy (nginx, Caddy, Traefik…), indique son adresse (<code>172.17.0.1/32</code>) : le bot lit
              alors l’adresse du visiteur dans <code>X-Forwarded-For</code>. Sans ce réglage, les réseaux autorisés et les
              limites (mot de passe, codes TeamSpeak) visent l’adresse du proxy, donc tous les visiteurs à la fois. Laisse vide
              sans proxy.
            </>
          }
        />
      </Grid>
    </Section>
  );
}
