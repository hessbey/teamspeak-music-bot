// Sections of the configuration form (saved together by the "Save" bar).
import { useMemo, useRef, useState, type ReactNode } from 'react';

import { safeHref } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { LANG_NAMES, LANGS, isLang, useLang, useT } from '@/lib/i18n';
import type { ConfigView } from '@/lib/types';
import {
  Chip,
  Field,
  Grid,
  LinesField,
  Note,
  NumberField,
  SecretField,
  Slider,
  SubTitle,
  TextField,
  Toggle,
  Toggles,
  type FieldState,
} from './fields';
import { IconCheck, IconPlus, IconTower, IconWarn } from './icons';
import {
  coveringNet,
  fmtSessionHours,
  hostNet,
  LIMITS,
  parseIp,
  YTDLP_FLAGS,
  ytdlpPending,
  ytdlpPresent,
  ytdlpToggle,
  type Draft,
  type FieldKey,
  type SectionKey,
} from './model';
import { messages } from './messages';
import { richMessages } from './rich.messages';
import Section from './Section';
import st from './Settings.module.css';

export interface FormApi {
  cfg: ConfigView;
  d: Draft;
  update: <K extends SectionKey>(section: K, patch: Partial<Draft[K]>) => void;
  /** State of a field: modified, error, locked. */
  fs: (key: FieldKey) => FieldState;
  /** Number of modified fields in a section of the draft. */
  count: (section: SectionKey) => number;
}

 // ---------- TeamSpeak server ----------

export function ServerSection({ f }: { f: FormApi }) {
  const { state } = useBot();
  const t = useT(messages).server;
  const rich = useT(richMessages);
  const { d, update, fs } = f;
  const channels = useMemo(() => channelPaths(state?.channels ?? []), [state?.channels]);
  const here = state?.channels.find((c) => c.id === state.channel_id)?.name;

  return (
    <Section
      id="serveur"
      changes={f.count('server')}
      intro={t.intro}
    >
      {state &&
        (state.connected ? (
          <Note tone="ok" icon={<IconCheck />}>
            <p>{rich.connected(state.server_name || f.cfg.server.address, here)}</p>
          </Note>
        ) : (
          <Note tone="warn" icon={<IconTower />}>
            <p>{f.cfg.server.address ? t.notConnected : t.noServer}</p>
          </Note>
        ))}
      <Grid>
        <TextField
          label={t.address}
          value={d.server.address}
          onChange={(v) => update('server', { address: v })}
          state={fs('server.address')}
          placeholder={t.addressPlaceholder}
          inputMode="url"
          maxLength={255}
          hint={t.addressHint}
        />
        <TextField
          label={t.nickname}
          value={d.server.nickname}
          onChange={(v) => update('server', { nickname: v })}
          state={fs('server.nickname')}
          counter={30}
          maxLength={40}
          hint={t.nicknameHint}
        />
        <TextField
          label={t.channel}
          value={d.server.channel}
          onChange={(v) => update('server', { channel: v })}
          state={fs('server.channel')}
          placeholder={t.channelPlaceholder}
          list="tsmb-canaux"
          maxLength={255}
          wide
          hint={t.channelHint}
        />
        <datalist id="tsmb-canaux">
          {channels.map((c) => (
            <option key={c} value={c} />
          ))}
        </datalist>
      </Grid>
      <SubTitle>{t.passwords}</SubTitle>
      <Grid>
        <SecretField
          label={t.password}
          has={f.cfg.server.has_password}
          value={d.server.password}
          onChange={(v) => update('server', { password: v })}
          state={fs('server.password')}
          what={t.passwordWhat}
          hint={t.secretHint}
        />
        <SecretField
          label={t.channelPassword}
          has={f.cfg.server.has_channel_password}
          value={d.server.channel_password}
          onChange={(v) => update('server', { channel_password: v })}
          state={fs('server.channel_password')}
          what={t.channelPasswordWhat}
          hint={t.channelPasswordHint}
        />
      </Grid>
    </Section>
  );
}

/** "Parent/Child" paths of the channels (flat list with depth). */
function channelPaths(list: { name: string; depth: number }[]): string[] {
  const stack: string[] = [];
  return list.map((c) => {
    stack.length = Math.max(0, c.depth);
    stack[c.depth] = c.name;
    return stack.slice(0, c.depth + 1).join('/');
  });
}

