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

[Quick start](#quick-start) · [Commands](#chat-commands) · [Language](#language) · [Updating](#updating) · [Documentation](#documentation)

<img src="docs/images/screenshot-music.jpg" alt="Dashboard: the track currently playing" width="100%">

</div>

WEJDENE joins your TeamSpeak server and plays music in its channel: YouTube links, searches,
Spotify and Apple Music tracks, albums and playlists. Members control it from the chat or from a
web dashboard they log in to with a code the bot sends them in TeamSpeak. It keeps a playlist
library and listening statistics, and runs blind tests. It ships as a Docker image and is
configured entirely from the dashboard.

## Features

- **Sources**: YouTube, YouTube Music, Spotify, Apple Music, SoundCloud and anything
  [yt-dlp](https://github.com/yt-dlp/yt-dlp) can read.
- **Playback**: queue, gapless transitions, volume, shuffle, repeat, optional loudness normalisation.
- **Karaoke lyrics**: the line being sung follows the music; click a line to jump to it.
- **Library**: import YouTube, Spotify, Apple Music and SoundCloud playlists, replay them in one click.
- **Statistics**: top tracks, activity by day and hour, member leaderboard.
- **Blind test**: games on library playlists, answers typed on the website, all-time leaderboard.
- **Pixel-art dashboard**: members log in with a TeamSpeak code; the password stays the admin access.
- **Automation**: pause when the channel is empty, stop after a delay, go back to the home channel.
- **Quiet mode**: public chat messages can be turned off; the bot then answers privately.
- **Christmas theme**: optional seasonal decoration for the whole dashboard.
- **English and French**: the bot and the dashboard speak both; each visitor picks EN or FR in the header.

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
git clone https://github.com/hessbey/ts-music.git
cd ts-music
docker compose up -d
```

This downloads the ready-made image (`ghcr.io/hessbey/ts-music`, Linux x86-64), so there is
nothing to compile. On an ARM machine (Raspberry Pi, many NAS), build it from source instead with
`docker compose up -d --build` (10 to 30 minutes the first time, longer on slower machines).

**2. Get the dashboard password**

Wait one or two minutes after startup (the container updates yt-dlp first), then:

```bash
docker compose logs musicbot | grep "Initial dashboard password"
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
| `!skip` | Skips to the next track |
| `!pause` · `!resume` | Pauses · resumes |
| `!queue` · `!np` | Shows the queue · the current track |
| `!volume [0-100]` | Shows or sets the volume (reserved for administrators once a list is set) |
| `!playlist <number or name>` | Adds a saved playlist to the queue |
| `!login` | Sends a dashboard login code (private message only) |
| `!help` | Lists the commands |

Every command, its French aliases (`!joue`, `!suivant`, `!aide`…) and the permission rules:
[docs/commands.md](docs/commands.md).

## Language

The bot and the dashboard are in English by default and also speak French.

- **Bot**: **Settings › Chat and commands › Bot language** sets the language of its chat replies
  and announcements (or `bot.language` in `config.toml`). Commands work in both languages.
- **Dashboard**: each visitor switches between EN and FR in the header; the choice is kept in
  their browser. Until then, the dashboard follows the bot language.
- **Existing installs** keep French: an install that already had a `settings.json` or a
  `config.toml` before this setting existed starts in French, a new one in English.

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

The detailed documentation is in [`docs/`](docs):

- [Chat commands](docs/commands.md): every command and alias, and who may use them.
- [Dashboard](docs/dashboard.md): logging in, permissions, playlists, statistics, listening time, Christmas theme.
- [Blind test](docs/blind-test.md): starting a game, answers, scoring and the hall of fame.
- [Configuration](docs/configuration.md): data folder, administrators, TeamSpeak permissions, environment variables, configuration file.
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
