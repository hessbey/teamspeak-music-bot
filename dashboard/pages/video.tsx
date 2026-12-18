import Head from 'next/head';
import Link from 'next/link';
import { useEffect, useState, type CSSProperties } from 'react';
import { fmtDuration } from '@/lib/format';
import { messages } from '@/components/Video.messages';
import st from '@/components/Video.module.css';
import { api } from '@/lib/api';
import { useBot } from '@/lib/bot';
import { useBotName } from '@/lib/brand';
import { useLang, useT } from '@/lib/i18n';
import type { Snapshot, VideoConfig } from '@/lib/types';

export default function Video() {
  const { state } = useBot();
  const name = useBotName();
  const t = useT(messages);
  if (!state) return null;
  return (
    <>
      <Head><title>{t.title} · {name}</title></Head>
      <div className="page-head">
        <div><h1 className="page-title">{t.title}</h1><p className="page-sub">{t.subtitle}</p></div>
      </div>
      <Studio key={String(state.me.can.settings)} state={state} />
    </>
  );
}

type Live = NonNullable<Snapshot['video']>;
type Command = Parameters<typeof api.videoControl>[1];

function Playback({ live, controller, busy, send }: {
  live: Live;
  controller: boolean;
  busy: boolean;
  send: (command: Command) => void;
}) {
  const t = useT(messages);
  const [preview, setPreview] = useState<number | null>(null);
  const p = live.playback;
  const manage = controller && live.can_manage;
  const seconds = preview ?? Math.floor((p?.position_ms ?? 0) / 1000);
  const duration = Math.ceil((p?.duration_ms ?? 0) / 1000);
  const elapsed = fmtDuration(seconds);
  const total = fmtDuration(duration);
  function commit() {
    if (preview !== null && manage && !busy) send({ action: 'seek', position_ms: preview * 1000 });
    setPreview(null);
  }

  return (
    <div className={st.playback}>
      {p && (
        <div className={st.timeline}>
          <span>{elapsed}</span>
          <input type="range" className="px-range" min={0} max={duration} step={1}
            aria-label={t.timeline} aria-valuetext={elapsed + ' / ' + total}
            value={seconds} disabled={!manage || busy}
            style={{ '--track-bg': `linear-gradient(to right, var(--accent) ${seconds * 100 / duration}%, var(--sunken-bg) 0)` } as CSSProperties}
            onChange={(event) => setPreview(event.currentTarget.valueAsNumber)}
            onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
            onPointerUp={commit} onPointerCancel={() => setPreview(null)}
            onKeyUp={commit} onBlur={commit} />
          <span>{total}</span>
        </div>
      )}
      <div className={st.buttons}>
        {p && manage && <button type="button" className="btn" disabled={busy || seconds === 0}
          aria-label={t.back} title={t.back} onClick={() => send({ action: 'jump', delta_ms: -10000 })}>−10 s</button>}
        {p && controller && <button type="button" className="btn btn--primary" disabled={busy}
          onClick={() => send({ action: p.paused ? 'resume' : 'pause' })}>
          <span className={p.paused ? 'px-icon px-icon--lecture' : 'px-icon px-icon--pause'} aria-hidden="true" />
          {p.paused ? t.resume : t.pause}
        </button>}
        {p && manage && <button type="button" className="btn" disabled={busy}
          aria-label={t.forward} title={t.forward} onClick={() => send({ action: 'jump', delta_ms: 10000 })}>+10 s</button>}
        {manage && <button type="button" className="btn btn--danger" disabled={busy}
          onClick={() => send({ action: 'stop' })}>{t.stop}</button>}
      </div>
      <small className="muted">{!controller ? t.access : !manage ? t.limited : p && t.shared}</small>
    </div>
  );
}

