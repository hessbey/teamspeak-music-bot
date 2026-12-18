// Types of the bot's API responses (see src/web/, src/access.rs, src/login.rs, src/panel_config.rs,
// src/library.rs, src/stats.rs, src/blindtest/).

import type { Lang } from './i18n/core';

/** Code attached to API errors (`code` field), to react without comparing messages. */
export type ErrorCode =
  | 'auth_required'
  | 'ts_left'
  | 'ts_absent'
  | 'forbidden'
  | 'not_in_channel'
  | 'not_player'
  | 'invalid'
  | 'bad_code'
  | 'not_found'
  | 'expired'
  | 'blindtest_running'
  | 'channel_empty'
  | 'no_game'
  | 'not_round'
  | 'phase_changed'
  | 'name_taken'
  | 'already_joined'
  | 'too_early'
  | 'locked'
  | 'rate_limited'
  | 'locked_out'
  | 'send_failed'
  | 'bot_offline'
  | 'too_many_sessions'
  | 'track_changed'
  | 'not_seekable';

/** Simple response (success: `message`; failure: `error`, often with `code` / `retry_in`). */
export interface ApiMessage {
  ok: boolean;
  message?: string;
  error?: string;
  code?: ErrorCode;
  /** Seconds before a retry is allowed (`rate_limited`, `locked_out`). */
  retry_in?: number;
}

// ---------- Login ----------

/** GET /api/login/info: is TeamSpeak login possible right now? */
export interface LoginInfo {
  ts_login: boolean;
  /** Why it is not (null if it is). */
  reason: string | null;
  bot_name: string;
  /** Christmas theme (a bot setting, the same for everyone). */
  noel?: boolean;
  /** Bot language: the dashboard default for visitors who have not picked one (missing from an
   *  older bot). */
  lang?: Lang;
}

/** GET /api/login/names?q=: nicknames of the people connected to the TeamSpeak server. */
export interface LoginNames {
  /** false: the bot cannot see the connected people (yet). */
  available: boolean;
  names: string[];
}

/** POST /api/login/code: code sent as a TeamSpeak private message. */
export interface CodeChallenge {
  ok: true;
  challenge: string;
  /** Nickname the code was sent to. */
  name: string;
  /** Seconds until the code expires. */
  expires_in: number;
  /** Seconds before a new code can be requested. */
  resend_in: number;
  message: string;
}

/** POST /api/login/verify: code requested from the site (challenge) or with !login or !connexion (nickname). */
export type VerifyBody = { challenge: string; code: string } | { name: string; code: string };

// ---------- Me ----------

/** owner: password login; admin: UID in bot.admins (or empty list); member: everyone else. */
export type Role = 'owner' | 'admin' | 'member';

export interface Me {
  kind: 'password' | 'teamspeak';
  /** Current TeamSpeak nickname; « Administrateur » for the password session. */
  name: string;
  /** The person's own TeamSpeak unique identifier; null for the password session. */
  uid: string | null;
  role: Role;
  /** owner: always 'present'. 'absent': during the 15 s grace period; 'unknown': bot offline. */
  presence: 'present' | 'absent' | 'unknown';
  in_channel: boolean;
  /** TeamSpeak channel the person is in; null for the password session or when absent. */
  channel_id: number | null;
  channel_name: string | null;
  /** bot.admins is empty: everyone has admin rights for chat commands, but the settings stay
   *  reserved to the password session. */
  admins_open: boolean;
  /** `library`: add playlists (import, saved queue), open to any session; editing them depends on
   *  each playlist (`added_by`). `settings`: settings, resetting stats and the leaderboard
   *  (password session, or an admin listed in bot.admins). */
  can: { control: boolean; admin: boolean; library: boolean; settings: boolean };
}

// ---------- Blind test ----------

export type BlindPhase = 'idle' | 'lobby' | 'loading' | 'countdown' | 'round' | 'reveal' | 'finished';
export type SlotKind = 'title' | 'artist' | 'feat';

/** Summary in /api/state (banners, disabling controls). */
export interface BlindBrief {
  phase: Exclude<BlindPhase, 'idle' | 'finished'>;
  /** 0 in the lobby. */
  round: number;
  rounds: number;
  launcher: string;
  players: number;
  /** ids of the locked playlists. */
  playlists: string[];
}

export interface TrackView {
  id: number;
  title: string;
  link: string | null;
  duration: number | null;
  requested_by: string;
  /** Saved playlist (library id) the track was queued from; missing otherwise. */
  playlist?: string | null;
}

export interface ChannelView {
  id: number;
  name: string;
  depth: number;
  users: string[];
}

