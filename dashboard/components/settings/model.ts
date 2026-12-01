// Model of the settings form: editable draft, conversion to the API, change detection and
// validation (same rules as the bot, src/config.rs).

import { isLang, type Lang } from '@/lib/i18n';
import type { ConfigEdit, ConfigView } from '@/lib/types';

/** Password / secret: never displayed. Empty = unchanged; `remove` = to be deleted. */
export interface Secret {
  value: string;
  remove: boolean;
}

export interface Draft {
  server: { address: string; nickname: string; channel: string; password: Secret; channel_password: Secret };
  bot: {
    command_prefix: string;
    listen_server_chat: boolean;
    public_messages: boolean;
    announce_tracks: boolean;
    max_queue: string;
    max_playlist: string;
    admins: string;
    language: Lang;
  };
  audio: { volume: number; max_volume: number; bitrate_kbps: number; normalize: boolean; buffer_seconds: number };
  tools: { cookies_file: string; ytdlp_args: string; proxy: string; soundcloud_fallback: boolean; youtube_music: boolean };
  spotify: { client_id: string; client_secret: Secret };
  idle: { pause_when_alone: boolean; stop_when_alone_minutes: string; return_home_minutes: string; away_minutes: string };
  dashboard: { allowed_networks: string; session_hours: string; trusted_proxies: string };
}

export type SectionKey = keyof Draft;
/** Identifier of a field: "section.field", as in `ConfigView.locked`. */
export type FieldKey = string;

const noSecret = (): Secret => ({ value: '', remove: false });

export function fromConfig(c: ConfigView): Draft {
  return {
    server: {
      address: c.server.address,
      nickname: c.server.nickname,
      channel: c.server.channel,
      password: noSecret(),
      channel_password: noSecret(),
    },
    bot: {
      command_prefix: c.bot.command_prefix,
      listen_server_chat: c.bot.listen_server_chat,
      public_messages: c.bot.public_messages,
      announce_tracks: c.bot.announce_tracks,
      max_queue: String(c.bot.max_queue),
      max_playlist: String(c.bot.max_playlist),
      admins: c.bot.admins.join('\n'),
      // Always sent by the bot; English for an older bot without the setting.
      language: isLang(c.bot.language) ? c.bot.language : 'en',
    },
    audio: { ...c.audio },
    tools: {
      cookies_file: c.tools.cookies_file,
      ytdlp_args: c.tools.ytdlp_args.join('\n'),
      proxy: c.tools.proxy,
      soundcloud_fallback: c.tools.soundcloud_fallback,
      youtube_music: c.tools.youtube_music,
    },
    spotify: { client_id: c.spotify.client_id, client_secret: noSecret() },
    idle: {
      pause_when_alone: c.idle.pause_when_alone,
      stop_when_alone_minutes: String(c.idle.stop_when_alone_minutes),
      return_home_minutes: String(c.idle.return_home_minutes),
      away_minutes: String(c.idle.away_minutes),
    },
    dashboard: {
      allowed_networks: c.dashboard.allowed_networks.join('\n'),
      session_hours: String(c.dashboard.session_hours),
      trusted_proxies: (c.dashboard.trusted_proxies ?? []).join('\n'),
    },
  };
}

export function lines(text: string): string[] {
  return text
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean);
}

const int = (s: string) => Number.parseInt(s.trim(), 10);

function secretEdit(s: Secret): string | null {
  if (s.remove) return '';
  return s.value === '' ? null : s.value;
}

export function toEdit(d: Draft): ConfigEdit {
  return {
    server: {
      address: d.server.address.trim(),
      nickname: d.server.nickname.trim(),
      channel: d.server.channel.trim(),
      password: secretEdit(d.server.password),
      channel_password: secretEdit(d.server.channel_password),
    },
    bot: {
      command_prefix: d.bot.command_prefix.trim(),
      listen_server_chat: d.bot.listen_server_chat,
      public_messages: d.bot.public_messages,
      announce_tracks: d.bot.announce_tracks,
      max_queue: int(d.bot.max_queue),
      max_playlist: int(d.bot.max_playlist),
      admins: lines(d.bot.admins),
      language: d.bot.language,
    },
    audio: {
      volume: Math.min(d.audio.volume, d.audio.max_volume),
      max_volume: d.audio.max_volume,
      bitrate_kbps: d.audio.bitrate_kbps,
      normalize: d.audio.normalize,
      buffer_seconds: d.audio.buffer_seconds,
    },
    tools: {
      cookies_file: d.tools.cookies_file.trim(),
      ytdlp_args: lines(d.tools.ytdlp_args),
      proxy: d.tools.proxy.trim(),
      soundcloud_fallback: d.tools.soundcloud_fallback,
      youtube_music: d.tools.youtube_music,
    },
    spotify: { client_id: d.spotify.client_id.trim(), client_secret: secretEdit(d.spotify.client_secret) },
    idle: {
      pause_when_alone: d.idle.pause_when_alone,
      stop_when_alone_minutes: int(d.idle.stop_when_alone_minutes),
      return_home_minutes: int(d.idle.return_home_minutes),
      away_minutes: int(d.idle.away_minutes),
    },
    dashboard: {
      allowed_networks: lines(d.dashboard.allowed_networks),
      session_hours: int(d.dashboard.session_hours),
      trusted_proxies: lines(d.dashboard.trusted_proxies),
    },
  };
}

