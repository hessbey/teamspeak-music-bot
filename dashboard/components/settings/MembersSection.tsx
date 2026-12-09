// Members of the statistics: the merges the bot suggests for the older plays of nicknames, a merge
// of any two members, and the merges made (each can be undone). Those who may change the settings
// only; the Statistics page points here when there are suggestions.
import { useCallback, useEffect, useMemo, useState } from 'react';

import { ConfirmDialog, FormDialog } from '@/components/music/Dialog';
import { shownName } from '@/components/stats/locale';
import { mergeChoices } from '@/components/stats/members';
import { api } from '@/lib/api';
import { commonMessages, fmtDate, fmtRelative, useLang, useT } from '@/lib/i18n';
import type { MemberBrief, MembersView, StatsSuggestion } from '@/lib/types';
import { Note } from './fields';
import { IconCheck, IconWarn } from './icons';
import ms from './MembersSection.module.css';
import { messages } from './messages';
import Section from './Section';

/** `version` changes when the statistics were reset elsewhere on the page: the lists are read again. */
export function MembersSection({ version }: { version: number }) {
  const { lang } = useLang();
  const t = useT(messages).members;
  const common = useT(commonMessages);
  const [view, setView] = useState<MembersView | null>(null);
  const [now, setNow] = useState(0);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [done, setDone] = useState('');
  const [failed, setFailed] = useState('');
  // Row being acted on (`MemberBrief.id` or a merge id), or "all".
  const [busy, setBusy] = useState<string | null>(null);
  const [confirmAll, setConfirmAll] = useState(false);
  const [manual, setManual] = useState(false);
  const [first, setFirst] = useState('');
  const [second, setSecond] = useState('');

  const load = useCallback(async () => {
    try {
      const v = await api.statsMembers();
      setView(v);
      setNow(Date.now() / 1000);
      setLoadError(null);
    } catch (e) {
      setLoadError(e instanceof Error ? e.message : '');
    }
  }, []);

  useEffect(() => {
    load();
  }, [load, version]);

  const name = (n: string) => shownName(lang, n);
  /** A date kept on one line ("9 décembre 2026"). */
  const day = (secs: number) => fmtDate(lang, secs).replace(/ /g, '\u00a0');
  const seen = (m: MemberBrief) => (m.last_seen ? t.seen(fmtRelative(lang, m.last_seen, now)) : t.neverSeen);
  const counts = (m: MemberBrief) => (m.requested > 0 || m.tracks_heard === 0 ? t.requested(m.requested) : t.heard(m.tracks_heard));
  const aka = (m: MemberBrief) => (m.aka.length ? t.alsoKnown(m.aka.slice(0, 3).map(name).join(', ')) : null);
  /** When the plays of a member span (falls back on the last visit without any play). */
  const span = (m: MemberBrief) => (m.first_seen ? t.playsSpan(day(m.first_seen), day(m.last_seen)) : seen(m));
  /** What tells the two sides of a suggestion apart: when the older plays end, since when the
   *  member uses the nickname. */
  const olderMeta = (m: MemberBrief) => [counts(m), span(m), aka(m)].filter(Boolean).join(' · ');
  const intoMeta = (s: StatsSuggestion) => [seen(s.into), s.since ? t.since(day(s.since)) : t.sinceServer, aka(s.into)].filter(Boolean).join(' · ');

  /** Runs an action, shows its message, reads the lists again. Focus left on a row that is gone
   *  goes to the heading of its part. */
  const act = async (key: string, run: () => Promise<{ message?: string }>, fallback: string, heading: string) => {
    if (busy) return false;
    setBusy(key);
    setDone('');
    setFailed('');
    try {
      const r = await run();
      setDone(r.message || fallback);
      await load();
      requestAnimationFrame(() => {
        if (document.activeElement === document.body || !document.activeElement?.isConnected) {
          document.getElementById(heading)?.focus();
        }
      });
      return true;
    } catch (e) {
      setFailed(e instanceof Error ? e.message : common.error);
      return false;
    } finally {
      setBusy(null);
    }
  };

  const accept = (list: StatsSuggestion[], key: string) =>
    act(key, () => api.acceptSuggestions(list.map((s) => ({ from: s.from.id, into: s.into.id }))), t.merged, 'membres-suggestions');

  const choices = useMemo(() => (view ? mergeChoices(lang, view.members, now) : []), [view, lang, now]);
  const others = useMemo(() => choices.filter((c) => c.value !== first), [choices, first]);
  const byId = useMemo(() => new Map((view?.members ?? []).map((m) => [m.id, m])), [view]);
  /** What the dialog says of a picked member: enough to tell two members of the same name apart. */
  const summary = (id: string) => {
    const m = byId.get(id);
    if (!m) return null;
    const numbers = [t.requested(m.requested), t.heard(m.tracks_heard)].join(' · ');
    return [m.linked ? t.identity : t.olderKind, numbers, span(m), aka(m)].filter(Boolean).join(' · ');
  };
  /** Pairs listed in the "Merge all" confirmation; the rest is counted. */
  const LISTED = 30;

  const openManual = () => {
    setFirst('');
    setSecond('');
    setManual(true);
  };

  const suggestions = view?.suggestions ?? [];
  const merges = view?.merges ?? [];
  return (
    <Section id="membres" intro={t.intro}>
      <span className="visually-hidden" role="status">
        {done}
      </span>
      {done && (
        <Note tone="ok" icon={<IconCheck />}>
          <p>{done}</p>
        </Note>
      )}
      {failed && !manual && (
        <p className={`error ${ms.failed}`} role="alert">
          <IconWarn /> {failed}
        </p>
      )}
      {loadError !== null ? (
        <div className={ms.loadError} role="alert">
          <p>
            <strong>{t.loadFailed}</strong> {loadError}
          </p>
          <button type="button" className="btn btn--small" onClick={load}>
            {t.retry}
          </button>
        </div>
      ) : !view ? (
        <p className={ms.none} aria-busy="true">
          {t.loading}
        </p>
      ) : (
        <>
          <section className={ms.part} aria-labelledby="membres-suggestions">
            <div className={ms.partHead}>
              <div className={ms.partWho}>
                <h3 id="membres-suggestions" className={ms.partTitle} tabIndex={-1}>
                  {t.suggestionsTitle}
                  {suggestions.length > 0 && <span className={`px-chip px-chip--accent ${ms.count}`}>{suggestions.length}</span>}
                </h3>
                <p className={ms.partText}>{t.suggestionsText}</p>
              </div>
              {suggestions.length > 1 && (
                <button
                  type="button"
                  className={`btn btn--small ${ms.partBtn}`}
                  onClick={() => {
                    if (!busy) setConfirmAll(true);
                  }}
                  aria-disabled={!!busy}
                >
                  {busy === 'all' ? t.merging : t.mergeAll(suggestions.length)}
                </button>
              )}
            </div>
            {suggestions.length === 0 ? (
              <p className={ms.none}>{t.suggestionsNone}</p>
            ) : (
              <ul className={ms.rows}>
                {suggestions.map((s) => {
                  const [from, into] = [t.older(name(s.from.name)), name(s.into.name)];
                  return (
                    <li key={s.from.id} className={ms.row}>
                      <span className={ms.pair}>
                        <span className={ms.side}>
                          <span className={ms.name}>{from}</span>
                          <span className={ms.meta}>{olderMeta(s.from)}</span>
                        </span>
                        <span className={ms.arrow} aria-hidden="true">
                          →
                        </span>
                        <span className="visually-hidden"> {t.goesTo} </span>
                        <span className={ms.side}>
                          <span className={ms.name}>{into}</span>
                          <span className={ms.meta}>{intoMeta(s)}</span>
                        </span>
                      </span>
                      <button
                        type="button"
                        className={`btn btn--small ${ms.rowBtn}`}
                        onClick={() => accept([s], s.from.id)}
                        aria-disabled={!!busy}
                      >
                        {busy === s.from.id ? t.merging : t.merge}
                        <span className="visually-hidden"> {t.mergeOf(from, into)}</span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </section>

          <section className={ms.part} aria-labelledby="membres-manuel">
            <div className={ms.partHead}>
              <div className={ms.partWho}>
                <h3 id="membres-manuel" className={ms.partTitle} tabIndex={-1}>
                  {t.manualTitle}
                </h3>
                <p className={ms.partText}>{view.members.length < 2 ? t.manualNone : t.manualText}</p>
              </div>
              <button
                type="button"
                className={`btn btn--small btn--ghost ${ms.partBtn}`}
                onClick={openManual}
                disabled={view.members.length < 2}
              >
                <span className="px-icon px-icon--utilisateur px-icon--s" aria-hidden="true" />
                {t.manualButton}
              </button>
            </div>
          </section>

          <section className={ms.part} aria-labelledby="membres-fusions">
            <div className={ms.partWho}>
              <h3 id="membres-fusions" className={ms.partTitle} tabIndex={-1}>
                {t.mergesTitle}
                {merges.length > 0 && <span className={`px-chip px-chip--muted ${ms.count}`}>{merges.length}</span>}
              </h3>
            </div>
            {merges.length === 0 ? (
              <p className={ms.none}>{t.mergesNone}</p>
            ) : (
              <ul className={ms.rows}>
                {merges.map((m) => {
                  // A nickname's older plays are marked: the same name can be both a person and their older plays.
                  const side = (n: string, linked: boolean) => (linked ? name(n) : t.older(name(n)));
                  const [from, into] = [side(m.from, m.from_linked), side(m.into, m.into_linked)];
                  // Two identities that use the same nickname: "Arthur and Arthur" would say nothing.
                  const twin = from === into;
                  return (
                    <li key={m.id} className={ms.row}>
                      <span className={ms.mergeText}>
                        {twin ? t.mergedTwin(from) : t.mergedRow(from, into)}
                        <span className={ms.meta}>
                          {t.mergedShown(name(m.shown))} · {t.mergedOn(day(m.t))}
                        </span>
                      </span>
                      <button
                        type="button"
                        className={`btn btn--ghost btn--small ${ms.rowBtn}`}
                        onClick={() => act(m.id, () => api.unmergeMember(m.id), t.unmerged, 'membres-fusions')}
                        aria-disabled={!!busy}
                      >
                        {busy === m.id ? t.undoing : t.undo}
                        <span className="visually-hidden"> {twin ? t.undoTwin(from) : t.undoOf(from, into)}</span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </section>
        </>
      )}

      <ConfirmDialog
        open={confirmAll}
        title={t.mergeAllTitle(suggestions.length)}
        message={
          <>
            <p>{t.mergeAllText}</p>
            <ul className={ms.confirmList}>
              {suggestions.slice(0, LISTED).map((s) => (
                <li key={s.from.id}>
                  {t.older(name(s.from.name))} <span aria-hidden="true">→</span>
                  <span className="visually-hidden"> {t.goesTo} </span> {name(s.into.name)}
                  <span className={ms.meta}>{s.since ? t.since(day(s.since)) : t.sinceServer}</span>
                </li>
              ))}
              {suggestions.length > LISTED && <li className={ms.meta}>{t.andMore(suggestions.length - LISTED)}</li>}
            </ul>
          </>
        }
        confirmLabel={t.mergeAllYes}
        onConfirm={() => accept(suggestions, 'all')}
        onClose={() => setConfirmAll(false)}
      />
      <FormDialog
        open={manual}
        title={t.manualTitle}
        message={<p>{t.dialogText}</p>}
        submitLabel={t.merge}
        busyLabel={t.merging}
        canSubmit={!!first && !!second && first !== second}
        onSubmit={() => act('manual', () => api.mergeMembers(first, second), t.merged, 'membres-fusions')}
        onClose={() => setManual(false)}
        fields={(working) => (
          <>
            <div className="field">
              <span id="membres-premier-nom">{t.first}</span>
              <select
                className="select"
                aria-labelledby="membres-premier-nom"
                value={first}
                onChange={(e) => {
                  setFirst(e.target.value);
                  if (e.target.value === second) setSecond('');
                }}
                disabled={working}
                aria-describedby={first ? 'membres-premier' : undefined}
                autoFocus
              >
                <option value="" disabled>
                  {t.placeholder}
                </option>
                {choices.map((c) => (
                  <option key={c.value} value={c.value}>
                    {c.label}
                  </option>
                ))}
              </select>
              {first && (
                <span id="membres-premier" className={ms.picked}>
                  {summary(first)}
                </span>
              )}
            </div>
            <div className="field">
              <span id="membres-second-nom">{t.second}</span>
              <select
                className="select"
                aria-labelledby="membres-second-nom"
                value={second}
                onChange={(e) => setSecond(e.target.value)}
                disabled={working || !first}
                aria-describedby={second ? 'membres-second' : undefined}
              >
                <option value="" disabled>
                  {t.placeholder}
                </option>
                {others.map((c) => (
                  <option key={c.value} value={c.value}>
                    {c.label}
                  </option>
                ))}
              </select>
              {second && (
                <span id="membres-second" className={ms.picked}>
                  {summary(second)}
                </span>
              )}
            </div>
            {view?.members_truncated && <p className="small muted">{t.truncated(view.members.length)}</p>}
            {failed && (
              <p className="error" role="alert">
                {failed}
              </p>
            )}
          </>
        )}
      />
    </Section>
  );
}