// ---------- Chat and commands ----------

export function ChatSection({ f }: { f: FormApi }) {
  const { d, update, fs } = f;
  const t = useT(messages);
  const c = t.chat;
  const rich = useT(richMessages);
  const prefix = d.bot.command_prefix.trim() || '!';
  return (
    <Section id="chat" changes={f.count('bot')} intro={c.intro}>
      <Toggles>
        <Toggle
          label={c.publicMessages}
          checked={d.bot.public_messages}
          onChange={(v) => update('bot', { public_messages: v })}
          modified={fs('bot.public_messages').modified}
          hint={rich.publicHint}
        />
        <Toggle
          label={c.announce}
          checked={d.bot.announce_tracks}
          onChange={(v) => update('bot', { announce_tracks: v })}
          modified={fs('bot.announce_tracks').modified}
          hint={c.announceHint}
          inert={!d.bot.public_messages ? c.announceInert : undefined}
        />
        <Toggle
          label={c.listenServer}
          checked={d.bot.listen_server_chat}
          onChange={(v) => update('bot', { listen_server_chat: v })}
          modified={fs('bot.listen_server_chat').modified}
          hint={c.listenServerHint}
        />
      </Toggles>
      <Grid>
        <Field label={t.language.label} hint={t.language.hint} state={fs('bot.language')}>
          {(a) => (
            <select
              {...a}
              className="select"
              value={d.bot.language}
              onChange={(e) => {
                if (isLang(e.target.value)) update('bot', { language: e.target.value });
              }}
            >
              {LANGS.map((l) => (
                <option key={l} value={l} lang={l}>
                  {LANG_NAMES[l]}
                </option>
              ))}
            </select>
          )}
        </Field>
      </Grid>
      <Grid cols={3}>
        <TextField
          label={c.prefix}
          value={d.bot.command_prefix}
          onChange={(v) => update('bot', { command_prefix: v })}
          state={fs('bot.command_prefix')}
          counter={5}
          maxLength={8}
          mono
          hint={rich.prefixHint(prefix)}
        />
        <NumberField
          label={c.maxQueue}
          value={d.bot.max_queue}
          onChange={(v) => update('bot', { max_queue: v })}
          state={fs('bot.max_queue')}
          min={LIMITS.max_queue[0]}
          max={LIMITS.max_queue[1]}
          unit={c.tracks}
          hint={c.maxQueueHint}
        />
        <NumberField
          label={c.maxPlaylist}
          value={d.bot.max_playlist}
          onChange={(v) => update('bot', { max_playlist: v })}
          state={fs('bot.max_playlist')}
          min={LIMITS.max_playlist[0]}
          max={LIMITS.max_playlist[1]}
          unit={c.tracks}
          hint={c.maxPlaylistHint}
        />
      </Grid>
      <Grid>
        <LinesField
          label={c.admins}
          value={d.bot.admins}
          onChange={(v) => update('bot', { admins: v })}
          state={fs('bot.admins')}
          noun={c.adminsNoun}
          rows={3}
          placeholder={c.examplePlaceholder('ohjcC764VPVQpGIeRQiY+h0dQHFkuBYH57h96Fv5RxI=')}
          hint={rich.adminsHint(prefix)}
        />
      </Grid>
    </Section>
  );
}

// ---------- Audio ----------

const BITRATES = [64, 96, 128, 192] as const;

