#!/usr/bin/env bash
# End-to-end scenario: dashboard login with a TeamSpeak code, channel rule, settings
# permissions (empty or non-empty admin list), blind test (hiding, guesses, excerpt outside the
# intro, queue restored), bot away, listening time (sound muted, away, microphone muted, bot muted
# for the test client only), playlists open to members (added from any channel, edited by their
# author and the admins, UID never sent), removing the playing track from its playlist (skipped,
# not replayed by repeat, kept out, restored; refused during a game and for others' playlists),
# statistics through a nickname change (one member, old lines, merging members and undoing it,
# older nicknames suggested for their owner and never merged by themselves, merges named after a
# reset),
# bot language (French run, then English replies in the chat and the dashboard API), end of
# TeamSpeak sessions and server outage.
#
# Requirements: running Docker daemon, cargo, ffmpeg, yt-dlp, python3, curl and jq.
# Usage, from the repository root: deploy/e2e-blindtest.sh
#
# Optional variables:
#   E2E_DIR         working directory (default: a fresh temporary directory)
#   E2E_HTTP_PORT   dashboard port (default: 8080)
#   E2E_WWW_PORT    port of the server hosting the test tracks (default: 8765)
#   E2E_TS_NAME     TeamSpeak 6 container name (default: ts6, reused if already running)
#   E2E_TS_PORT     TeamSpeak server UDP port (default: 9987)
#   E2E_QUERY_PORT  server HTTP query port (default: 10080)
#   E2E_KEEP=1      keep the container created by the script
#   E2E_SKIP_PAUSE=1  skip step 11 (pauses the TeamSpeak server)
#   TS6_API_KEY     server HTTP query key (otherwise looked up in its logs)
#
# The script does not configure the TeamSpeak 6 server beyond creating it: the HTTP query is
# enabled by TSSERVER_QUERY_HTTP_ENABLED (check the image documentation); without a usable key,
# the "Salle 2" channel is created by a second test client that stays in it.

set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
W="${E2E_DIR:-$(mktemp -d -t tsmb-e2e-XXXXXX)}"
HTTP_PORT="${E2E_HTTP_PORT:-8080}"
WWW_PORT="${E2E_WWW_PORT:-8765}"
TS_NAME="${E2E_TS_NAME:-ts6}"
TS_PORT="${E2E_TS_PORT:-9987}"
QUERY_PORT="${E2E_QUERY_PORT:-10080}"
TS_ADDR="127.0.0.1:$TS_PORT"
BASE="http://127.0.0.1:${HTTP_PORT}"
DATA="$W/data"
PASS="e2e-$(od -An -N6 -tx1 /dev/urandom | tr -d ' \n')"
BOT_BIN="$ROOT/target/release/teamspeak-music-bot"
CLIENT_BIN="$ROOT/target/release/examples/test_client"
BLIND_ID="b1b1b1b1b1b1"
FOND_ID="f0f0f0f0f0f0"
GOUT_ID="a0a0a0a0a0a0"
# Blind test titles (and their form inside a link): never visible during a round.
SECRET_RE='Get Lucky|Get%20Lucky|Papaoutai|Médicament|M%C3%A9dicament|Pharrell'

PASSED=0
FAILED=0
CREATED_TS=0
PAUSED_TS=0
BOT_PID=""
WWW_PID=""
CLIENT_PID=""
GARDIEN_PID=""
MEMBER_PIDS=""

unset TS_ADDRESS TS_PASSWORD TS_NICKNAME TS_CHANNEL TS_CHANNEL_PASSWORD DASHBOARD_PASSWORD

say() { printf '\n== %s\n' "$*"; }
ok() { PASSED=$((PASSED + 1)); printf '  [ok]    %s\n' "$*"; }
ko() { FAILED=$((FAILED + 1)); printf '  [FAIL]  %s\n' "$*"; }
die() { printf '\n[ABORT] %s\n' "$*"; exit 1; }
# check "description" command...: passes if the command succeeds.
check() { local d="$1"; shift; if "$@"; then ok "$d"; else ko "$d"; fi; }

cleanup() {
	exec 5>&- 6>&- 7>&- 8>&-
	for p in "$CLIENT_PID" "$GARDIEN_PID" $MEMBER_PIDS "$BOT_PID" "$WWW_PID"; do
		[ -n "$p" ] && kill "$p" 2>/dev/null
	done
	wait 2>/dev/null
	[ "$PAUSED_TS" = 1 ] && docker unpause "$TS_NAME" >/dev/null 2>&1
	if [ "$CREATED_TS" = 1 ] && [ "${E2E_KEEP:-0}" != 1 ]; then
		docker rm -f "$TS_NAME" >/dev/null 2>&1
	fi
	printf '\nWorking directory: %s\n' "$W"
}
trap cleanup EXIT

# --- Helpers -------------------------------------------------------------------------------

# api METHOD PATH [BODY] [COOKIE_FILE]: response body in $BODY, status in $STATUS.
# Without API_LANG, no Accept-Language header is sent: the bot answers in its own language.
# API_LANG=en|fr api ...: request language for that call only.
# API_ORIGIN=<url> api ...: Origin header, like a browser sends with a POST.
api() {
	local method="$1" path="$2" data="${3:-}" jar="${4:-}"
	local args=(-s -o "$W/body" -w '%{http_code}' -X "$method" -H 'Content-Type: application/json')
	[ -n "${API_LANG:-}" ] && args+=(-H "Accept-Language: $API_LANG")
	[ -n "${API_ORIGIN:-}" ] && args+=(-H "Origin: $API_ORIGIN")
	[ -n "$jar" ] && args+=(-b "$jar" -c "$jar")
	[ -n "$data" ] && args+=(--data "$data")
	STATUS="$(curl "${args[@]}" "$BASE$path")"
	BODY="$(cat "$W/body")"
}
# jqb FILTER: applies a jq filter to the last received body.
jqb() { jq -r "$1" <<<"$BODY" 2>/dev/null; }
is() { [ "$1" = "$2" ] || { echo "    got \"$1\", expected \"$2\""; return 1; }; }

# wait_for SECONDS command...: waits until the command succeeds.
wait_for() {
	local t="$1"; shift
	local end=$((SECONDS + t))
	while [ "$SECONDS" -lt "$end" ]; do
		"$@" && return 0
		sleep 0.5
	done
	return 1
}

# Step sent to the test client (wait|step format).
ts() { printf '%s\n' "$1" >&7; }
# Mark in the client output: the following waits only look at lines added afterwards.
mark() { MARK="$(wc -l <"$W/testeur.out")"; }
since_mark() { tail -n +"$((MARK + 1))" "$W/testeur.out"; }
out_has() { since_mark | grep -qE "$1"; }
# Private messages from the bot received by the test client.
bot_pms() { [ -f "$W/testeur.jsonl" ] && jq -c 'select(.bot and .target == "private")' "$W/testeur.jsonl" 2>/dev/null; }
pm_count() { bot_pms | wc -l; }
last_pm() { bot_pms | tail -1 | jq -r .text; }
pm_after() { [ "$(pm_count)" -gt "$1" ]; }
# Client "[audio]" lines (after the mark with "first") reduced to "packets rms frequency".
audio_lines() {
	local src
	if [ "${1:-}" = first ]; then src="$(since_mark)"; else src="$(cat "$W/testeur.out")"; fi
	grep '^\[audio\]' <<<"$src" | awk '{
		p = 0; r = 0
		for (i = 1; i <= NF; i++) {
			# The value may be attached to the name ("rms=1945") or be in the next field ("rms=   924").
			if ($i ~ /^packets=/) { p = substr($i, 9); if (p == "") p = $(i + 1) }
			if ($i ~ /^rms=/) { r = substr($i, 5); if (r == "") r = $(i + 1) }
		}
		if (match($0, /freq≈ *[0-9]+/)) { f = substr($0, RSTART, RLENGTH); gsub(/[^0-9]/, "", f) } else f = 0
		print p + 0, r + 0, f
	}'
}
# Frequency (Hz) of the last complete second of audio, or of the first one after the mark
# ("first"). A second is written when it ends and averages everything it contains: a second at
# a start, an end or a transition (fade of an excerpt followed by the background resuming) mixes
# two sounds; only full seconds (>= 45 packets out of 50) at full volume give the playback position.
audio_freq() {
	audio_lines "${1:-}" | awk '$1 >= 45 && $2 > 1000 { print $3 }' |
		{ if [ "${1:-}" = first ]; then head -1; else tail -1; fi; }
}
# Audible audio received since the mark, even partial.
audio_since_mark() { audio_lines first | awk '$2 > 200 { found = 1 } END { exit !found }'; }
full_second_since_mark() { [ -n "$(audio_freq first)" ]; }
# Client list considered reliable by the bot (connected for 5 s): required for code logins.
names_ready() { api GET "/api/login/names?q=Te"; [ "$(jqb .available)" = true ]; }
in_range() { [ -n "$1" ] && [ "$1" -ge "$2" ] && [ "$1" -le "$3" ]; }
near() { [ -n "$1" ] && [ -n "$2" ] && [ $(( $1 > $2 ? $1 - $2 : $2 - $1 )) -le "$3" ]; }

phase_is() { api GET /api/blindtest "" "$1"; [ "$(jqb .phase)" = "$2" ]; }

start_bot() {
	RUST_LOG=info "$BOT_BIN" --config "$DATA/config.toml" >>"$W/bot.log" 2>&1 &
	BOT_PID=$!
	wait_for 90 bot_ready || die "the bot did not connect to the TeamSpeak server (see $W/bot.log)"
	api GET /api/login/info
	BOT_NAME="$(jqb .bot_name)"
}
bot_ready() { api GET /api/login/info; [ "$(jqb .ts_login)" = true ]; }
stop_bot() {
	[ -n "$BOT_PID" ] || return 0
	kill -TERM "$BOT_PID" 2>/dev/null
	wait "$BOT_PID" 2>/dev/null
	BOT_PID=""
}

# "Testeur" test client, driven through its standard input (descriptor 7).
start_client() {
	# Set aside the outputs of a previous connection.
	local n
	for n in out jsonl; do [ -f "$W/testeur.$n" ] && mv "$W/testeur.$n" "$W/testeur-$SECONDS.$n"; done
	rm -f "$W/testeur.fifo"
	mkfifo "$W/testeur.fifo"
	"$CLIENT_BIN" --name Testeur --identity "$W/testeur.json" --bot-name "$BOT_NAME" \
		--code-file "$W/code" --log "$W/testeur.jsonl" "$TS_ADDR" - <"$W/testeur.fifo" >>"$W/testeur.out" 2>&1 &
	CLIENT_PID=$!
	exec 7>"$W/testeur.fifo"
	wait_for 30 grep -q '^\[test\] bot: ' "$W/testeur.out" || die "the test client does not see the bot (see $W/testeur.out)"
}

