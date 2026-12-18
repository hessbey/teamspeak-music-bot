# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.14.0] - 2026-12-18

### Added

- The Video tab and TeamSpeak chat now support pause, resume, relative jumps and
  seeking on supported on-demand videos. Viewers stay in the same screen share.

### Changed

- Members in the bot's channel can start a stream, pause it and resume it. The
  starter and administrators can seek or stop it. Advanced settings keep their
  existing permissions.

## [1.13.2] - 2026-12-18

### Fixed

- Long SponsorBlock skips could freeze YouTube playback and stop the TeamSpeak
  stream after 25 seconds without audio. The bot now prepares the next section
  before the skip and seeks past the unwanted segment on both tracks.
- Audio could start before the picture on YouTube videos with SponsorBlock skips.
  The bot now sends both tracks on a shared clock and buffers about three seconds
  of encoded media.

## [1.13.1] - 2026-12-18

### Fixed

- Twitch live playback could freeze or stutter after an ad break. The experimental
  filter now keeps a working alternate stream and refreshes playlists in the
  background. Ads can still play when no suitable stream is available.
- The dashboard and private TeamSpeak replies now explain when a Twitch replay
  requires a subscription the bot does not have. The bot also accepts Twitch player
  links and older channel replay links.

## [1.13.0] - 2026-12-17

### Added

- **Video in TeamSpeak 6** (experimental). Share a YouTube, Twitch, Kick or TikTok link
  from the new **Video** page or with `!live <link>`. Open the bot's screen share in the
  channel to start watching. Music pauses for the stream and the queue is kept. Use
  `!livestop` to end the share. Video is off by default. With Docker, publish UDP ports
  50000–50031 and choose an address the viewers can reach. See the [video guide](docs/video.md).
- Automatic video quality up to 1080p at 60 fps. Viewers using the same codec share
  an encoder. The bot adjusts the bitrate when packets are lost and can use Intel
  graphics on Linux.
- **Statistics › Video** shows how many streams each member started and watched,
  time spent streaming and watching, and totals by platform. History omits video titles and links.
- Two optional filters in **Video › Advanced settings**. SponsorBlock skips selected
  parts of recorded YouTube videos for everyone and counts the time skipped. During
  Twitch ad breaks, the experimental filter looks for matching footage from the same
  channel. Ads can still play when no match is available.
- The bot name and version in the dashboard footer now open the GitHub project in a new tab.

## [1.12.1] - 2026-12-13

### Fixed

- Playlist edits now report a save failure and keep the previous data in memory.
- The dashboard reports an unreadable response even when the HTTP status indicates success.
- Starting a new queue after playback stops no longer carries over previous failures.
  Skipping the last track while paused clears the pause for the next queue.
- Playlist imports distinguish links with different ports or encoded query separators.
- The blind test leaderboard keeps players with matching scores and nicknames in a stable order.
- Karaoke respects the 2,000-line limit even when one line has several timestamps.

### Changed

- Listening statistics and blind test results read recent records from the end of each log,
  avoiding a full scan when older entries fall outside the history window.

## [1.12.0] - 2026-12-09

### Changed

