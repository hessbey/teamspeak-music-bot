# Third-party notices

TeamSpeak Music Bot is released under the [MIT License](LICENSE). It includes, links to or runs
the third-party software listed below, which remains under its own license.

## Included in this repository

### tsproto and tsproto-types (vendored and patched)

- Source: [ReSpeak/tsclientlib](https://github.com/ReSpeak/tsclientlib), crates.io releases
  `tsproto` 0.2.0 and `tsproto-types` 0.1.0.
- Copyright: the tsclientlib contributors.
- License: MIT or Apache-2.0, at your option. The license texts are in
  [`patches/LICENSE-MIT`](patches/LICENSE-MIT) and
  [`patches/LICENSE-APACHE`](patches/LICENSE-APACHE).
- Modifications: listed in [`patches/README.md`](patches/README.md).

### Jersey fonts

- Jersey 10, Jersey 20 and Jersey 25, by the Soft Type Project authors
  ([scfried/soft-type-jersey](https://github.com/scfried/soft-type-jersey)).
- License: SIL Open Font License 1.1, included next to each font in
  [`dashboard/public/fonts/`](dashboard/public/fonts).

## Libraries

The bot is built from Rust crates listed in [`Cargo.toml`](Cargo.toml) and
[`Cargo.lock`](Cargo.lock), among them [tsclientlib](https://github.com/ReSpeak/tsclientlib)
(MIT or Apache-2.0), [tokio](https://tokio.rs), [axum](https://github.com/tokio-rs/axum) and
[audiopus](https://github.com/lakelezz/audiopus), which binds to the
[Opus](https://opus-codec.org) codec (BSD-3-Clause).

The optional TS6 video publisher uses [webrtc-rs](https://github.com/webrtc-rs/webrtc)
(MIT or Apache-2.0). Its signalling is based on the protocol observations documented by
[HoneyBBQ](https://github.com/HoneyBBQ/teamspeak-go/blob/main/docs/streams.md).

The dashboard is built from npm packages listed in
[`dashboard/package.json`](dashboard/package.json) and
[`dashboard/package-lock.json`](dashboard/package-lock.json), among them
[Next.js](https://nextjs.org) and [React](https://react.dev) (MIT), and
[three.js](https://threejs.org) with [React Three Fiber](https://github.com/pmndrs/react-three-fiber)
(MIT).

Each crate and package keeps its own license; `cargo metadata` and `npm ls` list them.

## External programs

The bot does not link to these programs: it runs them as separate processes. The Docker image
installs them; without Docker, you install them yourself.

| Program | Use | License |
|---|---|---|
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | Resolves links and searches, and downloads audio streams | The Unlicense |
| [FFmpeg](https://ffmpeg.org) | Decodes audio to PCM, optional loudness normalisation, test tracks in the end-to-end scenario | LGPL-2.1-or-later or GPL, depending on the build (the Docker image uses Ubuntu's package) |
| [Deno](https://deno.com) | JavaScript runtime that yt-dlp needs for YouTube | MIT |

## Online services

The bot reads data from these services; it is not affiliated with any of them.

- **YouTube and YouTube Music**: searches and audio, through yt-dlp.
- **Spotify**: public track, album and playlist metadata, from the public embed page and the web
  player's visitor endpoints, or from the official Web API when credentials are configured.
  Spotify audio is never streamed.
- **Apple Music**: public metadata from Apple Music pages and the iTunes lookup API. Apple Music
  audio is never streamed.
- **SoundCloud**: audio through yt-dlp, and optional fallback when YouTube blocks the machine.
- **[LRCLIB](https://lrclib.net)**: synchronised lyrics.

See the [disclaimer](docs/music-sources.md#disclaimer) in the documentation.