# Extra test clients (regular members): NAME DESCRIPTOR. Outputs in $W/NAME.*,
# steps sent with to_member DESCRIPTOR "wait|step".
start_member() {
	local nom="$1" fd="$2" f="$W/$1"
	rm -f "$f.fifo"
	mkfifo "$f.fifo"
	"$CLIENT_BIN" --name "$nom" --identity "$f.json" --bot-name "$BOT_NAME" \
		--code-file "$f.code" --log "$f.jsonl" "$TS_ADDR" - <"$f.fifo" >>"$f.out" 2>&1 &
	MEMBER_PIDS="$MEMBER_PIDS $!"
	eval "exec $fd>\"\$f.fifo\""
	wait_for 30 grep -q '^\[test\] bot: ' "$f.out" || die "the client \"$nom\" does not see the bot (see $f.out)"
}
to_member() { printf '%s\n' "$2" >&"$1"; }
# Private messages from the bot received by the client NAME.
member_pms() { [ -f "$W/$1.jsonl" ] && jq -c 'select(.bot and .target == "private")' "$W/$1.jsonl" 2>/dev/null; }
member_pm_count() { member_pms "$1" | wc -l; }
# Nickname suggested by the site's autocompletion.
name_listed() { api GET "/api/login/names?q=$(jq -rn --arg n "${1:0:3}" '$n|@uri')"; [ "$(jq -r --arg n "$1" '.names | index($n) != null' <<<"$BODY")" = true ]; }

# Login with a code requested from the site; cookie in the given file. "Testeur" client by
# default, or the one named in the second argument (started by start_member).
code_login() {
	local jar="$1" nom="${2:-Testeur}" code="$W/code"
	[ "$nom" = Testeur ] || code="$W/$nom.code"
	rm -f "$code" "$jar"
	# Right after startup, the bot answers 503 bot_offline until its client list is reliable.
	wait_for 15 names_ready || { echo "    client list never reliable"; return 1; }
	wait_for 15 name_listed "$nom" || { echo "    \"$nom\" missing from the client list"; return 1; }
	api POST /api/login/code "$(jq -cn --arg n "$nom" '{name: $n}')"
	[ "$STATUS" = 200 ] || { echo "    /api/login/code : $STATUS $BODY"; return 1; }
	CHALLENGE="$(jqb .challenge)"
	wait_for 15 test -s "$code" || { echo "    code not received in private"; return 1; }
	api POST /api/login/verify "{\"challenge\":\"$CHALLENGE\",\"code\":\"$(cat "$code")\"}" "$jar"
	[ "$STATUS" = 200 ]
}

# The bot language is set explicitly: the checks below expect French, until the "Bot language"
# section switches to English from the dashboard and back.
write_config() {
	local admins="$1"
	cat >"$DATA/config.toml" <<EOF
[server]
address = "$TS_ADDR"
nickname = "Barde-e2e"

[bot]
language = "fr"
admins = [$admins]

[idle]
away_minutes = 1

[dashboard]
password = '$PASS'
listen = "127.0.0.1:$HTTP_PORT"
EOF
}

url_of() { printf 'http://127.0.0.1:%s/%s' "$WWW_PORT" "$(jq -rn --arg f "$1" '$f | @uri')"; }

# --- Setup ---------------------------------------------------------------------------------

for c in docker cargo ffmpeg yt-dlp python3 curl jq; do
	command -v "$c" >/dev/null || die "command not found: $c"
done
docker info >/dev/null 2>&1 || die "the Docker daemon does not respond"
mkdir -p "$DATA" "$W/www"
echo "Working directory: $W"
# A history left by an older version, readable by everyone: made private at start.
: >"$DATA/history.jsonl"
chmod 644 "$DATA/history.jsonl"

say "Build"
(cd "$ROOT" && cargo build --release --bin teamspeak-music-bot --example test_client) || die "build failed"

say "TeamSpeak 6 server"
RUNNING="$(docker inspect -f '{{.State.Running}}' "$TS_NAME" 2>/dev/null)"
if [ "$RUNNING" = true ]; then
	echo "Container \"$TS_NAME\" already running: reused."
elif [ "$RUNNING" = false ]; then
	echo "Container \"$TS_NAME\" stopped: restarted."
	docker start "$TS_NAME" >/dev/null || die "could not restart the container \"$TS_NAME\""
	sleep 10
else
	docker run -d --name "$TS_NAME" -p "$TS_PORT:9987/udp" -p 30033:30033 -p "$QUERY_PORT:10080" \
		-e TSSERVER_LICENSE_ACCEPTED=accept -e TSSERVER_QUERY_HTTP_ENABLED=true \
		teamspeaksystems/teamspeak6-server:latest >/dev/null || die "could not start the TeamSpeak 6 server"
	CREATED_TS=1
	sleep 15
fi
API_KEY="${TS6_API_KEY:-$(docker logs "$TS_NAME" 2>&1 | grep -oiE 'api[ _-]?key[^A-Za-z0-9+/=]*[A-Za-z0-9+/=_-]{16,}' | tail -1 | grep -oE '[A-Za-z0-9+/=_-]{16,}$')}"

say "Channel \"Salle 2\""
SALLE2=""
if [ -n "$API_KEY" ]; then
	r="$(curl -s -H "x-api-key: $API_KEY" "http://127.0.0.1:$QUERY_PORT/1/channelcreate?channel_name=Salle%202&channel_flag_permanent=1")"
	c="$(jq -r '.status.code // empty' <<<"$r" 2>/dev/null)"
	# 771: the channel already exists.
	if [ "$c" = 0 ] || [ "$c" = 771 ]; then SALLE2=requete; echo "Created (or already present) through the HTTP query."; fi
fi
if [ -z "$SALLE2" ]; then
	echo "HTTP query unavailable: temporary channel created by the \"Gardien\" client."
	rm -f "$W/gardien.fifo"
	mkfifo "$W/gardien.fifo"
	"$CLIENT_BIN" --name Gardien --identity "$W/gardien.json" "$TS_ADDR" "0|MKCHAN Salle 2" - \
		<"$W/gardien.fifo" >"$W/gardien.out" 2>&1 &
	GARDIEN_PID=$!
	exec 8>"$W/gardien.fifo"
	wait_for 30 grep -q 'MKCHAN Salle 2' "$W/gardien.out" || die "the \"Gardien\" client did not connect"
	sleep 2
	SALLE2=gardien
fi

say "Tracks and library"
for f in "Daft Punk - Get Lucky (feat. Pharrell Williams)" "Stromae - Papaoutai" "Niska, Booba - Médicament" "Fond sonore - Glissando"; do
	# Frequency rising over time (200 to 2,000 Hz over 240 s): it gives the playback position.
	[ -s "$W/www/$f.mp3" ] || ffmpeg -nostdin -loglevel error -y -f lavfi \
		-i "aevalsrc=0.5*sin(2*PI*(200*t+3.75*t*t)):s=48000:d=240" -ac 2 -b:a 128k "$W/www/$f.mp3" ||
		die "could not generate \"$f\""
done
python3 -m http.server "$WWW_PORT" --bind 127.0.0.1 --directory "$W/www" >"$W/www.log" 2>&1 &
WWW_PID=$!
# Duration and metadata written in advance: yt-dlp's generic extractor does not give an MP3's duration.
jq -n --arg a "$(url_of 'Daft Punk - Get Lucky (feat. Pharrell Williams).mp3')" \
	--arg b "$(url_of 'Stromae - Papaoutai.mp3')" --arg c "$(url_of 'Niska, Booba - Médicament.mp3')" \
	--arg d "$(url_of 'Fond sonore - Glissando.mp3')" --arg bid "$BLIND_ID" --arg fid "$FOND_ID" --arg gid "$GOUT_ID" '
	def track($t; $u; $m): { title: $t, source: { Url: $u }, duration: 240, link: $u } + (if $m then { meta: $m } else {} end);
	{ playlists: [
		{ id: $bid, name: "Blind e2e", source_url: "", source: "file", imported_at: 0, updated_at: 0, tracks: [
			track("Daft Punk - Get Lucky (feat. Pharrell Williams)"; $a; { track: "Get Lucky", artists: ["Daft Punk", "Pharrell Williams"] }),
			track("Stromae - Papaoutai"; $b; null),
			track("Niska, Booba - Médicament"; $c; { track: "Médicament", artists: ["Niska", "Booba"] })
		] },
		{ id: $fid, name: "Fond e2e", source_url: "", source: "file", imported_at: 0, updated_at: 0, tracks: [
			track("Fond sonore - Glissando"; $d; null)
		] },
		# Same sound under three links (the query string is ignored by the file server).
		{ id: $gid, name: "Goûts e2e", source_url: "", source: "file", imported_at: 0, updated_at: 0, tracks: [
			track("Goût 1"; "\($d)?g=1"; null), track("Goût 2"; "\($d)?g=2"; null), track("Goût 3"; "\($d)?g=3"; null)
		] }
	] }' >"$DATA/library.json"

say "Bot and test client"
# Right after a previous run (server paused), the server keeps the old clients for a while:
# the bot and the test clients would then get another nickname.
leftovers() {
	curl -s -H "x-api-key: $API_KEY" "http://127.0.0.1:$QUERY_PORT/1/clientlist" 2>/dev/null |
		jq -e '[.body[]?.client_nickname | select(test("^(Barde-e2e|Testeur|Arthur|Perceval)[0-9]*$"))] | length == 0' >/dev/null
}
if [ -n "$API_KEY" ] && ! leftovers; then
	echo "Clients from a previous run still connected: waiting for them to leave."
	wait_for 180 leftovers || die "clients from a previous run still connected to the TeamSpeak server"
