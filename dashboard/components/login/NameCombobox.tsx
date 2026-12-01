import { useEffect, useRef, useState, type KeyboardEvent, type RefObject } from 'react';

import { api } from '@/lib/api';
import { useT } from '@/lib/i18n';
import { matchRange, moveActive, typedIsSuggestion } from './code';
import { messages } from './messages';
import styles from './NameCombobox.module.css';

/** Autocompletion from 2 characters, 200 ms after the last keystroke. */
const MIN_CHARS = 2;
const DEBOUNCE_MS = 200;

interface Props {
  id: string;
  value: string;
  onChange: (value: string) => void;
  disabled?: boolean;
  autoFocus?: boolean;
  inputRef?: RefObject<HTMLInputElement | null>;
}

/** Autocompletion response for a typed text. */
interface Results {
  q: string;
  available: boolean;
  names: string[];
}

/**
 * "Your TeamSpeak nickname" field with the list of connected people whose nickname starts with
 * what was typed (ARIA "combobox" pattern: ↑/↓ to browse, Enter to choose, Escape to close,
 * Tab to accept the highlighted suggestion).
 */
export default function NameCombobox({ id, value, onChange, disabled, autoFocus, inputRef }: Props) {
  const t = useT(messages);
  const [results, setResults] = useState<Results | null>(null);
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const [focused, setFocused] = useState(false);
  /** Number of the latest request: an older response is ignored. */
  const seq = useRef(0);
  /** Nickname chosen from the list: no new search until it is edited. */
  const picked = useRef<string | null>(null);

  const q = value.trim();
  useEffect(() => {
    if (q.length < MIN_CHARS || picked.current === value) {
      seq.current += 1;
      if (q.length < MIN_CHARS) setResults(null);
      return;
    }
    const my = ++seq.current;
    const t = setTimeout(() => {
      api
        .loginNames(q)
        .then((r) => {
          if (my !== seq.current) return;
          const found = Array.isArray(r.names) ? r.names : [];
          setResults({ q, available: r.available, names: found });
          setActive(-1);
          if (typedIsSuggestion(found, value)) setOpen(false);
        })
        .catch(() => {
          // Rate limit or bot unreachable: typing still works, without suggestions.
          if (my === seq.current) setResults(null);
        });
    }, DEBOUNCE_MS);
    return () => clearTimeout(t);
  }, [q, value]);

  const fresh = results !== null && results.q === q && picked.current !== value;
  const names = fresh ? results.names : [];
  // The list covers the submit button: it only opens on typing or with ↑/↓, and stays closed when
  // the typed nickname is already one of the suggestions (↑/↓ still reopen it).
  const expanded = open && focused && !disabled && names.length > 0;
  const listId = `${id}-liste`;
  const optionId = (i: number) => `${id}-option-${i}`;

  function pick(name: string) {
    picked.current = name;
    onChange(name);
    setOpen(false);
    setActive(-1);
  }

  function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    switch (e.key) {
      case 'ArrowDown':
      case 'ArrowUp': {
        if (names.length === 0) return;
        e.preventDefault();
        const dir = e.key === 'ArrowDown' ? 1 : -1;
        setActive((a) => (expanded ? moveActive(a, names.length, dir) : moveActive(-1, names.length, dir)));
        setOpen(true);
        return;
      }
      case 'Enter':
        // Without a highlighted suggestion, Enter submits the form with the typed text.
        if (expanded && active >= 0 && active < names.length) {
          e.preventDefault();
          pick(names[active]);
        } else {
          setOpen(false);
        }
        return;
      case 'Escape':
        if (expanded) {
          e.preventDefault();
          setOpen(false);
          setActive(-1);
        }
        return;
      case 'Tab':
        if (expanded && active >= 0 && active < names.length) pick(names[active]);
        return;
    }
  }

  let hint = '';
  if (fresh && !results.available) hint = t.namesUnavailable;
  else if (fresh && names.length === 0) hint = t.noMatch;

  return (
    <div className={`field ${styles.field}`}>
      <label htmlFor={id} className={styles.label}>
        {t.nickname}
      </label>
      <div className={styles.box}>
        <input
          ref={inputRef}
          id={id}
          className="input"
          type="text"
          name="username"
          role="combobox"
          aria-autocomplete="list"
          aria-expanded={expanded}
          aria-controls={listId}
          aria-activedescendant={expanded && active >= 0 ? optionId(active) : undefined}
          aria-describedby={`${id}-aide`}
          autoComplete="off"
          autoCapitalize="none"
          spellCheck={false}
          maxLength={64}
          required
          autoFocus={autoFocus}
          disabled={disabled}
          value={value}
          onChange={(e) => {
            picked.current = null;
            onChange(e.target.value);
            setOpen(true);
            setActive(-1);
          }}
          onKeyDown={onKeyDown}
          // No opening on focus: focus is also set by code (error return, nickname step shown again) and
          // the list would then hide the button and its countdown.
          onFocus={() => setFocused(true)}
          onBlur={() => {
            setFocused(false);
            setOpen(false);
            setActive(-1);
          }}
        />
        <ul id={listId} role="listbox" aria-label={t.connectedPeople} className={`card--parchemin px-frame ${styles.list}`} hidden={!expanded}>
          {names.map((n, i) => (
            <li
              key={n}
              id={optionId(i)}
              role="option"
              aria-selected={i === active}
              className={`${styles.option} ${i === active ? styles.active : ''}`}
              onMouseDown={(e) => {
                // Keeps focus in the field: choosing must not lose it.
                e.preventDefault();
                pick(n);
              }}
            >
              <span aria-hidden="true" className="px-icon px-icon--s px-icon--utilisateur" />
              <Highlighted name={n} typed={q} />
            </li>
          ))}
        </ul>
      </div>
      <p id={`${id}-aide`} className={`small muted ${styles.hint}`} aria-live="polite">
        {hint}
      </p>
    </div>
  );
}

/** Nickname with the typed part in bold. */
function Highlighted({ name, typed }: { name: string; typed: string }) {
  const r = matchRange(name, typed);
  if (!r) return <span className={styles.name}>{name}</span>;
  return (
    <span className={styles.name}>
      {name.slice(0, r[0])}
      <b>{name.slice(r[0], r[1])}</b>
      {name.slice(r[1])}
    </span>
  );
}
