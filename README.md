<div align="center">

# TeamSpeak Music Bot

**A self-hosted music bot for TeamSpeak 6 and TeamSpeak 3: it plays YouTube, Spotify and Apple
Music in your channel, with a pixel-art web dashboard, playlists, listening stats and a blind test.**

[![CI](https://github.com/hessbey/teamspeak-music-bot/actions/workflows/ci.yml/badge.svg)](https://github.com/hessbey/teamspeak-music-bot/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/hessbey/teamspeak-music-bot)](https://github.com/hessbey/teamspeak-music-bot/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
[![Docker image](https://img.shields.io/badge/ghcr.io-teamspeak--music--bot-2496ed?logo=docker&logoColor=white)](https://github.com/hessbey/teamspeak-music-bot/pkgs/container/teamspeak-music-bot)
![TeamSpeak 6 | 3](https://img.shields.io/badge/TeamSpeak-6%20%7C%203-2580c3)

**English** · [Français](README.fr.md)

[Quick start](#quick-start) · [Commands](#chat-commands) · [Language](#language) · [Updating](#updating) · [Documentation](#documentation) · [Website](https://hessbey.github.io/teamspeak-music-bot/)

<img src="docs/images/screenshot-music.jpg" alt="TeamSpeak Music Bot web dashboard: the track currently playing" width="100%">

</div>

Paste a YouTube, Spotify or Apple Music link in the TeamSpeak chat and the bot plays it in your
channel. Members control it from the chat or from a web dashboard they log in to with a code the
bot sends them in TeamSpeak. It runs on your own machine from a Docker image, and everything is
configured from the dashboard. Its default nickname is WEJDENE; change it in the settings.

## Features

- **TeamSpeak 6 and TeamSpeak 3**: joins as a regular client, no server plugin needed.
- **[Video in TeamSpeak 6](docs/video.md)** (experimental). Watch YouTube, Twitch, Kick or
  TikTok together in the bot's screen share, up to 1080p at 60 fps.
- **Sources**: YouTube, YouTube Music, Spotify, Apple Music, SoundCloud and anything
  [yt-dlp](https://github.com/yt-dlp/yt-dlp) can read; tracks, albums and playlists.
- **Playback**: queue, gapless transitions, volume, shuffle, repeat, optional loudness normalisation.
- **Karaoke lyrics**: the line being sung follows the music; click a line to jump to it.
- **Library**: import YouTube, Spotify, Apple Music and SoundCloud playlists, replay them in one click.
- **Statistics**: top tracks, activity by day and hour, member leaderboard.
- **Blind test**: music quiz games on library playlists, answers typed on the website, all-time leaderboard.
- **Pixel-art dashboard**: members log in with a TeamSpeak code; the password stays the admin access.
- **Automation**: pause when the channel is empty, stop after a delay, go back to the home channel.
- **Quiet mode**: public chat messages can be turned off; the bot then answers privately.
- **Christmas theme**: optional seasonal decoration for the whole dashboard.
- **English and French**: the bot and the dashboard speak both; each visitor picks EN or FR in the header.
- **Self-hosted**: ready-made Docker image, no account or API key required, MIT licensed.

## Requirements

- A machine that stays on: a NAS, a mini PC, a Raspberry Pi 4/5 running a 64-bit OS, or a server.
- [Docker](https://docs.docker.com/get-docker/) with Docker Compose v2 (the `docker compose`
  command) and [Git](https://git-scm.com/downloads). On some NAS systems, `docker` commands need
  `sudo`.
- A TeamSpeak 3 or TeamSpeak 6 server the bot can join.

> [!TIP]
> YouTube often blocks rented servers (VPS). The bot works best on a machine at home (NAS, mini
> PC). If the bot says "YouTube is rejecting this server" or mentions `tools.proxy`,
> see [YouTube blocks the bot](docs/troubleshooting.md#youtube-blocks-the-bot)
> (proxy option `tools.proxy`, cookies, SoundCloud fallback).

> [!WARNING]
> The default `docker-compose.yml` publishes port 8080 on every interface, and Docker's published
> ports bypass firewalls such as ufw. On a machine reachable from the Internet, restrict the port
> before the first start: see
> [Restricting the published port](docs/deployment.md#restricting-the-published-port).

## Quick start

**1. Start the bot**

```bash
git clone https://github.com/hessbey/teamspeak-music-bot.git
cd teamspeak-music-bot
docker compose up -d
```

This downloads the ready-made image (`ghcr.io/hessbey/teamspeak-music-bot`, Linux x86-64), so there is
nothing to compile. On an ARM machine (Raspberry Pi, many NAS), build it from source instead with
`docker compose up -d --build` (10 to 30 minutes the first time, longer on slower machines).

**2. Get the dashboard password**

Wait one or two minutes after startup (the container updates yt-dlp first), then:

```bash
docker compose logs teamspeak-music-bot | grep "Initial dashboard password"
```

The password can also be read with `sudo cat data/dashboard-initial-password.txt` until it is
changed.

**3. Connect the bot to TeamSpeak**

Open `http://<machine-ip>:8080` from the machine's local network, or over Tailscale or a VPN:
other addresses get "Access denied from this address". On a
remote server, use an SSH tunnel (`ssh -L 8080:localhost:8080 <server>`, then open
`http://localhost:8080`); see [Deployment and security](docs/deployment.md).

Log in, then in **Settings**:

- **TeamSpeak server**: the server address (and its password, if it has one), and optionally the
  channel to join;
- **Password**: replace the initial password;
- **Chat and commands › Bot language**: English or French, for the bot's chat replies (an install
  that existed before this setting keeps French).

The bot joins the server as soon as the settings are saved, in the default channel (or the one
set in **Channel to join**). Join that channel and type in its chat:

```
!play https://www.youtube.com/watch?v=dQw4w9WgXcQ
```

**4. Choose the administrators**

By default, every TeamSpeak user may use every chat command. Each administrator sends `!uid` to
the bot, then their identifiers go in **Settings › Chat and commands › Administrators**. See
[Administrators](docs/configuration.md#administrators).

## Chat commands

Type them in the chat of the bot's channel, or in a private message to the bot (the `!` is
optional there, and a bare link is played directly). Music commands require being in the bot's
channel.

| Command | Effect |
|---|---|
| `!play <link or search>` | Plays, or adds to the queue |
| `!live <link>` · `!livestop` | Starts or stops a [YouTube, Twitch, Kick or TikTok stream in TS6](docs/video.md) (experimental, opt-in) |
| `!skip` | Skips to the next track |
| `!dislike` | Removes the current track from the saved playlist it came from, and skips it |
| `!pause` · `!resume` | Pauses · resumes |
| `!queue` · `!np` | Shows the queue · the current track |
| `!volume [0-100]` | Shows or sets the volume (reserved for administrators once a list is set) |
| `!playlist <number or name>` | Adds a saved playlist to the queue |
| `!login` | Sends a dashboard login code (private message only) |
| `!help` | Lists the commands |

Every command, its French aliases (`!joue`, `!suivant`, `!aide`…) and the permission rules:
[docs/commands.md](docs/commands.md).

### Watching a video in TeamSpeak 6

Video is off by default. Follow the [network setup](docs/video.md#enable-the-publisher)
to publish UDP ports 50000–50031 with Docker and choose the address viewers can reach.
In **Video**, select **Enable video**. Anyone in the bot's channel can start a stream
and pause or resume supported videos. The person who started the stream and bot
administrators can seek and stop it. An empty admin list gives everyone these rights.

Paste a link and select **Start stream**, or type `!live <link>` in the channel. Open
the bot's screen share in TeamSpeak to start playback. Music pauses and the queue is kept.
Use the timeline in **Video** or type `!livepause`, `!liveresume`, `!liveseek +10`,
`!liveseek -10` or `!liveseek 1:30`. Use `!livestop` to stop. **Statistics › Video** shows viewing time per member.
The [optional filters](docs/video.md#optional-filters) for YouTube and Twitch are in
**Video › Advanced settings**.

## Language

The bot and the dashboard are in English by default and also speak French.

- **Bot**: **Settings › Chat and commands › Bot language** sets the language of its chat replies
  and announcements (or `bot.language` in `config.toml`). Commands work in both languages.
- **Dashboard**: each visitor switches between EN and FR in the header; the choice is kept in
  their browser. Until then, the dashboard follows the bot language.
- **Existing installs** keep French: an install that already ran before this setting existed
  (a `config.toml`, or a `settings.json` or `identity.json` in its data folder) starts in French, a
  new one in English.

Details: [Language](docs/configuration.md#language).

## Updating

```bash
git pull
docker compose pull
docker compose up -d
```

The `data/` folder is kept. On an ARM machine, or to build the image from source, run `git pull`
then `docker compose up -d --build` instead: `docker compose pull` only fetches the x86-64 image.

## Documentation

The detailed documentation is in [`docs/`](docs), also published as a
[website](https://hessbey.github.io/teamspeak-music-bot/):

- [Chat commands](docs/commands.md): every command and alias, and who may use them.
- [Video in TeamSpeak 6](docs/video.md) covers setup, supported links, quality and filters.
- [Dashboard](docs/dashboard.md): logging in, permissions, playlists, statistics, listening time, Christmas theme.
- [Blind test](docs/blind-test.md): starting a game, answers, scoring and the hall of fame.
- [Configuration](docs/configuration.md): data folder, administrators, TeamSpeak permissions, language, environment variables, configuration file.
- [Deployment and security](docs/deployment.md): security model, port publishing, reverse proxy, running without Docker, systemd.
- [Where the music comes from](docs/music-sources.md): YouTube, Spotify, Apple Music, SoundCloud, lyrics, disclaimer.
- [Troubleshooting](docs/troubleshooting.md): YouTube blocking the bot and other common problems.

## Contributing

Contributions are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md), which also describes the project
layout and the checks. Notable changes are listed in [CHANGELOG.md](CHANGELOG.md).

## Security

To report a vulnerability, see [SECURITY.md](SECURITY.md). How the dashboard is protected and how
to expose it safely: [Deployment and security](docs/deployment.md).

## License and third-party software

The project is released under the [MIT License](LICENSE), except for:

- the vendored [`tsproto` and `tsproto-types`](patches) crates from
  [tsclientlib](https://github.com/ReSpeak/tsclientlib), which keep their upstream license
  (MIT or Apache-2.0, see [`patches/`](patches));
- the dashboard fonts (Jersey 10, Jersey 20, Jersey 25), under the SIL Open Font License, see
  [`dashboard/public/fonts/`](dashboard/public/fonts).

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for the libraries and tools the bot relies
on.
