# Blind test

[Back to README](https://github.com/hessbey/teamspeak-music-bot/blob/main/README.md)

A blind test is a music quiz played on the dashboard: the bot plays excerpts from library
playlists in its TeamSpeak channel, and players type their answers on the website. Points depend
on speed, and an all-time hall of fame keeps the results.

## Starting a game

On the **Blind test** page of the dashboard, choose:

- one or more library playlists;
- the number of rounds (10 by default);
- the length of a round (30 seconds by default);
- the lobby duration (2 minutes by default, so that others have time to open the website).

The bot announces the game in its channel and everyone joins with the nickname of their choice.
The person who started the game can begin early with **Let's go**.

Starting a game and playing in it requires being in the bot's channel in TeamSpeak, like the
other music actions (see [Permissions](dashboard.md#permissions)).

## Rounds and answers

Each round, the bot plays an excerpt taken at random from a track (neither the intro nor the
ending). Players must find the **title**, the **artist** and any **featured artists**: the slots
to find are shown, and everything is typed into a single field, in any order ("daft punk get
lucky" finds both the artist and the title). Capitals, accents and small typos are accepted, but
artist names must be complete ("Pharrell" is not enough for "Pharrell Williams"). The answer is
shown at the end of the round.

## Scoring and hall of fame

- Points: 100 for the title, 80 for the artist, 80 shared between the featured artists.
- The value drops to half by the end of the round, and a bonus rewards the fastest players when
  several play against each other.
- The hall of fame (**Statistics** page) only counts games with two players or more; solo games
  are listed separately, and a game where nobody scored gives no win and no podium.
- Games are saved in `data/blindtest.jsonl`. The hall of fame can be reset from the
  **Statistics** page (a copy is kept as `blindtest.jsonl.bak`).

## Skipping a round or stopping the game

The person who started the game, the administrators and a password session can skip a round or
stop the game; if the starter is away for more than one minute, any player present can.

## What changes during a game

- The current track and the queue are hidden everywhere; the queue is set aside and resumes where
  it stopped once the game is over.
- Music commands are refused in TeamSpeak and on the dashboard; the volume and the automatic
  behaviours can still be changed (chat details in
  [Chat commands](commands.md#during-a-blind-test)).
- A playlist used by the game cannot be viewed, deleted, re-imported (dashboard, `!import`) or
  refreshed, and no track can be removed from it or put back; lyrics are not available.
- Removing the playing track from its playlist (`!dislike`, or the button next to **Next**) is
  refused: it would give the answer away.

## When a game stops by itself

The game stops by itself if:

- a change of server settings forces a reconnection;
- the bot is disconnected for more than 10 seconds;
- its channel stays empty for 30 seconds;
- nobody plays for 2 rounds;
- 5 tracks in a row cannot be played. The game then ends with "Not enough readable tracks left
  (YouTube may be blocking the server)": see
  [Troubleshooting](troubleshooting.md#other-problems).

Temporary files for the excerpts are kept in `data/tmp/`, emptied on startup.