export function isSecret(v: unknown): v is Secret {
  return typeof v === 'object' && v !== null && 'remove' in v;
}

/** List of fields modified compared with the loaded configuration. */
export function changedFields(d: Draft, base: Draft): Set<FieldKey> {
  const out = new Set<FieldKey>();
  for (const section of Object.keys(d) as SectionKey[]) {
    const cur = d[section] as Record<string, unknown>;
    const ini = base[section] as Record<string, unknown>;
    for (const k of Object.keys(cur)) {
      const a = cur[k];
      const b = ini[k];
      const changed = isSecret(a)
        ? a.remove || a.value !== ''
        : typeof a === 'string' && typeof b === 'string'
          ? normText(a) !== normText(b)
          : a !== b;
      if (changed) out.add(`${section}.${k}`);
    }
  }
  return out;
}

/** Spaces at line edges and empty lines do not count as a change. */
function normText(s: string): string {
  return lines(s).join('\n');
}

// ---------- IP addresses and networks (CIDR) ----------
// Same grammar as the ipnet crate used by the bot (dashboard.allowed_networks): an IPv4 octet
// may have leading zeros ("010" is 10), "::" may replace no group at all
// ("::1:2:3:4:5:6:7:8"), the prefix has at most 2 digits in IPv4 and 3 in IPv6.

interface Ip {
  v: 4 | 6;
  n: bigint;
}

function parseV4(s: string): bigint | null {
  const m = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(s);
  if (!m) return null;
  let n = BigInt(0);
  for (let i = 1; i <= 4; i++) {
    const p = Number(m[i]);
    if (p > 255) return null;
    n = (n << BigInt(8)) | BigInt(p);
  }
  return n;
}

function parseV6(s: string): bigint | null {
  if (!/^[0-9a-fA-F:.]+$/.test(s) || s.split('::').length > 2) return null;
  let tail4: bigint | null = null;
  let str = s;
  const lastColon = s.lastIndexOf(':');
  if (s.includes('.')) {
    tail4 = parseV4(s.slice(lastColon + 1));
    if (tail4 === null) return null;
    str = `${s.slice(0, lastColon + 1)}0:0`;
  }
  const [head, rest] = str.split('::');
  const h = head ? head.split(':') : [];
  const t = rest !== undefined ? (rest ? rest.split(':') : []) : null;
  const groups = t === null ? h : [...h, ...Array(Math.max(0, 8 - h.length - t.length)).fill('0'), ...t];
  // Before "::", at most 7 groups (8 groups followed by "::" are refused by the bot).
  if (groups.length !== 8 || (t !== null && h.length > 7)) return null;
  let n = BigInt(0);
  for (const g of groups) {
    if (!/^[0-9a-fA-F]{1,4}$/.test(g)) return null;
    n = (n << BigInt(16)) | BigInt(parseInt(g, 16));
  }
  if (tail4 !== null) n = (n & ~BigInt(0xffffffff)) | tail4;
  return n;
}

/** Address as written: "::ffff:a.b.c.d" stays an IPv6 address. */
function parseIpRaw(s: string): Ip | null {
  const v4 = parseV4(s.trim());
  if (v4 !== null) return { v: 4, n: v4 };
  const v6 = parseV6(s.trim());
  return v6 === null ? null : { v: 6, n: v6 };
}

/** Client address: an IPv4-mapped address (::ffff:a.b.c.d) is reduced to IPv4, as the bot does
 *  (to_canonical). Networks, on the other hand, are not converted (see parseNet). */
export function parseIp(s: string): Ip | null {
  const ip = parseIpRaw(s);
  if (ip && ip.v === 6 && ip.n >> BigInt(32) === BigInt(0xffff)) return { v: 4, n: ip.n & BigInt(0xffffffff) };
  return ip;
}

