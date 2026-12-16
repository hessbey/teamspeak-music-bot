# YouTube and Twitch in TeamSpeak 6

**Experimental.** One bot identity publishes one screen share at a time. The server must
advertise `STREAM_P2P`. TeamSpeak 3 continues to support music only. The signalling protocol
is undocumented and can change between releases. See the
[interoperability notes](https://github.com/HoneyBBQ/teamspeak-go/blob/main/docs/streams.md).

## Enable the publisher

Add this section to `data/config.toml` and restart the bot. For Docker, replace the example
IPv4 address with the address viewers can reach on the **bot host**. On a directly connected
machine without Docker or NAT, leave out `advertised_ip` to use local interface addresses.

```toml
[video]
enabled = true
advertised_ip = "192.168.1.20"
```

With Docker bridge networking, merge the following port mapping into
`docker-compose.override.yml`. The default Compose file opens no video ports.

```yaml
services:
  teamspeak-music-bot:
    ports:
      - "50000-50031:50000-50031/udp"
```

Run `docker compose up -d --build` from the project directory to use local source changes.
On a LAN, use the host's LAN address. For Internet viewers behind a router, the host needs
a reachable public address and the same UDP ports forwarded. This version has no TURN relay.
WebRTC peers can see the bot's advertised address. Each viewer consumes additional upload
bandwidth, roughly 2.5 Mbit/s per viewer at the target quality plus transport overhead.

## Start and stop

1. Join the bot's channel. Set an administrator list first if only selected members should
   control video. An empty administrator list allows **everyone in the channel** to start and stop.
2. Type `!live https://www.youtube.com/watch?v=VIDEO_ID`, `!live https://www.twitch.tv/CHANNEL`
   or `!live https://www.twitch.tv/videos/VIDEO_NUMBER`. Replace the placeholder.
   Only use content you have permission to broadcast. An offline channel, a restricted video
   or a region block can prevent playback.
3. Open the bot's screen share in TS6. Playback starts with the first connected viewer.
   Up to eight viewers can join. Only clients in the same channel can receive the stream.
4. Type `!livestop` to stop. The bot also ends the share when the source ends, the bot moves
   or disconnects, or no viewers are connected for 90 seconds.

Music pauses during preparation and streaming. The music queue remains available. A track
that was already paused stays paused. The music commands still control the music player.
A blind test and a video cannot run together. File upload, video seeking and video queues
are outside this version.

## Troubleshooting

- **No share appears** — Check the TS6 server, the bot log and yt-dlp. The bot uses the
  configured tool paths, cookies and yt-dlp options. Only HTTP proxies are passed on to
  FFmpeg. Some media URLs require the same source IP for extraction and playback.
- **The share appears but never starts** — Check the advertised address and the UDP range.
  A Docker address is usually unreachable from another computer. Some NATs need a relay.
- **Playback stops or stutters** — Check available upload bandwidth and CPU. FFmpeg must
  support libvpx and libopus. The bot encodes VP8 at up to 1280×720, 30 fps and stereo Opus
  once, then sends the same packets over separate WebRTC connections.

## Developer checks

Run `cargo test --locked two_viewers_receive_audio_and_video -- --ignored` with FFmpeg installed
to exercise two local WebRTC receivers with generated video and audio.

The separate `ts6_live_roundtrip` test sends actual chat commands. Use only a dedicated test
server with a running bot in the default channel, default prefix and empty admin list.
Set `TS6_TEST_ADDRESS` to its host and port and `TS6_TEST_URL` to an authorized media link.
Run `cargo test --locked ts6_live_roundtrip -- --ignored --nocapture`. It connects an independent
Rust viewer, joins the share, receives audio and video, sends `!livestop` and verifies the end
notification. Also check playback, lip sync and late joins in the official TS6 desktop client.
