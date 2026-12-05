# Where the music comes from

[Back to README](https://github.com/hessbey/teamspeak-music-bot/blob/main/README.md)

The bot plays YouTube and YouTube Music, Spotify and Apple Music (tracks, albums, playlists),
SoundCloud and anything else [yt-dlp](https://github.com/yt-dlp/yt-dlp) can read. This page
explains how each source is played, and what that implies.

## Sources

- **YouTube and YouTube Music** (videos, playlists, search): playback goes through
  [yt-dlp](https://github.com/yt-dlp/yt-dlp), which downloads the audio stream, decoded by
  [ffmpeg](https://ffmpeg.org) and encoded to Opus for TeamSpeak. yt-dlp needs
  [Deno](https://deno.com) for YouTube (included in the Docker image) and is updated on every
  container start, since YouTube changes often (disable with `YTDLP_AUTO_UPDATE=0`). Text
  searches look on YouTube Music first (official album versions) when `tools.youtube_music` is on,
  which is the default.
- **Spotify and Apple Music** do not allow streaming their audio. The bot only reads public
  metadata (title, artist, duration) and plays the official version found on YouTube Music (same
  duration), otherwise the best match on YouTube.
- **SoundCloud and other sites** supported by yt-dlp are played directly. With
  `soundcloud_fallback` (off by default), tracks are looked up on SoundCloud when YouTube rejects
  the machine.
- **Lyrics** come from [LRCLIB](https://lrclib.net), a free service that needs no account.

If YouTube rejects the machine, see [YouTube blocks the bot](troubleshooting.md#youtube-blocks-the-bot).

## How fast a track starts

Most of the wait before a track starts is yt-dlp reading the video page (a few seconds, more on
a small server). The bot reads each video once: the information yt-dlp extracts when a link or a
search is added is reused to start playback, and seeking far into the track uses it too. While a
track plays, the next one in the queue is prepared (Spotify and Apple Music tracks are looked up
on YouTube Music, YouTube links are read), so that it follows without a gap. This information is
kept in `data/tmp/`, readable by the bot only, for at most 30 minutes, and only for tracks added
to the queue (not for library imports). It is deleted once the track has played or left the
queue, within a few minutes when the track never reached the queue, and when the yt-dlp proxy,
cookies or arguments change. When it can no longer be used, the track is read again as usual,
which adds about half a second to that wait.

## Spotify

Spotify playlists and albums are read in full, without an account or credentials, the way
Spotify's web player shows them to a visitor who is not logged in: the bot reads the public embed
page, then the rest of the list page by page through the web player's internal endpoints. Only
tracks removed from Spotify and podcast episodes are left out (local files are looked up by title
and artist). Above 5000 tracks, the rest of a playlist is not imported.

### Optional Spotify credentials

The `SPOTIFY_CLIENT_ID` / `SPOTIFY_CLIENT_SECRET` credentials of a Spotify application
([developer.spotify.com](https://developer.spotify.com/dashboard)) are optional and rarely
useful. They are used first for tracks and albums (ISRC codes give a better match on YouTube
Music), and as a last resort for playlists: Spotify limits them to the playlists of the
application's owner, with a Premium account. They can be set in **Settings** (Spotify section),
with these [environment variables](configuration.md#environment-variables), or in `[spotify]` of the
[configuration file](configuration.md#configuration-file).

## Disclaimer

This project is not affiliated with, endorsed by or sponsored by TeamSpeak Systems, Spotify,
Apple, Google/YouTube or SoundCloud; all trademarks belong to their owners. The Spotify visitor
route relies on unofficial, undocumented web-player endpoints that may stop working or change at
any time. You are responsible for complying with the terms of service of the platforms you use
and with copyright law where you live, in particular for what you play to others. If you use the
YouTube cookies option, use a secondary account, at your own risk. The software is provided "as
is", without warranty of any kind (see [LICENSE](https://github.com/hessbey/teamspeak-music-bot/blob/main/LICENSE)).
