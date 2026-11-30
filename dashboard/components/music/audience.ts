// Who is listening to the bot in its channel, for the Musique page header.

const listFmt =
  typeof Intl !== 'undefined' && 'ListFormat' in Intl ? new Intl.ListFormat('fr-FR', { type: 'conjunction' }) : null;

/** "Arthur, Merlin et Perceval"; beyond 4 names: "Arthur, Merlin, Perceval et 2 autres". */
export function nameList(names: string[]): string {
  if (names.length <= 4) return listFmt ? listFmt.format(names) : names.join(', ');
  const shown = names.slice(0, 3);
  return `${shown.join(', ')} et ${names.length - 3} autres`;
}

/**
 * Continuation of "Dans <canal>": the present people (`present`, excluding the bot) who are
 * listening (`listening`, same definition as listening time: sound not muted, not away, bot not
 * muted for them), in channel order.
 */
export function audienceText(present: string[], listening: string[]): string {
  const ears = new Set(listening);
  const names = present.filter((n) => ears.has(n));
  if (names.length > 0) return ` avec ${nameList(names)}`;
  if (present.length > 0) return ', personne à l’écoute pour l’instant';
  return ', seul pour l’instant';
}