export interface IdleConfig {
  pause_when_alone: boolean;
  stop_when_alone_minutes: number;
  return_home_minutes: number;
  away_minutes: number;
}

export type LoopMode = 'off' | 'track' | 'queue';

export type SkipCategory = 'sponsor' | 'selfpromo' | 'intro' | 'outro' | 'interaction';

export interface VideoConfig {
  sponsorblock: boolean;
  skip_categories: SkipCategory[];
  twitch_ad_filter: boolean;
  enabled: boolean;
  advertised_ip: string | null;
  public_ip: boolean;
  height: number;
  fps: number;
  bitrate_kbps: number;
  adaptive: boolean;
  codec: 'auto' | 'vp8' | 'h264';
  hardware: boolean;
  max_viewers: number;
  idle_seconds: number;
}

/** Bot state, refreshed every second (GET /api/state). */
export interface Snapshot {
  video_enabled: boolean;
  video_failed: boolean;
  video_error?: 'twitch_subscribers' | 'twitch_vod' | 'other' | null;
  video: {
    session: string;
    can_manage: boolean;
    playback: {
      position_ms: number;
      duration_ms: number;
      paused: boolean;
      seeking: boolean;
    } | null;
    filters: {
      sponsor: 'ready' | 'empty' | 'unavailable' | null;
      twitch: 'watching' | 'backup' | 'fallback' | null;
      skipped_ms: number;
      skipped_segments: number;
    };
    platform: string;
    phase: 'preparing' | 'waiting' | 'live';
    viewers: number;
    limit: number;
    height: number;
    fps: number;
    source_fps: number | null;
    encoders: [string, number][];
  } | null;
  version: string;
  connected: boolean;
  server_name: string;
  bot_name: string;
  channel_id: number;
  home_channel_id: number;
  channels: ChannelView[];
  current: TrackView | null;
  position: number;
  paused: boolean;
  /** Seek in progress: `position` is already the target position, but it does not advance until
   *  audio from that point has arrived. */
  seeking: boolean;
  auto_paused: boolean;
  away: boolean;
  volume: number;
  max_volume: number;
  loop_mode: LoopMode;
  queue: TrackView[];
  queue_len: number;
  queue_duration: number;
  idle: IdleConfig;
  youtube_blocked: boolean;
  configured: boolean;
  public_messages: boolean;
  /** People in the bot's channel who are listening (sound not muted, not away, bot not muted for them). */
  listening: string[];
  /** During a game: queue = [], queue_len / queue_duration are the real values. */
  queue_hidden: boolean;
  /** Blind test in progress (from the lobby to the end), otherwise null. */
  blindtest: BlindBrief | null;
  /** Christmas theme, chosen for everyone in Settings (missing from an older bot: disabled). */
  noel?: boolean;
  /** Bot language: the dashboard default for viewers who have not picked one (missing from an
   *  older bot). */
  lang?: Lang;
  /** The logged-in person and their permissions, recomputed on every request. */
  me: Me;
  /** Saved playlist the current track was queued from, as seen by this session; null for a track
   *  added by hand and during a blind test (missing from an older bot). */
  origin?: TrackOrigin | null;
}

/** Saved playlist the current track comes from: whoever may edit it can take the track out. */
export interface TrackOrigin {
  id: string;
  name: string;
  added_by: AddedBy | null;
  /** The current session added the playlist. */
  mine: boolean;
}

export interface BotConfig {
  command_prefix: string;
  listen_server_chat: boolean;
  public_messages: boolean;
  announce_tracks: boolean;
  max_queue: number;
  max_playlist: number;
  admins: string[];
  /** Language of the chat replies, also the dashboard default (always sent by the bot; optional
   *  when sent back, for older bots). */
  language?: Lang;
}

export interface AudioConfig {
  volume: number;
  max_volume: number;
  bitrate_kbps: number;
  normalize: boolean;
  buffer_seconds: number;
}

/** Settings (GET /api/config). Passwords are never returned: only has_*. */
export interface ConfigView {
  server: { address: string; nickname: string; channel: string; has_password: boolean; has_channel_password: boolean };
  bot: BotConfig;
  audio: AudioConfig;
  tools: { cookies_file: string; ytdlp_args: string[]; proxy: string; soundcloud_fallback: boolean; youtube_music: boolean };
  spotify: { client_id: string; has_client_secret: boolean };
  idle: IdleConfig;
  dashboard: {
    allowed_networks: string[];
    session_hours: number;
    listen: string;
    password_locked: boolean;
    initial_password: boolean;
    /** Proxies whose X-Forwarded-For header is trusted (CIDR). */
    trusted_proxies: string[];
  };
  /** Fields forced by an environment variable, e.g. "server.address". */
  locked: string[];
  your_ip: string;
  allowed_ytdlp_options: string[];
}