fi
write_config ""
start_bot
echo "Bot: $BOT_NAME"
[ "$BOT_NAME" = Barde-e2e ] || die "bot nickname \"$BOT_NAME\": another \"Barde-e2e\" client is connected"
check "older history.jsonl made readable by its owner only" is "$(stat -c %a "$DATA/history.jsonl")" 600
start_client
# UID assigned by the server, as `!uid` gives it: a TeamSpeak 6 server does not use the UID
# that --print-uid computes locally (TeamSpeak 3 formula).
n="$(pm_count)"
ts "0|PM !uid"
wait_for 10 pm_after "$n" || die "no answer from the bot to !uid (see $W/testeur.out)"
TESTEUR_UID="$(last_pm | sed -n 's/^Ton identifiant TeamSpeak : \[b\]\([^[]*\)\[\/b\].*/\1/p')"
[ -n "$TESTEUR_UID" ] || die "UID missing from the answer to !uid: $(last_pm)"
echo "Test client UID: $TESTEUR_UID"
api GET /api/login/info
check "bot language from config.toml: fr" is "$(jqb .lang)" fr
api GET /api/state  # 401 expected: no session
check "/api/state without a session → 401 auth_required" is "$STATUS/$(jqb .code)" "401/auth_required"

# --- 1. Autocompletion --------------------------------------------------------------------

say "1. Nickname autocompletion"
wait_for 20 names_ready
check "q=Te contains \"Testeur\"" is "$(jqb '.names | index("Testeur") != null')" true
api GET "/api/login/names?q=$(jq -rn --arg n "${BOT_NAME:0:2}" '$n|@uri')"
check "the bot is never suggested" is "$(jq -r --arg b "$BOT_NAME" '.names | index($b) == null' <<<"$BODY")" true
api GET "/api/login/names?q=T"
check "q=T → no suggestion" is "$(jqb '.names | length')" 0

# --- 2. Code login --------------------------------------------------------------------------

say "2. Code login"
JAR="$W/cookies-ts"
rm -f "$W/code" "$JAR"
api POST /api/login/code '{"name":"Testeur"}'
check "/api/login/code → 200" is "$STATUS" 200
CHALLENGE="$(jqb .challenge)"
check "code received in a private message" wait_for 15 test -s "$W/code"
CODE="$(cat "$W/code" 2>/dev/null)"
WRONG="$(printf '%06d' $(( (10#${CODE:-0} + 1) % 1000000 )))"
api POST /api/login/verify "{\"challenge\":\"$CHALLENGE\",\"code\":\"$WRONG\"}" "$JAR"
check "wrong code → 400 bad_code" is "$STATUS/$(jqb .code)" "400/bad_code"
api POST /api/login/verify "{\"challenge\":\"$CHALLENGE\",\"code\":\"$CODE\"}" "$JAR"
check "right code → 200 and cookie" is "$STATUS/$(grep -c tsmb_session "$JAR" 2>/dev/null)" "200/1"

JAR2="$W/cookies-connexion"
rm -f "$W/code" "$JAR2"
ts "0|PM !connexion"
check "!connexion → code received in private" wait_for 15 test -s "$W/code"
api POST /api/login/verify "{\"name\":\"Testeur\",\"code\":\"$(cat "$W/code" 2>/dev/null)\"}" "$JAR2"
check "!connexion code → 200 and cookie" is "$STATUS/$(grep -c tsmb_session "$JAR2" 2>/dev/null)" "200/1"

# --- 3. State ------------------------------------------------------------------------------

say "3. TeamSpeak session state"
api GET /api/state "" "$JAR"
BOT_CHANNEL_ID="$(jqb .channel_id)"
BOT_CHANNEL="$(jqb '.channel_id as $c | .channels[] | select(.id == $c) | .name')"
check "me.kind = teamspeak" is "$(jqb .me.kind)" teamspeak
check "me.in_channel = true" is "$(jqb .me.in_channel)" true
check "me.channel_id = bot channel" is "$(jqb .me.channel_id)" "$BOT_CHANNEL_ID"
check "empty bot.admins: me.role = admin, admins_open" is "$(jqb '"\(.me.role)/\(.me.admins_open)"')" "admin/true"
check "me.uid = UID given by !uid" is "$(jqb .me.uid)" "$TESTEUR_UID"
check "empty bot.admins: settings closed (can.settings = false)" is "$(jqb .me.can.settings)" false
api GET /api/config "" "$JAR"
check "settings refused → 403" is "$STATUS/$(jqb .code)" "403/forbidden"
check "... the refusal gives the identifier" bash -c 'grep -qF -- "$1" <<<"$2"' _ "$TESTEUR_UID" "$(jqb .error)"

# --- 4. Requested by -----------------------------------------------------------------------

say "4. \"Requested by\" from the site"
api POST /api/action "{\"action\":\"play\",\"query\":\"$(url_of 'Fond sonore - Glissando.mp3')\"}" "$JAR"
check "play → 200" is "$STATUS" 200
requested_by_testeur() { api GET /api/state "" "$JAR"; [ "$(jqb .current.requested_by)" = Testeur ]; }
check "current.requested_by = Testeur" wait_for 40 requested_by_testeur
api POST /api/action '{"action":"skip"}' "$JAR"
check "skip → 200" is "$STATUS" 200

# --- 5. Channel rule -----------------------------------------------------------------------

say "5. Channel rule"
ts "0|MOVE Salle 2"
not_in_channel() { api GET /api/state "" "$JAR"; [ "$(jqb .me.in_channel)" = false ] && [ "$(jqb .me.presence)" = present ]; }
check "in \"Salle 2\": me.in_channel = false" wait_for 10 not_in_channel
api POST /api/action '{"action":"pause"}' "$JAR"
check "pause outside the channel → 403 not_in_channel" is "$STATUS/$(jqb .code)" "403/not_in_channel"
mark
ts "0|PM !play x"
ts "0|WAITPM Tu dois être dans mon canal"
check "!play outside the channel → refused in private" wait_for 20 out_has 'WAITPM: received'
n="$(pm_count)"
ts "0|PM !np"
check "!np outside the channel → normal answer" wait_for 10 pm_after "$n"
check "... without refusal" bash -c '! grep -q "Tu dois être" <<<"$1"' _ "$(last_pm)"
ts "0|MOVE $BOT_CHANNEL"
in_channel() { api GET /api/state "" "$JAR"; [ "$(jqb .me.in_channel)" = true ]; }
check "back in the bot channel" wait_for 10 in_channel

# --- 6. Blind test -------------------------------------------------------------------------

say "6. Blind test"
api POST "/api/playlists/$FOND_ID/play" '{"mode":"append"}' "$JAR"
check "playing the background playlist → 200" is "$STATUS" 200
playing_fond() { api GET /api/state "" "$JAR"; [[ "$(jqb .current.title)" == "Fond sonore"* ]] && [ "$(jqb .paused)" = false ]; }
check "background track playing" wait_for 40 playing_fond
api GET /api/state "" "$JAR"
check "current.playlist = background playlist, origin \"Fond e2e\"" is "$(jqb .current.playlist)/$(jqb .origin.name)" "$FOND_ID/Fond e2e"
sleep 25
F_BEFORE="$(audio_freq)"
echo "    frequency before the game: ${F_BEFORE:-?} Hz"
api POST /api/blindtest/start '{"playlists":["'"$BLIND_ID"'"],"rounds":3,"round_secs":10,"reveal_secs":3,"lobby_secs":0}' "$JAR"
check "start → 200 \"Blind test lancé : 3 manches.\"" is "$STATUS/$(jqb .message)" "200/Blind test lancé : 3 manches."
check "round 1 started" wait_for 90 phase_is "$JAR" round
mark
api GET /api/state "" "$JAR"
STATE_BODY="$BODY"
check "/api/state contains no title" bash -c '! grep -qE "$1" <<<"$2"' _ "$SECRET_RE|Fond sonore" "$STATE_BODY"
check "queue_hidden = true" is "$(jqb .queue_hidden)" true
check "no origin playlist, no current.playlist" is "$(jqb .origin)/$(jqb .current.playlist)" "null/null"
check "displayed title \"Blind test — manche 1/3\"" is "$(jqb .current.title)" "Blind test — manche 1/3"
api GET /api/blindtest "" "$JAR"
check "/api/blindtest contains no title" bash -c '! grep -qE "$1" <<<"$2"' _ "$SECRET_RE" "$BODY"
api GET /api/lyrics "" "$JAR"
check "/api/lyrics → 409" is "$STATUS/$(jqb .code)" "409/blindtest_running"
api POST /api/blindtest/guess '{"text":"zzz qqq"}' "$JAR"
check "wrong guess → found: []" is "$STATUS/$(jqb '.found | length')" "200/0"
FOUND=""
for g in "Get Lucky" "Papaoutai" "Médicament"; do
	sleep 0.6
	api POST /api/blindtest/guess "$(jq -cn --arg t "$g" '{text: $t}')" "$JAR"
	if [ "$(jqb '.found | length')" -gt 0 ] 2>/dev/null; then FOUND="$g"; break; fi
done
echo "    title found: ${FOUND:-none}"
check "right guess → points > 0" is "$(jqb '(.found[0].points // 0) > 0 and .score > 0')" true
wait_for 5 full_second_since_mark
F_ROUND="$(audio_freq first)"
echo "    frequency during the round: ${F_ROUND:-?} Hz"
# Start picked between 15 % and 70 % of the duration (36 s to 168 s here): never the intro.
check "excerpt outside the intro (440 to 1,600 Hz)" in_range "${F_ROUND:-0}" 440 1600

n="$(pm_count)"
ts "0|PM !np"
check "!np during the game → answer" wait_for 10 pm_after "$n"
NP="$(last_pm)"
check "... \"Blind test en cours\", without title" bash -c 'grep -q "Blind test en cours" <<<"$2" && ! grep -qE "$1" <<<"$2"' _ "$SECRET_RE" "$NP"
mark
ts "0|PM !play x"
ts "0|WAITPM Blind test en cours"
check "!play during the game → refused" wait_for 20 out_has 'WAITPM: received'
api POST /api/action '{"action":"dislike","id":0}' "$JAR"
check "dislike during the game → 409 blindtest_running" is "$STATUS/$(jqb .code)" "409/blindtest_running"
mark
ts "0|PM !jaimepas"
ts "0|WAITPM la partie se pilote depuis le tableau de bord"
check "!jaimepas during the game → refused" wait_for 20 out_has 'WAITPM: received'

# --- 7. End of game -----------------------------------------------------------------------

say "7. End of game"
check "game finished" wait_for 150 phase_is "$JAR" finished
mark
one_game() { [ "$(wc -l <"$DATA/blindtest.jsonl" 2>/dev/null | tr -d ' ')" = 1 ]; }
check "blindtest.jsonl: one game" wait_for 5 one_game
api GET /api/blindtest/leaderboard "" "$JAR"
check "leaderboard: solo game has no entry" is "$(jqb '.entries | length')" 0
check "recent_games[0].solo = true" is "$(jqb '.recent_games[0].solo')" true
check "the previous queue resumes" wait_for 20 playing_fond
sleep 4
F_AFTER="$(audio_freq first)"
echo "    frequency on resume: ${F_AFTER:-?} Hz (before: ${F_BEFORE:-?} Hz)"
check "resumed where it was interrupted (± 80 Hz)" near "${F_AFTER:-}" "${F_BEFORE:-}" 80

