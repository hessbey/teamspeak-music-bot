# Chat commands

[Back to README](https://github.com/hessbey/teamspeak-music-bot/blob/main/README.md)

The full list of chat commands, with every alias and the rules that decide who may use them. The
bot answers in English or French (**Settings › Chat and commands › Bot language**,
`bot.language`); every command name, alias and argument works in both languages.

- [Where to type commands](#where-to-type-commands)
- [Command list](#command-list)
- [Aliases](#aliases)
- [Who may use which command](#who-may-use-which-command)
- [During a blind test](#during-a-blind-test)

## Where to type commands

- In the chat of the bot's channel, or in a private message to the bot. The server chat is
  ignored unless **Listen to the server chat** is enabled in **Settings › Chat and commands**
  (`bot.listen_server_chat`).
- In a private message, the prefix is optional, and a bare link (or a `spotify:` URI) is played
  directly, as if sent with `!play`.
- The prefix `!` can be changed in the settings (`bot.command_prefix`, 1 to 5 characters).
- Command names are not case-sensitive. Most commands also accept French aliases (`!joue`,
  `!suivant`, `!aide`…): see [Aliases](#aliases).
- When public messages are turned off (`bot.public_messages = false`), the bot never writes in
  the channel or server chat and answers privately instead.

## Command list

| Command | Effect |
|---|---|
| `!play <link or search>` | Plays, or adds to the queue. Without an argument: resumes playback if paused |
| `!playnext <link or search>` | Adds to the front of the queue |
| `!live <link>` | Starts a [TS6 video stream](video.md) from YouTube, Twitch, Kick or TikTok |
| `!livepause` · `!liveresume` | Pauses or resumes a supported video for the whole channel |
| `!liveseek +10` · `!liveseek -10` · `!liveseek 1:30` | Jumps forward, back or to a time in the video (starter or admin) |
| `!livestop` | Ends the video stream and releases the music player (starter or admin) |
| `!skip [n]` | Skips to the next track; with *n*, skips *n* tracks at once ¹ |
| `!dislike` | Removes the current track from the saved playlist it was played from, for good, and skips it ³ |
| `!pause` · `!resume` | Pauses · resumes |
| `!queue` · `!np` | Shows the queue · the current track |
| `!shuffle` | Shuffles the queue |
| `!loop [off\|track\|queue]` | Sets repeat: off, current track or whole queue. Without an argument, cycles off → track → queue |
| `!remove <n>` | Removes track number *n* from the queue |
| `!lyrics [artist - title]` | Sends the lyrics of the current track (or of the one named) as a private message |
| `!playlists` | Lists the saved playlists (the first 25) |
| `!playlist <number or name> [shuffle]` | Adds a saved playlist to the queue; `shuffle` shuffles it first |
| `!stats` | Statistics for the last 30 days |
| `!stop` | Stops and clears the queue ¹ |
| `!clear` | Clears the queue, keeping the current track ¹ |
| `!volume [0-100\|+10\|-10]` | Shows the volume without an argument, otherwise sets it (capped by `audio.max_volume`) ¹ |
| `!join` | Brings the bot to your channel ¹ |
| `!import <links…>` | Imports playlists into the library ² |
| `!uid` | Shows your TeamSpeak identifier (to add to the administrator list) |
| `!login` | Sends a dashboard login code (private message to the bot only; in a channel, the bot asks you to send it privately) |
| `!help` | Lists the commands |

¹ Reserved for administrators when an administrator list is set (see
[Administrators](configuration.md#administrators)). For `!skip`, only skipping several tracks at
once (`!skip 3`) is reserved; a plain `!skip` is open to everyone.<br>
² Open to everyone, from any channel (at most 5 links at a time for a member). A link that was
already imported only updates its playlist for administrators and for the person who added it
(see [Permissions](dashboard.md#permissions)).<br>
³ Same rights as editing that playlist: administrators and the person who added it. The track also
leaves the queue if it was queued again from that playlist, and repeat does not bring it back. It
stays out when the playlist is updated from its source; it can only be put back from the
playlist's track list on the dashboard (see [Playlists](dashboard.md#playlists)), so with the
dashboard turned off a removal cannot be undone. For a track that was not played from a saved
playlist, the bot suggests `!skip`.

Accepted values:

- `!loop`: `off`, `none`, `non`, `aucun`, `0` (off); `track`, `titre`, `one`, `song`, `1`, `on`
  (current track); `queue`, `file`, `all`, `tout`, `playlist` (whole queue).
- `!playlist`: the last word may be `shuffle`, `random`, `mélange`, `melange`, `aléatoire` or
  `aleatoire` to shuffle the playlist.
- `!volume`: a number, or `+n` / `-n` relative to the current volume; a trailing `%` is accepted.

The commands that make network requests or send long messages (`!lyrics`, `!stats`, `!queue`,
`!help`, `!playlists`, `!import`) are rate-limited: a second one from the same person within 4
seconds is ignored.

## Aliases

Every alias follows the same rules as the main command name.

| Command | Aliases |
|---|---|
| `!play` | `!p`, `!joue`, `!jouer`, `!add` |
| `!playnext` | `!pn`, `!next-up`, `!ensuite` |
| `!live` · `!livepause` · `!liveresume` · `!liveseek` · `!livestop` | none |
| `!skip` | `!s`, `!next`, `!n`, `!suivant`, `!passer` |
| `!dislike` | `!nope`, `!jaimepas`, `!beurk` |
| `!pause` | none |
| `!resume` | `!reprendre`, `!continue`, `!unpause`, `!r` |
| `!shuffle` | `!melange`, `!mélange`, `!mix` |
| `!remove` | `!rm`, `!retirer`, `!supprimer`, `!del` |
| `!loop` | `!repeat`, `!boucle`, `!repeter`, `!répéter` |
| `!playlist` | `!lp`, `!charger` |
| `!playlists` | `!bibliotheque`, `!bibliothèque`, `!lib` |
| `!stop` | `!arret`, `!arrêt` |
| `!clear` | `!vider` |
| `!volume` | `!vol`, `!v` |
| `!join` | `!viens`, `!come`, `!summon` |
| `!import` | `!importer` |
| `!login` | `!connexion`, `!code` |
| `!np` | `!now`, `!nowplaying`, `!encours`, `!song` |
| `!queue` | `!q`, `!list`, `!liste`, `!file` |
| `!lyrics` | `!lyric`, `!paroles`, `!ly` |
| `!stats` | `!statistiques`, `!stat` |
| `!uid` | `!whoami`, `!id` |
| `!help` | `!aide`, `!h`, `!commands`, `!commandes`, `!?` |

## Who may use which command

- **Administrators**: by default, every TeamSpeak user may use every command. Once an
  administrator list is set, `!stop`, `!clear`, `!volume` and `!join`, as well as skipping several
  tracks at once, are reserved for the listed administrators (see
  [Administrators](configuration.md#administrators)). Others get "This command is reserved for the bot
  administrators.", or, for `!skip n`, "Skipping several tracks is reserved for the bot
  administrators."
- **Being in the bot's channel**: commands that act on the music (`!play`, `!playnext`, `!skip`,
  `!dislike`, `!pause`, `!resume`, `!stop`, `!clear`, `!shuffle`, `!remove`, `!loop`, `!playlist`,
  `!live`, `!livepause`, `!liveresume`, `!liveseek`, `!livestop`, `!volume <n>`, and a link pasted in a private message) require being in the bot's channel,
  administrators included. The others work from any channel. `!volume` without an argument is
  exempt from this rule only: it stays reserved for administrators once a list is set. Outside
  the channel, the bot answers "You must be in my channel "…" to control the music.", and
  suggests `!join` to administrators.
- The same rules apply on the dashboard: see [Permissions](dashboard.md#permissions).

## During a blind test

During a [blind test](blind-test.md), music commands (except `!volume`), `!dislike` and `!join`
are refused, and `!np`, `!queue` and `!lyrics` reveal nothing about the track playing.