export function AudioSection({ f }: { f: FormApi }) {
  const { state } = useBot();
  const { pct, audio: t } = useT(messages);
  const { d, update, fs } = f;
  return (
    <Section id="audio" changes={f.count('audio')} intro={t.intro}>
      <Grid>
        <Slider
          label={t.volume}
          value={Math.min(d.audio.volume, d.audio.max_volume)}
          min={0}
          max={d.audio.max_volume}
          onChange={(v) => update('audio', { volume: v })}
          format={pct}
          modified={fs('audio.volume').modified}
          hint={t.volumeHint(state ? state.volume : null)}
        />
        <Slider
          label={t.maxVolume}
          value={d.audio.max_volume}
          min={0}
          max={100}
          onChange={(v) => update('audio', { max_volume: v, volume: Math.min(d.audio.volume, v) })}
          format={pct}
          modified={fs('audio.max_volume').modified}
          hint={t.maxVolumeHint((d.bot.command_prefix.trim() || '!') + 'volume')}
        />
        <Slider
          label={t.bitrate}
          value={d.audio.bitrate_kbps}
          min={32}
          max={192}
          step={8}
          onChange={(v) => update('audio', { bitrate_kbps: v })}
          format={(v) => `${v} kbit/s`}
          modified={fs('audio.bitrate_kbps').modified}
          presets={BITRATES.map((value) => ({ value, label: t.bitrates[value] }))}
          hint={t.bitrateHint}
        />
        <Slider
          label={t.buffer}
          value={d.audio.buffer_seconds}
          min={2}
          max={60}
          onChange={(v) => update('audio', { buffer_seconds: v })}
          format={(v) => `${v} s`}
          modified={fs('audio.buffer_seconds').modified}
          hint={t.bufferHint}
        />
      </Grid>
      <Toggles>
        <Toggle
          label={t.normalize}
          checked={d.audio.normalize}
          onChange={(v) => update('audio', { normalize: v })}
          modified={fs('audio.normalize').modified}
          hint={t.normalizeHint}
        />
      </Toggles>
    </Section>
  );
}

// ---------- Automatic behaviours ----------

/** `format`: delay in minutes, written in the viewer's language. */
function minutes(v: string, format: (n: number) => string, on: (m: string) => ReactNode, off: ReactNode): ReactNode {
  const n = Number.parseInt(v, 10);
  if (!/^\s*\d+\s*$/.test(v)) return off;
  if (n === 0) return off;
  return on(format(n));
}

export function IdleSection({ f }: { f: FormApi }) {
  const { d, update, fs } = f;
  const { idleDelay, idle: t } = useT(messages);
  const prefix = d.bot.command_prefix.trim() || '!';
  return (
    <Section id="automatismes" changes={f.count('idle')} intro={t.intro}>
      <Toggles>
        <Toggle
          label={t.pause}
          checked={d.idle.pause_when_alone}
          onChange={(v) => update('idle', { pause_when_alone: v })}
          modified={fs('idle.pause_when_alone').modified}
          hint={t.pauseHint}
        />
      </Toggles>
      <Grid cols={3}>
        <NumberField
          label={t.stop}
          value={d.idle.stop_when_alone_minutes}
          onChange={(v) => update('idle', { stop_when_alone_minutes: v })}
          state={fs('idle.stop_when_alone_minutes')}
          min={LIMITS.idle[0]}
          max={LIMITS.idle[1]}
          unit="min"
          hint={minutes(d.idle.stop_when_alone_minutes, idleDelay, t.stopOn, t.stopOff)}
        />
        <NumberField
          label={t.home}
          value={d.idle.return_home_minutes}
          onChange={(v) => update('idle', { return_home_minutes: v })}
          state={fs('idle.return_home_minutes')}
          min={LIMITS.idle[0]}
          max={LIMITS.idle[1]}
          unit="min"
          hint={minutes(d.idle.return_home_minutes, idleDelay, (m) => t.homeOn(m, prefix), t.homeOff)}
        />
        <NumberField
          label={t.away}
          value={d.idle.away_minutes}
          onChange={(v) => update('idle', { away_minutes: v })}
          state={fs('idle.away_minutes')}
          min={LIMITS.idle[0]}
          max={LIMITS.idle[1]}
          unit="min"
          hint={minutes(d.idle.away_minutes, idleDelay, (m) => t.awayOn(m, prefix), t.awayOff)}
        />
      </Grid>
    </Section>
  );
}

// ---------- YouTube and sources ----------

