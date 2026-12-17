**A self-hosted music bot for TeamSpeak 6 and TeamSpeak 3.** Paste a YouTube, Spotify or Apple
Music link in the TeamSpeak chat and the bot plays it in your channel. Members control it from the
chat or from a pixel-art web dashboard, with a playlist library, listening statistics, karaoke
lyrics and a built-in blind test. Free and open source (MIT), in English and French.

[Source code on GitHub](https://github.com/hessbey/teamspeak-music-bot) ·
[Latest release](https://github.com/hessbey/teamspeak-music-bot/releases/latest) ·
[Quick start](#quick-start) ·
[Version française](https://github.com/hessbey/teamspeak-music-bot/blob/main/README.fr.md)

![TeamSpeak Music Bot web dashboard: the track currently playing](images/screenshot-music.jpg)

## Features

- **TeamSpeak 6 and TeamSpeak 3**: the bot joins your server as a regular client, no server
  plugin needed.
- **Music sources**: YouTube, YouTube Music, Spotify, Apple Music, SoundCloud and anything
  [yt-dlp](https://github.com/yt-dlp/yt-dlp) can read; tracks, albums and playlists. Public
  Spotify playlists are read without an account.
- **Playback**: queue with drag and drop, gapless transitions, volume, shuffle, repeat, optional
  loudness normalisation.
- **Karaoke lyrics**: the line being sung follows the music; click a line to jump to it.
- **Playlist library**: import YouTube, Spotify, Apple Music and SoundCloud playlists and replay
  them in one click, from the dashboard or with `!playlist`.
- **[Video in TeamSpeak 6](video.md)** (experimental). Watch YouTube, Twitch, Kick or TikTok
  together in the bot's screen share.
- **Listening statistics**: top tracks, activity by day and hour, member leaderboard.
- **Blind test**: music quiz games on library playlists, answers typed on the website, all-time
  hall of fame.
- **Web dashboard**: medieval pixel-art style; members log in with a code the bot sends them in
  TeamSpeak, administrators with a password.
- **Automation**: pause when the channel is empty, stop after a delay, go back to the home
  channel.
- **English and French**: the bot's chat replies and the dashboard, each visitor picks a language.
- **Self-hosted**: ready-made Docker image, configured entirely from the dashboard.

## Screenshots

![Playlist library](images/screenshot-playlists.jpg)

![Statistics: member leaderboard](images/screenshot-stats.jpg)

## Quick start

You need a machine that stays on (NAS, mini PC, Raspberry Pi 4/5, server) with
[Docker](https://docs.docker.com/get-docker/) and Git, and a TeamSpeak 3 or TeamSpeak 6 server.

```bash
git clone https://github.com/hessbey/teamspeak-music-bot.git
cd teamspeak-music-bot
docker compose up -d
docker compose logs teamspeak-music-bot | grep "Initial dashboard password"
```

Open `http://<machine-ip>:8080`, log in with that password, enter the TeamSpeak server address in
**Settings**, and the bot joins. Then type `!play <link or search>` in its channel. The
[README](https://github.com/hessbey/teamspeak-music-bot/blob/main/README.md#quick-start) has every
step, including ARM machines and choosing the administrators.

## Documentation

- [Chat commands](commands.md): every command and alias, and who may use them.
- [Video in TeamSpeak 6](video.md) covers setup, supported links, quality and filters.
- [Dashboard](dashboard.md): logging in, permissions, playlists, statistics, listening time,
  Christmas theme.
- [Blind test](blind-test.md): starting a game, answers, scoring and the hall of fame.
- [Configuration](configuration.md): data folder, administrators, TeamSpeak permissions, language,
  environment variables, configuration file.
- [Deployment and security](deployment.md): security model, port publishing, reverse proxy,
  running without Docker, systemd.
- [Where the music comes from](music-sources.md): YouTube, Spotify, Apple Music, SoundCloud,
  lyrics, disclaimer.
- [Troubleshooting](troubleshooting.md): YouTube blocking the bot and other common problems.

## Source code, issues and contributions

The bot is written in Rust and the dashboard in TypeScript (Next.js). The source code, releases,
issues and the contribution guide are on
[GitHub](https://github.com/hessbey/teamspeak-music-bot). Notable changes are listed in the
[changelog](https://github.com/hessbey/teamspeak-music-bot/blob/main/CHANGELOG.md).
