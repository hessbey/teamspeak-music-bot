# Contributing

Thanks for your interest in the project. Bug reports, ideas and pull requests are welcome.

## Before you start

- For a bug, open an issue with the bug report template: version (`ts-music-bot --version`),
  TeamSpeak 3 or 6, Docker or not, and the relevant log lines.
- For a new feature or a larger change, open an issue first so that we can agree on the approach
  before you spend time on it.
- Security problems must not be reported in public issues: see [SECURITY.md](SECURITY.md).

## Development setup

You need:

- [Rust](https://rustup.rs) 1.95 or newer, with `rustfmt` and `clippy`;
- [Node.js](https://nodejs.org) 22.18 or newer (the dashboard tests run TypeScript files directly
  with `node --test`);
- on Debian or Ubuntu: `sudo apt install build-essential cmake pkg-config libopus-dev libssl-dev`;
- to run the bot itself: `ffmpeg`, [yt-dlp](https://github.com/yt-dlp/yt-dlp) and
  [Deno](https://deno.com) in the `PATH` (see
  [Running without Docker](docs/deployment.md#running-without-docker)).

Build the dashboard once with `npm ci && npm run build` in `dashboard/`, then rebuild the bot.
Without `dashboard/out`, the bot still compiles and serves a placeholder page, which is enough to
work on the Rust side.

## Architecture

- **Bot**: Rust (tokio, axum), TeamSpeak protocol through
  [tsclientlib](https://github.com/ReSpeak/tsclientlib) (with fixes for TeamSpeak 5/6 in
  [`patches/`](patches)), audio pipeline yt-dlp → ffmpeg → Opus.
- **Dashboard**: Next.js (Pages Router) and Three.js (pixelated 3D rendering), exported as static
  files by `npm run build`. [`build.rs`](build.rs) embeds `dashboard/out` into the binary, which
  serves it with a strict Content Security Policy.

### Project layout

```
src/                 the bot
  main.rs            entry point, command line, configuration loading
  bot/               TeamSpeak connection, main loop, chat commands, presence
  player/            queue, playback and decoding (yt-dlp → ffmpeg → Opus)
  resolve.rs         links and searches → tracks (YouTube, YouTube Music, SoundCloud…)
  spotify/           Spotify metadata (embed page, visitor route, optional API)
  apple.rs           Apple Music metadata
  lyrics.rs          synced lyrics from LRCLIB
  library.rs         playlist library (library.json)
  stats.rs           listening history and statistics (history.jsonl)
  reception.rs       detection of a per-listener mute of the bot
  blindtest/         blind test engine, excerpts, answer matching, scoring, saved games
  web/               HTTP API, sign-in, security headers and static dashboard (axum)
  access.rs          dashboard sessions, roles and permissions
  login.rs           dashboard login with a TeamSpeak code
  auth.rs            password hashing (Argon2id)
  config.rs          config.toml and environment variables
  settings.rs        settings saved from the dashboard (settings.json)
  panel_config.rs    settings editable from the dashboard, with safeguards
  identity.rs        the bot's TeamSpeak identity (identity.json)
  jsonl.rs           append-only JSON Lines files
  text.rs            BBCode and text helpers
  tslog.rs           forwards tsclientlib logs to the bot's log
dashboard/           Next.js dashboard (pages/, components/, lib/, styles/)
patches/             vendored and patched tsproto / tsproto-types crates
examples/            TeamSpeak test client used by the end-to-end scenario
deploy/              systemd unit and end-to-end test script
docker/              container entrypoint
docs/                user documentation (English) and screenshots
```

## Checks

Run these before opening a pull request; CI runs the same ones.

```bash
# Rust
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Dashboard
cd dashboard
npm ci
npm run typecheck   # also generates the Next.js type declarations (next typegen)
npm run lint
npm test
npm run build
```

Use `cargo fmt` (not `cargo fmt --all`): the vendored crates in [`patches/`](patches) keep their
upstream formatting.

### End-to-end scenario

[`deploy/e2e-blindtest.sh`](deploy/e2e-blindtest.sh) runs about 150 checks against a real
TeamSpeak 6 server in Docker: dashboard login with a TeamSpeak code, permissions, blind test,
listening time, playlists and server outages. It generates test tracks with ffmpeg and drives the
bot with a test client ([`examples/test_client.rs`](examples/test_client.rs)). It needs a running Docker daemon, cargo, ffmpeg,
yt-dlp, python3, curl and jq; its header documents the `E2E_*` variables. Running it pulls the
official TeamSpeak 6 server image and accepts the TeamSpeak server license on your behalf.

Please run it when you change the bot's behaviour in TeamSpeak, the dashboard API or the blind
test.

## Code style

- **Rust**: hard tabs, formatted with `cargo fmt` (see [`rustfmt.toml`](rustfmt.toml)); `clippy`
  must pass without warnings. Prefer small, focused functions and keep `unwrap()` away from data
  that comes from the network, the user or the disk.
- **Dashboard**: TypeScript in strict mode, 2-space indentation, single quotes. Keep the tests that
  `node --test` runs free of runtime imports from Next.js or React. `npm run typecheck` uses the
  TypeScript 7 compiler (installed as `@typescript/native`), while the `typescript` package is the
  official TypeScript 6 compatibility package (`@typescript/typescript6`) because typescript-eslint
  and the Next.js build still need the TypeScript 6 API.
- [`.editorconfig`](.editorconfig) sets indentation and line endings for every file type.

### Language

- **Code, comments, log messages and documentation are in English.**
- **Everything end users see exists in English and French**: TeamSpeak chat replies, dashboard
  texts, toasts and error messages returned to users. English is the default; French texts are
  kept as they are.
  - Rust: `src/i18n.rs` (`Lang`, the `tr!(l, en: …, fr: …)` macro, plurals). Chat replies and
    announcements use the bot language (`Bot::lang()`, `bot.language`); answers to dashboard
    requests use the request language (`Accept-Language`, read by `src/web/lang.rs`).
  - Dashboard: `lib/i18n` (provider, `useLang`, `useT`, locale-aware formatting). Texts live in
    `messages.ts` catalogues next to the components; the French catalogue is typed after the
    English one, so a missing or extra key fails `npm run typecheck`.
  - A new language is added to `Lang` (Rust) and `LANGS` (dashboard); the compiler then lists
    every text to translate.
  - Guard tests (`assert_english`, `assertEnglish`) fail on French words in English texts.
- Identifiers that are part of a contract never change with the language: JSON field names,
  configuration keys, environment variable names, data file names, stored names such as
  "Tableau de bord", CSS class names and `localStorage` keys. The settings page is `/settings`;
  `/reglages` still redirects there.
- Logs stay in English.

## Commits and pull requests

- Use [Conventional Commits](https://www.conventionalcommits.org): `feat:`, `fix:`, `refactor:`,
  `docs:`, `test:`, `style:`, `chore:`, `ci:`. Write the summary in English, in the imperative
  mood, without a trailing period.
- Keep each pull request focused on one topic, and add or update tests for any change of
  behaviour.
- Update [CHANGELOG.md](CHANGELOG.md) under "Unreleased" for user-visible changes, and the
  documentation when you change documented behaviour: the relevant page in [`docs/`](docs)
  (English only), and both [README.md](README.md) and [README.fr.md](README.fr.md) when the change
  touches what they cover (requirements, quick start, essential commands, updating).

## Releases

The version lives in two places that must be bumped together: `Cargo.toml` (used at runtime) and
`dashboard/package.json`. Each release gets a section in [CHANGELOG.md](CHANGELOG.md) and a
`vX.Y.Z` git tag.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
Changes to the vendored crates in [`patches/`](patches) are licensed under their upstream terms
(MIT or Apache-2.0).