# --- 7b. Removing the playing track from its playlist ---------------------------------------

say "7b. Removing the playing track from its playlist"
api POST /api/action '{"action":"loop","mode":"queue"}' "$JAR"
check "repeat the whole queue → 200" is "$STATUS" 200
api POST "/api/playlists/$GOUT_ID/play" '{"mode":"replace"}' "$JAR"
check "playlist \"Goûts e2e\" replaces the queue → 200" is "$STATUS" 200
# current_is TITLE: that track plays, queued from "Goûts e2e".
current_is() { api GET /api/state "" "$JAR"; [ "$(jqb .current.title)/$(jqb .origin.id)" = "$1/$GOUT_ID" ]; }
check "\"Goût 1\" playing, origin = Goûts e2e" wait_for 40 current_is "Goût 1"
check "... origin: no author, mine = false (admin: allowed anyway)" is "$(jqb '"\(.origin.added_by)/\(.origin.mine)"')" "null/false"
api POST /api/action "{\"action\":\"dislike\",\"id\":$(( $(jqb .current.id) + 1000 ))}" "$JAR"
check "dislike of a track no longer playing → 409 track_changed" is "$STATUS/$(jqb .code)" "409/track_changed"
api GET /api/state "" "$JAR"
api POST /api/action "{\"action\":\"dislike\",\"id\":$(jqb .current.id)}" "$JAR"
check "dislike → 200 \"« Goût 1 » retiré de « Goûts e2e »…\"" is "$STATUS/$(jqb .message)" \
	"200/« Goût 1 » retiré de « Goûts e2e » (il peut être remis depuis la page Playlists)."
check "\"Goût 2\" plays next" wait_for 20 current_is "Goût 2"
api GET "/api/playlists/$GOUT_ID" "" "$JAR"
check "playlist: 2 tracks left, 1 removed (\"Goût 1\", by Testeur)" \
	is "$(jqb '"\(.tracks | length)/\(.removed | length)/\(.removed[0].track.title)/\(.removed[0].by)"')" "2/1/Goût 1/Testeur"
GOUT1_KEY="$(jqb '.removed[0].key')"
check "library.json: removed track saved" is "$(jq -r --arg id "$GOUT_ID" '.playlists[] | select(.id == $id) | .removed[0].track.title' "$DATA/library.json")" "Goût 1"
n="$(pm_count)"
ts "0|PM !jaimepas"
check "!jaimepas → answer" wait_for 10 pm_after "$n"
check "... \"👎 Goût 2 retiré de « Goûts e2e » et passé.\"" bash -c 'grep -qF "👎 Goût 2 retiré de « Goûts e2e » et passé." <<<"$1"' _ "$(last_pm)"
check "\"Goût 3\" plays next" wait_for 20 current_is "Goût 3"
check "repeat queue: neither removed track came back" is "$(jqb '"\(.queue_len)/\([.queue[].title] | join(","))"')" "0/"
api GET /api/playlists "" "$JAR"
check "list: removed_count = 2" is "$(jq -r --arg id "$GOUT_ID" '.[] | select(.id == $id) | "\(.count)/\(.removed_count)"' <<<"$BODY")" "1/2"
api POST "/api/playlists/$GOUT_ID/restore" "$(jq -cn --arg k "$GOUT1_KEY" '{key: $k}')" "$JAR"
check "restore \"Goût 1\" → 200" is "$STATUS/$(jqb .message)" "200/« Goût 1 » est de nouveau dans « Goûts e2e »."
api GET "/api/playlists/$GOUT_ID" "" "$JAR"
check "... back in first position, 1 removed left" is "$(jqb '"\(.tracks[0].title)/\(.tracks | length)/\(.removed | length)"')" "Goût 1/2/1"
api POST "/api/playlists/$GOUT_ID/restore" "$(jq -cn --arg k "$GOUT1_KEY" '{key: $k}')" "$JAR"
check "restore it again → 400" is "$STATUS/$(jqb .error)" "400/Ce titre n'est plus dans la liste des titres retirés."
# A track added by hand: nothing to take it out of.
api POST /api/action "{\"action\":\"play\",\"query\":\"$(url_of 'Fond sonore - Glissando.mp3')?main=1\",\"next\":true}" "$JAR"
check "track added by hand → 200" is "$STATUS" 200
api POST /api/action '{"action":"skip"}' "$JAR"
by_hand() { api GET /api/state "" "$JAR"; [ "$(jqb .origin)" = null ] && [ "$(jqb .current.title)" != "Goût 3" ] && [ "$(jqb .current)" != null ]; }
check "track added by hand playing: origin = null" wait_for 40 by_hand
n="$(pm_count)"
ts "0|PM !dislike"
check "!dislike → answer" wait_for 10 pm_after "$n"
check "... \"Ce titre ne vient pas d'une playlist enregistrée : !skip pour le passer.\"" \
	is "$(last_pm)" "Ce titre ne vient pas d'une playlist enregistrée : !skip pour le passer."
api POST /api/action '{"action":"loop","mode":"off"}' "$JAR"

# --- 8. Bot away --------------------------------------------------------------------------

say "8. Game started while the bot is \"away\""
api POST /api/action '{"action":"stop"}' "$JAR"
check "stop → 200" is "$STATUS" 200
away() { api GET /api/state "" "$JAR"; [ "$(jqb .away)" = true ]; }
check "bot \"away\" after one minute without music" wait_for 100 away
api POST /api/blindtest/start '{"playlists":["'"$BLIND_ID"'"],"rounds":3,"round_secs":10,"reveal_secs":3,"lobby_secs":0}' "$JAR"
check "start → 200" is "$STATUS" 200
check "round 1 started" wait_for 90 phase_is "$JAR" round
mark
sleep 3
check "audio received" audio_since_mark
api POST /api/blindtest/stop '{}' "$JAR"
check "stop → \"Partie arrêtée.\"" is "$STATUS/$(jqb .message)" "200/Partie arrêtée."

# --- 9. Leaving the server -----------------------------------------------------------------

say "9. TeamSpeak client leaves"
ts "0|QUIT"
exec 7>&-
wait "$CLIENT_PID" 2>/dev/null
CLIENT_PID=""
ts_left() { api GET /api/state "" "$JAR"; [ "$STATUS/$(jqb .code)" = "401/ts_left" ]; }
check "session ended: 401 ts_left" wait_for 40 ts_left

# --- 10. Password --------------------------------------------------------------------------

say "10. Admin password"
OJAR="$W/cookies-owner"
api POST /api/login "{\"password\":\"$PASS\"}" "$OJAR"
check "password login → 200" is "$STATUS" 200
api GET /api/state "" "$OJAR"
check "me.role = owner" is "$(jqb .me.role)/$(jqb .me.kind)" "owner/password"
check "me.uid = null, settings open" is "$(jqb '"\(.me.uid)/\(.me.can.settings)"')" "null/true"
api GET /api/config "" "$OJAR"
check "settings (password) → 200" is "$STATUS" 200
api POST /api/action '{"action":"volume","value":40}' "$OJAR"
check "action allowed outside the channel (volume)" is "$STATUS" 200

say "Listening history"
stop_bot
check "history.jsonl: \"by\": \"Testeur\"" grep -q '"by":"Testeur"' "$DATA/history.jsonl"
check "history.jsonl: no excerpt" bash -c '! grep -qE "$1" "$2"' _ "$SECRET_RE" "$DATA/history.jsonl"

# --- Second pass: admins defined -----------------------------------------------------------

say "Second pass: admin list with the test client's UID"
write_config "\"$TESTEUR_UID\""
start_bot
start_client
JAR="$W/cookies-ts2"
check "code login" code_login "$JAR"
api GET /api/state "" "$JAR"
check "me.role = admin, admins_open = false" is "$(jqb '"\(.me.role)/\(.me.admins_open)"')" "admin/false"
check "listed admin: can.settings = true" is "$(jqb .me.can.settings)" true
api GET /api/config "" "$JAR"
check "settings open → 200" is "$STATUS/$(jqb '.bot.admins | length')" "200/1"
CFG="$BODY"
# Change sent the way the dashboard does it (ConfigEdit sections), based on the settings read.
config_edit() {
	jq -c "$1"' | {
		server: { address: .server.address, nickname: .server.nickname, channel: .server.channel, password: null, channel_password: null },
		bot: .bot, audio: .audio, tools: .tools, spotify: { client_id: .spotify.client_id, client_secret: null }, idle: .idle,
		dashboard: { allowed_networks: .dashboard.allowed_networks, session_hours: .dashboard.session_hours, trusted_proxies: .dashboard.trusted_proxies }
	}' <<<"$CFG"
}
api POST /api/config "$(config_edit '.bot.max_queue = 900')" "$JAR"
check "saving a setting → 200" is "$STATUS" 200
api GET /api/config "" "$JAR"
check "... setting applied" is "$(jqb .bot.max_queue)" 900
api POST /api/config "$(config_edit '.bot.admins = []')" "$JAR"
check "removing oneself from the list → 403" is "$STATUS/$(jqb .code)" "403/forbidden"
api POST /api/password '{"current":"x","new":"y"}' "$JAR"
check "dashboard password → 403" is "$STATUS/$(jqb .code)" "403/forbidden"

# --- Listening time ------------------------------------------------------------------------

say "Listening time: sound muted, away, microphone muted"
HIST_BEFORE="$(wc -l <"$DATA/history.jsonl" 2>/dev/null | tr -d ' ')"
api POST /api/action "{\"action\":\"play\",\"query\":\"$(url_of 'Fond sonore - Glissando.mp3')\"}" "$JAR"
check "play → 200" is "$STATUS" 200
check "background track playing" wait_for 40 playing_fond
# 8 s listening, 8 s sound muted, 8 s away, 8 s microphone muted: only the 16 s in the middle are missing.
sleep 8
ts "0|MUTE"
sleep 8
ts "0|UNMUTE"
ts "0|AWAY Parti manger"
sleep 8
ts "0|BACK"
ts "0|MICMUTE"
sleep 8
ts "0|MICUNMUTE"
api POST /api/action '{"action":"skip"}' "$JAR"
check "skip → 200" is "$STATUS" 200
new_entry() { tail -n +"$((${HIST_BEFORE:-0} + 1))" "$DATA/history.jsonl" 2>/dev/null | grep '"end":"passe"' | tail -1; }
has_new_entry() { [ -n "$(new_entry)" ]; }
check "track recorded in the history" wait_for 10 has_new_entry
ENTRY="$(new_entry)"
PLAYED="$(jq -r .secs <<<"$ENTRY" 2>/dev/null)"
HEARD="$(jq -r '.heard.Testeur // 0' <<<"$ENTRY" 2>/dev/null)"
echo "    played: ${PLAYED:-?} s, heard by Testeur: ${HEARD:-?} s"
check "muted sound and away not counted, muted microphone counted (16 ± 4 s removed)" \
	near "$(( ${PLAYED:-0} - ${HEARD:-0} ))" 16 4

