// Settings draft kept in the tab (sessionStorage): a sign-out, an expired session or a reload no
// longer lose pending changes. Typed passwords and secrets are NEVER kept (only a possible
// removal request).

import type { ConfigView } from '@/lib/types';
import { changedFields, isSecret, type Draft, type FieldKey, type SectionKey } from './model';

const KEY = 'tsmb-reglages-brouillon';

export interface StoredDraft {
  at: number;
  fields: Record<FieldKey, unknown>;
}

export function saveDraft(d: Draft, changed: Set<FieldKey>): void {
  const fields: Record<FieldKey, unknown> = {};
  for (const k of changed) {
    const [section, name] = k.split('.') as [SectionKey, string];
    const v = (d[section] as Record<string, unknown>)[name];
    if (isSecret(v)) {
      if (v.remove) fields[k] = { remove: true };
      continue;
    }
    fields[k] = v;
  }
  try {
    if (Object.keys(fields).length) sessionStorage.setItem(KEY, JSON.stringify({ at: Date.now(), fields }));
    else sessionStorage.removeItem(KEY);
  } catch {
    /* storage unavailable: never mind */
  }
}

export function clearDraft(): void {
  try {
    sessionStorage.removeItem(KEY);
  } catch {
    /* storage unavailable */
  }
}

function loadDraft(): StoredDraft | null {
  try {
    const raw = sessionStorage.getItem(KEY);
    if (!raw) return null;
    const v = JSON.parse(raw) as StoredDraft;
    return typeof v?.at === 'number' && v.fields && typeof v.fields === 'object' ? v : null;
  } catch {
    return null;
  }
}

const SECRET_SET: Record<string, (c: ConfigView) => boolean> = {
  'server.password': (c) => c.server.has_password,
  'server.channel_password': (c) => c.server.has_channel_password,
  'spotify.client_secret': (c) => c.spotify.has_client_secret,
};

/** Applies the saved draft to the current form: only the fields it contains change
 *  (the others keep their value, even if someone changed them in the meantime). */
export function applyDraft(base: Draft, stored: StoredDraft, cfg: ConfigView): Draft {
  const d = JSON.parse(JSON.stringify(base)) as Draft;
  for (const [k, v] of Object.entries(stored.fields)) {
    if (cfg.locked.includes(k)) continue;
    const [section, name] = k.split('.');
    const target = d[section as SectionKey] as Record<string, unknown> | undefined;
    if (!target || !(name in target)) continue;
    const cur = target[name];
    if (isSecret(cur)) {
      if (isSecret(v) && v.remove && SECRET_SET[k]?.(cfg)) target[name] = { value: '', remove: true };
    } else if (typeof v === typeof cur) {
      target[name] = v;
    }
  }
  return d;
}

export interface DraftOffer {
  stored: StoredDraft;
  count: number;
}

/** Draft to offer for restoring, if it still brings changes. */
export function draftOffer(base: Draft, cfg: ConfigView): DraftOffer | null {
  const stored = loadDraft();
  if (!stored) return null;
  const count = changedFields(applyDraft(base, stored, cfg), base).size;
  if (!count) {
    clearDraft();
    return null;
  }
  return { stored, count };
}