/** Settings update (POST /api/config).
 *  Passwords: null = unchanged, "" = removed, otherwise the new value. */
export interface ConfigEdit {
  server: { address: string; nickname: string; channel: string; password: string | null; channel_password: string | null };
  bot: BotConfig;
  audio: AudioConfig;
  tools: { cookies_file: string; ytdlp_args: string[]; proxy: string; soundcloud_fallback: boolean; youtube_music: boolean };
  spotify: { client_id: string; client_secret: string | null };
  idle: IdleConfig;
  /** `trusted_proxies` missing: the current value is kept. */
  dashboard: { allowed_networks: string[]; session_hours: number; trusted_proxies?: string[] };
}

export type PlaylistSource = 'youtube' | 'spotify' | 'apple' | 'soundcloud' | 'file' | 'autre';

export interface PlaylistSummary {
  id: string;
  name: string;
  source_url: string;
  source: PlaylistSource;
  imported_at: number;
  updated_at: number;
  count: number;
  /** Total known duration, in seconds. */
  duration: number;
  /** Tracks imported with their metadata (title, artists). */
  with_meta: number;
  /** Person who added it; null for a playlist added before the bot recorded this, or by the
   *  password session (then only admins can edit it). */
  added_by: AddedBy | null;
  /** The current session added it (its TeamSpeak unique identifier is never sent). */
  mine: boolean;
  /** Tracks removed from it (missing from an older bot). */
  removed_count?: number;
}

/** Author of a playlist: they can rename, delete and update it. */
export interface AddedBy {
  /** Nickname at the time it was added. */
  name: string;
}

/** Metadata of an imported track (missing from imports made before version 1.8). */
export interface TrackMeta {
  track?: string;
  artists?: string[];
  channel?: string;
}

export interface SavedTrack {
  title: string;
  source: { Url: string } | { Search: { query: string; duration: number | null; isrc?: string | null } };
  duration: number | null;
  link: string | null;
  meta?: TrackMeta | null;
}

export interface Playlist extends Omit<PlaylistSummary, 'count' | 'duration' | 'removed_count'> {
  tracks: SavedTrack[];
  /** Tracks taken out of it, oldest first: left out when it is updated from its source until they
   *  are restored (missing when there are none). */
  removed?: RemovedTrack[];
}

/** Track taken out of a saved playlist (src/library.rs, RemovedTrack). */
export interface RemovedTrack {
  /** Stable identity of the track, sent back to restore it. */
  key: string;
  track: SavedTrack;
  /** When it was removed (Unix seconds). */
  at: number;
  /** Nickname of whoever removed it (stored data: may be « Tableau de bord » or « Administrateur »). */
  by?: string | null;
  /** Position it had in the playlist. */
  pos?: number;
}

export interface ImportResult {
  url: string;
  ok: boolean;
  created: boolean;
  /** Incomplete list (track limit reached, or source only partly read). */
  truncated: boolean;
  /** Incomplete without reaching the limit: the source was only partly read. */
  partial: boolean;
  playlist: PlaylistSummary | null;
  error: string | null;
}

export type PlayMode = 'replace' | 'append' | 'next';

export interface Totals {
  plays: number;
  listened_secs: number;
  skips: number;
  failures: number;
  distinct_tracks: number;
  distinct_requesters: number;
  /** Plays requested by people (excluding the dashboard). */
  requested_plays: number;
  /** Cumulative listening time of all listeners (one hour with three people = three hours). */
  heard_secs: number;
  /** Distinct people who listened to at least one track. */
  distinct_listeners: number;
}

/** Stats of one person over the period (excluding the dashboard). */
export interface UserStats {
  /** Opaque identifier of the person (never their TeamSpeak identity): stable across nickname
   *  changes. */
  id: string;
  /** Latest nickname. */
  name: string;
  /** Other nicknames recorded in the history, the most recent first (at most 4). */
  aka: string[];
  /** Tied to a TeamSpeak identity (false: a nickname only, from an older history). */
  linked: boolean;
  /** Tracks requested and actually played (failures excluded). */
  requested: number;
  /** Seconds played from their requests. */
  requested_secs: number;
  /** Time spent listening in the bot's channel (pauses excluded). */
  listened_secs: number;
  /** Tracks they heard at least one second of. */
  tracks_heard: number;
  /** Tracks they skipped with !skip. */
  skips: number;
  /** Distinct tracks requested (case-insensitive). */
  distinct_requested: number;
  /** Their most requested track. */
  favorite: { title: string; link: string | null; plays: number } | null;
  /** Their most requested source (youtube, spotify, apple, soundcloud, autre). */
  top_source: string | null;
  /** First and last play they appear in (Unix seconds, track start). */
  first_seen: number;
  last_seen: number;
}

