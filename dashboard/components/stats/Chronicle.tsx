import { memo, type ReactNode } from 'react';

import { fmtDate, useLang, useT, type Lang } from '@/lib/i18n';
import type { StatsView } from '@/lib/types';
import { fmtListen, fmtPct, nb, pct, type Heat, type Series } from './compute';
import { fmtDay, hourName, premier, shownName, TIME_OPTS, WEEKDAYS } from './locale';
import { messages, type Seg } from './messages';
import { sourceShares } from './sources';
import styles from './Stats.module.css';

interface Props {
  view: StatsView;
  series: Series;
  heat: Heat;
  botName: string;
  className?: string;
}

const SEAL_DATE: Intl.DateTimeFormatOptions = { day: 'numeric', month: 'long', year: 'numeric' };

/** Dates in a sentence: "1er novembre 2026" (fr), "November 1, 2026" (en). */
const sentenceDate: Record<Lang, (s: string) => string> = { en: (s) => s, fr: premier };

/** Sentence pieces: bold names and values, quoted title. */
function segs(list: Seg[]): ReactNode {
  return list.map((s, i) =>
    typeof s === 'string' ? (
      s
    ) : 'b' in s ? (
      <strong key={i}>{s.b}</strong>
    ) : (
      <span key={i} className={styles.quoted}>
        {s.q}
      </span>
    ),
  );
}

/** Summary of the whole page in sentences, village crier style: the text view of the charts. */
function Chronicle({ view, series, heat, botName, className }: Props) {
  const { lang } = useLang();
  const t = useT(messages).chronicle;
  const p = view.period;
  const who = botName || t.theBot;
  const listen = (secs: number) => fmtListen(lang, secs);
  const opening =
    view.days >= 3650
      ? view.first_play
        ? t.sinceFirst(sentenceDate[lang](fmtDate(lang, view.first_play)))
        : t.sinceStart
      : view.days === 365
        ? t.lastYear
        : t.lastDays(view.days);

  const perDay = p.listened_secs / series.spanDays;
  const peak = series.peak;
  const top = view.top_tracks[0];
  const fan = view.top_requesters[0];
  const shares = sourceShares(lang, view.sources);
  const lead = shares.reduce<(typeof shares)[number] | null>((a, s) => (!a || s.plays > a.plays ? s : a), null);
  const sealed = new Date(view.now * 1000);
  const ear = view.users.reduce<StatsView['users'][number] | null>((a, u) => (!a || u.listened_secs > a.listened_secs ? u : a), null);

  return (
    <section className={`card ${styles.chartCard} ${className ?? ''}`} aria-labelledby="chronique-t">
      <h2 className="card-title" id="chronique-t">
        {t.title}
      </h2>
      <div className={styles.chronicle}>
        {p.plays > 0 ? (
          <p>{segs(t.played(opening, who, nb(t.tracks(p.plays)), listen(p.listened_secs), listen(perDay)))}</p>
        ) : (
          <p>{t.nothing(opening)}</p>
        )}
        {peak && (
          <p>
            {segs(
              t.busiest(
                series.granularity,
                peak.phrase,
                nb(t.plays(peak.plays)),
                heat.peak ? t.peakWhen(WEEKDAYS[lang][heat.peak.day], hourName(lang, heat.peak.hour)) : null,
              ),
            )}
          </p>
        )}
        {top && (
          <p>
            {segs(t.favorite(top.title, nb(t.times(top.plays))))}
            {fan &&
              segs(
                t.fan(shownName(lang, fan.name), nb(t.requests(fan.plays)), p.distinct_requesters > 1 ? nb(t.lovers(p.distinct_requesters)) : null),
              )}
          </p>
        )}
        {p.heard_secs > 0 && (
          <p>
            {segs(
              t.heard(
                nb(t.listeners(p.distinct_listeners)),
                listen(p.heard_secs),
                ear && ear.listened_secs > 0 ? { name: shownName(lang, ear.name), time: listen(ear.listened_secs) } : null,
              ),
            )}
          </p>
        )}
        {lead && (
          <p>
            {segs(t.source(lead.label, fmtPct(lang, pct(lead.plays, p.plays || lead.plays))))}
            {p.skips > 0 ? nb(t.skipped(p.skips, fmtPct(lang, pct(p.skips, p.plays)))) : t.noSkip}
            {p.failures > 0 && nb(t.failed(p.failures))}
          </p>
        )}
        <p className={styles.seal}>{t.seal(sentenceDate[lang](fmtDay(lang, sealed, SEAL_DATE)), fmtDay(lang, sealed, TIME_OPTS[lang]))}</p>
      </div>
    </section>
  );
}

export default memo(Chronicle);
