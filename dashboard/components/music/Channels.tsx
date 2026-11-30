// "Canaux" card: server tree, present users, the bot's channel (accent frame and "Le bot est
// ici" badge) and home channel; "Venir ici" moves the bot.
import { useId, useMemo, useState, type CSSProperties } from 'react';

import { useBot } from '@/lib/bot';
import { plural } from '@/lib/format';
import { canJoinChannel, joinChannelReason } from '@/lib/perm';
import type { ChannelView, Snapshot } from '@/lib/types';
import styles from './Channels.module.css';
import { Icon } from './icons';

// Colours of the initial tokens (art style palette, light text always readable on top).
const TINCTURES = [
  'var(--c-rouge-1)',
  'var(--c-bleu)',
  'var(--c-herbe-0)',
  'var(--c-vin)',
  'var(--c-ardoise)',
  'var(--c-rouille)',
];
function tincture(name: string): string {
  let h = 0;
  for (const ch of name) h = (h * 31 + ch.codePointAt(0)!) >>> 0;
  return TINCTURES[h % TINCTURES.length];
}

interface TreeLines {
  /** A sibling follows (same depth, before any shallower channel): the line continues. */
  cont: boolean;
  /** Ancestor levels whose line runs along this channel (1 = direct parent). */
  rails: number[];
}

/** Tree lines, computed from the depth of each channel (server order). */
function treeLines(channels: ChannelView[]): TreeLines[] {
  const depth = channels.map((c) => Math.min(c.depth, 6));
  const cont = depth.map((d, i) => {
    for (let j = i + 1; j < depth.length; j++) {
      if (depth[j] < d) return false;
      if (depth[j] === d) return true;
    }
    return false;
  });
  const ancestors: number[] = [];
  return depth.map((d, i) => {
    ancestors.length = d;
    const rails: number[] = [];
    for (let k = 1; k < d; k++) {
      const a = ancestors[k];
      if (a !== undefined && cont[a]) rails.push(d - k);
    }
    ancestors[d] = i;
    return { cont: d > 0 && cont[i], rails };
  });
}

export default function Channels({ state }: { state: Snapshot }) {
  const { act } = useBot();
  const uid = useId();
  const [joining, setJoining] = useState<number | null>(null);

  const lines = useMemo(() => treeLines(state.channels), [state.channels]);
  const people = state.channels.reduce((n, c) => n + c.users.filter((u) => u !== state.bot_name).length, 0);

  // Channel where the person signed in through TeamSpeak is ("Tu es ici" marker).
  const mine = state.me.kind === 'teamspeak' ? state.me.channel_id : null;

  async function join(c: ChannelView) {
    if (!canJoinChannel(state, c.id)) return;
    setJoining(c.id);
    await act({ action: 'join', channel: c.id });
    setJoining(null);
  }

  return (
    <section className="card" aria-labelledby={`${uid}-t`}>
      <h2 id={`${uid}-t`} className="card-title">
        Canaux
      </h2>
      <p className={styles.lead}>
        {state.connected ? (
          <>
            <strong>{state.server_name || 'Serveur TeamSpeak'}</strong> ·{' '}
            {plural(people, 'personne connectée', 'personnes connectées')}
          </>
        ) : (
          'Le bot n’est pas connecté au serveur.'
        )}
      </p>

      {state.channels.length === 0 ? (
        <p className="empty">Aucun canal visible.</p>
      ) : (
        <ul className={styles.tree} role="list">
          {state.channels.map((c, i) => {
            const here = c.id === state.channel_id;
            const home = c.id === state.home_channel_id;
            const you = c.id === mine;
            const denied = joinChannelReason(state, c.id);
            const others = c.users.filter((u) => u !== state.bot_name);
            // Long name: it takes the whole line (2 lines at most, full name on hover); the badges move
            // below, on the same line as "Venir ici".
            const long = c.name.length > 24;
            const tags = (
              <span className={styles.tags}>
                {here && (
                  <span className="px-chip px-chip--accent">
                    <Icon name="note" size="s" /> Le bot est ici
                  </span>
                )}
                {home && (
                  <span className="px-chip px-chip--muted">
                    <Icon name="maison" size="s" /> Départ
                  </span>
                )}
                {you && (
                  <span className="px-chip px-chip--muted">
                    <Icon name="utilisateur" size="s" /> Tu es ici
                  </span>
                )}
                <span className={styles.countTag}>
                  <span className="visually-hidden">{plural(others.length, 'personne', 'personnes')}</span>
                  <span aria-hidden="true">{others.length}</span>
                </span>
              </span>
            );
            return (
              <li
                key={c.id}
                className={`${styles.chan} ${c.depth > 0 ? styles.sub : ''} ${lines[i]?.cont ? styles.cont : ''} ${here ? styles.here : ''} ${long ? styles.longChan : ''}`}
                style={{ '--depth': Math.min(c.depth, 6) } as CSSProperties}
              >
                {lines[i]?.rails.map((lvl) => (
                  <span
                    key={lvl}
                    className={styles.rail}
                    style={{ '--lvl': lvl } as CSSProperties}
                    aria-hidden="true"
                  />
                ))}
                <div className={styles.row}>
                  <span className={styles.icon} aria-hidden="true">
                    <Icon name={c.depth > 0 ? 'porte' : 'tour'} />
                  </span>
                  <span className={`${styles.name} ${long ? styles.nameLong : ''}`}>
                    <span className={styles.nameText} title={long ? c.name : undefined}>
                      {c.name}
                    </span>
                    {!long && tags}
                  </span>
                  {long && tags}
                  {!here && state.connected && (
                    <button
                      type="button"
                      className={`btn btn--small btn--ghost ${styles.join}`}
                      onClick={() => join(c)}
                      disabled={joining !== null || !!denied}
                      title={denied ?? `Faire venir le bot dans « ${c.name} »`}
                    >
                      {joining === c.id ? (
                        <Icon name="sablier" className={styles.wait} />
                      ) : (
                        <Icon name="entrer" />
                      )}
                      Venir ici
                      <span className="visually-hidden"> : faire venir le bot dans « {c.name} »</span>
                    </button>
                  )}
                </div>
                {c.users.length > 0 && (
                  <ul className={styles.users} role="list" aria-label={`Présents dans ${c.name}`}>
                    {c.users.map((u, i) => {
                      const bot = u === state.bot_name;
                      return (
                        <li key={`${u}-${i}`} className={`${styles.user} ${bot ? styles.userBot : ''}`}>
                          <span
                            className={styles.avatar}
                            aria-hidden="true"
                            style={bot ? undefined : { background: tincture(u) }}
                          >
                            {bot ? (
                              <Icon name="note" size="s" />
                            ) : (
                              (u.match(/\p{L}|\p{N}/u)?.[0] ?? '?').toLocaleUpperCase('fr-FR')
                            )}
                          </span>
                          <span className={styles.userName}>{u}</span>
                          {bot && <span className="visually-hidden"> (le bot)</span>}
                        </li>
                      );
                    })}
                  </ul>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