say "Listening time: bot muted for the test client only (clientmute)"
HIST_BEFORE="$(wc -l <"$DATA/history.jsonl" 2>/dev/null | tr -d ' ')"
api POST /api/action "{\"action\":\"play\",\"query\":\"$(url_of 'Fond sonore - Glissando.mp3')\"}" "$JAR"
check "play → 200" is "$STATUS" 200
check "background track playing" wait_for 40 playing_fond
listening_has() { api GET /api/state "" "$JAR"; [ "$(jqb '.listening | index("Testeur") != null')" = "$1" ]; }
check "Testeur among the listeners" wait_for 5 listening_has true
# 10 s listening, 20 s with the bot muted for Testeur only, 10 s listening: the 20 s in the middle are missing.
sleep 10
mark
MUTE_T=$SECONDS
ts "0|MUTEBOT"
check "mute detected: Testeur is no longer among the listeners" wait_for 15 listening_has false
REST=$(( 20 - (SECONDS - MUTE_T) ))
[ "$REST" -gt 0 ] && sleep "$REST"
ts "0|UNMUTEBOT"
check "clientmute and clientunmute accepted by the server" bash -c '! grep -q "command refused" <<<"$1"' _ "$(since_mark)"
check "among the listeners again" wait_for 15 listening_has true
sleep 2
api POST /api/action '{"action":"skip"}' "$JAR"
check "skip → 200" is "$STATUS" 200
check "track recorded in the history" wait_for 10 has_new_entry
ENTRY="$(new_entry)"
PLAYED="$(jq -r .secs <<<"$ENTRY" 2>/dev/null)"
HEARD="$(jq -r '.heard.Testeur // 0' <<<"$ENTRY" 2>/dev/null)"
echo "    played: ${PLAYED:-?} s, heard by Testeur: ${HEARD:-?} s"
check "bot muted for this client only not counted (20 ± 6 s removed)" \
	near "$(( ${PLAYED:-0} - ${HEARD:-0} ))" 20 6
check "history: one listener at the end of the track" is "$(jq -r .listeners <<<"$ENTRY" 2>/dev/null)" 1

# --- Playlists open to members ---------------------------------------------------------------

say "Playlists open to members: added from anywhere, edited by their author"
# Testeur stays an admin (list above); Arthur and Perceval are regular members.
# pl FIELD ID: field of a playlist from the last received list.
pl() { jq -r --arg id "$2" ".[] | select(.id == \$id) | $1" <<<"$BODY" 2>/dev/null; }
# No UID in a body sent to a member: neither a "uid" key nor the identifier of any client.
no_uid() {
	local u
	grep -q '"uid"' <<<"$1" && { echo "    \"uid\" key present"; return 1; }
	for u in "$TESTEUR_UID" "$ARTHUR_UID" "$PERCEVAL_UID"; do
		[ -n "$u" ] && grep -qF -- "$u" <<<"$1" && { echo "    UID \"$u\" present"; return 1; }
	done
	return 0
}
# is_no_uid GOT EXPECTED BODY: like "is", and no UID in the body.
is_no_uid() { is "$1" "$2" && no_uid "$3"; }
api POST /api/action "{\"action\":\"play\",\"query\":\"$(url_of 'Fond sonore - Glissando.mp3')\"}" "$JAR"
check "play (admin) → 200" is "$STATUS" 200
check "background track playing" wait_for 40 playing_fond
api POST /api/playlists/from-queue '{"name":"File de Testeur"}' "$JAR"
check "admin: queue saved → 200" is "$STATUS" 200
start_member Arthur 5
start_member Perceval 6
AJAR="$W/cookies-arthur"
BJAR="$W/cookies-perceval"
check "Arthur's code login" code_login "$AJAR" Arthur
check "Perceval's code login" code_login "$BJAR" Perceval
api GET /api/state "" "$BJAR"
PERCEVAL_UID="$(jqb .me.uid)"
check "Perceval: regular member, adding allowed (can.library)" is "$(jqb '"\(.me.role)/\(.me.can.admin)/\(.me.can.library)"')" "member/false/true"
to_member 5 "0|MOVE Salle 2"
arthur_away() { api GET /api/state "" "$AJAR"; [ "$(jqb .me.in_channel)/$(jqb .me.presence)" = false/present ]; }
check "Arthur in \"Salle 2\": outside the bot channel" wait_for 10 arthur_away
ARTHUR_UID="$(jqb .me.uid)"
check "Arthur: regular member, adding allowed (can.library)" is "$(jqb '"\(.me.role)/\(.me.can.admin)/\(.me.can.library)"')" "member/false/true"
check "... his state contains nobody else's UID" \
	bash -c '! grep -qF -- "$1" <<<"$3" && ! grep -qF -- "$2" <<<"$3"' _ "${TESTEUR_UID:-?}" "${PERCEVAL_UID:-?}" "$BODY"
api POST /api/action '{"action":"pause"}' "$AJAR"
check "Arthur outside the channel: pause → 403 not_in_channel" is "$STATUS/$(jqb .code)" "403/not_in_channel"

# Save the queue, outside the bot channel.
api POST /api/playlists/from-queue '{"name":"File d’Arthur"}' "$AJAR"
check "member outside the channel: save the queue → 200" is "$STATUS" 200
check "... message \"Playlist « File d’Arthur » enregistrée\"" bash -c 'grep -q "File d’Arthur » enregistrée" <<<"$1"' _ "$(jqb .message)"
api POST /api/playlists/from-queue '{"name":"Autre file d’Arthur"}' "$AJAR"
check "second queue saved → 200" is "$STATUS" 200
api GET /api/playlists "" "$AJAR"
check "list (Arthur) without any UID" no_uid "$BODY"
PA="$(jq -r '.[] | select(.name == "File d’Arthur") | .id' <<<"$BODY")"
PA2="$(jq -r '.[] | select(.name == "Autre file d’Arthur") | .id' <<<"$BODY")"
PT="$(jq -r '.[] | select(.name == "File de Testeur") | .id' <<<"$BODY")"
check "playlists created in the library" bash -c '[ -n "$1" ] && [ -n "$2" ] && [ -n "$3" ]' _ "$PA" "$PA2" "$PT"
check "... author \"Arthur\", mine = true (Arthur's view)" is "$(pl '"\(.added_by.name)/\(.mine)"' "$PA")" "Arthur/true"
check "... Testeur's one: author \"Testeur\", mine = false" is "$(pl '"\(.added_by.name)/\(.mine)"' "$PT")" "Testeur/false"
check "... older playlist (no author): added_by = null, mine = false" is "$(pl '"\(.added_by)/\(.mine)"' "$BLIND_ID")" "null/false"
check "library.json: Arthur's UID stored as author" is "$(jq -r --arg id "$PA" '.playlists[] | select(.id == $id) | .added_by.uid' "$DATA/library.json")" "${ARTHUR_UID:-?}"
api GET "/api/playlists/$PA" "" "$AJAR"
check "details (Arthur) → 200, mine = true, no UID" is_no_uid "$STATUS/$(jqb .added_by.name)/$(jqb .mine)" "200/Arthur/true" "$BODY"

# Perceval: sees the author, but cannot edit someone else's playlist.
api GET /api/playlists "" "$BJAR"
check "list (Perceval) without any UID" no_uid "$BODY"
check "... Arthur's one: author \"Arthur\", mine = false" is "$(pl '"\(.added_by.name)/\(.mine)"' "$PA")" "Arthur/false"
api GET "/api/playlists/$PA" "" "$BJAR"
check "details (Perceval) → 200, mine = false, no UID" is_no_uid "$STATUS/$(jqb .added_by.name)/$(jqb .mine)" "200/Arthur/false" "$BODY"
api GET "/api/playlists/$PT" "" "$BJAR"
check "details of Testeur's one (Perceval): no UID" no_uid "$BODY"
# Perceval, in the bot channel, cannot take the playing track out of Testeur's playlist.
api POST "/api/playlists/$PT/play" '{"mode":"replace"}' "$JAR"
check "Testeur's playlist replaces the queue → 200" is "$STATUS" 200
from_pt() { api GET /api/state "" "$BJAR"; [ "$(jqb .origin.id)" = "$PT" ]; }
check "Perceval's state: origin = Testeur's playlist" wait_for 40 from_pt
check "... author \"Testeur\", mine = false" is "$(jqb '"\(.origin.added_by.name)/\(.origin.mine)"')" "Testeur/false"
check "... without Testeur's UID" bash -c '! grep -qF -- "$1" <<<"$2"' _ "${TESTEUR_UID:-?}" "$BODY"
api POST /api/action "{\"action\":\"dislike\",\"id\":$(jqb .current.id)}" "$BJAR"
check "Perceval: dislike → 403 \"Réservé aux administrateurs du bot et à Testeur…\"" \
	is "$STATUS/$(jqb .error)" "403/Réservé aux administrateurs du bot et à Testeur, qui a ajouté cette playlist."
