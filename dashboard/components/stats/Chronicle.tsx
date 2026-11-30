import { memo } from 'react';

import { fmtDate, plural } from '@/lib/format';
import type { StatsView } from '@/lib/types';
import { fmtListen, fmtPct, hourName, nb, pct, premier, WEEKDAYS, type Heat, type Series } from './compute';
import { sourceShares } from './sources';
import styles from './Stats.module.css';

interface Props {
  view: StatsView;
  series: Series;
  heat: Heat;
  botName: string;
  className?: string;
}

const sealDate = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long', year: 'numeric' });
const sealTime = new Intl.DateTimeFormat('fr-FR', { hour: '2-digit', minute: '2-digit' });

const LEAD: Record<Series['granularity'], string> = {
  day: 'Le jour le plus animé fut',
  week: 'La semaine la plus animée fut',
  month: 'Le mois le plus animé fut',
};

/** Summary of the whole page in sentences, village crier style: the text view of the charts. */
function Chronicle({ view, series, heat, botName, className }: Props) {
  const p = view.period;
  const who = botName || 'le bot';
  const opening =
    view.days >= 3650
      ? view.first_play
        ? `Depuis le premier air, le ${premier(fmtDate(view.first_play))}`
        : 'Depuis le début'
      : view.days === 365
        ? 'Durant les douze derniers mois'
        : `Durant les ${view.days} derniers jours`;

  const perDay = p.listened_secs / series.spanDays;
  const peak = series.peak;
  const top = view.top_tracks[0];
  const fan = view.top_requesters[0];
  const shares = sourceShares(view.sources);
  const lead = shares.reduce<(typeof shares)[number] | null>((a, s) => (!a || s.plays > a.plays ? s : a), null);
  const sealed = new Date(view.now * 1000);
  const ear = view.users.reduce<StatsView['users'][number] | null>((a, u) => (!a || u.listened_secs > a.listened_secs ? u : a), null);

  return (
    <section className={`card ${styles.chartCard} ${className ?? ''}`} aria-labelledby="chronique-t">
      <h2 className="card-title" id="chronique-t">
        La gazette du crieur
      </h2>
      <div className={styles.chronicle}>
        {p.plays > 0 ? (
          <p>
            {opening}, {who} a joué <strong>{nb(plural(p.plays, 'titre', 'titres'))}</strong> pour{' '}
            <strong>{fmtListen(p.listened_secs)}</strong> d&apos;écoute, soit environ {fmtListen(perDay)} par jour.
          </p>
        ) : (
          <p>
            {opening}, aucun titre n&apos;a été joué : la scène est restée vide. Les nouvelles plus anciennes t&apos;attendent sur une période plus
            longue.
          </p>
        )}
        {peak && (
          <p>
            {LEAD[series.granularity]} <strong>{peak.phrase}</strong>, avec {nb(plural(peak.plays, 'lecture', 'lectures'))}
            {heat.peak && (
              <>
                {' '}
                ; l&apos;heure de pointe tombe{' '}
                <strong>
                  le {WEEKDAYS[heat.peak.day]} vers {hourName(heat.peak.hour)}
                </strong>
              </>
            )}
            .
          </p>
        )}
        {top && (
          <p>
            Le titre favori est <span className={styles.quoted}>«&nbsp;{top.title}&nbsp;»</span>, joué{' '}
            {nb(plural(top.plays, 'fois', 'fois'))}.
            {fan && (
              <>
                {' '}
                <strong>{fan.name}</strong> est le plus gros demandeur avec {nb(plural(fan.plays, 'demande', 'demandes'))}
                {p.distinct_requesters > 1 && <>, parmi {nb(plural(p.distinct_requesters, 'mélomane', 'mélomanes'))}</>}.
              </>
            )}
          </p>
        )}
        {p.heard_secs > 0 && (
          <p>
            Côté tablée, {nb(plural(p.distinct_listeners, 'auditeur a', 'auditeurs ont'))} écouté{' '}
            <strong>{fmtListen(p.heard_secs)}</strong> de musique en tout (chacun compté à part)
            {ear && ear.listened_secs > 0 && (
              <>
                {' '}
                ; <strong>{ear.name}</strong> est resté le plus longtemps à l&apos;écoute, avec {fmtListen(ear.listened_secs)}
              </>
            )}
            .
          </p>
        )}
        {lead && (
          <p>
            <strong>{lead.label}</strong> fournit {fmtPct(pct(lead.plays, p.plays || lead.plays))} des lectures.{' '}
            {p.skips > 0
              ? nb(`${plural(p.skips, 'titre a été passé', 'titres ont été passés')} avant la fin (${fmtPct(pct(p.skips, p.plays))}).`)
              : "Aucun titre n'a été passé avant la fin."}
            {p.failures > 0 && ` ${nb(plural(p.failures, 'lecture a échoué', 'lectures ont échoué'))}.`}
          </p>
        )}
        <p className={styles.seal}>
          Écrit le {premier(sealDate.format(sealed))} à {sealTime.format(sealed)}.
        </p>
      </div>
    </section>
  );
}

export default memo(Chronicle);
