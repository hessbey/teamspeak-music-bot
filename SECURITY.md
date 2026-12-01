# Security policy

## Supported versions

Only the latest release receives security fixes. Please check that the problem still exists on
the latest version of the `main` branch before reporting it.

## Reporting a vulnerability

Please **do not** open a public issue for a security problem.

Report it privately through GitHub instead: on the repository page, open the **Security** tab and
choose **Report a vulnerability**
([direct link](https://github.com/hessbey/teamspeak-music-bot/security/advisories/new)). Include:

- the affected version (`teamspeak-music-bot --version`) and how the bot is deployed (Docker or
  not, reverse proxy or not);
- the steps to reproduce, and what an attacker gains;
- any proof of concept, logs or suggested fix.

If that form is not available, open a public issue that only asks for a private way to send the
details, without describing the problem.

You should get a first answer within a week. Once a fix is ready, it is released and the
advisory is published, with credit to you unless you prefer otherwise.

## Scope and threat model

The bot is meant to run on a home or community server, for a TeamSpeak server whose members are
known. The main protections are:

- the web dashboard requires a password (Argon2id hash) or a one-time code sent through
  TeamSpeak, with lockouts after repeated failures;
- by default, the dashboard only answers clients from local networks and the Tailscale range
  (`dashboard.allowed_networks`);
- session cookies are random, `HttpOnly` and `SameSite=Strict`; cross-site requests are refused;
  the dashboard is served with a strict Content Security Policy;
- yt-dlp always runs with `--ignore-config`, user input is passed after `--`, and only a fixed
  list of yt-dlp options can be set from the dashboard.

Known limitations, documented in [Security model](docs/deployment.md#security-model) and
[Restricting the published port](docs/deployment.md#restricting-the-published-port), are not
considered vulnerabilities on their own:

- anyone allowed to queue music can make the bot open arbitrary `http(s)` links through yt-dlp,
  including addresses on its local network;
- when Docker relays connections (IPv6 clients, `docker-proxy`), the source address seen by the
  bot may be the Docker gateway, which belongs to the default allowed networks;
- the generated initial password is printed in the logs until it is changed.

Some dependencies pulled in by the TeamSpeak library ([tsclientlib](https://github.com/ReSpeak/tsclientlib)
0.2, vendored and patched in [`patches/`](patches)) and by the reqwest 0.11 it uses are old versions
with published advisories (for example curve25519-dalek 3, h2 0.3 and idna 0.2). They cannot be
upgraded without moving off that TeamSpeak stack; reports that show a practical impact on the bot
are welcome.

Reports that show a way around the password, the TeamSpeak code login, the role checks or the
settings safeguards are especially welcome.