export interface VideoMember {
  id: string;
  name: string;
  watched: number;
  watched_secs: number;
  started: number;
  started_secs: number;
  platform_secs: Record<string, number>;
}

export interface StatsView {
  video: {
    skipped_ms: number;
    skipped_segments: number;
    all_streams: number;
    streams: number;
    stream_secs: number;
    watched_secs: number;
    viewers: number;
    platforms: Record<string, number>;
    users: VideoMember[];
    users_truncated: boolean;
  };
  now: number;
  days: number;
  first_play: number | null;
  all_time: Totals;
  period: Totals;
  top_tracks: { title: string; link: string | null; plays: number; secs: number }[];
  top_requesters: { name: string; plays: number; secs: number }[];
  sources: { name: string; plays: number; secs: number }[];
  /** [play start (Unix seconds), seconds played], grouped by day/hour in the browser. */
  events: [number, number][];
  recent: {
    t: number;
    title: string;
    link: string | null;
    by: string;
    src: string;
    end: string;
    secs: number;
    /** Who skipped the track (end = passe): a name, « Tableau de bord », or null if unknown. */
    skipped_by: string | null;
  }[];
  /** Sorted by listening time then by requested tracks; at most 200 people. */
  users: UserStats[];
  /** The users list was truncated to 200 people. */
  users_truncated: boolean;
  /** Number of merges the bot suggests for older nicknames: only sent to those who may merge
   *  members (the tools are in Settings). */
  suggestions?: number;
}

/** A member in brief, for the merge tools of the Settings page. */
export interface MemberBrief {
  /** Opaque identifier (`UserStats.id`). */
  id: string;
  name: string;
  aka: string[];
  /** Tied to a TeamSpeak identity (false: the older plays of a nickname). */
  linked: boolean;
  /** Tracks requested, since the history began. */
  requested: number;
  tracks_heard: number;
  /** First play they appear in (0: none, seen on the server only). */
  first_seen: number;
  /** Last play they appear in, or last time the bot saw them on the server (0: never). */
  last_seen: number;
}

/** A merge the bot suggests: the older plays of a nickname, and the only member seen with it. */
export interface StatsSuggestion {
  from: MemberBrief;
  into: MemberBrief;
  /** First play in which `into` appears under one of the older nicknames (0: seen with it on the
   *  server only). */
  since: number;
}

/** GET /api/stats/members (those who may merge members only). */
export interface MembersView {
  /** Every member since the history began, the biggest listeners first (at most 5,000). */
  members: MemberBrief[];
  members_truncated: boolean;
  suggestions: StatsSuggestion[];
  merges: StatsMerge[];
}

/** "`from` counts as `into`" (display names). */
export interface StatsMerge {
  /** Identifier of the merged member, to undo the merge. */
  id: string;
  /** Name of the merged member. */
  from: string;
  /** `from` is a TeamSpeak identity (false: a nickname's older plays). */
  from_linked: boolean;
  /** Name of the member the administrator chose. */
  into: string;
  into_linked: boolean;
  /** Name the merged member is shown under (the latest nickname of the two). */
  shown: string;
  /** When (Unix seconds). */
  t: number;
}

export interface Lyrics {
  ok: true;
  /** Track the bot looked up lyrics for (may differ from the displayed one if the track just changed). */
  track_id: number;
  track_title: string;
  artist: string;
  title: string;
  text: string | null;
  /** Synced lyrics for the karaoke view: [start in seconds, line], sorted. null if unavailable. */
  synced: [number, string][] | null;
}

// ---------- Blind test: game ----------

export interface BlindSettings {
  rounds: number;
  round_secs: number;
  reveal_secs: number;
  lobby_secs: number;
  playlists: { id: string; name: string }[];
}

export interface BlindSlot {
  kind: SlotKind;
  /** 0 for the title and the artist; 0, 1, 2 for featured artists (« Featuring 1 » = index 0). */
  index: number;
  /** Text: only if I found it, or during the reveal. */
  label: string | null;
  found_by_me: boolean;
  /** Players who found this item. */
  finders: number;
  /** Points I earned on this item (0 if not found). */
  my_points: number;
}