/** Single-address network: "ip/32" or "ip/128". */
export function hostNet(ip: string): string {
  return `${ip}/${parseIp(ip)?.v === 6 ? 128 : 32}`;
}

export interface Net {
  text: string;
  ip: Ip;
  prefix: number;
}

/** "address/prefix" network. A "::ffff:…" network stays IPv6: as for the bot, it then contains
 *  no IPv4 address (netContains compares the versions first). */
export function parseNet(s: string): Net | null {
  const m = /^([^/\s]+)\/(\d{1,3})$/.exec(s.trim());
  if (!m) return null;
  const ip = parseIpRaw(m[1]);
  const prefix = Number(m[2]);
  if (!ip || m[2].length > (ip.v === 4 ? 2 : 3) || prefix > (ip.v === 4 ? 32 : 128)) return null;
  return { text: s.trim(), ip, prefix };
}

export function netContains(net: Net, ip: Ip): boolean {
  if (net.ip.v !== ip.v) return false;
  const shift = BigInt((ip.v === 4 ? 32 : 128) - net.prefix);
  return net.ip.n >> shift === ip.n >> shift;
}

/** First allowed network containing the address, or null. */
export function coveringNet(networks: string, yourIp: string): string | null {
  const ip = parseIp(yourIp);
  if (!ip) return null;
  for (const l of lines(networks)) {
    const n = parseNet(l);
    if (n && netContains(n, ip)) return n.text;
  }
  return null;
}

// ---------- Validation ----------

export const LIMITS = {
  max_queue: [1, 10_000],
  max_playlist: [1, 5_000],
  idle: [0, 24 * 60],
  session_hours: [1, 24 * 90],
} as const;

function checkInt(v: string, [min, max]: readonly [number, number], what: string): string | null {
  if (!/^\s*\d+\s*$/.test(v)) return `${what} : un nombre entier est attendu.`;
  const n = int(v);
  if (n < min || n > max) return `${what} : entre ${min.toLocaleString('fr-FR')} et ${max.toLocaleString('fr-FR')}.`;
  return null;
}

const CONTROL = /[\u0000-\u001f\u007f]/;

