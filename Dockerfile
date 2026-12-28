# ---------- Dashboard (Next.js, static export) ----------
FROM node:26-trixie-slim AS dashboard
WORKDIR /dashboard
COPY dashboard/package.json dashboard/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY dashboard/ ./
RUN npm run build

# ---------- Build ----------
FROM ubuntu:26.04 AS build
RUN apt-get -o Acquire::Retries=3 update --error-on=any \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      ca-certificates curl build-essential cmake pkg-config libopus-dev libssl-dev \
 && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl --proto '=https' -sSf -o /tmp/rustup-init \
      "https://static.rust-lang.org/rustup/dist/$(uname -m)-unknown-linux-gnu/rustup-init" \
 && chmod +x /tmp/rustup-init \
 && /tmp/rustup-init -y --no-modify-path --profile minimal --default-toolchain stable \
 && rm /tmp/rustup-init
WORKDIR /src
COPY Cargo.toml Cargo.lock build.rs ./
COPY patches ./patches
COPY src ./src
COPY --from=dashboard /dashboard/out ./dashboard/out
RUN cargo build --release --locked && strip target/release/teamspeak-music-bot

# ---------- Deno (JavaScript runtime required by yt-dlp for YouTube) ----------
FROM denoland/deno:bin-2.9.10 AS deno

# ---------- Final image ----------
FROM ubuntu:26.04
LABEL org.opencontainers.image.title="teamspeak-music-bot" \
      org.opencontainers.image.description="Music bot for TeamSpeak 3 and TeamSpeak 6 with a web dashboard" \
      org.opencontainers.image.source="https://github.com/hessbey/teamspeak-music-bot" \
      org.opencontainers.image.licenses="MIT"
RUN apt-get -o Acquire::Retries=3 update --error-on=any \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      ffmpeg python3 python3-venv ca-certificates libopus0 libssl3t64 tini \
 && rm -rf /var/lib/apt/lists/* \
 && (userdel -r ubuntu 2>/dev/null || true) \
 && useradd --uid 1000 --create-home --shell /usr/sbin/nologin bot \
 && python3 -m venv /opt/yt-dlp \
 && /opt/yt-dlp/bin/pip install --no-cache-dir -U "yt-dlp[default]" \
 && chown -R bot:bot /opt/yt-dlp \
 && mkdir -p /data && chown bot:bot /data
# Optional Intel media driver for the video compose overlay.
ARG INTEL_VAAPI=0
RUN if [ "$INTEL_VAAPI" = 1 ]; then \
      apt-get -o Acquire::Retries=3 update --error-on=any \
      && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends intel-media-va-driver-non-free \
      && rm -rf /var/lib/apt/lists/*; \
    fi
COPY --from=deno /deno /usr/local/bin/deno
COPY --from=build /src/target/release/teamspeak-music-bot /usr/local/bin/teamspeak-music-bot
COPY docker/entrypoint.sh /usr/local/bin/entrypoint.sh
RUN chmod 755 /usr/local/bin/entrypoint.sh
ENV PATH=/opt/yt-dlp/bin:$PATH \
    CONFIG=/data/config.toml \
    YTDLP_AUTO_UPDATE=1 \
    RUST_LOG=info \
    HOME=/home/bot
WORKDIR /data
VOLUME /data
# Web dashboard.
EXPOSE 8080
ENTRYPOINT ["/usr/bin/tini", "--", "/usr/local/bin/entrypoint.sh"]
