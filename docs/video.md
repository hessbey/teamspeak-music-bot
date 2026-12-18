# YouTube, Twitch, Kick and TikTok in TeamSpeak 6

[Back to README](https://github.com/hessbey/teamspeak-music-bot/blob/main/README.md)

**Experimental.** One bot identity publishes one screen share at a time. The server must
advertise `STREAM_P2P`. TeamSpeak 3 continues to support music only. The signalling protocol
is undocumented and can change between releases. See the
[interoperability notes](https://github.com/HoneyBBQ/teamspeak-go/blob/main/docs/streams.md).

- [Supported links](#supported-links)
- [Network and Docker setup](#enable-the-publisher)
- [Start and stop](#start-and-stop)
- [Optional filters](#optional-filters)
- [Video statistics](#video-statistics)
- [Quality and encoding](#quality-and-encoding)
- [Intel graphics on Linux](#intel-graphics-on-linux)
- [Troubleshooting](#troubleshooting)
- [Separate test bot](#separate-test-bot)
- [Developer checks](#developer-checks)

## Supported links

Paste a single public video link into **Video** or use `!live <link>` in the channel.

| Source | Examples of accepted links |
| --- | --- |
| YouTube | `youtu.be/VIDEO_ID`, watch links, Shorts and live video links |
| Twitch | `twitch.tv/CHANNEL`, `twitch.tv/videos/NUMBER`, `player.twitch.tv/?video=vNUMBER` |
| Kick | `kick.com/CHANNEL`, `/CHANNEL/videos/UUID`, `/CHANNEL/clips/clip_ID`, `/CHANNEL?clip=clip_ID` |
| TikTok | `www.tiktok.com/@USER/video/NUMBER`, `www.tiktok.com/@USER/live`, short links on `vm.tiktok.com`, `vt.tiktok.com` and `www.tiktok.com/t/` |

Use complete HTTPS links. For TikTok posts, yt-dlp reads the media in its own session and
passes it to FFmpeg through a pipe. A small prefix is buffered in memory for format detection.
If a short link redirects to the home page, try the full video URL. Access can vary by server
IP and region. Profiles, photo posts and collections are unsupported.

Twitch replays start at the beginning. The bot uses its own access to Twitch, including
any session configured for yt-dlp via `tools.cookies_file`. Signing in to Twitch in your
browser does not sign the bot in. If Twitch requires a subscription the bot does not
have, the dashboard or the private chat reply explains why playback failed. Never
share session cookies in chat or logs.

## Enable the publisher

Sign in with the dashboard password or as a [listed administrator](configuration.md#administrators).
Open **Video** and select **Enable video** once for both chat and the dashboard.
In **Advanced settings**, choose the address viewers can reach and save your changes.
Restoring automatic quality keeps the network and viewer settings. Changes are stored in `settings.json`
and apply to the next stream. Disabling video stops the current stream. For file-based
defaults, see the `[video]` section in [config.example.toml](https://github.com/hessbey/teamspeak-music-bot/blob/main/config.example.toml).

- **Host interfaces** uses addresses from the bot's network interfaces. This is suitable
  for a directly reachable host or a private Docker network.
- **Manual IPv4** announces a reachable address of the bot host, for example its LAN IP
  for viewers on the same network.
- **Detect public IPv4** queries `https://api.ipify.org` at the start of each stream.
  This opt-in setting shares the address with viewers. It does not open firewall ports
  or create router mappings. A lookup failure stops preparation. Use a manual address
  when the inbound address differs from the outbound one.

With Docker bridge networking, merge the following port mapping into
`docker-compose.override.yml`. The default Compose file opens no video ports.

```yaml
services:
  teamspeak-music-bot:
    ports:
      - "50000-50031:50000-50031/udp"
```

Run `docker compose up -d` from the project directory to apply the mapping.
If you are upgrading from an older release, run `docker compose pull` first.
On a LAN, use the host's LAN address. For Internet viewers behind a router, the host needs
a reachable public address and the same UDP ports forwarded. This version has no TURN relay.
WebRTC peers can see the bot's advertised address. Each viewer consumes additional upload
bandwidth. At 1080p plan for about 5 Mbit/s per viewer at 30 fps or 8 Mbit/s at 60 fps, plus 112 kbit/s of Opus
audio, protocol overhead and bursts.

WebRTC randomly chooses a starting UDP port inside this range and tries the next available
port if it is busy. Keep the same port numbers on both sides of the Docker mapping.

## Optional filters

Administrators can enable either filter in **Video › Advanced settings**. Both are
off by default. Save before starting the next video. One playback timeline is shared
by all viewers, including people who join late.

- **YouTube · SponsorBlock** checks prerecorded videos against the
  [SponsorBlock API](https://wiki.sponsor.ajay.app/w/API_Docs). The request contains
  the first four hexadecimal digits of the SHA-256 hash of the video ID. The service
  can see the requesting IP. Results stay in memory for ten minutes, up to 128 videos.
  If the lookup fails or times out after three seconds, playback continues normally.
  Sponsorships are selected initially. You can also select self-promotion, intros,
  outros and subscription requests. Overlapping segments count as one skip.
  Live broadcasts and ads served by YouTube are outside the scope of SponsorBlock.
  For videos with skips, the bot prepares the next section before the cut and sends
  audio and video on the same clock. It buffers about three seconds of encoded media.
  Video statistics count skipped duration once per session, regardless of audience size.
- **Twitch · Experimental** uses the backup player approach from
  [ryanbr's VAFT](https://github.com/ryanbr/TwitchAdSolutions/blob/master/vaft/vaft.user.js).
  The bot reads Twitch live playlists through a temporary loopback-only listener.
  When an ad break starts, the bot looks for another stream of the same channel
  that lines up with playback. It stays on that stream while it works, even after the
  break ends. If no suitable stream is available, the ad can play. When a stream starts
  with an ad, the bot may wait up to two extra seconds to buffer the transition back
  to the channel. FFmpeg still fetches the media directly. No extra Docker port or
  browser extension is needed.
  The filter is bypassed for VODs and when a tools proxy is configured. Twitch may
  change its playlist markers or stop providing an alternative at any time.

## Video statistics

**Statistics › Video** shows streams hosted and watched per member, time spent streaming
and watching, unique viewers and platform totals. An hour with three viewers counts as
one hour streamed and three viewer hours. Watch time is estimated from outgoing frames.
It cannot establish whether the viewer actually displayed them. Sessions without a viewer
reaching one second are ignored. The stream counts in the period when its first frames
were sent. A password login gives no member credit for hosting.

After a stream ends, the bot stores one record in `history.jsonl` with platform, durations,
nicknames and TeamSpeak identities. It leaves out source URLs and video titles. The dashboard
uses the same opaque member IDs and merges as music statistics. Resetting history clears
both categories together and keeps the usual backup.

## Quality and encoding

The default is up to 1080p with **Automatic** frame rate (`fps = 0`). The bot chooses a
rate at stream startup from yt-dlp metadata, using ffprobe for missing or rounded on-demand
rates where available. It keeps fractional rates such as 60000/1001 and limits output
to 60 fps. If detection fails, the fallback is 30 fps. A manual value of 24, 25, 30, 50 or
60 is a ceiling. Existing explicit settings are preserved. To remove a previous 30 fps
cap, select **Automatic** and save. Variable-rate sources use a constant output cadence.

With the bitrate field empty the following video targets apply. A custom target can be 500–12000 kbit/s.

| Resolution | Through 30 fps | Above 30 fps |
|---|---:|---:|
| 480p | 1200 kbit/s | 2000 kbit/s |
| 720p | 2500 kbit/s | 4000 kbit/s |
| 1080p | 5000 kbit/s | 8000 kbit/s |

Automatic codec selection uses the viewer's WebRTC answer. The bot prefers compatible
H.264 constrained baseline with packetization mode 1, falling back to VP8. A fixed codec
requires support from every viewer. Separate video and audio inputs can use one reader per track.
Viewers using the same codec share a video encoder. Two encoders run for a mixed group.
With fixed H.264 and adaptation disabled, compatible constrained-baseline on-demand
sources within the selected limits can bypass video encoding when starting at the beginning without cuts. Seeking to another position requires decoding to start on the requested frame. Live sources always go
through the encoder so the bot can repair timestamp discontinuities.

Adaptive bitrate uses the worst reported video loss per codec over each four-second
window. At about 5% loss it cuts the target by 25%. After three clean windows it adds
10% of the initial target, up to the configured value. Without feedback the rate is
unchanged. Changing rate restarts that encoder at a frame boundary and keeps the source,
audio, WebRTC connections and RTP timeline running.

Everyone follows the same source position, including late joiners. Each client buffers
and renders the stream independently, so screen presentation times can differ.

## Intel graphics on Linux

Check that `/dev/dri/renderD128` is the Intel render node. The optional overlay publishes
the UDP range, maps just that device and installs Ubuntu's `intel-media-va-driver-non-free`
in the image. Use this command for a new installation. Include any existing custom Compose
files as well when updating an installation.

```sh
docker compose -f docker-compose.yml -f compose.video-intel.yml up -d --build
```

Alternatively merge the overlay into `docker-compose.override.yml` and use the usual
`docker compose up -d --build`. Keep the dashboard restricted to trusted networks.
Enable GPU use in **Video**. While streaming, the tab shows the active encoder and
target bitrate. VAAPI needs working driver and device access. The bot retries in software
when the hardware encoder cannot accept frames. It also uses software when no device
is present. The decoder and audio encoder still use the CPU.

## Start and stop

1. Join the bot's channel. Channel members can start a video, pause it and resume it.
   Only the starter and administrators can seek or stop. An empty admin list gives
   everyone in the channel administrator rights. The dashboard password retains full control.
2. Paste a link in **Video** and select **Start stream**, or type `!live https://www.youtube.com/watch?v=VIDEO_ID`, `!live https://www.twitch.tv/CHANNEL`
   or `!live https://www.twitch.tv/videos/VIDEO_NUMBER`. Replace the placeholder.
   Only use content you have permission to broadcast. An offline channel, a restricted video
   or a region block can prevent playback.
3. Open the bot's screen share in TS6. Playback starts with the first connected viewer.
   The default limit is eight viewers, configurable from 1 to 32. Only clients in the same channel can receive the stream.
4. Use **Stop stream** or type `!livestop` to stop. The bot also ends the share when the source ends, the bot moves
   or disconnects, or no viewers are connected for 90 seconds by default (15–900 seconds).

### Playback controls

**Video** shows the original timeline for on-demand sources with a known duration,
including YouTube videos and Twitch or Kick replays. Live broadcasts, TikTok posts
read through a pipe and sources without a known duration have no timeline.

- Use **Pause** and **Resume** or type `!livepause` and `!liveresume`. This affects everyone.
- Drag the slider or use `!liveseek 90`, `!liveseek 1:30` or `!liveseek 0:01:30` to go to
  the same point. Seeking into a SponsorBlock segment moves to its end.
- The **−10 s** and **+10 s** buttons match `!liveseek -10` and `!liveseek +10`.
  Relative jumps count playable time and skip filtered sections.
- Seeking while paused keeps playback paused. Buffered playback keeps its place for 15 seconds before releasing the readers.
  Resuming after a longer pause or seeking can take a few seconds while the bot reopens the source. Viewers stay in the same screen share.

Music pauses during preparation and streaming. The music queue remains available. A track
that was already paused stays paused. The music commands still control the music player.
A blind test and a video cannot run together. File uploads and video queues
are outside this version.

## Troubleshooting

- **No share appears** — Check the TS6 server, the bot log and yt-dlp. The bot uses the
  configured tool paths, cookies and yt-dlp options. Only HTTP proxies are passed on to
  FFmpeg. Some media URLs require the same source IP for extraction and playback.
- **The share appears but never starts** — Check the advertised address and the UDP range.
  A Docker address is usually unreachable from another computer. Some NATs need a relay.
- **Playback stops or stutters** — Check available upload bandwidth and CPU. FFmpeg must
  support libvpx, libx264 and libopus. Try 720p, automatic codec selection and adaptive bitrate.

## Separate test bot

To try video alongside a music bot, copy [the sample configuration](https://github.com/hessbey/teamspeak-music-bot/blob/main/deploy/video-test.example.toml)
to `deploy/video-test/config.toml`. Set the server address, channel, your TeamSpeak UID
and the bot host's reachable IPv4 address. Use a host where UDP ports 50000–50031 are free.

```sh
docker compose -f compose.video-test.yml up -d --build
```

This starts `WEJDENE-Test` with its own identity and no dashboard. The prefix is `?`.
If you need your UID, send `?uid`, update `admins` in the test file and run
`docker compose -f compose.video-test.yml restart`. Use `?live <link>` and `?livestop`.
Run `docker compose -f compose.video-test.yml down` when finished.

## Developer checks

Run `cargo test --locked two_viewers_receive_audio_and_video -- --ignored` with FFmpeg installed
to exercise two local WebRTC receivers with generated video and audio over H.264 and VP8. Also run
`cargo test --locked -- --ignored twitch_timestamp adaptive_encoder` to test HLS timestamp
discontinuities and RTP continuity after a bitrate change.
Use `cargo test --locked five_viewers -- --ignored --nocapture` to compare frame timestamps
and packet arrival times on five local WebRTC receivers. This does not measure screen delay.
Run `cargo test --locked fractional_source -- --ignored` to check fractional-rate RTP timing.
Run `cargo test --locked sponsorblock_keeps -- --ignored` to check both tracks across a skip.

Run `cargo test --locked playback_controls_preserve -- --ignored` to check pause, resume and repeated seeks.

The separate `ts6_live_roundtrip` test sends actual chat commands. Use only a dedicated test
server with a running bot in the default channel, default prefix and empty admin list.
Set `TS6_TEST_ADDRESS` to its host and port and `TS6_TEST_URL` to an authorized media link.
Set `TS6_TEST_SECONDS` to require sustained media reception on both tracks.
Run `cargo test --locked ts6_live_roundtrip -- --ignored --nocapture`. It connects an independent
Rust viewer, joins the share, receives audio and video, sends `!livestop` and verifies the end
notification. Also check playback, lip sync and late joins in the official TS6 desktop client.