export interface BlindPlayer {
  /** Stable identifier within the game (React key), never the UID. */
  id: string;
  name: string;
  score: number;
  rank: number;
  /** Points earned during the current / revealed round. */
  round_points: number;
  /** Items found during the round, without their text. */
  round_found: SlotKind[];
  rounds_played: number;
  active: boolean;
  is_me: boolean;
  is_launcher: boolean;
}

export interface BlindFeedItem {
  /** Unix milliseconds. */
  t: number;
  text: string;
}

export interface BlindFind {
  player_id: string;
  name: string;
  kind: SlotKind;
  index: number;
  points: number;
  rank: number;
  /** Time elapsed since the start of the round, in ms. */
  ms: number;
}

export interface BlindReveal {
  round: number;
  title: string;
  artist: string | null;
  feats: string[];
  playlist: string;
  link: string | null;
  /** Nickname of whoever skipped the round, otherwise null. */
  skipped_by: string | null;
  /** Who found what, in order of arrival. */
  finds: BlindFind[];
}

export interface BlindStanding {
  id: string;
  name: string;
  score: number;
  rank: number;
  titles: number;
  artists: number;
  feats: number;
  rounds_played: number;
  is_me: boolean;
}

export interface BlindFinal {
  game_id: string;
  /** Unix milliseconds. */
  ended_at: number;
  aborted: boolean;
  reason: string | null;
  rounds_played: number;
  standings: BlindStanding[];
  rounds: BlindReveal[];
}

/** GET /api/blindtest: the game as seen by the logged-in person. */
export interface BlindView {
  phase: BlindPhase;
  /** Server clock (Unix milliseconds) at the time of the response. */
  server_now: number;
  game_id: string | null;
  settings: BlindSettings | null;
  /** Current round (1 = first), 0 before the first one. */
  round: number;
  /** Unix milliseconds. */
  phase_started_at: number | null;
  /** Unix milliseconds; lobby: automatic start; null while loading. */
  phase_ends_at: number | null;
  /** Lobby: the first clip is ready. */
  first_ready: boolean;
  launcher: string | null;
  /** Me: I can skip / stop / start from the lobby. */
  can_control: boolean;
  /** Unix milliseconds from which "Skip" is accepted (null: right away or not applicable). */
  skip_available_at: number | null;
  /** Me: I can start / join / answer (in the channel, or password session). */
  can_play: boolean;
  me: { id: string; name: string; score: number; rank: number | null } | null;
  suggested_name: string;
  slots: BlindSlot[];
  players: BlindPlayer[];
  feed: BlindFeedItem[];
  /** Set during 'reveal'. */
  reveal: BlindReveal | null;
  /** Previous round, set during 'countdown' and 'loading' (compact card). */
  previous_reveal: BlindReveal | null;
  last_result: BlindFinal | null;
  message: string | null;
}

/** POST /api/blindtest/start. */
export interface BlindStartBody {
  playlists: string[];
  /** Default 10, from 3 to 30. */
  rounds?: number;
  /** Default 30, from 10 to 60. */
  round_secs?: number;
  /** Default 5, from 3 to 15. */
  reveal_secs?: number;
  /** Default 120, from 0 to 300 (0: no lobby). */
  lobby_secs?: number;
  /** In-game nickname of the launcher (default: suggested_name). */
  name?: string;
}

export interface GuessFound {
  kind: SlotKind;
  index: number;
  label: string;
  points: number;
  time_points: number;
  bonus: number;
  rank: number;
}

/** POST /api/blindtest/guess. */
export interface GuessResult {
  ok: true;
  /** Newly found items ([] if nothing new). */
  found: GuessFound[];
  /** Items I had already found that this guess also matches (shows "Already found"). */
  already: { kind: SlotKind; index: number }[];
  score: number;
  round_done: boolean;
}

// ---------- Blind test: all-time leaderboard ----------

export interface LeaderEntry {
  id: string;
  name: string;
  /** Games with 2 or more players. */
  games: number;
  solo_games: number;
  wins: number;
  podiums: number;
  points: number;
  rounds: number;
  titles: number;
  artists: number;
  feats: number;
  best_game: number;
  avg_round: number;
  /** Unix seconds. */
  last_played: number;
}

export interface LeaderGame {
  /** Unix seconds. */
  t: number;
  rounds: number;
  played: number;
  players: number;
  solo: boolean;
  winner: string | null;
  winner_points: number;
  playlists: string[];
  aborted: boolean;
}

/** GET /api/blindtest/leaderboard?days=. */
export interface Leaderboard {
  /** Unix seconds. */
  now: number;
  days: number;
  games: number;
  entries: LeaderEntry[];
  recent_games: LeaderGame[];
}
