#!/bin/sh
set -e

# Started as root: make /data accessible to the "bot" user (uid 1000), whoever owns the
# directory on the host, then drop root privileges.
if [ "$(id -u)" = "0" ]; then
	mkdir -p /data
	chown -R bot:bot /data 2>/dev/null || echo "Warning: could not change the owner of /data."
	exec setpriv --reuid=bot --regid=bot --init-groups "$0" "$@"
fi

if [ ! -w "$(dirname "$CONFIG")" ]; then
	echo "Warning: the directory $(dirname "$CONFIG") is not writable by the bot (uid $(id -u))."
	echo "On the host, run: sudo chown -R 1000:1000 data"
fi

# YouTube changes often: keep yt-dlp up to date on every start.
if [ "$YTDLP_AUTO_UPDATE" = "1" ]; then
	echo "Updating yt-dlp..."
	timeout 120 pip install --no-cache-dir --disable-pip-version-check -q -U "yt-dlp[default]" \
		|| echo "Could not update yt-dlp, continuing with the installed version."
fi

exec teamspeak-music-bot --config "$CONFIG"
