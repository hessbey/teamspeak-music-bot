# Dashboard

[Back to README](https://github.com/hessbey/teamspeak-music-bot/blob/main/README.md)

The web dashboard controls playback, the queue, the playlist library, the statistics, the blind
test and every setting. It is in English or French: each visitor picks a language with the EN/FR
switch in the header (or on the login page), and the choice is remembered in their browser.
Until a visitor picks one, the dashboard uses the bot language (**Settings › Chat and commands ›
Bot language**). Answers from the bot (confirmations, errors) follow the visitor's language.

- [Pages](#pages)
- [Logging in](#logging-in)
- [Permissions](#permissions)
- [Playlists](#playlists)
- [Statistics](#statistics)
- [Listening time](#listening-time)
- [Christmas theme](#christmas-theme)

## Pages

The dashboard is available on port **8080**, from a computer or a phone on the local network.

| Page | Contents |
|---|---|
| **Music** | Current track, controls, volume, queue (drag and drop), channels, karaoke lyrics |
| **Video** | [TeamSpeak 6 screen share](video.md), viewers, quality, optional filters and network settings |
| **Playlists** | Import one or more links, library, playback, refresh |
| **Blind test** | Start a game, lobby, answers, live scoreboard, podium (see [Blind test](blind-test.md)) |
| **Statistics** | Key figures, listening by day and by hour, top charts, members, blind test hall of fame, recent plays |
| **Settings** (`/settings`) | Server, chat and commands, audio, automatic behaviour, sources, Spotify, access, password, seasonal decor, animations, statistics members, danger zone |

<p>
  <img src="images/screenshot-playlists.jpg" alt="Playlists page" width="49%">
  <img src="images/screenshot-stats.jpg" alt="Statistics page: member leaderboard" width="49%">
</p>

**Karaoke lyrics**: the line being sung follows the music. Clicking a line of the lyrics (or
pressing Enter on the line selected with the keyboard) moves playback to that line, without
resuming playback if paused. It needs the same rights as pausing, and is not available during a
blind test or on live streams. Lyrics come from [LRCLIB](https://lrclib.net).

**Animations** are on by default; the button at the top right reduces or disables them.

## Logging in

The login page offers two methods:

- **With TeamSpeak**: type your TeamSpeak nickname (connected nicknames are suggested), then
  the 6-digit code the bot sends you as a private message. The code is valid for 5 minutes, for
  a single login, with 3 attempts, and is only sent to someone connected to the server. If it does
  not arrive, send `!login` to the bot in a private message, then choose "I got a code with
  !login".
- **Password** (the administrator password): full access, including the settings and the dashboard password.
  It also works when the bot is not connected to TeamSpeak.

A TeamSpeak session follows the person's identity, not their nickname. It ends about fifteen
seconds after they leave the server, or after one minute if the bot can no longer check their
presence (bot disconnected). Every session lasts at most `dashboard.session_hours` (168 hours by
default).

To appear in the nickname list, a person must be in a channel the bot can subscribe to (see
[Recommended TeamSpeak permissions](configuration.md#recommended-teamspeak-permissions)).
The lockouts that protect both methods are described in
[Deployment and security](deployment.md#security-model).

> **Note:** Exposing the dashboard to the Internet makes the connected nicknames visible on the login page.

## Permissions

There are three roles. Click your name at the top of the dashboard to see yours (with your
TeamSpeak identifier and a button to copy it):

- **Member**: anyone logged in through TeamSpeak who is not an administrator.
- **Bot administrator**: someone whose identifier is listed in
  **Settings › Chat and commands › Administrators** (see
  [Administrators](configuration.md#administrators)).
- **Administrator password**: logged in with the dashboard password.

| Action | Member | Bot administrator | Administrator password |
|---|---|---|---|
| See playback, the queue, playlists, statistics, lyrics | ✓ | ✓ | ✓ |
| Play, pause, skip, seek, shuffle, reorder the queue, add a playlist to the queue | ✓ ¹ | ✓ ¹ | ✓ |
| Start a blind test, play in it | ✓ ¹ | ✓ ¹ | ✓ |
| Stop, clear the queue, set the volume, replace the queue with a playlist | | ✓ ¹ | ✓ |
| Start a video stream, pause or resume supported videos | ✓ ¹ | ✓ ¹ | ✓ |
| Seek or stop a video stream | their own stream ¹ | ✓ ¹ | ✓ |
| Enable video or change advanced video settings | | ✓ | ✓ |
| Bring the bot over | | to their own channel | to any channel |
| Add playlists to the library (import links, save the queue) | ✓ ³ | ✓ | ✓ |
| Refresh, rename, delete a playlist | the ones they added | ✓ | ✓ |
| Remove the playing track from its playlist, put a removed track back | the ones they added ⁴ | ✓ ⁴ | ✓ |
| Bot settings (server, chat, audio, automation, sources, access, Christmas theme) | | ✓ ² | ✓ |
| Reset the statistics and the blind test leaderboard | | ✓ ² | ✓ |
| Merge members in the statistics (**Settings › Statistics members**) | | ✓ ² | ✓ |
| Change the dashboard password | | | ✓ |

¹ From the bot's channel in TeamSpeak, like the [chat commands](commands.md#who-may-use-which-command).
Outside the channel, the dashboard stays available read-only.<br>
² An administrator cannot remove their own identifier from the administrator list (only the
password can). The settings safeguards apply to everyone: you cannot remove your own address from
the allowed networks, and fields forced by an environment variable cannot be changed.<br>
³ From any channel, like `!import`: adding a playlist does not touch the music. For a member: at
most 5 links per import, one member import at a time (administrator imports are not limited),
at most 20 playlists in their name, and the last 20 slots of the library (200 playlists) are kept
for administrators.<br>
⁴ Removing the playing track also skips it, so it also needs the bot's channel, like skipping.
Putting a track back works from anywhere.

The bot remembers who added each playlist ("Added by …" on its card). Playlists
added before it remembered this, or with the administrator password, can only be changed by
administrators.

When the administrator list is **empty**, everyone has the "Bot administrator" rights for music,
playlists and video playback. Settings, resets and member merges still require the
administrator password. To restrict playback controls, log in once with the
administrator password and add the identifiers in **Settings › Chat and commands ›
Administrators**.

## Playlists

- The library holds up to 200 playlists, of up to 5000 tracks each. YouTube, Spotify, Apple Music
  and SoundCloud playlists can be imported from the **Playlists** page or with `!import`, and
  replayed in one click (or with `!playlist`).
- A `youtube.com/watch?v=…&list=…` link imports the whole playlist from the **Playlists** page or
  with `!import`; with `!play`, only the video is played.
- A playlist can be refreshed from its card. A list that could only be read partly never replaces
  a longer list already saved.
- The current queue can be saved as a playlist.
- A track you do not like can be taken out of its playlist while it plays: the thumbs-down button
  next to **Next** on the **Music** page, or `!dislike` in TeamSpeak. It is skipped, leaves the
  queue if it was queued again from the same playlist, and repeat does not bring it back. It stays
  out when the playlist is refreshed or its link imported again. The button only shows for a
  track played from a saved playlist, to someone who may edit that playlist; it is disabled, with
  the reason, when they may not skip (outside the bot's channel, for example). Up to 5000 tracks
  can be removed from one playlist.
- Removed tracks are listed at the bottom of the playlist's track list (**Tracks** on its card),
  with who removed them and when; **Restore** puts a track back where it was. A track that
  appeared several times in the playlist is put back once. A playlist that already holds 5000
  tracks has no room for it.
- How many tracks a playlist or an album adds to the queue is limited by `bot.max_playlist` (300
  by default), and the queue itself by `bot.max_queue` (1000 by default); see the
  [configuration file](configuration.md#configuration-file).

## Statistics

Choose **Music** or **Video**. The [video statistics](video.md#video-statistics) show
streaming and viewing time separately. Resetting the history clears both categories.

- Every play is appended to `data/history.jsonl`; the dashboard and `!stats` compute the figures
  on demand (`!stats` covers the last 30 days).
- The **Statistics** page shows the most played tracks, activity by day and hour, and a member
  leaderboard: who listens the longest, who adds the most music, who skips the most.
- Statistics can be reset from **Settings › Danger zone**; a copy is kept as
  `history.jsonl.bak`. Merged members are kept; the nicknames the bot has seen on the server are
  forgotten.
- Statistics follow each person, not their nickname: every play records the TeamSpeak identity of
  whoever requested it, listened to it or skipped it, along with their nickname at the time. A
  member keeps their numbers when they change nickname, and shows under their latest one; their
  card lists their other nicknames. The **Recent plays** log keeps the nicknames of the
  time.
- Plays recorded by older versions (before 1.11.0) only have a nickname. The bot does not guess
  whose they are: they stay a member of their own, marked "(older plays)" for administrators,
  until an administrator merges them, even when someone uses that nickname today. Someone who
  takes the nickname of a person who has not come back gets none of their older plays.
- The merge tools are in **Settings › Statistics members** (administrators only):
  - **Suggestions**: older nicknames that a single member has used since, in the history or on
    the server (identities merged together count as one). Each shows what the older plays hold
    and when they end, and since when the member uses the nickname. A nickname used by several
    identities is never suggested. **Merge** accepts one, **Merge all** accepts them all after a
    confirmation that lists them; if one changed in the meantime, nothing is merged and the page
    asks to be reloaded. Check before accepting: someone may have taken the nickname of a person
    who has not come back, which shows as older plays that ended long before the member started
    using the nickname.
  - **Merge two members**: any two members, for what the bot cannot suggest (a nickname several
    people used, a reinstall with a new identity, a computer and a phone). Members shown the same
    are told apart by their other nicknames and their last visit; once picked, each one's plays
    and dates are shown under it.
  - **Merges made**: every merge, each with **Undo**. After a statistics reset it still names each
    side as it was when merged; a side that was a nickname's older plays is marked "(older plays)".
    Up to 10,000 merges are kept.
- Merged members count as one member, shown under the most recent nickname among them; two
  identities merged together (one person's computer and phone) count once for a track they both
  heard. A nickname merged with an identity stays with that identity: someone else who takes it
  later counts apart. Accepting a suggestion is an ordinary merge, undone the same way.
- When the bot has suggestions, administrators see one line on the **Statistics** page saying how
  many, with a link to them; nobody else sees anything new. When two members share a name,
  everyone sees "(older plays)" next to the one recorded under that nickname only.
- The blind test hall of fame is described in [Blind test](blind-test.md#scoring-and-hall-of-fame).

## Listening time

A member's listening time is the music actually played (pauses excluded) while they are in the
bot's channel, with their sound on, not marked away, and while the bot is allowed to speak. A
muted microphone does not prevent listening.

Muting the bot for oneself only is not reported to the bot. While it plays, the bot asks the
server, about every 5 seconds, how much audio each client receives, and does not count anyone who
receives less than half of it, once the voice of the other people in the channel (which the bot
receives too) is set aside. When someone talks almost non-stop, the bot cannot decide and keeps
its last decision: a mute that starts at that moment is only noticed once that person stops
talking. This requires the server to let the bot read client connection information (see
[Recommended TeamSpeak permissions](configuration.md#recommended-teamspeak-permissions));
otherwise that time still counts. Only lowering the bot's volume in one's own client remains
invisible.

The listener count stored in the history and the "with …" list on the **Music** page
follow the same rule.

## Christmas theme

**Settings › Seasonal decor › Christmas theme** dresses up
the whole dashboard for the holidays: falling snow, string lights under the header, holly next to
the titles, snow on the cards, a decorated village and turntable, red, fir green and gold colours.

- The choice applies to everyone, login page included: as soon as it changes, every open page
  switches without reloading, within a second (half a minute at most on the login page).
- Snow falls behind cards and text, never over them.
- The theme is off by default and never turns on by itself (`ui.noel` in the configuration file).
- Only the administrator password and the bot administrators can change it; members see the
  switch greyed out.
- Snow follows the animation setting: it falls with full animations, slower and sparser with
  reduced animations, and stays still when animations are off.