export function SourcesSection({ f }: { f: FormApi }) {
  const { state } = useBot();
  const all = useT(messages);
  const t = all.sources;
  const rich = useT(richMessages);
  const { d, update, fs, cfg } = f;
  const area = useRef<HTMLTextAreaElement>(null);
  const [typing, setTyping] = useState(false);
  const present = ytdlpPresent(d.tools.ytdlp_args);
  const pending = ytdlpPending(d.tools.ytdlp_args);
  const argsState = fs('tools.ytdlp_args');
  // Option just added, value being typed: a hint rather than a red error.
  const softPending = typing && !!pending && argsState.error === all.validation.optionNeedsValue(pending);

  const toggleOption = (o: string) => {
    const adding = !present.has(o);
    const text = ytdlpToggle(d.tools.ytdlp_args, o);
    update('tools', { ytdlp_args: text });
    if (adding && !YTDLP_FLAGS.has(o)) {
      // Cursor on the empty line reserved for the value.
      requestAnimationFrame(() => {
        const el = area.current;
        if (!el) return;
        el.focus();
        el.setSelectionRange(el.value.length, el.value.length);
        el.scrollTop = el.scrollHeight;
      });
    }
  };
  return (
    <Section id="sources" changes={f.count('tools')} intro={t.intro}>
      {state?.youtube_blocked && (
        <Note tone="warn" icon={<IconWarn />}>
          <p>{t.blocked}</p>
        </Note>
      )}
      <Grid>
        <TextField
          label={t.proxy}
          value={d.tools.proxy}
          onChange={(v) => update('tools', { proxy: v })}
          state={fs('tools.proxy')}
          placeholder={all.chat.examplePlaceholder('socks5://127.0.0.1:1080')}
          inputMode="url"
          mono
          maxLength={300}
          hint={t.proxyHint}
        />
        <TextField
          label={t.cookies}
          value={d.tools.cookies_file}
          onChange={(v) => update('tools', { cookies_file: v })}
          state={fs('tools.cookies_file')}
          placeholder={all.chat.examplePlaceholder('cookies.txt')}
          mono
          maxLength={100}
          hint={rich.cookiesHint}
        />
        <LinesField
          label={t.ytdlp}
          value={d.tools.ytdlp_args}
          onChange={(v) => update('tools', { ytdlp_args: v })}
          state={softPending ? { ...argsState, error: undefined } : argsState}
          notice={softPending ? rich.pendingValue(pending) : undefined}
          inputRef={area}
          onFocus={() => setTyping(true)}
          onBlur={() => setTyping(false)}
          noun={t.ytdlpNoun}
          rows={4}
          placeholder={t.ytdlpPlaceholder}
          hint={rich.ytdlpHint}
        />
      </Grid>
      <div className={st.allowed}>
        <p className={st.allowedTitle} id="ytdlp-autorisees">
          {t.allowed} <span className="muted">{t.allowedHelp}</span>
        </p>
        <div className={st.chips} role="group" aria-labelledby="ytdlp-autorisees">
          {cfg.allowed_ytdlp_options.map((o) => {
            const on = present.has(o);
            const flag = YTDLP_FLAGS.has(o);
            return (
              <Chip
                key={o}
                onClick={() => toggleOption(o)}
                pressed={on}
                label={flag ? o : t.takesValue(o)}
                title={on ? (flag ? t.removeFlag : t.removeWithValue) : flag ? t.addFlag : t.addWithValue}
              >
                <span className={st.chipIcon}>{on ? <IconCheck /> : <IconPlus />}</span>
                <code className={st.chipCode}>{o}</code>
                {!flag && <span className={st.chipValue}>{t.value}</span>}
              </Chip>
            );
          })}
        </div>
        <p className="small muted">{rich.ytdlpSecurity}</p>
      </div>
      <Toggles>
        <Toggle
          label={t.youtubeMusic}
          checked={d.tools.youtube_music}
          onChange={(v) => update('tools', { youtube_music: v })}
          modified={fs('tools.youtube_music').modified}
          hint={t.youtubeMusicHint}
        />
        <Toggle
          label={t.soundcloud}
          checked={d.tools.soundcloud_fallback}
          onChange={(v) => update('tools', { soundcloud_fallback: v })}
          modified={fs('tools.soundcloud_fallback').modified}
          hint={t.soundcloudHint}
        />
      </Toggles>
    </Section>
  );
}

// ---------- Spotify ----------

export function SpotifySection({ f }: { f: FormApi }) {
  const all = useT(messages);
  const t = all.spotify;
  const rich = useT(richMessages);
  const { d, update, fs, cfg } = f;
  const configured = !!cfg.spotify.client_id && cfg.spotify.has_client_secret;
  return (
    <Section
      id="spotify"
      changes={f.count('spotify')}
      intro={t.intro}
    >
      <Note tone={configured ? 'ok' : 'info'} icon={configured ? <IconCheck /> : undefined}>
        <p>
          {configured
            ? t.configured
            : rich.spotifyApp(
                <a href={safeHref('https://developer.spotify.com/dashboard')} target="_blank" rel="noopener noreferrer">
                  developer.spotify.com
                </a>,
              )}
        </p>
      </Note>
      <Grid>
        <TextField
          label="Client ID"
          value={d.spotify.client_id}
          onChange={(v) => update('spotify', { client_id: v })}
          state={fs('spotify.client_id')}
          placeholder={t.clientIdPlaceholder}
          mono
          maxLength={100}
        />
        <SecretField
          label="Client secret"
          has={cfg.spotify.has_client_secret}
          value={d.spotify.client_secret}
          onChange={(v) => update('spotify', { client_secret: v })}
          state={fs('spotify.client_secret')}
          what={t.secretWhat}
          hint={all.server.secretHint}
        />
      </Grid>
    </Section>
  );
}

