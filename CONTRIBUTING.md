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
  [Deno](https://deno.com) in the `PATH` (see "Running without Docker" in the
  [README](README.md#running-without-docker)).

The dashboard is a Next.js static export that [`build.rs`](build.rs) embeds into the binary. Build
it once with `npm ci && npm run build` in `dashboard/`, then rebuild the bot. Without
`dashboard/out`, the bot still compiles and serves a placeholder page, which is enough to work on
the Rust side.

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
listening time, playlists and server outages. It needs a running Docker daemon, cargo, ffmpeg,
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
- **Everything end users see stays in French**: TeamSpeak chat replies, dashboard texts, toasts
  and error messages returned to users. Do not translate them. The same goes for identifiers that
  are part of a contract: French routes such as `/reglages`, JSON field names, configuration keys,
  environment variable names, data file names, CSS class names and `localStorage` keys.
- New user-facing text must be written in French, in the same tone as the existing texts.

## Commits and pull requests

- Use [Conventional Commits](https://www.conventionalcommits.org): `feat:`, `fix:`, `refactor:`,
  `docs:`, `test:`, `style:`, `chore:`, `ci:`. Write the summary in English, in the imperative
  mood, without a trailing period.
- Keep each pull request focused on one topic, and add or update tests for any change of
  behaviour.
- Update [CHANGELOG.md](CHANGELOG.md) under "Unreleased" for user-visible changes, and both
  [README.md](README.md) and [README.fr.md](README.fr.md) when you change documented behaviour.

## Releases

The version lives in two places that must be bumped together: `Cargo.toml` (used at runtime) and
`dashboard/package.json`. Each release gets a section in [CHANGELOG.md](CHANGELOG.md) and a
`vX.Y.Z` git tag.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
Changes to the vendored crates in [`patches/`](patches) are licensed under their upstream terms
(MIT or Apache-2.0).