n="$(member_pm_count Perceval)"
perceval_pm_after() { [ "$(member_pm_count Perceval)" -gt "$1" ]; }
to_member 6 "0|PM !dislike"
check "Perceval: !dislike → answer" wait_for 10 perceval_pm_after "$n"
check "... refused, Testeur named" bash -c 'grep -qF "Testeur, qui a ajouté cette playlist." <<<"$1"' _ "$(member_pms Perceval | tail -1 | jq -r .text)"
api GET "/api/playlists/$PT" "" "$JAR"
check "... Testeur's playlist untouched" is "$(jqb '"\(.tracks | length)/\(.removed // [] | length)"')" "1/0"
api POST "/api/playlists/$PA/rename" '{"name":"Volée"}' "$BJAR"
check "Perceval renames Arthur's one → 403" is "$STATUS/$(jqb .code)" "403/forbidden"
check "... \"Réservé aux administrateurs du bot et à Arthur, qui a ajouté cette playlist.\"" \
	is "$(jqb .error)" "Réservé aux administrateurs du bot et à Arthur, qui a ajouté cette playlist."
api POST "/api/playlists/$PA/delete" '{}' "$BJAR"
check "Perceval deletes Arthur's one → 403" is "$STATUS/$(jqb .code)" "403/forbidden"
api POST "/api/playlists/$PA/sync" '{}' "$BJAR"
check "Perceval updates Arthur's one → 403" is "$STATUS/$(jqb .code)" "403/forbidden"
api POST "/api/playlists/$PT/delete" '{}' "$BJAR"
check "Perceval deletes Testeur's one → 403" is "$STATUS/$(jqb .code)" "403/forbidden"
api GET "/api/playlists/$PA" "" "$AJAR"
check "... Arthur's one untouched" is "$STATUS/$(jqb .name)/$(jqb '.tracks | length')" "200/File d’Arthur/1"

# Older playlist, with no known author: reserved for admins.
api POST "/api/playlists/$BLIND_ID/rename" '{"name":"Volée"}' "$AJAR"
check "Arthur renames a playlist without author → 403 \"Réservé aux administrateurs du bot.\"" \
	is "$STATUS/$(jqb .error)" "403/Réservé aux administrateurs du bot."
api POST "/api/playlists/$FOND_ID/delete" '{}' "$AJAR"
check "Arthur deletes a playlist without author → 403" is "$STATUS/$(jqb .code)" "403/forbidden"
api POST "/api/playlists/$BLIND_ID/sync" '{}' "$AJAR"
check "Arthur updates a playlist without author → 403" is "$STATUS/$(jqb .code)" "403/forbidden"
api POST "/api/playlists/$FOND_ID/rename" '{"name":"Volée"}' "$BJAR"
check "Perceval renames a playlist without author → 403" is "$STATUS/$(jqb .code)" "403/forbidden"
api GET /api/playlists "" "$AJAR"
check "... playlists without author untouched" is "$(pl .name "$BLIND_ID")/$(pl .name "$FOND_ID")" "Blind e2e/Fond e2e"

# The author renames and deletes their own, from anywhere.
api POST "/api/playlists/$PA/rename" '{"name":"File d’Arthur renommée"}' "$AJAR"
check "Arthur renames his own (outside the channel) → 200" is "$STATUS" 200
api GET "/api/playlists/$PA" "" "$AJAR"
check "... new name" is "$(jqb .name)" "File d’Arthur renommée"
api POST "/api/playlists/$PA/delete" '{}' "$AJAR"
check "Arthur deletes his own → 200" is "$STATUS" 200
api GET "/api/playlists/$PA" "" "$AJAR"
check "... not found afterwards (404)" is "$STATUS" 404

# Admins: password and TeamSpeak admin edit a member's playlist.
OJAR="$W/cookies-owner2"
api POST /api/login "{\"password\":\"$PASS\"}" "$OJAR"
check "password login → 200" is "$STATUS" 200
api POST "/api/playlists/$PA2/rename" '{"name":"Renommée par le mot de passe"}' "$OJAR"
check "password: renames Arthur's one → 200" is "$STATUS" 200
api POST "/api/playlists/$PA2/rename" '{"name":"Renommée par Testeur"}' "$JAR"
check "TeamSpeak admin: renames Arthur's one → 200" is "$STATUS" 200
api GET /api/playlists "" "$AJAR"
check "... Arthur sees the new name, still his own" is "$(pl '"\(.name)/\(.added_by.name)/\(.mine)"' "$PA2")" "Renommée par Testeur/Arthur/true"
api POST "/api/playlists/$PA2/delete" '{}' "$JAR"
check "TeamSpeak admin: deletes Arthur's one → 200" is "$STATUS" 200

# Import by link, from the dashboard and the chat, outside the bot channel.
WEB_URL="$(url_of 'Fond sonore - Glissando.mp3')"
CHAT_URL="$(url_of 'Stromae - Papaoutai.mp3')"
six="$(jq -cn '{urls: [range(6) | "https://youtu.be/v\(.)"]}')"
api POST /api/playlists/import "$six" "$AJAR"
check "member: 6 links at once → 400 \"5 liens maximum à la fois.\"" is "$STATUS/$(jqb .error)" "400/5 liens maximum à la fois."
api POST /api/playlists/import "$(jq -cn --arg u "$WEB_URL" '{urls: [$u], name: "Import d’Arthur"}')" "$AJAR"
check "member outside the channel: link import → 200, no permission refusal" \
	bash -c '[ "$1" = 200 ] && ! grep -qE "Réservé|Tu dois être" <<<"$2"' _ "$STATUS" "$BODY"
check "... imported, author Arthur, mine = true, no UID" \
	is_no_uid "$(jqb '"\(.results[0].ok)/\(.results[0].playlist.added_by.name)/\(.results[0].playlist.mine)"')" "true/Arthur/true" "$BODY"
PW="$(jqb '.results[0].playlist.id // empty')"
api POST /api/playlists/import "$(jq -cn --arg u "$WEB_URL" '{urls: [$u]}')" "$BJAR"
check "Perceval re-imports Arthur's link → refused, Arthur named" \
	bash -c '[ "$1" = "200/false" ] && grep -q "Arthur, qui l.a ajoutée" <<<"$2"' _ "$STATUS/$(jqb .ok)" "$(jqb '.results[0].error')"
if [ -n "$PW" ]; then
	api POST "/api/playlists/$PW/sync" '{}' "$BJAR"
	check "Perceval updates Arthur's import → 403" is "$STATUS/$(jqb .code)" "403/forbidden"
	api POST "/api/playlists/$PW/sync" '{}' "$AJAR"
	check "Arthur updates his own from its link → 200, no UID" is_no_uid "$STATUS/$(jqb .playlist.mine)" "200/true" "$BODY"
	api POST "/api/playlists/$PW/delete" '{}' "$AJAR"
	check "Arthur deletes his import → 200" is "$STATUS" 200
fi

# !import in private from "Salle 2": accepted (no permission refusal).
n="$(member_pm_count Arthur)"
to_member 5 "0|PM !import $CHAT_URL"
import_done() { member_pms Arthur | tail -n +"$((n + 1))" | jq -r .text | grep -qE 'Importée|Mise à jour|Échec|Réservé|Tu dois être|Utilisation'; }
check "!import from a member outside the channel → answer" wait_for 60 import_done
CHAT_REPLY="$(member_pms Arthur | tail -n +"$((n + 1))" | jq -r .text)"
echo "    answer: $(tr '\n' ' ' <<<"$CHAT_REPLY")"
check "... no permission refusal" bash -c '! grep -qE "Réservé aux administrateurs|Tu dois être dans mon canal" <<<"$1"' _ "$CHAT_REPLY"
check "... \"Import en cours…\" then imported" bash -c 'grep -q "Import en cours" <<<"$1" && grep -q "Importée" <<<"$1"' _ "$CHAT_REPLY"
api GET /api/playlists "" "$AJAR"
PC="$(jq -r --arg u "$CHAT_URL" '.[] | select(.source_url == $u) | .id' <<<"$BODY")"
check "... in the library, author Arthur, mine = true" is "$(pl '"\(.added_by.name)/\(.mine)"' "$PC")" "Arthur/true"
api GET /api/playlists "" "$BJAR"
check "... mine = false for Perceval" is "$(pl .mine "$PC")" false
if [ -n "$PC" ]; then
	api POST "/api/playlists/$PC/delete" '{}' "$BJAR"
	check "Perceval deletes Arthur's import → 403" is "$STATUS/$(jqb .code)" "403/forbidden"
	api POST "/api/playlists/$PC/delete" '{}' "$AJAR"
	check "Arthur deletes the chat import → 200" is "$STATUS" 200
fi
api POST "/api/playlists/$PT/delete" '{}' "$JAR"
check "Testeur deletes his own → 200" is "$STATUS" 200
api POST /api/action '{"action":"stop"}' "$JAR"
check "stop → 200" is "$STATUS" 200

# --- Statistics through a nickname change ------------------------------------------------------

say "Statistics: one member through a nickname change"
HIST_BEFORE="$(wc -l <"$DATA/history.jsonl" 2>/dev/null | tr -d ' ')"
listens_as() { api GET /api/state "" "$JAR"; [ "$(jq -r --arg n "$1" '.listening | index($n) != null' <<<"$BODY")" = true ]; }
api POST /api/action "{\"action\":\"play\",\"query\":\"$(url_of 'Fond sonore - Glissando.mp3')\"}" "$JAR"
check "play as Testeur → 200" is "$STATUS" 200
check "background track playing" wait_for 40 playing_fond
sleep 5
ts "0|NICK Testeur2"
check "nickname changed in the middle of the track: Testeur2 listening" wait_for 15 listens_as Testeur2
sleep 3
api POST /api/action '{"action":"skip"}' "$JAR"
check "skip → 200" is "$STATUS" 200
api POST /api/action "{\"action\":\"play\",\"query\":\"$(url_of 'Fond sonore - Glissando.mp3')\"}" "$JAR"
check "play as Testeur2 → 200" is "$STATUS" 200
check "background track playing" wait_for 40 playing_fond
sleep 5
api POST /api/action '{"action":"skip"}' "$JAR"
check "skip → 200" is "$STATUS" 200
nick_entries() { tail -n +"$((${HIST_BEFORE:-0} + 1))" "$DATA/history.jsonl" 2>/dev/null | grep '"end":"passe"'; }
two_entries() { [ "$(nick_entries | wc -l)" -ge 2 ]; }
check "both plays recorded" wait_for 10 two_entries
E1="$(nick_entries | sed -n 1p)"
E2="$(nick_entries | sed -n 2p)"
check "1st play: requested as Testeur, with the identity" is "$(jq -r '"\(.by)/\(.by_uid)"' <<<"$E1")" "Testeur/$TESTEUR_UID"
check "... heard once, under the new nickname" is "$(jq -r '"\(.heard | has("Testeur"))/\(.heard | has("Testeur2"))/\(.heard_uid.Testeur2)"' <<<"$E1")" "false/true/$TESTEUR_UID"
check "... skipped by Testeur2, with the identity" is "$(jq -r '"\(.skipped_by)/\(.skipped_uid)"' <<<"$E1")" "Testeur2/$TESTEUR_UID"
check "2nd play: requested as Testeur2, same identity" is "$(jq -r '"\(.by)/\(.by_uid)"' <<<"$E2")" "Testeur2/$TESTEUR_UID"
check "history.jsonl readable by its owner only" is "$(stat -c %a "$DATA/history.jsonl")" 600

api GET "/api/stats?days=3650" "" "$JAR"
check "statistics: one member Testeur2, also known as Testeur" \
	is "$(jqb '[.users[] | select(.name == "Testeur2")] | "\(length)/\(.[0].aka | index("Testeur") != null)/\(.[0].linked)"')" "1/true/true"
check "... no member Testeur left" is "$(jqb '[.users[] | select(.name == "Testeur")] | length')" 0
check "... top DJ: Testeur2" is "$(jqb '.top_requesters[0].name')" Testeur2
check "... recent plays keep the names of the time" is "$(jqb '[.recent[0].by, .recent[1].by] | join("/")')" "Testeur2/Testeur"
check "... no TeamSpeak identifier in the statistics" bash -c '! grep -qF -- "$1" <<<"$2"' _ "$TESTEUR_UID" "$BODY"
check "... number of suggestions for a listed admin, no merges list" is "$(jqb '.suggestions | type')/$(jqb 'has("merges")')" number/false
api GET "/api/stats?days=3650" "" "$AJAR"
check "member: no suggestions" is "$STATUS/$(jqb 'has("suggestions")')" "200/false"
check "member: no TeamSpeak identifier" bash -c '! grep -qF -- "$1" <<<"$2"' _ "$TESTEUR_UID" "$BODY"
api GET /api/stats/members "" "$JAR"
check "merge tools for a listed admin → 200, members and merges" is "$STATUS/$(jqb '.members | length > 0')/$(jqb '.merges | type')" "200/true/array"
check "... no TeamSpeak identifier" bash -c '! grep -qF -- "$1" <<<"$2"' _ "$TESTEUR_UID" "$BODY"
api GET /api/stats/members "" "$AJAR"
check "merge tools for a member → 403" is "$STATUS" 403

# Old line, recorded before identities were: merged by hand, then undone.
printf '{"t":%s,"title":"Air ancien","src":"autre","by":"Ancien","secs":30,"end":"fini"}\n' "$(( $(date +%s) - 100 ))" >>"$DATA/history.jsonl"
api GET "/api/stats?days=3650" "" "$JAR"
N_USERS="$(jqb '.users | length')"
FROM_ID="$(jqb '.users[] | select(.name == "Ancien") | .id')"
INTO_ID="$(jqb '.users[] | select(.name == "Testeur2") | .id')"
check "old line read: member Ancien, older plays only" is "$(jqb '.users[] | select(.name == "Ancien") | .linked')" false
MERGE="{\"from\":\"$FROM_ID\",\"into\":\"$INTO_ID\"}"
API_ORIGIN="http://ailleurs.example" api POST /api/stats/merge "$MERGE" "$JAR"
check "merge from another site → 403" is "$STATUS" 403
API_ORIGIN="$BASE" api POST /api/stats/merge "$MERGE" "$AJAR"
check "merge by a member → 403" is "$STATUS/$(jqb .code)" "403/forbidden"
API_ORIGIN="$BASE" api POST /api/stats/merge "$MERGE" "$JAR"
check "merge by the admin → 200" is "$STATUS/$(jqb .message)" "200/« Ancien » et « Testeur2 » ne font plus qu'un, sous le nom « Testeur2 »."
api GET "/api/stats?days=3650" "" "$JAR"
check "... one member fewer, Ancien counted for Testeur2" \
	is "$(jqb '.users | length')/$(jqb '[.users[] | select(.name == "Testeur2")][0].aka | index("Ancien") != null')" "$((N_USERS - 1))/true"
api GET /api/stats/members "" "$JAR"
check "... listed: Ancien (older plays) and Testeur2, shown as Testeur2" \
	is "$(jqb '.merges[0] | "\(.from)/\(.from_linked)/\(.into)/\(.into_linked)/\(.shown)"')" "Ancien/false/Testeur2/true/Testeur2"
MERGE_ID="$(jqb '.merges[0].id')"
check "people.json readable by its owner only" is "$(stat -c %a "$DATA/people.json")" 600
API_ORIGIN="$BASE" api POST /api/stats/unmerge "{\"id\":\"$MERGE_ID\"}" "$AJAR"
check "undo by a member → 403" is "$STATUS" 403
API_ORIGIN="$BASE" api POST /api/stats/unmerge "{\"id\":\"$MERGE_ID\"}" "$JAR"
check "undo by the admin → 200" is "$STATUS/$(jqb .message)" "200/« Ancien » compte de nouveau à part."
api GET "/api/stats?days=3650" "" "$JAR"
N_NOW="$(jqb '.users | length')"
api GET /api/stats/members "" "$JAR"
check "... Ancien counted apart again" is "$N_NOW/$(jqb '.merges | length')" "$N_USERS/0"

# The chat summary counts the same way.
n="$(pm_count)"
ts "0|PM !stats"
check "!stats → answer" wait_for 15 pm_after "$n"
check "... top DJ: Testeur2" bash -c 'grep -q "Plus gros DJ :\[/b\] Testeur2 (" <<<"$1"' _ "$(last_pm)"
# Nicknames seen on the server: written at most once a minute.
nick_saved() { jq -e --arg u "$TESTEUR_UID" '.uids[$u].name == "Testeur2"' "$DATA/nicknames.json" >/dev/null 2>&1; }
check "nicknames.json: Testeur2 with its identity" wait_for 80 nick_saved
check "nicknames.json readable by its owner only" is "$(stat -c %a "$DATA/nicknames.json" 2>/dev/null)" 600
ts "0|NICK Testeur"
check "back to Testeur" wait_for 15 name_listed Testeur

to_member 5 "0|QUIT"
to_member 6 "0|QUIT"
exec 5>&- 6>&-

# Older nicknames of one person, merged by hand right after the update; their owner then comes back
# under one of them: suggested for the identity, never merged by itself.
say "Statistics: older nicknames suggested for their owner"
NOW_S="$(date +%s)"
for x in "Lanceur 300" "Lanceur 290" "Lance 280"; do
	printf '{"t":%s,"title":"Air de %s","src":"autre","by":"%s","secs":20,"end":"fini"}\n' "$((NOW_S - ${x#* }))" "${x% *}" "${x% *}"
done >>"$DATA/history.jsonl"
api GET "/api/stats?days=3650" "" "$JAR"
T_REQ="$(jqb ".users[] | select(.id == \"$INTO_ID\") | .requested")"
LANCE_ID="$(jqb '.users[] | select(.name == "Lance") | .id')"
LANCEUR_ID="$(jqb '.users[] | select(.name == "Lanceur") | .id')"
lances() { jqb '[.users[] | select(.name == "Lance" or .name == "Lanceur")] | sort_by(.name) | map("\(.name)/\(.requested)/\(.linked)") | join(",")'; }
check "older lines read: Lance and Lanceur, older plays only" is "$(lances)" "Lance/1/false,Lanceur/2/false"
check "... nothing suggested: nobody used them since" is "$(jqb .suggestions)" 0
API_ORIGIN="$BASE" api POST /api/stats/merge "{\"from\":\"$LANCE_ID\",\"into\":\"$LANCEUR_ID\"}" "$JAR"
check "Lance merged into Lanceur → 200" is "$STATUS/$(jqb .message)" "200/« Lance » et « Lanceur » ne font plus qu'un, sous le nom « Lance »."
api GET "/api/stats?days=3650" "" "$JAR"
check "... one member, shown as the latest nickname" is "$(lances)" "Lance/3/false"
ts "0|NICK Lanceur"
check "Testeur now called Lanceur" wait_for 15 name_listed Lanceur
suggested() {
	api GET /api/stats/members "" "$JAR"
	is "$(jqb '[.suggestions[] | "\(.from.name)/\(.from.requested)/\(.from.linked)/\(.into.id)/\(.into.linked)"] | join(",")')" "Lance/3/false/$INTO_ID/true" >/dev/null
}
check "... the merged nicknames are suggested for Testeur's identity" wait_for 30 suggested
SUGG="$BODY"
check "... no TeamSpeak identifier in the suggestions" bash -c '! grep -qF -- "$1" <<<"$2"' _ "$TESTEUR_UID" "$SUGG"
api GET "/api/stats?days=3650" "" "$JAR"
check "... but not merged by themselves" \
	is "$(jqb '[.users[] | select(.linked | not) | select(.name == "Lance")] | map("\(.requested)") | join(",")')/$(jqb ".users[] | select(.id == \"$INTO_ID\") | .requested")" "3/$T_REQ"
check "... one suggestion counted on the Statistics page" is "$(jqb .suggestions)" 1
check "... the suggestion names the other older nickname and dates both sides" \
	is "$(jq -r '.suggestions[0] | "\(.from.aka | join("+"))/\(.from.first_seen > 0)/\(.since | type)"' <<<"$SUGG")" "Lanceur/true/number"
PAIRS="$(jq -c '{pairs: [.suggestions[] | {from: .from.id, into: .into.id}]}' <<<"$SUGG")"
STALE="$(jq -c '.pairs += [{from: "0123456789abcdef", into: "fedcba9876543210"}]' <<<"$PAIRS")"
API_ORIGIN="$BASE" api POST /api/stats/suggestions/accept "$STALE" "$JAR"
check "one pair no longer suggested → 404, nothing merged" is "$STATUS/$(jqb .error)" "404/Ces suggestions ont changé entre-temps : recharge la page."
api GET "/api/stats?days=3650" "" "$JAR"
check "... still one suggestion" is "$(jqb .suggestions)" 1
API_ORIGIN="$BASE" api POST /api/stats/suggestions/accept "$PAIRS" "$AJAR"
check "suggestion accepted by a member → 403" is "$STATUS" 403
API_ORIGIN="http://ailleurs.example" api POST /api/stats/suggestions/accept "$PAIRS" "$JAR"
check "suggestion accepted from another site → 403" is "$STATUS" 403
API_ORIGIN="$BASE" api POST /api/stats/suggestions/accept "$PAIRS" "$JAR"
check "suggestion accepted by the admin → 200" is "$STATUS/$(jqb .message)" "200/Les anciennes écoutes de « Lance » comptent maintenant pour « Lanceur »."
api GET "/api/stats?days=3650" "" "$JAR"
check "... the older nicknames now count for Testeur's identity" \
	is "$(jqb ".users[] | select(.id == \"$INTO_ID\") | \"\(.name)/\(.requested)/\(.linked)\"")/$(jqb .suggestions)" "Lanceur/$((T_REQ + 3))/true/0"
check "... no nickname-only Lance or Lanceur left" is "$(jqb '[.users[] | select((.name == "Lance" or .name == "Lanceur") and (.linked | not))] | length')" 0
api GET /api/stats/members "" "$JAR"
check "... listed as an ordinary merge, after the first one" \
	is "$(jqb '[.merges[] | "\(.from)/\(.from_linked)/\(.into_linked)/\(.shown)"] | join(",")')" "Lance/false/false/Lanceur,Lanceur/false/true/Lanceur"
ts "0|NICK Testeur"
check "back to Testeur" wait_for 15 name_listed Testeur

# Perceval, gone from the server, merged into the older nickname Ancien; then the statistics are
# reset: the merges stay, named as they were made.
say "Statistics: merges named after a reset"
api GET "/api/stats?days=3650" "" "$JAR"
PERC_ID="$(jqb '.users[] | select(.name == "Perceval") | .id')"
ANCIEN_ID="$(jqb '.users[] | select(.name == "Ancien") | .id')"
check "Perceval and Ancien in the statistics" is "$([ -n "$PERC_ID" ] && [ -n "$ANCIEN_ID" ] && echo yes)" yes
API_ORIGIN="$BASE" api POST /api/stats/merge "{\"from\":\"$PERC_ID\",\"into\":\"$ANCIEN_ID\"}" "$JAR"
check "Perceval merged into Ancien → 200" is "$STATUS" 200
API_ORIGIN="$BASE" api POST /api/stats/reset "" "$JAR"
check "statistics reset → 200" is "$STATUS" 200
api GET /api/stats/members "" "$JAR"
check "... merges kept, each side named as when merged" \
	is "$(jqb '[.merges[] | "\(.from)/\(.into)"] | join(",")')" "Lance/Lanceur,Lanceur/Lanceur,Perceval/Ancien"
check "... no empty name, nothing suggested" is "$(jqb '[.merges[] | .from, .into, .shown | select(. == "")] | length')/$(jqb '.suggestions | length')" 0/0
API_ORIGIN="$BASE" api POST /api/stats/unmerge "{\"id\":\"$PERC_ID\"}" "$JAR"
check "undo Perceval → 200, named" is "$STATUS/$(jqb .message)" "200/« Perceval » compte de nouveau à part."

# --- Bot language ----------------------------------------------------------------------------

say "Bot language: English replies, then back to French"
# Testeur is a listed admin: the language is changed the way the dashboard does it.
api GET /api/config "" "$JAR"
check "settings: bot.language = fr" is "$STATUS/$(jqb .bot.language)" "200/fr"
CFG="$BODY"
api POST /api/config "$(config_edit '.bot.language = "en"')" "$JAR"
check "switch to English → 200" is "$STATUS" 200
api GET /api/config "" "$JAR"
check "... bot.language = en" is "$(jqb .bot.language)" en
check "... saved in settings.json" is "$(jq -r .language "$DATA/settings.json" 2>/dev/null)" en
api GET /api/state "" "$JAR"
check "state: lang = en" is "$(jqb .lang)" en
api GET /api/login/info
check "/api/login/info: lang = en" is "$(jqb .lang)" en

# Dashboard API: the bot language without a header, the request language otherwise.
api GET /api/state
check "no session, no header → \"Login required.\"" is "$STATUS/$(jqb .error)" "401/Login required."
API_LANG=fr api GET /api/state
check "no session, Accept-Language: fr → \"Connexion requise.\"" is "$STATUS/$(jqb .error)" "401/Connexion requise."
api POST /api/action '{"action":"pause"}' "$JAR"
check "pause with nothing playing → \"Nothing is playing.\"" is "$(jqb .error)" "Nothing is playing."

# Chat replies.
n="$(pm_count)"
ts "0|PM !uid"
check "!uid → answer" wait_for 10 pm_after "$n"
check "... \"Your TeamSpeak identifier: [b]<UID>[/b]\"" \
	bash -c 'grep -qF -- "Your TeamSpeak identifier: [b]$1[/b]" <<<"$2"' _ "${TESTEUR_UID:-?}" "$(last_pm)"
sleep 4
n="$(pm_count)"
ts "0|PM !help"
check "!help → answer" wait_for 10 pm_after "$n"
sleep 1
HELP="$(bot_pms | tail -n +"$((n + 1))" | jq -r .text)"
check "... English help listing !login and [off|track|queue]" \
	bash -c 'grep -qF "!login" <<<"$1" && grep -qF "[off|track|queue]" <<<"$1" && ! grep -qF "!connexion" <<<"$1"' _ "$HELP"
JAR3="$W/cookies-login-en"
rm -f "$W/code" "$JAR3"
n="$(pm_count)"
ts "0|PM !login"
check "!login → code received in private" wait_for 15 test -s "$W/code"
check "... \"Dashboard login code: …\"" bash -c 'grep -q "Dashboard login code: " <<<"$1"' _ "$(bot_pms | tail -n +"$((n + 1))" | jq -r .text)"
api POST /api/login/verify "{\"name\":\"Testeur\",\"code\":\"$(cat "$W/code" 2>/dev/null)\"}" "$JAR3"
check "!login code → 200 and cookie" is "$STATUS/$(grep -c tsmb_session "$JAR3" 2>/dev/null)" "200/1"
n="$(pm_count)"
ts "0|PM !np"
check "!np → answer" wait_for 10 pm_after "$n"
check "... \"Nothing is playing.\"" is "$(last_pm)" "Nothing is playing."
ts "0|MOVE Salle 2"
check "in \"Salle 2\"" wait_for 10 not_in_channel
mark
ts "0|PM !play x"
ts "0|WAITPM You must be in my channel"
check "!play outside the channel → \"You must be in my channel …\"" wait_for 20 out_has 'WAITPM: received'
ts "0|MOVE $BOT_CHANNEL"
check "back in the bot channel" wait_for 10 in_channel

# Blind test texts. Right after the move back, the bot may still count nobody in its channel
# (409 channel_empty): the start is retried for a few seconds.
start_game() {
	api POST /api/blindtest/start '{"playlists":["'"$BLIND_ID"'"],"rounds":3,"round_secs":10,"reveal_secs":3,"lobby_secs":0}' "$JAR"
	[ "$STATUS/$(jqb .code)" != 409/channel_empty ]
}
wait_for 15 start_game
check "start → 200 \"Blind test started: 3 rounds.\"" is "$STATUS/$(jqb '.message // .error')" "200/Blind test started: 3 rounds."
check "round 1 started" wait_for 90 phase_is "$JAR" round
api GET /api/state "" "$JAR"
check "displayed title \"Blind test — round 1/3\"" is "$(jqb .current.title)" "Blind test — round 1/3"
api GET /api/lyrics "" "$JAR"
check "/api/lyrics → 409 \"No lyrics during a blind test.\"" is "$STATUS/$(jqb .error)" "409/No lyrics during a blind test."
API_LANG=fr api GET /api/lyrics "" "$JAR"
check "... with Accept-Language: fr → \"Pas de paroles pendant un blind test.\"" is "$STATUS/$(jqb .error)" "409/Pas de paroles pendant un blind test."
n="$(pm_count)"
ts "0|PM !np"
check "!np during the game → answer" wait_for 10 pm_after "$n"
check "... \"Blind test running: round 1/3\", without title" \
	bash -c 'grep -q "Blind test running: round 1/3" <<<"$2" && ! grep -qE "$1" <<<"$2"' _ "$SECRET_RE" "$(last_pm)"
api POST /api/blindtest/stop '{}' "$JAR"
check "stop → \"Game stopped.\"" is "$STATUS/$(jqb '.message // .error')" "200/Game stopped."
check "game finished" wait_for 20 phase_is "$JAR" finished

# Back to French for the rest of the run.
api GET /api/config "" "$JAR"
CFG="$BODY"
api POST /api/config "$(config_edit '.bot.language = "fr"')" "$JAR"
check "switch back to French → 200" is "$STATUS" 200
api GET /api/config "" "$JAR"
check "... bot.language = fr" is "$(jqb .bot.language)" fr
# French is also the config.toml value: settings.json then drops its own copy (or keeps "fr").
check "... settings.json no longer says en" is "$(jq -r '.language // "fr"' "$DATA/settings.json" 2>/dev/null)" fr
api POST /api/action '{"action":"pause"}' "$JAR"
check "French bot, no header → \"Rien en cours de lecture.\"" is "$(jqb .error)" "Rien en cours de lecture."
API_LANG=en api POST /api/action '{"action":"pause"}' "$JAR"
check "French bot, Accept-Language: en → \"Nothing is playing.\"" is "$(jqb .error)" "Nothing is playing."
n="$(pm_count)"
ts "0|PM !uid"
check "!uid → French answer again" wait_for 10 pm_after "$n"
check "... \"Ton identifiant TeamSpeak : \"" bash -c 'grep -q "^Ton identifiant TeamSpeak : " <<<"$1"' _ "$(last_pm)"

# --- 11. Server outage ----------------------------------------------------------------------

if [ "${E2E_SKIP_PAUSE:-0}" = 1 ]; then
	say "11. Server outage: skipped (E2E_SKIP_PAUSE=1)"
else
	say "11. TeamSpeak server outage during a game"
	api POST "/api/playlists/$FOND_ID/play" '{"mode":"append"}' "$JAR"
	check "background track playing" wait_for 40 playing_fond
	api POST /api/blindtest/start '{"playlists":["'"$BLIND_ID"'"],"rounds":3,"round_secs":10,"reveal_secs":3,"lobby_secs":0}' "$JAR"
	check "start → 200" is "$STATUS" 200
	check "round 1 started" wait_for 90 phase_is "$JAR" round
	docker pause "$TS_NAME" >/dev/null && PAUSED_TS=1
	ended() { phase_is "$JAR" finished && [[ "$(jqb .message)" == *"déconnecté"* ]]; }
	check "game stopped (\"déconnecté\")" wait_for 120 ended
	# The published state follows the end of the game within a few tenths of a second.
	restored() { api GET /api/state "" "$JAR"; [ "$(jqb '"\(.blindtest)/\(.queue_hidden)"')" = "null/false" ]; }
	check "queue restored" wait_for 5 restored
	check "read-only TeamSpeak session: presence = unknown" is "$(jqb .me.presence)/$(jqb .me.can.control)" "unknown/false"
	check "then 401 ts_left" wait_for 90 ts_left
	api GET /api/login/info
	check "/api/login/info : ts_login = false" is "$(jqb .ts_login)" false
	docker unpause "$TS_NAME" >/dev/null && PAUSED_TS=0
fi

stop_bot
printf '\nResult: %d passed, %d failed.\n' "$PASSED" "$FAILED"
[ "$FAILED" = 0 ]
