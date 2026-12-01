# Deployment and security

[Back to README](https://github.com/hessbey/teamspeak-music-bot/blob/main/README.md)

How the dashboard is protected, how to expose it safely (published port, reverse proxy), and how
to run the bot without Docker. To report a vulnerability, see [SECURITY.md](https://github.com/hessbey/teamspeak-music-bot/blob/main/SECURITY.md).

- [Security model](#security-model)
- [Restricting the published port](#restricting-the-published-port)
- [Behind a reverse proxy](#behind-a-reverse-proxy)
- [Running without Docker](#running-without-docker)
- [Automatic startup with systemd](#automatic-startup-with-systemd)

## Security model

- A dashboard password is always required (any password you choose, no imposed rules). It is
  stored as an Argon2id hash. On first start, a random password is generated and saved in
  `data/dashboard-initial-password.txt`; it is printed in the log at every start until you change
  it and stays in the container logs until they rotate, so change it at first login.
- After 5 failed password attempts within 15 minutes, the address is locked until those 15
  minutes are over.
- [TeamSpeak login codes](dashboard.md#logging-in) are only sent to someone connected to the
  server. Wrong codes lock the address (5 in 15 minutes), then the code login of the targeted
  person, who is warned privately and can still use `!login`.
- Access is limited by default to local networks and Tailscale (`100.64.0.0/10`), through
  `dashboard.allowed_networks`. For remote access, a VPN is better than opening port 8080 to the
  Internet.
- Passwords (server, Spotify) are never sent back to the browser.

Anyone allowed to queue music can make the bot open any `http(s)` link through yt-dlp, including
addresses on the bot's local network. Only give the bot to people you trust, and keep it on a
network where that is acceptable.

## Restricting the published port

> **Warning:** `allowed_networks` is a second layer behind the password, not a firewall. With the default
> `docker-compose.yml`, Docker publishes port 8080 on every interface, and connections relayed by
> Docker (IPv6 clients in particular) can reach the container with the Docker gateway as source
> address, which belongs to the allowed `172.16.0.0/12` range. Docker's published ports also
> bypass firewalls such as ufw.

On a machine reachable from the Internet, publish the port on a specific address only, for example
`"127.0.0.1:8080:8080"` behind a reverse proxy, or the LAN or Tailscale address of the machine.
Do it in `docker-compose.override.yml`, next to `docker-compose.yml`, so that updates keep working
(`!override` replaces the list instead of adding to it; Docker Compose 2.24 or newer):

```yaml
services:
  teamspeak-music-bot:
    ports: !override
      - "127.0.0.1:8080:8080"
```

Then run `docker compose up -d` again. The same technique changes the port when 8080 is already in
use (see [Troubleshooting](troubleshooting.md#other-problems)).

## Behind a reverse proxy

To publish the dashboard behind Nginx Proxy Manager, Traefik or another proxy, create a
`docker-compose.override.yml` file next to `docker-compose.yml`, replacing
`nginx-proxy-manager_default` with the actual name of the proxy's network (shown by
`docker network ls`):

```yaml
services:
  teamspeak-music-bot:
    networks:
      - nginx-proxy-manager_default

networks:
  nginx-proxy-manager_default:
    external: true
```

Restart with `docker compose up -d`, then point the proxy to `http://teamspeak-music-bot:8080`. The proxy
must forward the original `Host` header and, over HTTPS, `X-Forwarded-Proto: https` (the session
cookie is then marked `Secure`). Nginx Proxy Manager, Traefik and Caddy do this by default.

### Trusted proxies

Then enter the proxy's address in **Settings › Dashboard access › Trusted proxies (CIDR)**
(`dashboard.trusted_proxies`, in CIDR notation, for example the proxy's Docker network). The bot then reads the visitor's address from
`X-Forwarded-For`, and the network filter applies to it.

The proxy must append its client's address to this header (or replace it), never pass it through
unchanged: Nginx Proxy Manager, Traefik and Caddy do this by default; a hand-written nginx
configuration needs `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`. `X-Real-IP`
is not read: behind a proxy that only sets that header, a visitor could choose their address by
sending their own `X-Forwarded-For`.

> **Note:** Without this setting, the bot sees the proxy's address instead of the visitors': every limit
> (password, TeamSpeak codes, nickname suggestions) then targets the proxy's address, and so all
> visitors at once. If the dashboard can be reached from the Internet, protect it at the proxy
> level too (access list, VPN).

## Running without Docker

Build and run on Linux. Requirements: [Rust](https://rustup.rs) 1.95 or newer (installed with
rustup), [Node.js](https://nodejs.org) 22.18 or newer, and [Deno](https://deno.com) in the `PATH`
(used by yt-dlp for YouTube). Everything else comes from apt:

```bash
sudo apt install -y build-essential cmake pkg-config libopus-dev libssl-dev ffmpeg python3-venv
python3 -m venv .venv && .venv/bin/pip install -U "yt-dlp[default]"

(cd dashboard && npm ci && npm run build)   # dashboard, embedded into the binary
cargo build --release
mkdir -p data
PATH="$PWD/.venv/bin:$PATH" ./target/release/teamspeak-music-bot --config data/config.toml
```

The initial dashboard password is printed in the terminal. Outside Docker, the bot does not update
yt-dlp by itself: run the `pip install -U` line again from time to time, since YouTube changes
often.

## Automatic startup with systemd

A systemd unit for an installation in `/opt/teamspeak-music-bot` is provided:
[`deploy/teamspeak-music-bot.service`](https://github.com/hessbey/teamspeak-music-bot/blob/main/deploy/teamspeak-music-bot.service).
It expects a `musicbot` user, and the binary, a yt-dlp venv in `venv/` and `config.toml` in
`/opt/teamspeak-music-bot`; adjust the paths if you install elsewhere. The unit updates yt-dlp in
that venv before each start.

Up to version 1.8.0 the binary, the unit and the folder were called `ts-music-bot`
(`/opt/ts-music-bot`). To update such an install, move the whole folder, so that `config.toml`,
`settings.json`, `identity.json` and the other data files come along (otherwise the bot starts as
a new install, with a new TeamSpeak identity), and recreate the venv, since a moved venv keeps its
old paths. From the folder that holds the new binary and unit:

```bash
sudo systemctl disable --now ts-music-bot
sudo mv /opt/ts-music-bot /opt/teamspeak-music-bot
sudo rm -rf /opt/teamspeak-music-bot/venv /opt/teamspeak-music-bot/ts-music-bot
sudo cp teamspeak-music-bot /opt/teamspeak-music-bot/
sudo python3 -m venv /opt/teamspeak-music-bot/venv
sudo /opt/teamspeak-music-bot/venv/bin/pip install -U "yt-dlp[default]"
sudo chown -R musicbot: /opt/teamspeak-music-bot
sudo rm /etc/systemd/system/ts-music-bot.service
sudo cp teamspeak-music-bot.service /etc/systemd/system/
sudo systemctl daemon-reload && sudo systemctl enable --now teamspeak-music-bot
```

To keep the old folder instead, edit the paths of the new unit so that they point to
`/opt/ts-music-bot` and to the new binary name.