/** Blocking errors, per field. */
export function validate(d: Draft, cfg: ConfigView): Map<FieldKey, string> {
  const e = new Map<FieldKey, string>();
  const put = (k: FieldKey, msg: string | null) => {
    if (msg && !e.has(k)) e.set(k, msg);
  };

  const address = d.server.address.trim();
  if (/\s/.test(address)) put('server.address', "L'adresse ne doit pas contenir d'espace.");
  if (address.length > 255) put('server.address', 'Adresse trop longue.');
  const nick = [...d.server.nickname.trim()].length;
  if (nick < 3 || nick > 30) put('server.nickname', 'Le pseudo doit faire entre 3 et 30 caractères (limite TeamSpeak).');
  if ([...d.server.channel.trim()].length > 255) put('server.channel', 'Nom de canal trop long.');
  for (const k of ['password', 'channel_password'] as const) {
    const v = d.server[k].value;
    if (v.length > 255 || CONTROL.test(v)) put(`server.${k}`, 'Mot de passe invalide ou trop long.');
  }

  const prefix = [...d.bot.command_prefix.trim()].length;
  if (prefix < 1 || prefix > 5) put('bot.command_prefix', 'Le préfixe doit faire entre 1 et 5 caractères.');
  put('bot.max_queue', checkInt(d.bot.max_queue, LIMITS.max_queue, "Taille de la file"));
  put('bot.max_playlist', checkInt(d.bot.max_playlist, LIMITS.max_playlist, 'Titres par playlist'));
  const admins = lines(d.bot.admins);
  if (admins.length > 100) put('bot.admins', "Trop d'administrateurs (100 maximum).");
  if (admins.some((a) => a.length > 100)) put('bot.admins', 'Un identifiant ne peut pas dépasser 100 caractères.');

  for (const k of ['stop_when_alone_minutes', 'return_home_minutes', 'away_minutes'] as const) {
    put(`idle.${k}`, checkInt(d.idle[k], LIMITS.idle, 'Durée'));
  }

  const cookies = d.tools.cookies_file.trim();
  if (cookies && cookies !== cfg.tools.cookies_file) {
    const simple = cookies.length <= 100 && !cookies.startsWith('.') && /^[A-Za-z0-9._-]+$/.test(cookies);
    if (RESERVED_FILES.includes(cookies.toLowerCase())) {
      put('tools.cookies_file', `« ${cookies} » est un fichier du bot : choisis un autre nom (ex. cookies.txt).`);
    } else if (!simple || !cookies.toLowerCase().endsWith('.txt')) {
      put('tools.cookies_file', 'Indique juste un nom de fichier « .txt » placé dans le dossier data/ (ex. cookies.txt).');
    }
  }
  const proxy = d.tools.proxy.trim();
  if (proxy && proxy !== cfg.tools.proxy) {
    const okScheme = /^(https?|socks4a?|socks5h?):\/\//i.test(proxy);
    if (!okScheme || /\s/.test(proxy) || proxy.length > 300) put('tools.proxy', 'Proxy invalide (ex. socks5://127.0.0.1:1080).');
  }
  const args = lines(d.tools.ytdlp_args);
  if (args.join('\n') !== cfg.tools.ytdlp_args.join('\n')) put('tools.ytdlp_args', checkYtdlp(args, cfg.allowed_ytdlp_options));

  if (d.spotify.client_id.trim().length > 100) put('spotify.client_id', 'Identifiant trop long.');
  const secret = d.spotify.client_secret.value;
  if (secret.length > 255 || CONTROL.test(secret)) put('spotify.client_secret', 'Secret invalide ou trop long.');

  const nets = lines(d.dashboard.allowed_networks);
  if (nets.length === 0) put('dashboard.allowed_networks', 'Il faut au moins un réseau autorisé.');
  else if (nets.length > 50) put('dashboard.allowed_networks', 'Trop de réseaux (50 maximum).');
  const bad = nets.find((n) => !parseNet(n));
  if (bad) put('dashboard.allowed_networks', `« ${bad.slice(0, 60)} » n'est pas un réseau valide (ex. 192.168.1.0/24).`);
  // The bot refuses a save that would cut off access for the address sending it (same computation).
  if (nets.length && parseIp(cfg.your_ip) && !coveringNet(d.dashboard.allowed_networks, cfg.your_ip)) {
    put(
      'dashboard.allowed_networks',
      `Aucun de ces réseaux ne contient ton adresse (${cfg.your_ip}) : le bot refuserait l'enregistrement.`,
    );
  }
  put('dashboard.session_hours', checkInt(d.dashboard.session_hours, LIMITS.session_hours, 'Durée de session'));
  // Trusted proxies: same grammar as the allowed networks, empty list allowed.
  const proxies = lines(d.dashboard.trusted_proxies);
  if (proxies.length > 50) put('dashboard.trusted_proxies', 'Trop de proxys (50 maximum).');
  const badProxy = proxies.find((n) => !parseNet(n));
  if (badProxy) {
    put('dashboard.trusted_proxies', `« ${badProxy.slice(0, 60)} » n'est pas un réseau valide (ex. 172.17.0.1/32).`);
  }
  return e;
}

/** Files in the data/ folder that the bot refuses as a cookies file (check_cookies_file). */
const RESERVED_FILES = ['config.toml', 'settings.json', 'identity.json', 'dashboard-initial-password.txt'];

/** yt-dlp options without a value (the other allowed options expect a value). */
export const YTDLP_FLAGS = new Set(['--force-ipv4', '-4', '--force-ipv6', '-6', '--geo-bypass', '--no-geo-bypass']);

interface YtdlpToken {
  name: string;
  /** Lines of the raw text taken by the option (and its value). */
  rows: number[];
  /** Option that expects a value on the next line and does not have one yet. */
  missing: boolean;
}

/** Splits the yt-dlp options text like the bot: option alone, "--option=value", or option
 *  followed by its value on the next (non-empty) line. */
function ytdlpTokens(text: string): YtdlpToken[] {
  const raw = text.split(/\r?\n/);
  const out: YtdlpToken[] = [];
  const next = (from: number) => {
    let j = from;
    while (j < raw.length && !raw[j].trim()) j++;
    return j;
  };
  for (let i = next(0); i < raw.length; i = next(i + 1)) {
    const a = raw[i].trim();
    const eq = a.indexOf('=');
    const inline = a.startsWith('--') && eq > 0;
    const name = inline ? a.slice(0, eq) : a;
    if (inline || YTDLP_FLAGS.has(name) || !name.startsWith('-')) {
      out.push({ name, rows: [i], missing: false });
      continue;
    }
    const j = next(i + 1);
    if (j < raw.length && !raw[j].trim().startsWith('-')) {
      out.push({ name, rows: [i, j], missing: false });
      i = j;
    } else {
      out.push({ name, rows: [i], missing: true });
    }
  }
  return out;
}

