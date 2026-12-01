<div align="center">

# WEJDENE

**A music bot for TeamSpeak 3 and TeamSpeak 6, with a web dashboard**

<sub>ts-music: WEJDENE is the bot's default nickname</sub>

Paste a YouTube, Spotify or Apple Music link in the chat and the bot plays it in your channel.<br>
Everything can be controlled from TeamSpeak or from a pixel-art web dashboard.

[![CI](https://github.com/hessbey/ts-music/actions/workflows/ci.yml/badge.svg)](https://github.com/hessbey/ts-music/actions/workflows/ci.yml)
![TeamSpeak 3 | 6](https://img.shields.io/badge/TeamSpeak-3%20%7C%206-2580c3)
![Docker](https://img.shields.io/badge/Docker-Compose-2496ed?logo=docker&logoColor=white)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

**English** · [Français](README.fr.md)

[Quick start](#quick-start) · [Commands](#chat-commands) · [Dashboard](#dashboard) · [Blind test](#blind-test) · [Configuration](#configuration) · [Troubleshooting](#troubleshooting) · [Development](#development)

<img src="docs/images/screenshot-music.jpg" alt="Dashboard: the track currently playing" width="100%">

</div>

> [!NOTE]
> The bot speaks French: its chat replies and the whole dashboard are in French. This README
> quotes the French labels as they appear on screen, for example **Réglages** (Settings), with an
> English gloss where it helps.

## Contents

- [Features](#features)
- [Requirements](#requirements)
- [Quick start](#quick-start)
- [Chat commands](#chat-commands)
- [Dashboard](#dashboard)
- [Blind test](#blind-test)
- [Playlists and statistics](#playlists-and-statistics)
- [Configuration](#configuration)
- [Security](#security)
- [Where the music comes from](#where-the-music-comes-from)
- [Updating](#updating)
- [Troubleshooting](#troubleshooting)
- [Running without Docker](#running-without-docker)
- [Development](#development)
- [Contributing](#contributing)
- [License and third-party software](#license-and-third-party-software)

## Features

- **Sources**: YouTube and YouTube Music (videos, playlists, search), Spotify and Apple Music
  (tracks, albums, playlists), SoundCloud and anything else [yt-dlp](https://github.com/yt-dlp/yt-dlp)
  can read.
- **Playback**: queue, gapless transitions, volume, shuffle, repeat, optional loudness
  normalisation.
- **Karaoke lyrics**: the line being sung follows the music on the dashboard; click a line to
  jump to it.
- **Library**: import YouTube, Spotify, Apple Music and SoundCloud playlists and replay them in one
  click.
- **Statistics**: most played tracks, activity by day and hour, and a member leaderboard (who
  listens the longest, who adds the most music, who skips the most).
- **Blind test**: games started from the dashboard on library playlists, answers typed on the
  website, points based on speed and an all-time leaderboard.
- **Pixel-art web dashboard**: playback, queue, playlists, statistics and every setting. Members
  log in with a code the bot sends them in TeamSpeak; the password remains the administrator
  access.
- **Automation**: pause when the channel is empty, stop after a delay, go back to the home
  channel.
- **Quiet mode**: messages in the public chat can be turned off; the bot then answers privately.
- **Christmas theme**: optional seasonal decoration for the whole dashboard.

## Requirements

- A machine that stays on: a NAS, a mini PC, a Raspberry Pi 4/5 running a 64-bit OS, or a
  server.
- [Docker](https://docs.docker.com/get-docker/) with Docker Compose v2 (the `docker compose`
  command) and [Git](https://git-scm.com/downloads). On some NAS systems, `docker` commands need
  `sudo`.
- A TeamSpeak 3 or TeamSpeak 6 server the bot can join.

> [!TIP]
> YouTube often blocks rented servers (VPS). The bot works best on a machine at home (NAS, mini
> PC). See [YouTube blocks the bot](#youtube-blocks-the-bot).

## Quick start

**1. Start the bot**

```bash
git clone https://github.com/hessbey/ts-music.git
cd ts-music
docker compose up -d
```

This downloads the ready-made image (`ghcr.io/hessbey/ts-music`, Linux x86-64), so there is
nothing to compile. To build it from source instead, use `docker compose up -d --build` (10 to 30
minutes the first time).

**2. Get the dashboard password**

Wait one or two minutes after startup (the container updates yt-dlp first), then:

```bash
docker compose logs musicbot | grep "Initial dashboard password"
```

The password can also be read with `sudo cat data/dashboard-initial-password.txt` until it is
changed.

**3. Connect the bot to TeamSpeak**

Open `http://<machine-ip>:8080`, log in, then in **Réglages** (Settings):

- **Serveur TeamSpeak** (TeamSpeak server): the server address (and its password, if it has
  one), and optionally the channel to join;
- **Mot de passe** (Password): replace the initial password.

The bot joins the server as soon as the settings are saved, in the default channel (or the one
set in **Canal à rejoindre**). Join that channel and type in its chat:

```
!play https://www.youtube.com/watch?v=dQw4w9WgXcQ
```

**4. Choose the administrators**

By default, every TeamSpeak user may use every chat command. Each administrator sends `!uid` to
the bot, then their identifiers go in **Réglages › Chat et commandes › Administrateurs**. See
[Administrators](#administrators).

## Chat commands

Type them in the chat of the bot's channel, or in a private message to the bot (the `!` is
optional there, and a bare link is played directly). The prefix `!` can be changed in the
settings. Most commands also accept French aliases (`!joue`, `!suivant`, `!aide`…).

| Command | Effect |
|---|---|
| `!play <link or search>` | Plays, or adds to the queue. Without an argument: resumes playback |
| `!playnext <link or search>` | Adds to the front of the queue |
| `!skip [n]` | Skips to the next track, or skips *n* tracks |
| `!pause` · `!resume` | Pauses · resumes |
| `!queue` · `!np` | Shows the queue · the current track |
| `!shuffle` · `!loop [off\|titre\|file]` | Shuffles the queue · sets repeat (off, track, queue) |
| `!remove <n>` | Removes track number *n* from the queue |
| `!lyrics [artist - title]` | Sends the lyrics as a private message |
| `!playlists` · `!playlist <number or name> [mélange]` | Lists saved playlists · adds one to the queue (optionally shuffled) |
| `!stats` | Statistics for the last 30 days |
| `!stop` · `!clear` | Stops and clears the queue · clears the queue ¹ |
| `!volume [0-100\|+10\|-10]` | Shows or sets the volume ¹ |
| `!join` | Brings the bot to your channel ¹ |
| `!import <links…>` | Imports playlists into the library ² |
| `!uid` | Shows your TeamSpeak identifier |
| `!connexion` | Sends a dashboard login code (private message to the bot only) |
| `!help` | Lists the commands |

¹ Reserved for administrators when an administrator list is set (see
[Administrators](#administrators)). Skipping several tracks at once (`!skip 3`) is also reserved for administrators.<br>
² Open to everyone, from any channel (at most 5 links at a time for a member). A link that was
already imported only updates its playlist for administrators and for the person who added it
(see [Permissions](#permissions)).

Commands that act on the music (`!play`, `!playnext`, `!skip`, `!pause`, `!resume`, `!stop`,
`!clear`, `!shuffle`, `!remove`, `!loop`, `!playlist`, `!volume <n>`, and a link pasted in a
private message) require being in the bot's channel, administrators included. The others work
from any channel. During a [blind test](#blind-test), music commands (except `!volume`) and
`!join` are refused, and `!np`, `!queue` and `!lyrics` reveal nothing about the track playing.

## Dashboard

Available on port **8080**, from a computer or a phone on the local network.

| Page | Contents |
|---|---|
| **Musique** (Music) | Current track, controls, volume, queue (drag and drop), channels, karaoke lyrics |
| **Playlists** | Import one or more links, library, playback, refresh |
| **Blind test** | Start a game, lobby, answers, live scoreboard, podium |
| **Statistiques** (Statistics) | Key figures, listening by day and by hour, top charts, members, blind test hall of fame, recent plays |
| **Réglages** (Settings) | Server, chat and commands, audio, automation, sources, Spotify, access, password, seasonal decoration, animations, danger zone |

<p>
  <img src="docs/images/screenshot-playlists.jpg" alt="Playlists page" width="49%">
  <img src="docs/images/screenshot-stats.jpg" alt="Statistics page: member leaderboard" width="49%">
</p>

In karaoke mode, clicking a line of the lyrics (or pressing Enter on the line selected with the
keyboard) moves playback to that line, without resuming playback if paused. It needs the same rights as
pausing, and is not available during a blind test or on live streams.

Animations are on by default; the button at the top right reduces or disables them.

### Logging in

The login page offers two methods:

- **Through TeamSpeak**: type your TeamSpeak nickname (connected nicknames are suggested), then
  the 6-digit code the bot sends you as a private message. The code is valid for 5 minutes, for
  a single login, with 3 attempts. If it does not arrive, send `!connexion` to the bot in a
  private message, then choose « J'ai reçu un code par !connexion ».
- **Administrator password**: full access, including the settings and the dashboard password.
  It also works when the bot is not connected to TeamSpeak.

A TeamSpeak session follows the person's identity, not their nickname. It ends about fifteen
seconds after they leave the server, or after one minute if the bot can no longer check their
presence (bot disconnected).

> [!NOTE]
> Exposing the dashboard to the Internet makes the connected nicknames visible on the login page.

### Permissions

There are three roles. Click your name at the top of the dashboard to see yours (with your
TeamSpeak identifier and a button to copy it):

- **Member**: anyone logged in through TeamSpeak who is not an administrator.
- **Bot administrator**: someone whose identifier is listed in
  **Réglages › Chat et commandes › Administrateurs** (see [Administrators](#administrators)).
- **Administrator password**: logged in with the dashboard password.

| Action | Member | Bot administrator | Administrator password |
|---|---|---|---|
| See playback, the queue, playlists, statistics, lyrics | ✓ | ✓ | ✓ |
| Play, pause, skip, seek, shuffle, reorder the queue, add a playlist to the queue | ✓ ¹ | ✓ ¹ | ✓ |
| Start a blind test, play in it | ✓ ¹ | ✓ ¹ | ✓ |
| Stop, clear the queue, set the volume, replace the queue with a playlist | | ✓ ¹ | ✓ |
| Bring the bot over | | to their own channel | to any channel |
| Add playlists to the library (import links, save the queue) | ✓ ³ | ✓ | ✓ |
| Refresh, rename, delete a playlist | the ones they added | ✓ | ✓ |
| Bot settings (server, chat, audio, automation, sources, access, Christmas theme) | | ✓ ² | ✓ |
| Reset the statistics and the blind test leaderboard | | ✓ ² | ✓ |
| Change the dashboard password | | | ✓ |

¹ From the bot's channel in TeamSpeak, like the chat commands. Outside the channel, the
dashboard stays available read-only.<br>
² An administrator cannot remove their own identifier from the administrator list (only the
password can). The settings safeguards apply to everyone: you cannot remove your own address from
the allowed networks, and fields forced by an environment variable cannot be changed.<br>
³ From any channel, like `!import`: adding a playlist does not touch the music. For a member: at
most 5 links per import, one member import at a time (administrator imports are not limited),
at most 20 playlists in their name, and the last 20 slots of the library (200 playlists) are kept
for administrators.

The bot remembers who added each playlist (« Ajoutée par … » on its card). Playlists added before
it remembered this, or with the administrator password, can only be changed by administrators.

When the administrator list is **empty**, everyone has the "Bot administrator" rights for music
and playlists, but not for the settings or the resets: log in once with the administrator
password and add the identifiers in **Réglages › Chat et commandes › Administrateurs**.

### Christmas theme

**Réglages › Décor de saison › Thème de Noël** dresses up the whole dashboard for the holidays:
falling snow, string lights under the header, holly next to the titles, snow on the cards, a
decorated village and turntable, red, fir green and gold colours. The choice applies to
everyone, login page included: as soon as it changes, every open page switches without reloading,
within a second (half a minute at most on the login page). Snow falls behind cards and text, never
over them. The theme is off by default and never turns on by itself. Only the administrator
password and the bot administrators can change it; members see the switch greyed out. Snow
follows the animation setting: it falls with full animations, slower and sparser with reduced
animations, and stays still when animations are off.

### Listening time

<details>
<summary>How the statistics decide who is listening</summary>

A member's listening time is the music actually played (pauses excluded) while they are in the
bot's channel, with their sound on, not marked away, and while the bot is allowed to speak. A
muted microphone does not prevent listening.

Muting the bot for oneself only is not reported to the bot. While it plays, the bot asks the
server, about every 5 seconds, how much audio each client receives, and does not count anyone who
receives less than half of it, once the voice of the other people in the channel (which the bot
receives too) is set aside. When someone talks almost non-stop, the bot cannot decide and keeps
its last decision: a mute that starts at that moment is only noticed once that person stops
talking. This requires the server to let the bot read client connection information (see
[Recommended TeamSpeak permissions](#recommended-teamspeak-permissions)); otherwise that time
still counts. Only lowering the bot's volume in one's own client remains invisible.

The listener count stored in the history and the « avec … » (with …) list on the Music page
follow the same rule.

</details>

## Blind test

On the **Blind test** page of the dashboard, choose one or more library playlists, the number of
rounds (10 by default), their length (30 seconds) and the lobby duration (2 minutes, so that
others have time to open the website). The bot announces the game in its channel and everyone
joins with the nickname of their choice. The person who started the game can begin early with
**C'est parti**.

Each round, the bot plays an excerpt taken at random from a track (neither the intro nor the
ending). Players must find the **title**, the **artist** and any **featured artists**: the slots to
find are shown, and everything is typed into a single field, in any order ("daft punk get lucky"
finds both the artist and the title). Capitals, accents and small typos are accepted, but artist
names must be complete ("Pharrell" is not enough for "Pharrell Williams"). The answer is shown at
the end of the round.

Points: 100 for the title, 80 for the artist, 80 shared between the featured artists. The value
drops to half by the end of the round, and a bonus rewards the fastest players when several play
against each other. The hall of fame (**Statistiques** page) only counts games with two players or
more; solo games are listed separately, and a game where nobody scored gives no win and no podium.

The person who started the game, the administrators and a password session can skip a round or
stop the game; if the starter is away for more than one minute, any player present can.

During a game:

- the current track and the queue are hidden everywhere; the queue is set aside and resumes
  where it stopped once the game is over;
- music commands are refused in TeamSpeak and on the dashboard; the volume and the automatic
  behaviours can still be changed;
- a playlist used by the game cannot be viewed, deleted, re-imported (dashboard, `!import`) or
  refreshed, and lyrics are not available.

The game stops by itself if a change of server settings forces a reconnection, if the bot is
disconnected for more than 10 seconds, if its channel stays empty for 30 seconds, if nobody plays
for 2 rounds, or if 5 tracks in a row cannot be played.

## Playlists and statistics

- **Library**: up to 200 playlists, 5000 tracks each. A `youtube.com/watch?v=…&list=…` link imports
  the whole playlist from the **Playlists** page or with `!import`; with `!play`, only the video is
  played. A playlist can be refreshed from its card; a list that could only be read partly never
  replaces a longer list already saved.
- **Statistics**: every play is appended to `data/history.jsonl`; the dashboard and `!stats`
  compute the figures on demand. Statistics can be reset from **Réglages › Zone dangereuse** (a
  copy is kept as `history.jsonl.bak`), and the blind test hall of fame from the **Statistiques**
  page (a copy is kept as `blindtest.jsonl.bak`).

## Configuration

Everything is set from the dashboard, on the **Réglages** page. No file needs editing.

Precedence: environment variables, then the dashboard (`data/settings.json`), then
`data/config.toml` (optional, see [`config.example.toml`](config.example.toml)). A value forced by
an environment variable is locked in the dashboard.

### Data folder

The `data/` folder holds the whole state of the bot. Keep it when updating.

| File | Contents |
|---|---|
| `config.toml` | Optional base configuration (see below) |
| `settings.json` | Settings saved from the dashboard (may contain the server and Spotify passwords; created readable by its owner only) |
| `identity.json` | The bot's TeamSpeak identity (keeps its UID, and therefore its groups and permissions) |
| `library.json` | Imported playlists (an unreadable file is copied to `library.json.bak`) |
| `history.jsonl` | Listening history, source of the statistics (copied to `history.jsonl.bak` on reset) |
| `blindtest.jsonl` | Blind test games, source of the hall of fame (copied to `blindtest.jsonl.bak` on reset) |
| `tmp/` | Blind test temporary files, emptied on startup |
| `dashboard-initial-password.txt` | Initial password, deleted as soon as it is changed |

### Administrators

By default, everyone can use every command. To reserve the sensitive commands, each
administrator gets their identifier (by sending `!uid` to the bot, or by clicking their name at
the top of the dashboard), then the identifiers are added, one per line, in
**Réglages › Chat et commandes › Administrateurs** (surrounding spaces are ignored). The same
rights apply on the dashboard with the TeamSpeak login, and listed administrators can also open
the settings there (see [Permissions](#permissions)).

### Recommended TeamSpeak permissions

Create a server group for the bot with:

- enough `i_client_talk_power` to talk in its channel;
- `b_client_ignore_antiflood` = 1, to answer several commands in a row;
- enough `i_channel_subscribe_power` to subscribe to every channel: the bot does not see people in
  channels it cannot subscribe to, and they then cannot log in to the dashboard through TeamSpeak;
- the right to read client connection information (the `getconnectioninfo` command, allowed by
  default, even to guests; a TeamSpeak 6 server accepts it even from a group without any
  permission), to detect who muted the bot for themselves only. If it is missing, the bot's log
  says so once, with the missing permission reported by the server, and that time counts as
  listening.

### Environment variables

All optional. With Docker, declare them in a `docker-compose.override.yml` file next to
`docker-compose.yml` (which then stays untouched for updates), and restart with
`docker compose up -d`:

```yaml
services:
  musicbot:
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
| `SPOTIFY_CLIENT_ID`, `SPOTIFY_CLIENT_SECRET` | Spotify application credentials: optional and rarely useful (see [Spotify](#spotify)) |
| `DASHBOARD_PASSWORD` | Dashboard password (it can then no longer be changed from the dashboard) |
| `CONFIG` | Path of the configuration file (default `./config.toml`; `/data/config.toml` in the Docker image). The `-c`/`--config` option takes precedence |
| `RUST_LOG` | Log level (default `info`; `debug` also shows TeamSpeak library warnings) |
| `YTDLP_AUTO_UPDATE` | Docker image only: `0` to skip updating yt-dlp on startup (default `1`) |

### Configuration file

`data/config.toml` is optional. Copy [`config.example.toml`](config.example.toml), which documents
every key, and keep only the lines you want to change. Keys marked "file only" cannot be changed
from the dashboard.

| Section | Key | Default | Notes |
|---|---|---|---|
| `[server]` | `address` | `""` | Domain name or IP, followed by `:port` if it is not 9987 |
| | `password` | `""` | Server password |
| | `nickname` | `"WEJDENE"` | 3 to 30 characters |
| | `channel`, `channel_password` | `""` | Channel joined on startup; empty = default channel |
| | `identity_file` | `"identity.json"` | File only; relative to the configuration folder |
| | `identity_level` | `8` | File only; identity security level (max 20) |
| `[bot]` | `command_prefix` | `"!"` | 1 to 5 characters |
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
| `[tools]` | `ytdlp`, `ffmpeg` | `"yt-dlp"`, `"ffmpeg"` | File only; paths of the tools |
| | `cookies_file` | `""` | YouTube cookies file, see [YouTube blocks the bot](#youtube-blocks-the-bot) |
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
| | `allowed_networks` | local networks and Tailscale | CIDR list, see [Security](#security) |
| | `session_hours` | `168` | Session length, 1 to 2160 hours |
| | `trusted_proxies` | `[]` | Reverse proxies whose `X-Forwarded-For` is trusted (CIDR) |
| `[ui]` | `noel` | `false` | Christmas theme |

Command line: `ts-music-bot [-c|--config <file>]`, and `ts-music-bot --version`.

### Behind a reverse proxy

To publish the dashboard behind Nginx Proxy Manager, Traefik or another proxy, create a
`docker-compose.override.yml` file next to `docker-compose.yml`, replacing
`nginx-proxy-manager_default` with the actual name of the proxy's network (shown by
`docker network ls`):

```yaml
services:
  musicbot:
    networks:
      - nginx-proxy-manager_default

networks:
  nginx-proxy-manager_default:
    external: true
```

Restart with `docker compose up -d`, then point the proxy to `http://ts-music-bot:8080`. The proxy
must forward the original `Host` header and, over HTTPS, `X-Forwarded-Proto: https` (the session
cookie is then marked `Secure`). Nginx Proxy Manager, Traefik and Caddy do this by default.

Then enter the proxy's address in **Réglages › Accès au tableau de bord › Proxys de confiance**
(`dashboard.trusted_proxies`, in CIDR notation, for example the proxy's Docker network). The bot
then reads the visitor's address from `X-Forwarded-For`, and the network filter applies to it.
The proxy must append its client's address to this header (or replace it), never pass it through
unchanged: Nginx Proxy Manager, Traefik and Caddy do this by default; a hand-written nginx
configuration needs `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`. `X-Real-IP` is
not read: behind a proxy that only sets that header, a visitor could choose their address by
sending their own `X-Forwarded-For`.

> [!NOTE]
> Without this setting, the bot sees the proxy's address instead of the visitors': every limit
> (password, TeamSpeak codes, nickname suggestions) then targets the proxy's address, and so all
> visitors at once. If the dashboard can be reached from the Internet, protect it at the proxy
> level too (access list, VPN).

## Security

- A dashboard password is always required (any password you choose, no imposed rules). It is
  stored as an Argon2id hash. On first start, a random password is generated and saved in
  `data/dashboard-initial-password.txt`; it is printed in the log at every start until you change
  it and stays in the container logs until they rotate, so change it at first login.
- After 5 failed attempts within 15 minutes, the address is locked until those 15 minutes are
  over.
- TeamSpeak login codes: 6 digits, valid for 5 minutes, 3 attempts, only sent to someone
  connected to the server. Wrong codes lock the address (5 in 15 minutes), then the code login of
  the targeted person, who is warned privately and can still use `!connexion`.
- Access is limited by default to local networks and Tailscale (`100.64.0.0/10`). For remote
  access, a VPN is better than opening port 8080 to the Internet.
- Passwords (server, Spotify) are never sent back to the browser.

> [!WARNING]
> `allowed_networks` is a second layer behind the password, not a firewall. With the default
> `docker-compose.yml`, Docker publishes port 8080 on every interface, and connections relayed by
> Docker (IPv6 clients in particular) can reach the container with the Docker gateway as source
> address, which belongs to the allowed `172.16.0.0/12` range. Docker's published ports also
> bypass firewalls such as ufw. On a machine reachable from the Internet, publish the port on a
> specific address only, for example `"127.0.0.1:8080:8080"` behind a reverse proxy, or the LAN or
> Tailscale address of the machine. Do it in `docker-compose.override.yml`, so that updates keep
> working (`!override` replaces the list instead of adding to it; Docker Compose 2.24 or newer):
>
> ```yaml
> services:
>   musicbot:
>     ports: !override
>       - "127.0.0.1:8080:8080"
> ```

Anyone allowed to queue music can make the bot open any `http(s)` link through yt-dlp, including
addresses on the bot's local network. Only give the bot to people you trust, and keep it on a
network where that is acceptable.

To report a vulnerability, see [SECURITY.md](SECURITY.md).

## Where the music comes from

- **YouTube and YouTube Music**: playback goes through [yt-dlp](https://github.com/yt-dlp/yt-dlp),
  which downloads the audio stream, decoded by [ffmpeg](https://ffmpeg.org) and encoded to Opus for
  TeamSpeak. yt-dlp needs [Deno](https://deno.com) for YouTube (included in the Docker image) and is
  updated on every container start, since YouTube changes often.
- **Spotify and Apple Music** do not allow streaming their audio. The bot only reads public
  metadata (title, artist, duration) and plays the official version found on YouTube Music (same
  duration), otherwise the best match on YouTube.
- **SoundCloud and other sites** supported by yt-dlp are played directly. With
  `soundcloud_fallback` (off by default), tracks are looked up on SoundCloud when YouTube rejects
  the machine.
- **Lyrics** come from [LRCLIB](https://lrclib.net), a free service that needs no account.

### Spotify

Spotify playlists and albums are read in full, without an account or credentials, the way
Spotify's web player shows them to a visitor who is not logged in: the bot reads the public embed
page, then the rest of the list page by page through the web player's internal endpoints. Only
tracks removed from Spotify and podcast episodes are left out (local files are looked up by title
and artist). Above 5000 tracks, the rest of a playlist is not imported.

The `SPOTIFY_CLIENT_ID` / `SPOTIFY_CLIENT_SECRET` credentials of a Spotify application
([developer.spotify.com](https://developer.spotify.com/dashboard)) are optional and rarely
useful. They are used first for tracks and albums (ISRC codes give a better match on YouTube
Music), and as a last resort for playlists: Spotify limits them to the playlists of the
application's owner, with a Premium account.

### Disclaimer

This project is not affiliated with, endorsed by or sponsored by TeamSpeak Systems, Spotify,
Apple, Google/YouTube or SoundCloud; all trademarks belong to their owners. The Spotify visitor
route relies on unofficial, undocumented web-player endpoints that may stop working or change at
any time. You are responsible for complying with the terms of service of the platforms you use
and with copyright law where you live, in particular for what you play to others. If you use the
YouTube cookies option, use a secondary account, at your own risk. The software is provided "as
is", without warranty of any kind (see [LICENSE](LICENSE)).

## Updating

```bash
git pull
docker compose pull
docker compose up -d
```

The `data/` folder is kept. If you build the image yourself, run `git pull` then
`docker compose up -d --build` instead. yt-dlp is also updated on every container start (disable with
`YTDLP_AUTO_UPDATE=0`).

## Troubleshooting

### YouTube blocks the bot

Message: `Sign in to confirm you're not a bot`. YouTube rejects the machine's IP address, usually a
rented server. Solutions, from the simplest to the most technical:

1. run the bot on a machine at home;
2. route YouTube through another connection with a proxy (**Réglages › YouTube et sources**);
3. provide the cookies of a secondary YouTube account: a file in Netscape format placed in
   `data/` under a `.txt` name (for example `data/cookies.txt`), then that name alone
   (`cookies.txt`) entered in **Réglages › YouTube et sources › Fichier cookies**.

### Other problems

| Problem | Solution |
|---|---|
| The bot is connected but silent | Check that it has enough talk power and is not muted in the TeamSpeak client. It also pauses when its channel is empty |
| The bot does not answer | It reads its channel chat and private messages, not the server chat, unless **Écouter le chat du serveur** is enabled (**Réglages › Chat et commandes**). Also check the prefix (`!` by default) |
| Server password refused | Fix it in **Réglages › Serveur TeamSpeak** |
| Wrong channel | Enter the exact name (case-sensitive) in **Réglages › Serveur TeamSpeak › Canal à rejoindre**; sub-channel: `Parent/Child` |
| TeamSpeak server on the same machine | Use the machine's local IP address (for example `192.168.1.20`): `127.0.0.1` is the container itself |
| `Permission denied` on `/data` | `sudo chown -R 1000:1000 data` |
| Port 8080 already in use (`port is already allocated`) | In `docker-compose.override.yml`, set `ports: !override ["8081:8080"]` under `services:` › `musicbot:` (see the [Security](#security) warning), run `docker compose up -d` again and open `http://<machine-ip>:8081` |
| Incomplete Spotify playlist (« seule une partie des titres a pu être lue ») | Spotify did not let the bot read the rest this time (the bot's log says so): try again later (refresh button on the playlist card, or import the link again). A partly read list never replaces a longer list already saved. No credentials are needed; a Spotify key only helps for your own playlists |
| Nickname not found when logging in through TeamSpeak | Be connected to the TeamSpeak server, in a channel the bot can subscribe to (see [Recommended TeamSpeak permissions](#recommended-teamspeak-permissions)); otherwise use the password |
| Dashboard is read-only | Join the bot's channel in TeamSpeak, or log in with the password |
| Settings refused to an administrator logged in through TeamSpeak | The administrator list is probably empty (everyone is then an administrator for commands, but not for the settings). Log in once with the password and add your identifier (shown by clicking your name at the top of the dashboard) in **Réglages › Chat et commandes › Administrateurs** |
| Blind test stopped: « Plus assez de titres lisibles » | YouTube is probably rejecting the machine: see [YouTube blocks the bot](#youtube-blocks-the-bot) (with the SoundCloud fallback enabled, excerpts come from SoundCloud) |
| Dashboard password lost | `docker compose down`, then `sudo sed -i '/"dashboard_password_hash"/d' data/settings.json`, then `docker compose up -d` and repeat step 2 of the [quick start](#quick-start) |

## Running without Docker

<details>
<summary>Build and run on Linux</summary>

Requirements: [Rust](https://rustup.rs) 1.95 or newer (installed with rustup),
[Node.js](https://nodejs.org) 22.18 or newer, and [Deno](https://deno.com) in the `PATH` (used by
yt-dlp for YouTube). Everything else comes from apt:

```bash
sudo apt install -y build-essential cmake pkg-config libopus-dev libssl-dev ffmpeg python3-venv
python3 -m venv .venv && .venv/bin/pip install -U "yt-dlp[default]"

(cd dashboard && npm ci && npm run build)   # dashboard, embedded into the binary
cargo build --release
mkdir -p data
PATH="$PWD/.venv/bin:$PATH" ./target/release/ts-music-bot --config data/config.toml
```

The initial dashboard password is printed in the terminal.

For automatic startup, a systemd unit for an installation in `/opt/ts-music-bot` is provided:
[`deploy/ts-music-bot.service`](deploy/ts-music-bot.service). It expects a `musicbot` user, and the
binary, a yt-dlp venv in `venv/` and `config.toml` in `/opt/ts-music-bot`; adjust the paths if you
install elsewhere.

</details>

## Development

- **Bot**: Rust (tokio, axum), TeamSpeak protocol through
  [tsclientlib](https://github.com/ReSpeak/tsclientlib) (with fixes for TeamSpeak 5/6 in
  [`patches/`](patches)), audio pipeline yt-dlp → ffmpeg → Opus.
- **Dashboard**: Next.js (Pages Router) and Three.js (pixelated 3D rendering), exported as static
  files by `npm run build`. [`build.rs`](build.rs) embeds `dashboard/out` into the binary, which
  serves it with a strict Content Security Policy. Without a built dashboard, the binary still
  compiles and serves a placeholder page.

### Project layout

```
src/                 the bot
  main.rs            entry point, command line, configuration loading
  bot/               TeamSpeak connection, main loop, chat commands, presence
  player/            queue, playback and decoding (yt-dlp → ffmpeg → Opus)
  resolve.rs         links and searches → tracks (YouTube, YouTube Music, SoundCloud…)
  spotify/           Spotify metadata (embed page, visitor route, optional API)
  apple.rs           Apple Music metadata
  lyrics.rs          synced lyrics from LRCLIB
  library.rs         playlist library (library.json)
  stats.rs           listening history and statistics (history.jsonl)
  reception.rs       detection of a per-listener mute of the bot
  blindtest/         blind test engine, excerpts, answer matching, scoring, saved games
  web/               HTTP API, sign-in, security headers and static dashboard (axum)
  access.rs          dashboard sessions, roles and permissions
  login.rs           dashboard login with a TeamSpeak code
  auth.rs            password hashing (Argon2id)
  config.rs          config.toml and environment variables
  settings.rs        settings saved from the dashboard (settings.json)
  panel_config.rs    settings editable from the dashboard, with safeguards
  identity.rs        the bot's TeamSpeak identity (identity.json)
  jsonl.rs           append-only JSON Lines files
  text.rs            BBCode and text helpers
  tslog.rs           forwards tsclientlib logs to the bot's log
dashboard/           Next.js dashboard (pages/, components/, lib/, styles/)
patches/             vendored and patched tsproto / tsproto-types crates
examples/            TeamSpeak test client used by the end-to-end scenario
deploy/              systemd unit and end-to-end test script
docker/              container entrypoint
```

### Checks

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

cd dashboard
npm ci
npm run typecheck
npm run lint
npm test
npm run build
```

The dashboard tests run TypeScript files directly with `node --test`, which needs Node.js 22.18 or
newer.

End-to-end scenario: [`deploy/e2e-blindtest.sh`](deploy/e2e-blindtest.sh) starts a TeamSpeak 6
server in Docker, generates test tracks with ffmpeg and drives the bot with a test client
([`examples/test_client.rs`](examples/test_client.rs)). Its header lists the requirements and
variables. Running it starts the official TeamSpeak 6 server image and accepts the TeamSpeak
server license on your behalf.

## Contributing

Contributions are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). Notable changes are listed in
[CHANGELOG.md](CHANGELOG.md).

## License and third-party software

The project is released under the [MIT License](LICENSE), except for:

- the vendored [`tsproto` and `tsproto-types`](patches) crates from
  [tsclientlib](https://github.com/ReSpeak/tsclientlib), which keep their upstream license
  (MIT or Apache-2.0, see [`patches/`](patches));
- the dashboard fonts (Jersey 10, Jersey 20, Jersey 25), under the SIL Open Font License, see
  [`dashboard/public/fonts/`](dashboard/public/fonts).

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for the libraries and tools the bot relies
on.