// ---------- Dashboard access ----------

/** Suggested session lengths, in hours (1, 7, 30 and 90 days). */
const SESSION_PRESETS = [24, 168, 720, 2160];

export function AccessSection({ f }: { f: FormApi }) {
  const { lang } = useLang();
  const all = useT(messages);
  const t = all.access;
  const rich = useT(richMessages);
  const { d, update, fs, cfg } = f;
  const known = !!parseIp(cfg.your_ip);
  const covering = coveringNet(d.dashboard.allowed_networks, cfg.your_ip);
  const mine = hostNet(cfg.your_ip);
  const hours = Number.parseInt(d.dashboard.session_hours, 10);
  return (
    <Section id="acces" changes={f.count('dashboard')} intro={t.intro}>
      <Note tone="warn" icon={<IconWarn />}>
        <p>{t.warning}</p>
      </Note>
      <div className={`${st.ipCard} ${covering ? st.ipOk : known ? st.ipBad : ''}`}>
        <div className={st.ipText}>
          <span className={st.ipLabel}>{t.yourIp}</span>
          <code className={st.ip}>{cfg.your_ip}</code>
        </div>
        <p className={st.ipStatus} aria-live="polite">
          {!known ? (
            <span className="muted">{t.unknownIp}</span>
          ) : covering ? (
            <>
              <IconCheck />
              <span>
                {t.allowedBy}
                <code className={st.inlineCode}>{covering}</code>
              </span>
            </>
          ) : (
            <>
              <IconWarn />
              <span>{t.outside}</span>
            </>
          )}
        </p>
        {known && !covering && (
          <button
            type="button"
            className={`btn btn--small ${st.ipAdd}`}
            onClick={() => update('dashboard', { allowed_networks: `${d.dashboard.allowed_networks.replace(/\s+$/, '')}\n${mine}`.replace(/^\n/, '') })}
          >
            <IconPlus /> {t.add}
            <code className={st.inlineCode}>{mine}</code>
          </button>
        )}
      </div>
      <Grid>
        <LinesField
          label={t.networks}
          value={d.dashboard.allowed_networks}
          onChange={(v) => update('dashboard', { allowed_networks: v })}
          state={fs('dashboard.allowed_networks')}
          noun={t.networksNoun}
          rows={6}
          wide={false}
          placeholder={all.chat.examplePlaceholder('192.168.1.0/24')}
          hint={rich.networksHint}
        />
        <div className={st.sessionBlock}>
          <NumberField
            label={t.session}
            value={d.dashboard.session_hours}
            onChange={(v) => update('dashboard', { session_hours: v })}
            state={fs('dashboard.session_hours')}
            min={LIMITS.session_hours[0]}
            max={LIMITS.session_hours[1]}
            unit={t.hours}
            hint={Number.isFinite(hours) && hours > 0 ? t.sessionHint(fmtSessionHours(lang, hours)) : t.sessionRange}
          />
          <div className={st.chips} role="group" aria-label={t.presets}>
            {SESSION_PRESETS.map((h) => (
              <Chip key={h} onClick={() => update('dashboard', { session_hours: String(h) })} pressed={hours === h}>
                {fmtSessionHours(lang, h)}
              </Chip>
            ))}
          </div>
          <p className="small muted">{rich.listen(cfg.dashboard.listen)}</p>
        </div>
        <LinesField
          label={t.proxies}
          value={d.dashboard.trusted_proxies}
          onChange={(v) => update('dashboard', { trusted_proxies: v })}
          state={fs('dashboard.trusted_proxies')}
          noun={t.proxiesNoun}
          rows={3}
          wide={false}
          placeholder={all.chat.examplePlaceholder('172.17.0.1/32')}
          hint={rich.proxiesHint}
        />
      </Grid>
    </Section>
  );
}