function Studio({ state }: { state: Snapshot }) {
  const t = useT(messages);
  const { refresh } = useBot();
  const { lang } = useLang();
  const rate = (fps: number) => new Intl.NumberFormat(lang, { maximumFractionDigits: 3 }).format(fps);
  const [config, setConfig] = useState<VideoConfig | null>(null);
  const [saved, setSaved] = useState<VideoConfig | null>(null);
  const [url, setUrl] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [attempt, setAttempt] = useState(0);
  const admin = state.me.can.settings;
  const controller = state.me.can.control;
  const dirty = JSON.stringify(config) !== JSON.stringify(saved);
  const live = state.video;
  const status = !state.connected ? t.offline : live?.playback?.paused ? t.paused
    : live?.phase === 'live' && live.playback?.seeking ? t.seeking : live ? t[live.phase] : state.video_enabled ? t.idle : t.disabled;

  useEffect(() => {
    if (!admin) return;
    let active = true;
    api.video().then((v) => {
      if (active) { setConfig(v); setSaved(v); }
    }).catch((e: Error) => { if (active) setError(e.message); });
    return () => { active = false; };
  }, [admin, attempt]);

  function change(patch: Partial<VideoConfig>) {
    setConfig((c) => c && { ...c, ...patch });
    setNotice('');
    setError('');
  }

  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError('');
    setNotice('');
    try { await action(); await refresh(); }
    catch (e) { setError(e instanceof Error ? e.message : t.error); }
    finally { setBusy(false); }
  }

  function save(next: VideoConfig) {
    if (live && !next.enabled && !window.confirm(t.confirm)) return;
    void run(async () => {
      await api.saveVideo(next);
      setConfig(next);
      setSaved(next);
      setNotice(live && next.enabled ? t.applied : t.saved);
    });
  }

  const mode = config?.public_ip ? 'public' : config?.advertised_ip != null ? 'manual' : 'local';
  const highRate = config && (config.fps === 0 || config.fps > 30);
  const automatic = config?.height === 1080 ? (highRate ? '5000–8000' : '5000')
    : config?.height === 720 ? (highRate ? '2500–4000' : '2500') : (highRate ? '1200–2000' : '1200');
  return (
    <div className="stack">
      <section className={`card ${st.studio}`} aria-label={t.title}>
        <div className={st.screen} data-live={live?.phase === 'live' && !live.playback?.paused}>
          <svg viewBox="0 0 42 28" width="126" height="84" aria-hidden="true" shapeRendering="crispEdges">
            <path fill="#1b1324" d="M1 1h40v21H1zM17 22h8v3h5v2H12v-2h5z"/>
            <path fill="#d48a43" d="M2 2h38v19H2z"/>
            <path fill="#ffd77b" d="M2 2h38v1H2zM2 3h1v17H2zM13 25h16v1H13z"/>
            <path fill="#201934" d="M4 4h34v15H4z"/>
            <path fill="currentColor" d={live?.playback?.paused ? "M16 6h4v11h-4zM23 6h4v11h-4zM34 20h3v1h-3z" : "M17 6h2v1h2v1h2v1h2v1h2v3h-2v1h-2v1h-2v1h-2v1h-2zM34 20h3v1h-3z"}/>
          </svg>
          <strong aria-live="polite">{status}</strong>
        </div>
        <div className={st.controls}>
          {live ? (
            <>
              <h2 className="card-title">{live.platform}{live.phase !== 'preparing' && ` · ${live.height}p · ${rate(live.fps)} ${t.fps}`}</h2>
              {live.phase !== 'preparing' && (live.source_fps == null ? <small>{t.fallback}</small> :
                live.source_fps !== live.fps && <small>{t.source} · {rate(live.source_fps)} {t.fps}</small>)}
              <div className="row">
                <span className="px-chip">{t.viewers} {live.viewers} / {live.limit}</span>
                {live.encoders.map(([name, rate]) => <span key={name} className="px-chip">{name}{rate ? ` · ${rate} kbit/s` : ''}</span>)}
              </div>
              {live.filters?.sponsor && <small>SponsorBlock · {t[live.filters.sponsor]}
                {live.filters.skipped_segments > 0 && ` · ${t.skipped} ${live.filters.skipped_segments} (${rate(live.filters.skipped_ms / 1000)} s)`}
              </small>}
              {live.filters?.twitch && <small>Twitch · {live.filters.twitch === 'fallback' ? t.original : t[live.filters.twitch]}</small>}
              {live.phase !== 'live' && <p>{t.join}</p>}
              <Playback key={live.session} live={live} controller={controller} busy={busy}
                send={(cmd) => void run(async () => { await api.videoControl(live.session, cmd); })} />
            </>
          ) : (
            <form onSubmit={(e) => { e.preventDefault(); void run(async () => { await api.stream(url.trim()); }); }}>
              <label htmlFor="source" className="card-title">{t.url}</label>
              <div className={st.source}>
                <input id="source" className="input" type="url" required maxLength={2048} placeholder="https://www.youtube.com/…"
                  value={url} onChange={(e) => setUrl(e.target.value)} disabled={!controller || busy} />
                <button className="btn btn--primary" disabled={busy || dirty || !controller || !url.trim() || !state.connected || !state.video_enabled || !!state.blindtest}>
                  <span className="px-icon px-icon--lecture" aria-hidden="true" />{t.start}
                </button>
              </div>
              <p className="muted">{!controller ? t.access : dirty ? t.dirty : !state.video_enabled ? t.off : t.help}</p>
              {!state.video_enabled && admin && config && !dirty && (
                <button type="button" className="btn" disabled={busy} onClick={() => save({ ...config, enabled: true })}>{t.enable}</button>
              )}
              {state.video_failed && (
                <p role="alert">
                  {state.video_error === 'twitch_subscribers' ? t.twitchSubscribers
                    : state.video_error === 'twitch_vod' ? t.twitchVod : t.failed}
                </p>
              )}
            </form>
          )}
        </div>
        <div className={st.info}>
          <span>{t.supported}</span>
          <Link href="/stats?media=video">{t.stats}</Link>
        </div>
      </section>
      {admin && !config && (error ? <button type="button" className="btn" onClick={() => {setError(''); setAttempt(attempt + 1);}}>{t.retry}</button> : <p>{t.loading}</p>)}
      {admin && config && (
        <details className={st.advanced}>
          <summary className="card">
            <span>{t.advanced}</span>
            <small>{dirty ? t.pending : t.defaultHint}</small>
          </summary>
          <form onSubmit={(e) => { e.preventDefault(); save(config); }} className="stack">
            <fieldset disabled={busy} className={st.grid}>
              <section className={`card ${st.fields}`}>
                <h2 className="card-title">{t.output}</h2>
                <div className={st.pair}>
                  <label>{t.resolution}
                    <select className="select" value={config.height} onChange={(e) => change({ height: +e.target.value })}>
                      {[480, 720, 1080].map(n => <option key={n} value={n}>{n}p</option>)}
                    </select>
                  </label>
                  <label>{t.frameRate}
                    <select className="select" value={config.fps} onChange={(e) => change({ fps: +e.target.value })}>
                      <option value={0}>{t.auto}</option>
                      {[24, 25, 30, 50, 60].map(n => <option key={n} value={n}>{n} {t.fps}</option>)}
                    </select>
                  </label>
                </div>
                <small>{t.nativeRate}</small>
                <div className={st.pair}>
                  <label>{t.codec}
                    <select className="select" value={config.codec} onChange={(e) => change({ codec: e.target.value as VideoConfig['codec'] })}>
                      <option value="auto">{t.auto}</option><option value="h264">H.264</option><option value="vp8">VP8</option>
                    </select>
                  </label>
                  <label>{t.bitrate}
                    <input type="number" className="input" min={config.bitrate_kbps === 0 ? 0 : 500} max={12000} value={config.bitrate_kbps || ''}
                      placeholder={`${t.auto} · ${automatic}`} onChange={(e) => change({ bitrate_kbps: +e.target.value })} />
                  </label>
                </div>
                {config.codec !== 'auto' && <small>{t.forced}</small>}
                <div>
                  <label className={st.check}><input type="checkbox" checked={config.adaptive} onChange={(e) => change({ adaptive: e.target.checked })} />{t.adaptive}</label>
                  <small>{t.adaptiveHint}</small>
                </div>
                <div>
                  <label className={st.check}><input type="checkbox" checked={config.hardware} onChange={(e) => change({ hardware: e.target.checked })} />{t.hardware}</label>
                  <small>{t.hardwareHint}</small>
                </div>
                <button type="button" className="btn btn--ghost btn--small" onClick={() => change({
                  height: 1080, fps: 0, codec: 'auto', bitrate_kbps: 0, adaptive: true, hardware: true,
                })}>{t.restore}</button>
              </section>
              <section className={`card ${st.fields}`}>
                <h2 className="card-title">{t.network}</h2>
                <div>
                  <label className={st.check}><input type="checkbox" checked={config.enabled} onChange={(e) => change({ enabled: e.target.checked })} />{t.allow}</label>
                  <small>{t.enableHint}</small>
                </div>
                <div className={st.pair}>
                  <label>{t.max}<input type="number" className="input" min="1" max="32" required value={config.max_viewers || ''} onChange={(e) => change({max_viewers: +e.target.value})} /></label>
                  <label>{t.timeout}<input type="number" className="input" min="15" max="900" required value={config.idle_seconds || ''} onChange={(e) => change({idle_seconds: +e.target.value})} /></label>
                </div>
                <label>{t.address}
                  <select className="select" value={mode} onChange={(e) => change({public_ip: e.target.value === 'public', advertised_ip: e.target.value === 'manual' ? saved?.advertised_ip ?? '' : null})}>
                    <option value="local">{t.local}</option><option value="manual">{t.manual}</option><option value="public">{t.public}</option>
                  </select>
                </label>
                {mode === 'manual' && <label>{t.ip}<input className="input" required maxLength={15} pattern="([0-9]{1,3}[.]){3}[0-9]{1,3}" value={config.advertised_ip ?? ''} onChange={(e) => change({advertised_ip: e.target.value})} /></label>}
                {mode === 'public' && <p>{t.publicHint}</p>}
                <small>{t.ports}</small>
              </section>
              <section className={`card ${st.fields}`}>
                <h2 className="card-title">YouTube · SponsorBlock</h2>
                <label className={st.check}>
                  <input type="checkbox" checked={config.sponsorblock}
                    onChange={(e) => change({ sponsorblock: e.target.checked, skip_categories: config.skip_categories.length ? config.skip_categories : ['sponsor'] })} />
                  {t.enableSponsor}
                </label>
                <small>{t.sponsorHint}</small>
                {config.sponsorblock && (['sponsor', 'selfpromo', 'intro', 'outro', 'interaction'] as const).map((category) => {
                  const selected = config.skip_categories.includes(category);
                  return <label className={st.check} key={category}>
                    <input type="checkbox" checked={selected} disabled={selected && config.skip_categories.length === 1}
                      onChange={() => change({ skip_categories: selected ? config.skip_categories.filter((k) => k !== category) : [...config.skip_categories, category] })} />
                    {t[category]}
                  </label>;
                })}
              </section>
              <section className={`card ${st.fields}`}>
                <h2 className="card-title">Twitch · {t.experimental}</h2>
                <label className={st.check}>
                  <input type="checkbox" checked={config.twitch_ad_filter} onChange={(e) => change({ twitch_ad_filter: e.target.checked })} />
                  {t.enableTwitch}
                </label>
                <small>{t.twitchHint}</small>
              </section>
            </fieldset>
            <div className={`card ${st.save}`}>
              <span role="status">{notice || t.next}</span>
              <button className="btn btn--primary" disabled={busy || !dirty}>{busy ? t.saving : t.save}</button>
            </div>
          </form>
        </details>
      )}
      {error && <div className="banner" role="alert">{error}</div>}
    </div>
  );
}
