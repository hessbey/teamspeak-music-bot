# Configuration

[Back to README](https://github.com/hessbey/teamspeak-music-bot/blob/main/README.md)

Everything is set from the dashboard, on the **Settings** page: no file needs editing.
This page describes the data folder, the administrator list, the TeamSpeak permissions the bot
needs, and the two optional ways to configure it without the dashboard: environment variables
and a configuration file.

- [Precedence](#precedence)
- [Data folder](#data-folder)
- [Administrators](#administrators)
- [Language](#language)
- [Recommended TeamSpeak permissions](#recommended-teamspeak-permissions)
- [Environment variables](#environment-variables)
- [Configuration file](#configuration-file)
- [Command line](#command-line)

## Precedence

Settings are read in this order, the first one found wins:

1. environment variables;
2. the dashboard (`data/settings.json`);
3. `data/config.toml` (optional, see [`config.example.toml`](https://github.com/hessbey/teamspeak-music-bot/blob/main/config.example.toml)).

A value forced by an environment variable is locked in the dashboard.

## Data folder

The `data/` folder holds the whole state of the bot. Keep it when updating.

| File | Contents |
|---|---|
| `config.toml` | Optional base configuration (see [Configuration file](#configuration-file)) |
| `settings.json` | Settings saved from the dashboard (may contain the server and Spotify passwords; created readable by its owner only) |
| `identity.json` | The bot's TeamSpeak identity (keeps its UID, and therefore its groups and permissions) |
| `library.json` | Imported playlists (an unreadable file is copied to `library.json.bak`) |
| `history.jsonl` | Listening history, source of the statistics, with the nickname and TeamSpeak identity of each requester and listener (copied to `history.jsonl.bak` on reset; readable by its owner only, older files included) |
| `people.json` | Members merged in the statistics from **Settings › Statistics members**, suggestions accepted included (with the names they had when merged; at most 10,000), and the secret behind the member identifiers the dashboard uses (readable by its owner only) |
| `nicknames.json` | Nicknames of every client the bot has seen on the server, with their TeamSpeak identities (a few at most) and when they were last seen, to suggest merges for older statistics recorded with a nickname only (at most 10,000; cleared when the statistics are reset; readable by its owner only) |
| `blindtest.jsonl` | Blind test games, source of the hall of fame (copied to `blindtest.jsonl.bak` on reset; readable by its owner only) |
| `tmp/` | Temporary files (blind test excerpts, stream information of the tracks about to play), emptied on startup |
| `dashboard-initial-password.txt` | Initial password, deleted as soon as it is changed |

With Docker, the folder is mounted at `/data` in the container, where the bot runs as UID 1000
(see `Permission denied` in [Troubleshooting](troubleshooting.md#other-problems)).

## Administrators

By default, everyone can use every command. To reserve the sensitive commands:

1. each administrator gets their identifier, by sending `!uid` to the bot or by clicking their
   name at the top of the dashboard;
2. the identifiers are added, one per line, in
   **Settings › Chat and commands › Administrators**; surrounding spaces are ignored. In the configuration file, this is
   `bot.admins`.

The same rights apply on the dashboard with the TeamSpeak login, and listed administrators can
also open the settings there (see [Permissions](dashboard.md#permissions)). The commands reserved
for administrators are listed in [Chat commands](commands.md#who-may-use-which-command).

## Language

The bot and the dashboard speak English and French. English is the default.

- **Bot language**: the language of the chat replies, the channel announcements and the private
  messages the bot sends. Change it in **Settings › Chat and commands › Bot language**, or with
  `language = "en"` or `language = "fr"` in the `[bot]` section of `data/config.toml`. Command
  names and arguments work in both languages whatever the setting (see
  [Chat commands](commands.md#aliases)).
- **Dashboard language**: each visitor picks EN or FR with the switch in the header (or on the
  login page). The choice is kept in that browser only. A visitor who has not picked one sees the
  dashboard in the bot language. Confirmations and error messages from the bot follow the
  visitor's language.
- **Existing installs**: when no language is set anywhere, a new install starts in English, and an
  install that already ran keeps French, as before this setting existed. An install counts as
  existing when `config.toml` exists, or when the data folder already holds `settings.json`,
  `identity.json` (created on every start, so an install configured only with environment
  variables has it too), `history.jsonl` or `library.json`. The result is saved in
  `data/settings.json` on the first start, so it never changes on its own afterwards: switch to
  English (or back to French) from the settings page at any time.

## Recommended TeamSpeak permissions

Create a server group for the bot with:

- enough `i_client_talk_power` to talk in its channel;
- `b_client_ignore_antiflood` = 1, to answer several commands in a row;
- enough `i_channel_subscribe_power` to subscribe to every channel: the bot does not see people in
  channels it cannot subscribe to, and they then cannot log in to the dashboard through TeamSpeak;
- the right to read client connection information (the `getconnectioninfo` command, allowed by
  default, even to guests; a TeamSpeak 6 server accepts it even from a group without any
  permission), to detect who muted the bot for themselves only (see
  [Listening time](dashboard.md#listening-time)). If it is missing, the bot's log says so once,
  with the missing permission reported by the server, and that time counts as listening.

## Environment variables

All optional. With Docker, declare them in a `docker-compose.override.yml` file next to
`docker-compose.yml` (which then stays untouched for updates), and restart with
`docker compose up -d`:

```yaml
services:
  teamspeak-music-bot:
    environment:
      TS_ADDRESS: "ts.example.com"
      TS_CHANNEL: "Music"
```

A `$` in a value is written `$$`. An empty value is ignored.

| Variable | Setting |
|---|---|
| `TS_ADDRESS`, `TS_PASSWORD` | TeamSpeak server address and password |
| `TS_NICKNAME` | Bot nickname (default `WEJDENE`, 3 to 30 characters) |
| `TS_CHANNEL`, `TS_CHANNEL_PASSWORD` | Channel joined on startup (`Parent/Child` for a sub-channel) and its password |
| `SPOTIFY_CLIENT_ID`, `SPOTIFY_CLIENT_SECRET` | Spotify application credentials: optional and rarely useful (see [Spotify](music-sources.md#spotify)) |
| `DASHBOARD_PASSWORD` | Dashboard password (it can then no longer be changed from the dashboard) |
| `CONFIG` | Path of the configuration file (default `./config.toml`; `/data/config.toml` in the Docker image). The `-c`/`--config` option takes precedence |
| `RUST_LOG` | Log level (default `info`; `debug` also shows TeamSpeak library warnings) |
| `YTDLP_AUTO_UPDATE` | Docker image only: `0` to skip updating yt-dlp on startup (default `1`) |

## Configuration file

`data/config.toml` is optional. Copy [`config.example.toml`](https://github.com/hessbey/teamspeak-music-bot/blob/main/config.example.toml), which
documents every key, and keep only the lines you want to change. Keys marked "file only" cannot be
changed from the dashboard.

| Section | Key | Default | Notes |
|---|---|---|---|
| `[server]` | `address` | `""` | Domain name or IP, followed by `:port` if it is not 9987 |
| | `password` | `""` | Server password |
| | `nickname` | `"WEJDENE"` | 3 to 30 characters |
| | `channel`, `channel_password` | `""` | Channel joined on startup; empty = default channel |
| | `identity_file` | `"identity.json"` | File only; relative to the configuration folder |
| | `identity_level` | `8` | File only; identity security level (max 20) |
| `[bot]` | `language` | see note | Chat language and the dashboard's default: `"en"` or `"fr"`. When set nowhere, English for a new install and French for an install that already ran (see [Language](#language)); the result is saved in `settings.json`. The example file sets `"en"` |
| | `command_prefix` | `"!"` | 1 to 5 characters |
| | `listen_server_chat` | `false` | Also read commands from the server chat |
| | `public_messages` | `true` | `false`: never write in the channel or server chat, answer privately |
| | `announce_tracks` | `true` | Announce every new track in the channel chat |
| | `max_queue` | `1000` | 1 to 10000 |
| | `max_playlist` | `300` | Tracks added from a playlist or an album, 1 to 5000 |
| | `admins` | `[]` | TeamSpeak UIDs of the bot administrators |
| `[audio]` | `volume` | `50` | Volume on startup (0 to `max_volume`) |
| | `max_volume` | `100` | Highest volume accepted by `!volume` |
| | `bitrate_kbps` | `96` | Opus bitrate, 32 to 192 |
| | `normalize` | `false` | Even out loudness between tracks (ffmpeg `loudnorm`) |
| | `buffer_seconds` | `10` | Audio prepared in advance, 2 to 60 |
| `[video]` | `enabled` | `false` | [TeamSpeak 6 screen sharing](video.md), also available under **Video** |
| | `advertised_ip`, `public_ip` | unset, `false` | [Viewer access](video.md#enable-the-publisher) through host interfaces, a manual IPv4 address or a public IPv4 lookup |
| | `height`, `fps`, `bitrate_kbps` | `1080`, `0`, `0` | Maximum height, frame rate and target bitrate. Zero selects automatic frame rate or bitrate |
| | `codec`, `adaptive`, `hardware` | `"auto"`, `true`, `true` | [Codec selection, adaptive bitrate and hardware encoding](video.md#quality-and-encoding) |
| | `max_viewers`, `idle_seconds` | `8`, `90` | Viewer limit (1–32) and time to wait without viewers (15–900 seconds) |
| | `sponsorblock`, `skip_categories` | `false`, `["sponsor"]` | [YouTube skips](video.md#optional-filters) for `sponsor`, `selfpromo`, `intro`, `outro` and `interaction` |
| | `twitch_ad_filter` | `false` | Look for an alternative stream during Twitch ad breaks (experimental) |
| `[tools]` | `ytdlp`, `ffmpeg` | `"yt-dlp"`, `"ffmpeg"` | File only; paths of the tools |
| | `cookies_file` | `""` | YouTube cookies file, see [YouTube blocks the bot](troubleshooting.md#youtube-blocks-the-bot) |
| | `ytdlp_args` | `[]` | Extra yt-dlp options (the dashboard only accepts a safe list) |
| | `proxy` | `""` | Proxy for YouTube, e.g. `socks5://127.0.0.1:1080` |
| | `soundcloud_fallback` | `false` | Play from SoundCloud when YouTube rejects the machine |
| | `youtube_music` | `true` | Search YouTube Music first (official album versions) |
| `[spotify]` | `client_id`, `client_secret` | `""` | Optional Spotify application credentials |
| `[idle]` | `pause_when_alone` | `true` | Pause when the bot's channel is empty, resume when someone comes back |
| | `stop_when_alone_minutes` | `15` | Stop and clear the queue; `0` = never (max 1440) |
| | `return_home_minutes` | `10` | Go back to the home channel without music; `0` = never (max 1440) |
| | `away_minutes` | `10` | "Away" status without music; `0` = never (max 1440) |
| `[dashboard]` | `enabled` | `true` | File only; `false` disables the dashboard |
| | `listen` | `"0.0.0.0:8080"` | File only; listen address |
| | `password` | `""` | File only; empty = managed from the dashboard (recommended) |
| | `allowed_networks` | local networks and Tailscale | CIDR list, see [Deployment and security](deployment.md#security-model) |
| | `session_hours` | `168` | Session length, 1 to 2160 hours |
| | `trusted_proxies` | `[]` | Reverse proxies whose `X-Forwarded-For` is trusted (CIDR), see [Behind a reverse proxy](deployment.md#behind-a-reverse-proxy) |
| `[ui]` | `noel` | `false` | [Christmas theme](dashboard.md#christmas-theme) |

## Command line

`teamspeak-music-bot [-c|--config <file>]`, and `teamspeak-music-bot --version`.
