[Back to README](../README.md)

# Troubleshooting

Solutions to the most common problems. The bot's log (`docker compose logs musicbot`) usually
says what went wrong; set `RUST_LOG=debug` for more detail (see
[Environment variables](configuration.md#environment-variables)).

## YouTube blocks the bot

Message: `Sign in to confirm you're not a bot`. YouTube rejects the machine's IP address, usually
a rented server (VPS). In the chat, the bot then says « YouTube refuse l'adresse IP de ce
serveur » (YouTube rejects this server's IP address), and failed tracks mention « YouTube bloque
l'adresse IP du serveur » (YouTube blocks the server's IP address). After 5 failed tracks
in a row, it stops playback and points to « YouTube refuse ce serveur » in the README, whose tip
links to this section. Solutions, from the simplest to the most technical:

1. run the bot on a machine at home (NAS, mini PC);
2. route YouTube through another connection with a proxy (**Réglages › YouTube et sources**,
   YouTube and sources; `tools.proxy`, for example `socks5://127.0.0.1:1080`);
3. provide the cookies of a secondary YouTube account: a file in Netscape format placed in
   `data/` under a `.txt` name (for example `data/cookies.txt`), then that name alone
   (`cookies.txt`) entered in **Réglages › YouTube et sources › Fichier cookies** (Cookies file;
   `tools.cookies_file`). Read the [disclaimer](music-sources.md#disclaimer) first.

The SoundCloud fallback (`tools.soundcloud_fallback`, off by default) plays tracks from SoundCloud
instead: when YouTube rejects the machine, the bot announces « YouTube refuse ce serveur » (YouTube
rejects this server) and searches and plays tracks through SoundCloud for the next 30 minutes.

## Other problems

| Problem | Solution |
|---|---|
| The bot is connected but silent | Check that it has enough talk power and is not muted in the TeamSpeak client. It also pauses when its channel is empty |
| The bot does not answer | It reads its channel chat and private messages, not the server chat, unless **Écouter le chat du serveur** (Listen to the server chat) is enabled (**Réglages › Chat et commandes**). Also check the prefix (`!` by default) |
| Server password refused | Fix it in **Réglages › Serveur TeamSpeak** |
| Wrong channel | Enter the exact name (case-sensitive) in **Réglages › Serveur TeamSpeak › Canal à rejoindre** (Channel to join); sub-channel: `Parent/Child` |
| TeamSpeak server on the same machine | Use the machine's local IP address (for example `192.168.1.20`): `127.0.0.1` is the container itself |
| `Permission denied` on `/data` | `sudo chown -R 1000:1000 data` |
| Port 8080 already in use (`port is already allocated`) | In `docker-compose.override.yml`, set `ports: !override ["8081:8080"]` under `services:` › `musicbot:` (see [Restricting the published port](deployment.md#restricting-the-published-port)), run `docker compose up -d` again and open `http://<machine-ip>:8081` |
| Incomplete Spotify playlist (« seule une partie des titres a pu être lue », only part of the tracks could be read) | Spotify did not let the bot read the rest this time (the bot's log says so): try again later (refresh button on the playlist card, or import the link again). A partly read list never replaces a longer list already saved. No credentials are needed; a Spotify key only helps for your own playlists (see [Spotify](music-sources.md#spotify)) |
| Nickname not found when logging in through TeamSpeak | Be connected to the TeamSpeak server, in a channel the bot can subscribe to (see [Recommended TeamSpeak permissions](configuration.md#recommended-teamspeak-permissions)); otherwise use the password |
| The dashboard shows « Accès refusé depuis cette adresse » (Access denied from this address) | By default the dashboard only answers the local networks and Tailscale (`dashboard.allowed_networks`, see [Security model](deployment.md#security-model)). Open it from the machine's local network, over Tailscale or a VPN, or through an SSH tunnel: `ssh -L 8080:localhost:8080 <server>`, then `http://localhost:8080`. Behind a reverse proxy, see [Trusted proxies](deployment.md#trusted-proxies) |
| Dashboard is read-only | Join the bot's channel in TeamSpeak, or log in with the password |
| Settings refused to an administrator logged in through TeamSpeak | The administrator list is probably empty (everyone is then an administrator for commands, but not for the settings). Log in once with the password and add your identifier (shown by clicking your name at the top of the dashboard) in **Réglages › Chat et commandes › Administrateurs** |
| Blind test stopped: « Plus assez de titres lisibles » (Not enough playable tracks left) | YouTube is probably rejecting the machine: see [YouTube blocks the bot](#youtube-blocks-the-bot) (with the SoundCloud fallback enabled, excerpts come from SoundCloud) |
| Dashboard password lost | `docker compose down`, then `sudo sed -i '/"dashboard_password_hash"/d' data/settings.json`, then `docker compose up -d` and repeat step 2 of the [quick start](../README.md#quick-start) |
