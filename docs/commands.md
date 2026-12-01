[Back to README](../README.md)

# Chat commands

The full list of chat commands, with every alias and the rules that decide who may use them. The
bot answers in French; replies quoted here are given as they appear in the chat, with an English
gloss.

- [Where to type commands](#where-to-type-commands)
- [Command list](#command-list)
- [Aliases](#aliases)
- [Who may use which command](#who-may-use-which-command)
- [During a blind test](#during-a-blind-test)

## Where to type commands

- In the chat of the bot's channel, or in a private message to the bot. The server chat is
  ignored unless **Écouter le chat du serveur** (Listen to the server chat) is enabled in
  **Réglages › Chat et commandes** (`bot.listen_server_chat`).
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
| `!skip [n]` | Skips to the next track; with *n*, skips *n* tracks at once ¹ |
| `!pause` · `!resume` | Pauses · resumes |
| `!queue` · `!np` | Shows the queue · the current track |
| `!shuffle` | Shuffles the queue |
| `!loop [off\|titre\|file]` | Sets repeat: off, track (`titre`) or whole queue (`file`). Without an argument, cycles off → track → queue |
| `!remove <n>` | Removes track number *n* from the queue |
| `!lyrics [artist - title]` | Sends the lyrics of the current track (or of the one named) as a private message |
| `!playlists` | Lists the saved playlists (the first 25) |
| `!playlist <number or name> [mélange]` | Adds a saved playlist to the queue; `mélange` (shuffled) shuffles it first |
| `!stats` | Statistics for the last 30 days |
| `!stop` | Stops and clears the queue ¹ |
| `!clear` | Clears the queue, keeping the current track ¹ |
| `!volume [0-100\|+10\|-10]` | Shows the volume without an argument, otherwise sets it (capped by `audio.max_volume`) ¹ |
| `!join` | Brings the bot to your channel ¹ |
| `!import <links…>` | Imports playlists into the library ² |
| `!uid` | Shows your TeamSpeak identifier (to add to the administrator list) |
| `!connexion` | Sends a dashboard login code (private message to the bot only; in a channel, the bot asks you to send it privately) |
| `!help` | Lists the commands |

¹ Reserved for administrators when an administrator list is set (see
[Administrators](configuration.md#administrators)). For `!skip`, only skipping several tracks at
once (`!skip 3`) is reserved; a plain `!skip` is open to everyone.<br>
² Open to everyone, from any channel (at most 5 links at a time for a member). A link that was
already imported only updates its playlist for administrators and for the person who added it
(see [Permissions](dashboard.md#permissions)).

Accepted values:

- `!loop`: `off`, `non`, `aucun`, `0` (off); `titre`, `track`, `one`, `song`, `1`, `on` (current
  track); `file`, `queue`, `all`, `tout`, `playlist` (whole queue).
- `!playlist`: the last word may be `mélange`, `melange`, `shuffle`, `aléatoire` or `aleatoire`
  to shuffle the playlist.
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
| `!skip` | `!s`, `!next`, `!n`, `!suivant`, `!passer` |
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
| `!connexion` | `!login`, `!code` |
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
  [Administrators](configuration.md#administrators)). Others get « Cette commande est réservée aux
  administrateurs du bot. » (This command is reserved for the bot administrators.), or, for
  `!skip n`, « Sauter plusieurs titres est réservé aux administrateurs du bot. » (Skipping several
  tracks is reserved for the bot administrators.)
- **Being in the bot's channel**: commands that act on the music (`!play`, `!playnext`, `!skip`,
  `!pause`, `!resume`, `!stop`, `!clear`, `!shuffle`, `!remove`, `!loop`, `!playlist`,
  `!volume <n>`, and a link pasted in a private message) require being in the bot's channel,
  administrators included. The others work from any channel. `!volume` without an argument is
  exempt from this rule only: it stays reserved for administrators once a list is set. Outside
  the channel, the bot answers « Tu dois être dans mon canal « … » pour contrôler
  la musique. » (You must be in my channel to control the music), and suggests `!join` to
  administrators.
- The same rules apply on the dashboard: see [Permissions](dashboard.md#permissions).

## During a blind test

During a [blind test](blind-test.md), music commands (except `!volume`) and `!join` are refused,
and `!np`, `!queue` and `!lyrics` reveal nothing about the track playing.