- The bot no longer ties older plays to anyone by itself. Plays recorded before 1.11.0 only have
  a nickname; 1.11.0 counted them for the person using that nickname when the bot had only ever
  seen one identity with it, so someone who took the nickname of a person who had not come back
  since the update got that person's older plays. Older plays now stay a member of their own
  until an administrator merges them. After updating, members that 1.11.0 linked this way show
  apart again, their older plays marked "(older plays)" for administrators: they are listed as
  suggestions in **Settings › Statistics members**, where **Merge** (or **Merge all**) puts them
  back together. Merges already made are kept, and `people.json` and `nicknames.json` written by
  1.11.0 are read as they are. See [Statistics](docs/dashboard.md#statistics).
- The merge tools moved from the Statistics page to the new **Statistics members** section of
  Settings: merging two members, and the list of merges with **Undo**. Member cards no longer
  have a **Same person as…** button, and the **Merged members** card is gone from the Statistics
  page. When merging two members, the dialog shows what each one has played and when, so two
  members with the same nickname can be told apart.
- Up to 10,000 merges are kept (500 before), as many as the nicknames the bot remembers, so that
  every suggestion can be accepted.

### Added

- Merge suggestions in **Settings › Statistics members**: the older nicknames a single member has
  used since (in the history or on the server, identities merged together counting as one). Each
  shows when the older plays end and since when the member uses the nickname, so someone who took
  the nickname of a person who has not come back is easier to spot. Each has **Merge**, and
  **Merge all** lists them all in its confirmation; if one of them changed in the meantime,
  nothing is merged and the page asks to be reloaded. A nickname used by several identities is
  never suggested. Accepting a suggestion records an ordinary merge, undone the same way. When
  there are suggestions, administrators see one line on the Statistics page that links to them;
  nobody else sees anything new.

## [1.11.0] - 2026-12-08

### Changed

- Statistics now follow each person through nickname changes. Every play records the TeamSpeak
  identity of the requester, the listeners and whoever skipped it, next to their nickname: a
  member who changes nickname keeps their numbers, shows under their latest nickname, and their
  card lists their other nicknames. Older plays, recorded with the nickname only, count for the
  person who uses that nickname when the bot has only ever seen one identity with it. `!stats`
  counts the same way. Playlist cards show the current nickname of the person who added them. See
  [Statistics](docs/dashboard.md#statistics).
- `history.jsonl` and `blindtest.jsonl` (and their `.bak` copies) written by older versions are
  made readable by their owner only at start, since they now hold TeamSpeak identities.

### Added

- Administrators can merge two members of the statistics (**Same person as…** on a member's
  card), for nicknames the bot cannot tie to anyone by itself, and undo it from the **Merged
  members** card. Same rights as resetting the statistics; nobody else sees these controls. The
  merges are kept in `data/people.json`, and the nicknames the bot has seen in
  `data/nicknames.json` (cleared when the statistics are reset). Older nicknames merged together
  still follow their owner when they come back; a nickname merged with an identity stays with it,
  whoever takes it later. After a reset, the merges keep the names they were made under. When two
  members share a name, everyone sees which one holds the older plays of that nickname. Two
  identities merged (one person's computer and phone) share the older plays of a nickname both
  used, and count once for a track they both heard.

## [1.10.0] - 2026-12-06

### Added

- A track you do not like can be removed from its playlist while it plays: `!dislike` (or
  `!jaimepas`) in TeamSpeak, or the thumbs-down button next to **Next** on the dashboard. The
  track is skipped and taken out of the saved playlist it was played from for good: it stays out
  when the playlist is refreshed or its link imported again, and repeat does not bring it back.
  Removed tracks are listed in the playlist's track list on the dashboard, where they can be put
  back. Same rights as editing the playlist (administrators and the person who added it), from
  the bot's channel, like skipping. Older versions do not know about removed tracks: going back
  to one forgets them. See [Playlists](docs/dashboard.md#playlists).

## [1.9.2] - 2026-12-05

### Changed

- Tracks start several seconds sooner. The video information yt-dlp extracts when a link or a
  search is added is now reused to start playback, instead of reading the same video a second
  time, and seeking far into a track uses it too. While a track plays, the next one in the queue
  is prepared, so Spotify and Apple Music tracks no longer leave a silence between tracks. See
  [How fast a track starts](docs/music-sources.md#how-fast-a-track-starts).

## [1.9.1] - 2026-12-01

### Changed

- The Docker Compose service and container are now called `teamspeak-music-bot` (formerly
  `musicbot` and `ts-music-bot`), like the project.

## [1.9.0] - 2026-12-01

### Added

- Ready-made Docker image published to `ghcr.io/hessbey/teamspeak-music-bot` after every
  successful build of `main` (`latest`) and of each version tag, so installing and updating need
  no compilation.
- English and French: the bot and the dashboard speak both languages, English by default.
  The bot language (chat replies and announcements) is set in **Settings › Chat and commands ›
  Bot language** or with `bot.language` in `config.toml`. An install that existed before this
  setting keeps French. Each dashboard visitor can switch between EN and FR in the header; the
  dashboard's answers follow the visitor's language. Dates, numbers, durations and plurals are
  formatted for each language. See [Language](docs/configuration.md#language).
- `!login` is now the main name of the login code command (`!connexion` and `!code` still work);
  `!loop` also accepts `none` and `!playlist` also accepts `random`; help and usage messages show
  the English arguments (`off|track|queue`, `shuffle`), and every French argument still works.
- Documentation website built from [`docs/`](docs) with GitHub Pages:
  <https://hessbey.github.io/teamspeak-music-bot/>.

### Changed

- The project is now called TeamSpeak Music Bot and the repository moves to
  `hessbey/teamspeak-music-bot` (the old address redirects there). The Docker image is now
  `ghcr.io/hessbey/teamspeak-music-bot`, formerly `ghcr.io/hessbey/ts-music`: in an existing
  Docker Compose install, run `git pull`, then `docker compose pull` and `docker compose up -d`,
  since `docker-compose.yml` now points to the new image. The `data/` folder, the Compose service
  and container names, the settings files and the environment variables are unchanged.
- The binary is renamed from `ts-music-bot` to `teamspeak-music-bot`, and the systemd unit from
  `deploy/ts-music-bot.service` to `deploy/teamspeak-music-bot.service` (installed in
  `/opt/teamspeak-music-bot`, formerly `/opt/ts-music-bot`). For an install without Docker, stop
  and disable the old unit, move `/opt/ts-music-bot` to `/opt/teamspeak-music-bot` with its data
  files, put the new binary there, recreate the yt-dlp venv and install the new unit: see
  [Automatic startup with systemd](docs/deployment.md#automatic-startup-with-systemd).
- The settings page moves from `/reglages` to `/settings`; `/reglages` redirects there.
- The minimum supported Rust version is now 1.95 (required by `parking_lot` 0.13).
- Dashboard tooling: ESLint 10 and TypeScript 7 for `npm run typecheck`; the TypeScript 6 API
  stays installed for typescript-eslint and the Next.js build.
- Dependencies: axum 0.8, reqwest 0.13, toml 1, base64 0.23, sha2 0.11, rand 0.10, argon2 0.6
  (existing dashboard password hashes keep working) and parking_lot 0.13. `config.toml` now
  also accepts TOML 1.1 syntax. The English details at the end of some error messages are
  worded differently (configuration syntax errors, invalid query strings in the web API,
  network errors).
- Docker image: based on Ubuntu 26.04 (ffmpeg 8, Python 3.14) with Deno 2.9.8; the dashboard is
  built with Node.js 26.
- Documentation: the README now covers installation and the essentials; the detailed guides
  (commands, dashboard, configuration, deployment, blind test, music sources, troubleshooting)
  are in [`docs/`](docs), and the French README is a short summary.

## [1.8.0] - 2026-11-30

First public release.

### Added

- TeamSpeak 3 and TeamSpeak 6 support, including servers with TeamSpeak 5/6 license chains and
  keys with leading zero bytes (patched `tsproto` and `tsproto-types` crates).
- Playback from YouTube, YouTube Music, SoundCloud and any site supported by yt-dlp; Spotify and
  Apple Music tracks, albums and playlists played through their YouTube Music or YouTube
  equivalent.
- Full Spotify playlists and albums without an account or credentials; optional Spotify
  application credentials for ISRC-based matching.
- Queue with gapless transitions, volume, shuffle, repeat, optional loudness normalisation and
  seeking.
- Chat commands in the channel chat or by private message, with French aliases, per-user rate
  limits, an administrator list and a rule that music commands require being in the bot's
  channel.
- Web dashboard (Next.js static export embedded in the binary) in a medieval pixel-art style with
  an optional pixelated 3D scene: playback, queue with drag and drop, channels, playlists,
  statistics and every setting.
- Dashboard login with a 6-digit code sent through TeamSpeak, alongside the administrator
  password; three roles (member, bot administrator, administrator password) with a permission
  matrix shared with the chat commands.
- Synchronised karaoke lyrics from LRCLIB; clicking a line seeks to it.
- Playlist library: import from YouTube, Spotify and Apple Music, refresh, rename, delete;
  members can add playlists within per-member limits.
- Listening statistics: top tracks, activity by day and hour, member leaderboard with listening
  time that ignores people who are away, muted or who muted the bot for themselves.
- Blind test: games on library playlists with a lobby, typed answers matched against title,
  artist and featured artists, speed-based scoring and an all-time hall of fame.
- Automation: pause when the channel is empty, stop after a delay, return to the home channel,
  away status.
- Christmas theme for the whole dashboard, switched by administrators for everyone.
- Configuration from the dashboard, `config.toml` or environment variables, with settings
  safeguards and locked fields.
- Security: Argon2id password hashing, login lockouts, network allow list, trusted reverse
  proxies, strict Content Security Policy and security headers.
- Docker image and Docker Compose file, systemd unit for installations without Docker, and an
  end-to-end test scenario against a TeamSpeak 6 server.

[Unreleased]: https://github.com/hessbey/teamspeak-music-bot/compare/v1.14.0...HEAD
[1.14.0]: https://github.com/hessbey/teamspeak-music-bot/compare/v1.13.2...v1.14.0
[1.13.2]: https://github.com/hessbey/teamspeak-music-bot/compare/v1.13.1...v1.13.2
[1.13.1]: https://github.com/hessbey/teamspeak-music-bot/compare/v1.13.0...v1.13.1
[1.13.0]: https://github.com/hessbey/teamspeak-music-bot/compare/v1.12.1...v1.13.0
[1.12.1]: https://github.com/hessbey/teamspeak-music-bot/compare/v1.12.0...v1.12.1
[1.12.0]: https://github.com/hessbey/teamspeak-music-bot/compare/v1.11.0...v1.12.0
[1.11.0]: https://github.com/hessbey/teamspeak-music-bot/compare/v1.10.0...v1.11.0
[1.10.0]: https://github.com/hessbey/teamspeak-music-bot/compare/v1.9.2...v1.10.0
[1.9.2]: https://github.com/hessbey/teamspeak-music-bot/compare/v1.9.1...v1.9.2
[1.9.1]: https://github.com/hessbey/teamspeak-music-bot/compare/v1.9.0...v1.9.1
[1.9.0]: https://github.com/hessbey/teamspeak-music-bot/releases/tag/v1.9.0
[1.8.0]: https://github.com/hessbey/teamspeak-music-bot/commit/3859145828462fc1ce0c4c53e8f2e687c0c11dc5