/** Options present in the text (with or without a value). */
export function ytdlpPresent(text: string): Set<string> {
  return new Set(ytdlpTokens(text).map((t) => t.name));
}

/** Option added last that is still waiting for its value (being typed), otherwise null. */
export function ytdlpPending(text: string): string | null {
  const t = ytdlpTokens(text);
  const last = t[t.length - 1];
  return last?.missing && t.filter((x) => x.missing).length === 1 ? last.name : null;
}

/** Adds the option at the end (with an empty line for its value), or removes it along with its value. */
export function ytdlpToggle(text: string, option: string): string {
  const tokens = ytdlpTokens(text);
  const found = tokens.filter((t) => t.name === option);
  if (found.length) {
    const drop = new Set(found.flatMap((t) => t.rows));
    return text
      .split(/\r?\n/)
      .filter((_, i) => !drop.has(i))
      .join('\n')
      .replace(/\s+$/, '');
  }
  const base = text.replace(/\s+$/, '');
  return `${base ? `${base}\n` : ''}${option}${YTDLP_FLAGS.has(option) ? '' : '\n'}`;
}

/** Same logic as `check_ytdlp_args` (src/panel_config.rs): option alone or option + value on the next line. */
function checkYtdlp(args: string[], allowed: string[]): string | null {
  if (args.length > 40) return "Trop d'arguments (40 maximum).";
  const flags = YTDLP_FLAGS;
  let i = 0;
  while (i < args.length) {
    const a = args[i];
    if (a.length > 500 || CONTROL.test(a)) return 'Argument invalide.';
    const eq = a.indexOf('=');
    const inline = a.startsWith('--') && eq > 0;
    const name = inline ? a.slice(0, eq) : a;
    if (!allowed.includes(name)) {
      return `Option « ${name.slice(0, 60)} » non autorisée depuis le tableau de bord (les autres se mettent dans config.toml).`;
    }
    if (flags.has(name)) {
      if (inline) return `L'option « ${name} » ne prend pas de valeur.`;
      i += 1;
    } else if (inline) {
      i += 1;
    } else {
      const v = args[i + 1];
      if (v === undefined || v.startsWith('-')) return `L'option « ${name} » attend une valeur sur la ligne suivante.`;
      i += 2;
    }
  }
  return null;
}

// ---------- Fields set by the environment ----------

export const ENV_VAR: Record<string, string> = {
  'server.address': 'TS_ADDRESS',
  'server.password': 'TS_PASSWORD',
  'server.nickname': 'TS_NICKNAME',
  'server.channel': 'TS_CHANNEL',
  'server.channel_password': 'TS_CHANNEL_PASSWORD',
  'spotify.client_id': 'SPOTIFY_CLIENT_ID',
  'spotify.client_secret': 'SPOTIFY_CLIENT_SECRET',
  'dashboard.password': 'DASHBOARD_PASSWORD',
};

/** Table of contents sections, in page order. */
export const SECTIONS = [
  { id: 'serveur', label: 'Serveur TeamSpeak', short: 'Serveur', draft: 'server' },
  { id: 'chat', label: 'Chat et commandes', short: 'Chat', draft: 'bot' },
  { id: 'audio', label: 'Audio', short: 'Audio', draft: 'audio' },
  { id: 'automatismes', label: 'Comportements automatiques', short: 'Automatismes', draft: 'idle' },
  { id: 'sources', label: 'YouTube et sources', short: 'Sources', draft: 'tools' },
  { id: 'spotify', label: 'Spotify', short: 'Spotify', draft: 'spotify' },
  { id: 'acces', label: 'Accès au tableau de bord', short: 'Accès', draft: 'dashboard' },
  { id: 'securite', label: 'Mot de passe', short: 'Mot de passe', draft: null },
  { id: 'saison', label: 'Décor de saison', short: 'Saison', draft: null },
  { id: 'animations', label: 'Animations', short: 'Animations', draft: null },
  { id: 'danger', label: 'Zone dangereuse', short: 'Danger', draft: null },
] as const satisfies readonly { id: string; label: string; short: string; draft: SectionKey | null }[];

export type SectionId = (typeof SECTIONS)[number]['id'];

/** Readable duration in hours: "7 jours", "36 h". */
export function fmtSessionHours(h: number): string {
  if (!Number.isFinite(h) || h <= 0) return '';
  if (h % 24 === 0) {
    const d = h / 24;
    return d === 1 ? '1 jour' : `${d} jours`;
  }
  return h < 24 ? `${h} h` : `${Math.floor(h / 24)} j ${h % 24} h`;
}
